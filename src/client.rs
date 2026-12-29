//! Talks to one router: over REST (RouterOS 7.1 and newer) or the binary API (6 and 7).
//! Both take the same REST-style calls, so the rest of the program does not care which one is used.
use crate::http::{bad, decode, find, read_head};
use crate::store::{Device, Proto};
use crate::wire;
use base64::{prelude::BASE64_STANDARD, Engine};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Small routers need a while for the encryption.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_REPLY: u64 = 64 * 1024 * 1024;
/// How long an idle connection is trusted to still be open.
const KEEP: Duration = Duration::from_secs(20);
/// A change goes over a kept API connection only when that has just been used.
const FRESH: Duration = Duration::from_secs(3);

#[derive(Debug)]
pub enum Error {
    /// The certificate is new (`expected` is None) or differs from the accepted one.
    Cert { fingerprint: String, expected: Option<String> },
    /// No usable answer. `sent` is true when the router may have received the request.
    Net { message: String, sent: bool },
    /// The router answered with an error.
    Router { status: u16, message: String },
}

/// SHA-256 in plain lower-case hex, the way RouterOS shows it.
pub fn fingerprint(der: &[u8]) -> String {
    Sha256::digest(der).iter().map(|b| format!("{b:02x}")).collect()
}

trait Stream: Read + Write + Send {
    fn timeout(&self, t: Duration) -> io::Result<()>;
}
impl Stream for TcpStream {
    fn timeout(&self, t: Duration) -> io::Result<()> {
        self.set_read_timeout(Some(t))
    }
}
impl Stream for native_tls::TlsStream<TcpStream> {
    fn timeout(&self, t: Duration) -> io::Result<()> {
        self.get_ref().set_read_timeout(Some(t))
    }
}
type Conn = BufReader<Box<dyn Stream>>;

pub struct Client {
    host: String,
    port: u16,
    pub proto: Proto,
    user: String,
    password: String,
    fingerprint: Option<String>,
    /// How long to wait for a normal answer.
    wait: Duration,
    /// How long an idle API connection is kept. Each login may add a line to the router's log.
    api_keep: Duration,
    idle: Mutex<Vec<(Instant, Conn)>>,
    v6: OnceLock<bool>,
}

impl Client {
    pub fn new(d: &Device, wait: Duration) -> Self {
        Client {
            host: d.host.clone(),
            port: d.port,
            proto: d.proto,
            user: d.user.clone(),
            password: d.password.clone(),
            fingerprint: d.fingerprint.clone(),
            wait,
            api_keep: crate::config::Limits::default().api_keep,
            idle: Mutex::new(Vec::new()),
            v6: OnceLock::new(),
        }
    }

    /// Sets how long an idle API connection is kept.
    pub fn keeping(mut self, api_keep: Duration) -> Self {
        self.api_keep = api_keep;
        self
    }

    fn api(&self) -> bool {
        matches!(self.proto, Proto::Api | Proto::ApiSsl)
    }

    pub fn is_api(&self) -> bool {
        self.api()
    }

    /// The address that this server has towards the router. Only a connection is opened, nothing is sent.
    pub fn own_address(&self) -> Result<IpAddr, Error> {
        let net = |message: String| Error::Net { message, sent: false };
        let addrs = (self.host.as_str(), self.port).to_socket_addrs().map_err(|e| net(format!("Cannot find {}: {e}", self.host)))?;
        let mut last = net(format!("No address found for {}", self.host));
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).and_then(|t| t.local_addr()) {
                Ok(a) => return Ok(a.ip()),
                Err(e) => last = net(format!("Cannot connect to {addr}: {e}")),
            }
        }
        Err(last)
    }

    /// Connects, and checks the certificate before anything else is sent.
    fn connect(&self) -> Result<Conn, Error> {
        let net = |message: String| Error::Net { message, sent: false };
        let addrs = (self.host.as_str(), self.port)
            .to_socket_addrs()
            .map_err(|e| net(format!("Cannot find {}: {e}", self.host)))?;
        let mut last = net(format!("No address found for {}", self.host));
        for addr in addrs {
            let tcp = match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
                Ok(t) => t,
                Err(e) => {
                    last = net(format!("Cannot connect to {addr}: {e}"));
                    continue;
                }
            };
            tcp.set_nodelay(true)
                .and_then(|_| tcp.set_read_timeout(Some(HANDSHAKE_TIMEOUT)))
                .and_then(|_| tcp.set_write_timeout(Some(HANDSHAKE_TIMEOUT)))
                .map_err(|e| net(e.to_string()))?;
            if !self.proto.encrypted() {
                return Ok(BufReader::new(Box::new(tcp)));
            }
            // Routers have self-signed certificates, so nothing is checked during the handshake. The handshake
            // proves that the router owns its certificate, and the fingerprint below decides whether it is the right one.
            let (tls, seen) = handshake(&self.host, tcp, if self.api() { "api-ssl" } else { "www-ssl" })?;
            if self.fingerprint.as_ref() != Some(&seen) {
                return Err(Error::Cert { fingerprint: seen, expected: self.fingerprint.clone() });
            }
            return Ok(BufReader::new(Box::new(tls)));
        }
        Err(last)
    }

    /// A kept connection, if one was used within `age`.
    fn kept(&self, keep: Duration, age: Duration) -> Option<Conn> {
        let mut idle = self.idle.lock().unwrap();
        idle.retain(|(t, _)| t.elapsed() < keep);
        let last = idle.pop()?;
        if last.0.elapsed() < age {
            return Some(last.1);
        }
        idle.push(last);
        None
    }

    fn keep(&self, conn: Conn) {
        let mut idle = self.idle.lock().unwrap();
        if idle.len() < 4 {
            idle.push((Instant::now(), conn));
        }
    }

    // ---- REST ----

    /// One REST request. Pass `retry` only for requests that change nothing: they may be sent twice.
    fn rest(&self, method: &str, path: &str, body: Option<&Value>, retry: bool, wait: Duration) -> Result<Vec<u8>, Error> {
        let body = body.map(|b| b.to_string()).unwrap_or_default();
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        let msg = format!(
            "{method} /rest/{path} HTTP/1.1\r\nHost: {host}:{}\r\nAuthorization: Basic {}\r\nAccept: application/json\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            self.port,
            BASE64_STANDARD.encode(format!("{}:{}", self.user, self.password)),
            body.len()
        );
        // An idle connection may have been closed by the router, so changes always use a fresh one.
        if let Some(conn) = retry.then(|| self.kept(KEEP, KEEP)).flatten() {
            match self.exchange(conn, &msg, wait) {
                Ok(reply) => return check(reply),
                Err(e) if timed_out(&e) => return Err(lost(e)),
                Err(_) => {} // Closed meanwhile: try once more with a new connection.
            }
        }
        let conn = self.connect()?;
        check(self.exchange(conn, &msg, wait).map_err(lost)?)
    }

    fn exchange(&self, mut conn: Conn, msg: &str, wait: Duration) -> io::Result<(u16, Vec<u8>)> {
        conn.get_ref().timeout(wait)?;
        conn.get_mut().write_all(msg.as_bytes())?;
        conn.get_mut().flush()?;
        let (status, headers) = loop {
            let (start, headers) = read_head(&mut conn)?.ok_or_else(|| bad("closed without an answer"))?;
            let code = start.split(' ').nth(1).and_then(|s| s.parse::<u16>().ok());
            let code = code.filter(|_| start.starts_with("HTTP/1.")).ok_or_else(|| bad("not an HTTP answer"))?;
            if code >= 200 {
                break (code, headers);
            }
        };
        let mut keep = !find(&headers, "connection").is_some_and(|v| v.eq_ignore_ascii_case("close"));
        let chunked = find(&headers, "transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
        let mut body = Vec::new();
        if status == 204 || status == 304 {
            // These never have a body.
        } else if chunked {
            loop {
                let line = short_line(&mut conn)?;
                let size = line.split(';').next().unwrap_or("").trim();
                let size = u64::from_str_radix(size, 16).map_err(|_| bad("bad chunk"))?;
                if size > MAX_REPLY || size + body.len() as u64 > MAX_REPLY {
                    return Err(bad("answer too large"));
                }
                if size == 0 {
                    // Optional trailers, then an empty line.
                    while !short_line(&mut conn)?.trim().is_empty() {}
                    break;
                }
                read_n(&mut conn, size, &mut body)?;
                short_line(&mut conn)?;
            }
        } else if let Some(v) = find(&headers, "content-length") {
            let n: u64 = v.parse().map_err(|_| bad("bad Content-Length"))?;
            if n > MAX_REPLY {
                return Err(bad("answer too large"));
            }
            read_n(&mut conn, n, &mut body)?;
        } else {
            keep = false;
            match conn.by_ref().take(MAX_REPLY).read_to_end(&mut body) {
                Err(e) if e.kind() != io::ErrorKind::UnexpectedEof => return Err(e),
                _ => {}
            }
        }
        if keep {
            self.keep(conn);
        }
        Ok((status, body))
    }

    // ---- binary API ----

    fn api_login(&self) -> Result<Conn, Error> {
        let mut conn = self.connect()?;
        let mut login = |attrs: &[(&str, &str)]| {
            let attrs: Vec<_> = attrs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            wire::command(&mut conn, "/login", &attrs, MAX_REPLY).map_err(lost).map_err(|e| match e {
                // Nothing but the login was sent, so a change has certainly not happened.
                Error::Net { message, .. } => Error::Net { message, sent: false },
                e => e,
            })
        };
        let refused = |m: String| Error::Router { status: 401, message: format!("Wrong username or password ({m})") };
        let done = login(&[("name", &self.user), ("password", &self.password)])?.result.map_err(refused)?;
        // Before 6.43 the router answers with a challenge instead of checking the password.
        if let Some(challenge) = done.iter().find(|(k, _)| k == "ret").and_then(|(_, v)| hex(v)) {
            let sum = md5::compute([&[0], self.password.as_bytes(), &challenge].concat());
            login(&[("name", &self.user), ("response", &format!("00{sum:x}"))])?.result.map_err(refused)?;
        }
        Ok(conn)
    }

    fn api_run(&self, command: &str, words: &[(String, String)], retry: bool, wait: Duration) -> Result<wire::Reply, Error> {
        let run = |mut conn: Conn| -> io::Result<wire::Reply> {
            conn.get_ref().timeout(wait)?;
            let reply = wire::command(&mut conn, command, words, MAX_REPLY)?;
            // After any other ending a late answer could be taken for the next one, so the connection is dropped.
            self.keep(conn);
            Ok(reply)
        };
        let reply = match self.kept(self.api_keep, if retry { self.api_keep } else { FRESH }) {
            Some(conn) => match run(conn) {
                Err(e) if retry && !timed_out(&e) => run(self.api_login()?),
                r => r,
            },
            None => run(self.api_login()?),
        };
        reply.map_err(lost)
    }

    /// Turns a REST-style call into API words and the reply into what REST would have answered.
    fn api_call(&self, method: &str, path: &str, body: Option<&Value>, retry: bool, wait: Duration) -> Result<Value, Error> {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let (menu, last) = path.rsplit_once('/').unwrap_or(("", path));
        let on_item = last.starts_with('*');
        let mut words: Vec<(String, String)> = Vec::new();
        if on_item {
            // For `print` this is a query word, see wire::command.
            words.push((if method == "GET" { "?.id" } else { ".id" }.into(), last.into()));
        }
        for p in query.split('&').filter_map(|p| p.split_once('=')) {
            // `list=x` picks rows, as REST does it. A name with a dot is a word of its own, such as .proplist.
            let pick = method == "GET" && !p.0.starts_with('.');
            words.push((format!("{}{}", if pick { "?" } else { "" }, p.0), decode(p.1)));
        }
        for (k, v) in body.and_then(Value::as_object).into_iter().flatten() {
            words.push((k.clone(), v.as_str().map_or_else(|| v.to_string(), String::from)));
        }
        let command = match (method, on_item) {
            ("GET", true) => format!("/{menu}/print"),
            ("GET", false) => format!("/{path}/print"),
            ("PUT", _) => format!("/{path}/add"),
            ("PATCH", _) => format!("/{menu}/set"),
            ("DELETE", _) => format!("/{menu}/remove"),
            _ => format!("/{path}"),
        };
        let reply = self.api_run(&command, &words, retry, wait)?;
        let done = reply.result.map_err(|message| {
            let gone = message.to_lowercase().contains("no such item");
            Error::Router { status: if gone { 404 } else { 400 }, message }
        })?;
        let object = |a: Vec<(String, String)>| Value::Object(a.into_iter().map(|(k, v)| (k, v.into())).collect::<Map<_, _>>());
        let mut items = reply.items;
        match method {
            "GET" if on_item && items.is_empty() => Err(Error::Router { status: 404, message: "no such item".into() }),
            "GET" if on_item => Ok(object(items.swap_remove(0))),
            // Settings without rows come as one entry without an id. REST has them as an object.
            "GET" if items.len() == 1 && !query.contains(".proplist") && items[0].iter().all(|(k, _)| k != ".id") => {
                Ok(object(items.swap_remove(0)))
            }
            "GET" => Ok(items.into_iter().map(object).collect::<Vec<_>>().into()),
            "PUT" => {
                // The API answers with the new id only. The row is already there, so a failed look at it is no error.
                let id = done.into_iter().find(|(k, _)| k == "ret").map(|(_, v)| v).unwrap_or_default();
                let row = if id.starts_with('*') { self.get(&format!("{path}/{id}")).ok() } else { None };
                Ok(row.unwrap_or_else(|| json!({".id": id})))
            }
            _ if items.is_empty() && !done.is_empty() => Ok(object(done)),
            _ => Ok(items.into_iter().map(object).collect::<Vec<_>>().into()),
        }
    }

    // ---- for both ----

    pub fn call(&self, method: &str, path: &str, body: Option<&Value>, retry: bool) -> Result<Value, Error> {
        self.call_wait(method, path, body, retry, self.wait)
    }

    pub fn call_wait(&self, method: &str, path: &str, body: Option<&Value>, retry: bool, wait: Duration) -> Result<Value, Error> {
        if self.api() {
            return self.api_call(method, path, body, retry, wait);
        }
        let raw = self.rest(method, path, body, retry, wait)?;
        if raw.iter().all(u8::is_ascii_whitespace) {
            return Ok(Value::Null);
        }
        parse(&raw).ok_or_else(|| Error::Net {
            message: "The answer is not JSON. Is this a MikroTik REST API (RouterOS 7.1 or newer)?".into(),
            sent: true,
        })
    }

    pub fn get(&self, path: &str) -> Result<Value, Error> {
        self.call("GET", path, None, true)
    }

    /// Whether the router runs RouterOS 6. Asked once, because only the API reaches version 6 at all.
    pub fn is_v6(&self) -> bool {
        if !self.api() {
            return false;
        }
        if let Some(v) = self.v6.get() {
            return *v;
        }
        let Ok(r) = self.get("system/resource") else { return false };
        *self.v6.get_or_init(|| r["version"].as_str().is_some_and(|v| v.starts_with("6.")))
    }

    /// Exactly `want` bytes of a file from `offset` on (RouterOS 7.13 and newer), or None when they did not arrive whole.
    pub fn file_part(&self, name: &str, offset: usize, chunk: usize, want: usize) -> Result<Option<Vec<u8>>, Error> {
        let wait = Duration::from_secs(30);
        let (offset, chunk) = (offset.to_string(), chunk.to_string());
        if self.api() {
            let words = [("file", name), ("offset", &offset), ("chunk-size", &chunk)].map(|(k, v)| (k.to_string(), v.to_string()));
            return self.api_bytes("/file/read", &words, "data", want, wait);
        }
        let body = json!({"file": name, "offset": offset, "chunk-size": chunk});
        Ok(bytes_of(&self.rest("POST", "file/read", Some(&body), true, wait)?, "data", want))
    }

    /// A small file as a property of its row, for older versions.
    pub fn file_contents(&self, id: &str, want: usize) -> Result<Option<Vec<u8>>, Error> {
        let wait = Duration::from_secs(30);
        if self.api() {
            let words = [("?.id", id), (".proplist", "contents")].map(|(k, v)| (k.to_string(), v.to_string()));
            return self.api_bytes("/file/print", &words, "contents", want, wait);
        }
        Ok(bytes_of(&self.rest("GET", &format!("file/{id}"), None, true, wait)?, "contents", want))
    }

    fn api_bytes(&self, command: &str, words: &[(String, String)], key: &str, want: usize, wait: Duration) -> Result<Option<Vec<u8>>, Error> {
        let reply = self.api_run(command, words, true, wait)?;
        reply.result.map_err(|message| Error::Router { status: 400, message })?;
        let start = format!("={key}=");
        let data = reply.raw.into_iter().find_map(|w| w.strip_prefix(start.as_bytes()).map(<[u8]>::to_vec));
        Ok(data.filter(|d| d.len() == want))
    }
}

/// The TLS handshake without any check of the certificate, and the SHA-256 fingerprint of what the other side showed.
/// The handshake proves that the other side owns that certificate; the caller decides whether it is the right one.
fn handshake(host: &str, tcp: TcpStream, service: &str) -> Result<(native_tls::TlsStream<TcpStream>, String), Error> {
    let net = |message: String| Error::Net { message, sent: false };
    let tls = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .use_sni(host.parse::<IpAddr>().is_err())
        .build()
        .map_err(|e| net(e.to_string()))?;
    let tls = tls.connect(host, tcp).map_err(|e| {
        let why = match e {
            native_tls::HandshakeError::Failure(e) => e.to_string(),
            native_tls::HandshakeError::WouldBlock(_) => "no answer in time".into(),
        };
        net(format!("Secure connection failed: {why}. Does the service {service} have a certificate?"))
    })?;
    let der = tls.peer_certificate().ok().flatten().and_then(|c| c.to_der().ok());
    let seen = fingerprint(&der.ok_or_else(|| net("The router showed no certificate".into()))?);
    Ok((tls, seen))
}

/// Which certificate `host:port` serves right now, as a browser would see it: a fresh connection, nothing sent.
pub fn probe(host: &str, port: u16) -> Result<String, Error> {
    let net = |message: String| Error::Net { message, sent: false };
    let mut last = net(format!("No address found for {host}"));
    for addr in (host, port).to_socket_addrs().map_err(|e| net(format!("Cannot find {host}: {e}")))? {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(tcp) => {
                tcp.set_read_timeout(Some(HANDSHAKE_TIMEOUT)).and_then(|_| tcp.set_write_timeout(Some(HANDSHAKE_TIMEOUT))).map_err(|e| net(e.to_string()))?;
                let (mut tls, seen) = handshake(host, tcp, "www-ssl")?;
                let _ = tls.shutdown();
                return Ok(seen);
            }
            Err(e) => last = net(format!("Cannot connect to {addr}: {e}")),
        }
    }
    Err(last)
}

fn timed_out(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock)
}

/// The request was sent, but no usable answer came.
fn lost(e: io::Error) -> Error {
    let message = if timed_out(&e) { "The router did not answer in time".into() } else { format!("Connection lost: {e}") };
    Error::Net { message, sent: true }
}

fn hex(s: &str) -> Option<Vec<u8>> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

/// Finds text `key` in a REST answer and turns it into exactly `want` bytes.
/// The docs do not say how RouterOS writes bytes above 127, so both ways are tried: raw, then as UTF-8.
fn bytes_of(raw: &[u8], key: &str, want: usize) -> Option<Vec<u8>> {
    let bytes = |s: &str| -> Option<Vec<u8>> {
        let v: Value = serde_json::from_str(s).ok()?;
        let v = if v.is_array() { &v[0] } else { &v };
        let b: Option<Vec<u8>> = v[key].as_str()?.chars().map(|c| u8::try_from(c as u32).ok()).collect();
        b.filter(|b| b.len() == want)
    };
    bytes(&latin1(raw)).or_else(|| bytes(std::str::from_utf8(raw).ok()?))
}

fn short_line(conn: &mut Conn) -> io::Result<String> {
    let mut line = String::new();
    conn.by_ref().take(8192).read_line(&mut line)?;
    Ok(line)
}

fn read_n(conn: &mut Conn, n: u64, out: &mut Vec<u8>) -> io::Result<()> {
    if conn.by_ref().take(n).read_to_end(out)? as u64 != n {
        return Err(bad("answer cut short"));
    }
    Ok(())
}

/// One character per byte.
pub fn latin1(raw: &[u8]) -> String {
    raw.iter().map(|&b| b as char).collect()
}

fn parse(raw: &[u8]) -> Option<Value> {
    match std::str::from_utf8(raw) {
        Ok(s) => serde_json::from_str(s).ok(),
        Err(_) => serde_json::from_str(&latin1(raw)).ok(),
    }
}

fn check((status, body): (u16, Vec<u8>)) -> Result<Vec<u8>, Error> {
    if (200..300).contains(&status) {
        return Ok(body);
    }
    let v = parse(&body).unwrap_or(Value::Null);
    let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let message = match (text("message"), text("detail")) {
        (m, d) if m.is_empty() && d.is_empty() => format!("HTTP status {status}"),
        (m, d) if d.is_empty() => m,
        (m, d) if m.is_empty() => d,
        (m, d) => format!("{m}: {d}"),
    };
    Err(Error::Router { status, message })
}
