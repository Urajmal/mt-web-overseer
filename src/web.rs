//! A small HTTPS client for Let's Encrypt, Cloudflare and GitHub. Certificates are checked against the system's list.
use crate::http::{bad, find, read_head};
use serde_json::Value;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(30);
const MAX: u64 = 1024 * 1024;

pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        find(&self.headers, name)
    }
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_default()
    }
}

/// Fetches a file of at most `max` bytes. Redirects are followed, because GitHub keeps its files on another server.
pub fn fetch(url: &str, max: usize) -> Result<Vec<u8>, String> {
    let mut url = url.to_string();
    for _ in 0..5 {
        let r = request("GET", &url, &[], b"", max as u64 + 64 * 1024)?;
        match r.status {
            200 if r.body.len() <= max => return Ok(r.body),
            200 => return Err("The file is too large".into()),
            301 | 302 | 303 | 307 | 308 => url = r.header("location").ok_or("The server sent a redirect without an address")?.to_string(),
            s => return Err(format!("The server answered with error {s}")),
        }
    }
    Err("Too many redirects".into())
}

pub fn send(method: &str, url: &str, headers: &[(&str, &str)], body: &[u8]) -> Result<Reply, String> {
    request(method, url, headers, body, MAX)
}

/// One request on its own connection. Redirects are not followed.
/// Plain http:// is only accepted to this computer itself, where the automatic tests have their stand-ins.
fn request(method: &str, url: &str, headers: &[(&str, &str)], body: &[u8], max: u64) -> Result<Reply, String> {
    let (tls, rest) = match url.split_once("://") {
        Some(("https", r)) => (true, r),
        Some(("http", r)) if r.starts_with("127.0.0.1:") => (false, r),
        _ => return Err(format!("{url} is not an https:// address")),
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (name, port) = match host.split_once(':') {
        Some((n, p)) => (n, p.parse().map_err(|_| format!("{url} has a bad port"))?),
        None => (host, 443),
    };
    let mut msg = format!("{method} /{path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: mt-web/{}\r\nAccept: */*\r\nConnection: close\r\nContent-Length: {}\r\n", env!("CARGO_PKG_VERSION"), body.len());
    for (k, v) in headers {
        msg += &format!("{k}: {v}\r\n");
    }
    if [method, host, path].iter().any(|s| s.contains(|c: char| c.is_whitespace() || c.is_control())) || headers.iter().any(|(_, v)| v.contains(['\r', '\n'])) {
        return Err(format!("{url} has characters that are not allowed"));
    }
    msg += "\r\n";
    let lost = |e: String| format!("{name} does not answer: {e}");
    let mut last = lost("no address found".into());
    for addr in (name, port).to_socket_addrs().map_err(|e| lost(e.to_string()))? {
        let tcp = match TcpStream::connect_timeout(&addr, Duration::from_secs(10)) {
            Ok(t) => t,
            Err(e) => {
                last = lost(e.to_string());
                continue;
            }
        };
        tcp.set_read_timeout(Some(WAIT)).and_then(|_| tcp.set_write_timeout(Some(WAIT))).map_err(|e| lost(e.to_string()))?;
        let parts = [msg.as_bytes(), body].concat();
        return if tls {
            let t = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
            talk(t.connect(name, tcp).map_err(|e| lost(e.to_string()))?, &parts, method == "HEAD", max)
        } else {
            talk(tcp, &parts, method == "HEAD", max)
        }
        .map_err(|e| lost(e.to_string()));
    }
    Err(last)
}

/// The answer to a HEAD request has no body, whatever its headers say.
fn talk(mut s: impl Read + Write, msg: &[u8], head: bool, max: u64) -> io::Result<Reply> {
    s.write_all(msg)?;
    s.flush()?;
    let mut r = BufReader::new(s.take(max));
    let (start, headers) = read_head(&mut r)?.ok_or_else(|| bad("the connection was closed"))?;
    let status = start.split(' ').nth(1).and_then(|s| s.parse().ok()).ok_or_else(|| bad("unexpected reply"))?;
    let mut body = Vec::new();
    if head || status == 204 {
        return Ok(Reply { status, headers, body });
    }
    if find(&headers, "transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked")) {
        loop {
            let mut line = String::new();
            r.read_line(&mut line)?;
            let size = u64::from_str_radix(line.split(';').next().unwrap_or("").trim(), 16).map_err(|_| bad("unexpected reply"))?;
            if size == 0 {
                break;
            }
            if size > max || (&mut r).take(size).read_to_end(&mut body)? as u64 != size {
                return Err(bad("incomplete reply"));
            }
            r.read_line(&mut String::new())?;
        }
    } else if let Some(len) = find(&headers, "content-length") {
        let len: u64 = len.parse().map_err(|_| bad("unexpected reply"))?;
        if len > max || (&mut r).take(len).read_to_end(&mut body)? as u64 != len {
            return Err(bad("incomplete reply"));
        }
    } else {
        r.read_to_end(&mut body)?;
    }
    Ok(Reply { status, headers, body })
}
