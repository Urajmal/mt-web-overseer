//! Simulated routers for the demo and the tests, RouterOS 6 and 7 over all four protocols.
//! They answer the calls this program uses, as the MikroTik manual describes them. They are not a full RouterOS.
use crate::client::fingerprint;
use crate::http::{serve, Request, Response, Service};
use crate::store::Proto;
use crate::wire;
use base64::{prelude::BASE64_STANDARD, Engine};
use rustls::pki_types::{pem::PemObject, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{self, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

pub const USER: &str = "demo";
pub const PASSWORD: &str = "demo-Pass-4711";
const CHALLENGE: &str = "00112233445566778899aabbccddeeff";

pub struct Sim {
    pub port: u16,
    pub proto: Proto,
    /// RouterOS 6 instead of 7.
    pub v6: bool,
    /// Set when the connection is encrypted.
    pub fingerprint: Option<String>,
    /// How many requests arrived, logins included, whatever the answer was.
    pub requests: AtomicUsize,
    /// How many logins over the binary API succeeded.
    pub logins: AtomicUsize,
    /// Asks for the challenge login used before 6.43.
    pub old_login: AtomicBool,
    /// The next request with this text in its path (REST: method and path) is carried out, but answered this much later.
    pub late: Mutex<Option<(String, Duration)>>,
    /// Version 6 with the separate `ntp` package, which takes only IP addresses.
    pub ntp_package: AtomicBool,
    /// How many more requests (REST) or logins (API) other users than `USER` may make. Then they are refused.
    pub others: AtomicUsize,
    /// Closes every connection without an answer, like a router that went away.
    pub off: AtomicBool,
    /// Menus the router user may not use.
    pub forbidden: Mutex<Vec<String>>,
    /// Every menu by path: a list of rows, or one object.
    pub menus: Mutex<HashMap<String, Value>>,
    pub files: Mutex<HashMap<String, Vec<u8>>>,
    /// What goes wrong: `empty-file`, `short-read`, `big-export`, `no-check`, `no-download`, `never-back`, `wrong-version`, `no-restart`, `lost-upgrade`,
    /// `no-file-id` (files are deleted by name only), `no-fetch` (this server cannot be reached), `bad-fetch` (a file arrives cut off),
    /// `no-contents` (no files from text), `old-logout` (logins end with request-logout),
    /// and for certificates: `no-pem` (no import from text), `no-key` (keys are not imported), `ignore-switch` (www-ssl keeps serving the old one).
    pub faults: Mutex<Vec<&'static str>>,
    /// Backup files still being written, with the number of times they were looked at.
    growing: Mutex<HashMap<String, usize>>,
    /// The version that an update installs, and how long a restart takes.
    pub newest: Mutex<String>,
    pub restart: Mutex<Duration>,
    /// Every command that changes something, in order.
    pub commands: Mutex<Vec<String>>,
    /// Writes bytes above 127 raw into JSON instead of as UTF-8.
    raw_bytes: bool,
    /// Certificates with their key, made with `certificate/sign` or imported, by name.
    signed: Mutex<HashMap<String, Arc<ServerConfig>>>,
    /// What each encrypted service serves right now, by service name. Changing a service's certificate changes this.
    serving: Mutex<HashMap<String, Arc<ServerConfig>>>,
    /// Imported certificates without their key yet, by name.
    imported: Mutex<HashMap<String, Vec<u8>>>,
    /// Ports kept for the encrypted services until they are turned on.
    spare: Mutex<HashMap<String, TcpListener>>,
    me: OnceLock<Weak<Sim>>,
    started: Instant,
    next_id: AtomicUsize,
}

struct Door(Arc<Sim>);

/// A connection that breaks when the router is switched off.
struct Line(Box<dyn Both>, Arc<Sim>);

impl Read for Line {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(buf)?;
        if self.1.off.load(Ordering::SeqCst) { Err(io::ErrorKind::ConnectionReset.into()) } else { Ok(n) }
    }
}

impl Write for Line {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // Switched off in the middle of a command: it was carried out, but nobody hears about it.
        if self.1.off.load(Ordering::SeqCst) && self.1.fault("lost-upgrade") {
            return Err(io::ErrorKind::ConnectionReset.into());
        }
        self.0.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Service for Door {
    fn answer(&self, req: Request) -> Response {
        self.0.reply(req)
    }
}

type Answer = Result<Value, (u16, String)>;

fn trap<T>(detail: impl Into<String>) -> Result<T, (u16, String)> {
    Err((400, detail.into()))
}

trait Both: Read + Write {}
impl<T: Read + Write> Both for T {}

/// The rows of one address list, for a request with `list=`.
fn only_list(mut v: Value, name: Option<&str>) -> Value {
    if let (Some(name), Some(rows)) = (name, v.as_array_mut()) {
        rows.retain(|r| r["list"] == name);
    }
    v
}

impl Sim {
    /// RouterOS 7 with REST on a free local port. `branch` picks the second set of data.
    pub fn start(branch: bool, https: bool) -> Arc<Sim> {
        Sim::open(branch, false, if https { Proto::Https } else { Proto::Http })
    }

    pub fn open(branch: bool, v6: bool, proto: Proto) -> Arc<Sim> {
        let listener = TcpListener::bind("127.0.0.1:0").expect("free port");
        let mut tls = None;
        let mut print = None;
        if proto.encrypted() {
            let (config, p) = certificate();
            (tls, print) = (Some(config), Some(p));
        }
        let (mut menus, files) = seed(branch);
        // An encrypted router already has the certificate that "Enable HTTPS" makes, and uses it.
        if let Some(p) = &print {
            menus.insert("certificate".into(), json!([
                {".id": "*C1", "name": "mt-overseer-ca", "fingerprint": "ca".repeat(32), "private-key": "true", "invalid": "false", "expired": "false"},
                {".id": "*C2", "name": "mt-overseer-https", "fingerprint": p, "private-key": "true", "invalid": "false", "expired": "false"}]));
        }
        let port = listener.local_addr().unwrap().port().to_string();
        let mut spare = HashMap::new();
        for s in menus.get_mut("ip/service").and_then(Value::as_array_mut).unwrap() {
            if s["name"] == service_name(proto) && s["dynamic"] != "true" {
                s["port"] = port.as_str().into();
                s["disabled"] = "false".into();
                if proto.encrypted() {
                    s["certificate"] = "mt-overseer-https".into();
                }
            } else if let Some(name) = s["name"].as_str().filter(|n| n.ends_with("-ssl")).map(String::from) {
                let l = TcpListener::bind("127.0.0.1:0").expect("free port");
                s["port"] = l.local_addr().unwrap().port().to_string().into();
                spare.insert(name, l);
            }
            if v6 {
                let limit = s.as_object_mut().unwrap().shift_remove("available-from").unwrap_or_default();
                s["address"] = limit;
            }
        }
        if v6 {
            as_version_6(&mut menus);
        }
        let sim = Arc::new(Sim {
            port: listener.local_addr().unwrap().port(),
            proto,
            v6,
            fingerprint: print,
            requests: AtomicUsize::new(0),
            logins: AtomicUsize::new(0),
            old_login: AtomicBool::new(false),
            late: Mutex::new(None),
            ntp_package: AtomicBool::new(false),
            others: AtomicUsize::new(usize::MAX),
            off: AtomicBool::new(false),
            forbidden: Mutex::default(),
            menus: Mutex::new(menus),
            files: Mutex::new(files),
            faults: Mutex::default(),
            growing: Mutex::default(),
            newest: Mutex::new(if v6 { "6.49.19" } else { "7.27" }.into()),
            restart: Mutex::new(Duration::from_secs(4)),
            commands: Mutex::default(),
            raw_bytes: branch,
            signed: Mutex::new(tls.iter().map(|t| ("mt-overseer-https".to_string(), t.clone())).collect()),
            serving: Mutex::new(tls.iter().map(|t| (service_name(proto).to_string(), t.clone())).collect()),
            imported: Mutex::default(),
            spare: Mutex::new(spare),
            me: OnceLock::new(),
            started: Instant::now(),
            next_id: AtomicUsize::new(0x100),
        });
        let _ = sim.me.set(Arc::downgrade(&sim));
        sim.clone().listen(listener, proto);
        // Over API-SSL on version 7, HTTPS is on as well, with the same certificate, as mt-overseer leaves it.
        if proto == Proto::ApiSsl && !v6 {
            let mut menus = sim.menus.lock().unwrap();
            let www = menus.get_mut("ip/service").and_then(Value::as_array_mut).unwrap().iter_mut().find(|s| s["name"] == "www-ssl").unwrap();
            www["disabled"] = "false".into();
            www["certificate"] = "mt-overseer-https".into();
            let mut row = www.as_object().unwrap().clone();
            drop(menus);
            sim.serve_more(&mut row).expect("www-ssl");
        }
        sim
    }

    fn listen(self: Arc<Self>, listener: TcpListener, proto: Proto) {
        let me = self;
        std::thread::spawn(move || {
            for tcp in listener.incoming().flatten() {
                if me.off.load(Ordering::SeqCst) || me.switched_off(proto) {
                    continue;
                }
                let tls = proto.encrypted().then(|| me.serving.lock().unwrap().get(service_name(proto)).cloned()).flatten();
                let me = me.clone();
                std::thread::spawn(move || {
                    let _ = tcp.set_read_timeout(Some(Duration::from_secs(150)));
                    let _ = tcp.set_nodelay(true);
                    let stream: Box<dyn Both> = match tls.map(ServerConnection::new) {
                        Some(Ok(conn)) => Box::new(StreamOwned::new(conn, tcp)),
                        Some(Err(_)) => return,
                        None => Box::new(tcp),
                    };
                    let stream: Box<dyn Both> = Box::new(Line(stream, me.clone()));
                    let _ = match proto {
                        Proto::Https | Proto::Http => serve(stream, &Door(me)),
                        Proto::Api | Proto::ApiSsl => me.serve_api(stream),
                    };
                });
            }
        });
    }

    fn switched_off(&self, proto: Proto) -> bool {
        let menus = self.menus.lock().unwrap();
        crate::secure::service(&menus["ip/service"], service_name(proto)).is_some_and(|s| s["disabled"] == "true")
    }

    /// What a change under IP > Services does: the simulated router really opens the port.
    fn serve_more(&self, row: &mut Map<String, Value>) -> Result<(), (u16, String)> {
        let name = row["name"].as_str().unwrap_or("").to_string();
        let Some(proto) = Proto::ALL.into_iter().find(|p| p.encrypted() && service_name(*p) == name) else { return Ok(()) };
        if row["disabled"] == "true" {
            return Ok(());
        }
        let config = row.get("certificate").and_then(Value::as_str).and_then(|c| self.signed.lock().unwrap().get(c).cloned());
        let config = config.ok_or((400, "input does not match any value of certificate".to_string()))?;
        let mut serving = self.serving.lock().unwrap();
        if !serving.contains_key(&name) || !self.fault("ignore-switch") {
            serving.insert(name.clone(), config);
        }
        drop(serving);
        let Some(listener) = self.spare.lock().unwrap().remove(&name) else { return Ok(()) };
        self.me.get().and_then(Weak::upgrade).expect("running").listen(listener, proto);
        Ok(())
    }

    /// Makes `www-ssl` serve a certificate other than the listed one.
    pub fn swap_certificate(&self) {
        self.signed.lock().unwrap().insert("mt-overseer-https".into(), certificate().0);
    }

    /// Whether a user of the router logs in with the right password.
    // The new name of `fetch_update` is not in Rust 1.85.
    #[allow(deprecated)]
    fn lets_in(&self, user: &str, right: impl Fn(&str) -> bool) -> bool {
        let menus = self.menus.lock().unwrap();
        let known = menus["user"].as_array().into_iter().flatten().any(|u| u["name"] == user && u["disabled"] != "true" && u["password"].as_str().is_some_and(&right));
        known && (user == USER || self.others.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_ok())
    }

    fn wait_if_late(&self, path: &str) {
        let late = self.late.lock().unwrap().take_if(|(p, _)| path.contains(p.as_str()));
        if let Some((_, time)) = late {
            std::thread::sleep(time);
        }
    }

    // ---- REST ----

    fn reply(&self, req: Request) -> Response {
        self.requests.fetch_add(1, Ordering::SeqCst);
        if self.v6 {
            return Response::new(404, "text/html", "<html>404 Not Found</html>");
        }
        let given = req.header("authorization").and_then(|a| BASE64_STANDARD.decode(a.strip_prefix("Basic ")?).ok());
        let given = given.and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
        let (user, password) = given.split_once(':').unwrap_or_default();
        if !self.lets_in(user, |p| p == password) {
            return Response::json(401, &json!({"error": 401, "message": "Unauthorized"}));
        }
        let body = match req.body.is_empty() {
            true => Ok(Map::new()),
            false => serde_json::from_slice(&req.body).or_else(|_| trap("invalid JSON")),
        };
        let result = match req.path.strip_prefix("/rest/") {
            Some(path) => body.and_then(|b| self.route(&req.method, path, req.param(".proplist"), b)).map(|v| only_list(v, req.param("list"))),
            None => Err((404, "no such page".into())),
        };
        self.wait_if_late(&format!("{} {}", req.method, req.path));
        match result {
            Ok(Value::Null) => Response { status: 204, headers: vec![], body: vec![] },
            Ok(v) if self.raw_bytes && req.path.ends_with("file/read") => {
                let raw: Vec<u8> = v.to_string().chars().map(|c| c as u8).collect();
                Response::new(200, "application/json", raw)
            }
            Ok(v) => Response::json(200, &v),
            Err((status, detail)) => {
                let message = if status == 404 { "Not Found" } else { "Bad Request" };
                Response::json(status, &json!({"error": status, "message": message, "detail": detail}))
            }
        }
    }

    // ---- binary API ----

    fn serve_api(&self, stream: Box<dyn Both>) -> io::Result<()> {
        let mut c = BufReader::new(stream);
        let mut known = false;
        loop {
            let words = wire::read_sentence(&mut c, &mut (4 << 20))?;
            let Some(first) = words.first() else { continue };
            self.requests.fetch_add(1, Ordering::SeqCst);
            let command = wire::text(first);
            let attrs = wire::attributes(&words[1..]);
            if command == "/login" {
                let get = |k: &str| attrs.iter().find(|(n, _)| n == k).map_or("", |(_, v)| v);
                let old = self.old_login.load(Ordering::SeqCst);
                if old && get("response").is_empty() {
                    wire::write_sentence(&mut c, &["!done".to_string(), format!("=ret={CHALLENGE}")])?;
                    continue;
                }
                let bytes = (0..16).map(|i| u8::from_str_radix(&CHALLENGE[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<_>>();
                let sum = |p: &str| format!("00{:x}", md5::compute([&[0], p.as_bytes(), &bytes].concat()));
                known = self.lets_in(get("name"), |p| if old { get("response") == sum(p) } else { get("password") == p });
                if known {
                    self.logins.fetch_add(1, Ordering::SeqCst);
                } else {
                    wire::write_sentence(&mut c, &["!trap", "=message=invalid user name or password (6)"])?;
                }
                wire::write_sentence(&mut c, &["!done"])?;
                continue;
            }
            if !known {
                return wire::write_sentence(&mut c, &["!fatal", "not logged in"]);
            }
            let id = words.iter().find_map(|w| w.strip_prefix(b"?.id=".as_slice())).map(wire::text);
            let named = words.iter().find_map(|w| w.strip_prefix(b"?list=".as_slice())).map(wire::text);
            let result = self.api_route(&command, id, attrs).map(|(rows, ret)| match only_list(rows.into(), named.as_deref()) {
                Value::Array(rows) => (rows, ret),
                _ => (vec![], ret),
            });
            self.wait_if_late(&command);
            let mut done = vec![b"!done".to_vec()];
            match result {
                Ok((rows, ret)) => {
                    for r in rows {
                        let mut s = vec![b"!re".to_vec()];
                        for (k, v) in r.as_object().unwrap() {
                            let v = v.as_str().unwrap_or("");
                            // File contents are kept as one character per byte.
                            let raw = ["data", "contents"].contains(&k.as_str());
                            let v = if raw { v.chars().map(|c| c as u8).collect() } else { v.as_bytes().to_vec() };
                            s.push([format!("={k}=").into_bytes(), v].concat());
                        }
                        wire::write_sentence(&mut c, &s)?;
                    }
                    done.extend(ret.map(|r| format!("=ret={r}").into_bytes()));
                }
                Err(message) => wire::write_sentence(&mut c, &["!trap".to_string(), format!("=message={message}")])?,
            }
            wire::write_sentence(&mut c, &done)?;
        }
    }

    /// Rows, and the new id after `add`.
    fn api_route(&self, command: &str, query: Option<String>, attrs: wire::Attrs) -> Result<(Vec<Value>, Option<String>), String> {
        let mut body: Map<String, Value> = attrs.into_iter().map(|(k, v)| (k, v.into())).collect();
        let (menu, verb) = command.trim_start_matches('/').rsplit_once('/').unwrap_or(("", command.trim_start_matches('/')));
        let proplist = body.shift_remove(".proplist").and_then(|v| v.as_str().map(String::from));
        let mut item = || body.shift_remove(".id").and_then(|v| Some(format!("{menu}/{}", v.as_str()?)));
        let keep = |mut v: Value| {
            if let (Some(p), Some(o)) = (&proplist, v.as_object_mut()) {
                o.retain(|k, _| p.split(',').any(|x| x == k));
            }
            v
        };
        let result = match verb {
            "print" => match query {
                Some(id) => match self.route("GET", &format!("{menu}/{id}"), None, Map::new()) {
                    Err((404, _)) => Ok(json!([])),
                    r => r.map(keep),
                },
                None => self.route("GET", menu, proplist.as_deref(), Map::new()),
            },
            "add" => {
                let row = self.route("PUT", menu, None, body).map_err(|e| e.1)?;
                return Ok((vec![], row[".id"].as_str().map(String::from)));
            }
            "remove" => self.route("DELETE", &item().ok_or("no such item")?, None, Map::new()),
            "set" => match item() {
                Some(path) => self.route("PATCH", &path, None, body).map(|_| Value::Null),
                None => self.route("POST", &format!("{menu}/set"), None, body),
            },
            _ => self.route("POST", format!("{menu}/{verb}").trim_start_matches('/'), None, body),
        };
        match result.map_err(|e| e.1)? {
            Value::Array(rows) => Ok((rows, None)),
            Value::Null => Ok((vec![], None)),
            one => Ok((vec![one], None)),
        }
    }

    // ---- the router itself ----

    fn fault(&self, what: &str) -> bool {
        self.faults.lock().unwrap().contains(&what)
    }

    /// A new file is first empty, then half there, then finished.
    fn grow(&self, rows: &mut Value) {
        let (files, mut growing) = (self.files.lock().unwrap(), self.growing.lock().unwrap());
        for r in rows.as_array_mut().into_iter().flatten() {
            let name = r["name"].as_str().unwrap_or("").to_string();
            if let Some(looks) = growing.get_mut(&name) {
                let size = if self.fault("empty-file") { 0 } else { files[&name].len() * (*looks).min(2) / 2 };
                *looks += 1;
                r["size"] = size.to_string().into();
            }
        }
    }

    fn route(&self, method: &str, path: &str, proplist: Option<&str>, body: Map<String, Value>) -> Answer {
        let mut menus = self.menus.lock().unwrap();
        if self.v6 && path.starts_with("tool/netwatch") {
            if let Some(k) = ["type", "port", "name"].iter().find(|k| body.contains_key(**k)) {
                return trap(format!("unknown parameter {k}"));
            }
        }
        if method != "GET" {
            self.commands.lock().unwrap().push(path.into());
            self.strict(path, &body)?;
        }
        if self.forbidden.lock().unwrap().iter().any(|m| path.starts_with(m.as_str())) {
            return trap("not enough permissions (9)");
        }
        let (head, last) = path.rsplit_once('/').unwrap_or(("", path));
        match method {
            "GET" if last.starts_with('*') => {
                let rows = menus.get(head).and_then(Value::as_array);
                let row = rows.into_iter().flatten().find(|r| r[".id"] == last).cloned();
                let mut row = row.ok_or((404, "no such item".to_string()))?;
                if head == "file" {
                    self.add_contents(&mut row);
                }
                Ok(row)
            }
            "GET" => {
                if path == "file" {
                    self.grow(menus.get_mut(path).unwrap());
                }
                let mut v = menus.get(path).cloned().ok_or((400, format!("no such command or directory ({last})")))?;
                if path == "user" {
                    // Passwords are never shown.
                    v.as_array_mut().unwrap().iter_mut().for_each(|r| drop(r.as_object_mut().unwrap().shift_remove("password")));
                }
                if path == "system/resource" {
                    let t = self.started.elapsed().as_secs();
                    v["uptime"] = format!("5d4h{}m{}s", 10 + t / 60 % 50, t % 60).into();
                    v["cpu-load"] = format!("{}", (12.0 + 9.0 * (t as f64 / 7.0).sin()) as u32).into();
                }
                if let (Some(list), Some(rows)) = (proplist, v.as_array_mut()) {
                    let keep: Vec<&str> = list.split(',').collect();
                    for r in rows {
                        r.as_object_mut().unwrap().retain(|k, _| keep.contains(&k.as_str()));
                    }
                }
                Ok(v)
            }
            "PUT" if path == "file" && !self.v6 && !self.fault("no-contents") => {
                // A new file with its contents, as RouterOS 7 makes it.
                let name = body.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                let data: Vec<u8> = body.get("contents").and_then(Value::as_str).unwrap_or("").bytes().collect();
                if name.is_empty() || data.len() > 61439 {
                    return trap("invalid value for argument contents");
                }
                let id = self.next_id.fetch_add(1, Ordering::SeqCst);
                let row = json!({".id": format!("*{id:X}"), "name": name, "type": file_type(&name), "size": data.len().to_string()});
                self.files.lock().unwrap().insert(name, data);
                menus.get_mut("file").and_then(Value::as_array_mut).unwrap().push(row.clone());
                Ok(row)
            }
            "PUT" if path == "file" => trap("no such command"),
            "PUT" => {
                let rows = menus.get_mut(path).and_then(Value::as_array_mut);
                let rows = rows.ok_or((400, "no such command or directory".to_string()))?;
                let mut row = Map::new();
                let id = self.next_id.fetch_add(1, Ordering::SeqCst);
                row.insert(".id".into(), format!("*{id:X}").into());
                row.extend(body);
                let before = row.shift_remove("place-before");
                let at = match &before {
                    Some(id) => rows.iter().position(|r| r[".id"] == *id && r["dynamic"] != "true").ok_or((400, "no such item (place-before)".to_string()))?,
                    None => rows.len(),
                };
                valid(path, &row)?;
                for (k, v) in defaults(path).into_iter().filter(|(k, _)| !(self.v6 && path == "tool/netwatch" && *k == "type")) {
                    row.entry(k).or_insert(v.into());
                }
                rows.insert(at, row.clone().into());
                Ok(row.into())
            }
            "PATCH" => {
                let row = find(&mut menus, head, last)?;
                let mut new = row.clone();
                merge(&mut new, body);
                valid(head, &new)?;
                if head == "ip/service" {
                    self.serve_more(&mut new)?;
                }
                *row = new;
                Ok(row.clone().into())
            }
            "DELETE" if head == "user/active" && (self.v6 || self.fault("old-logout")) => trap("no such command"),
            "DELETE" => {
                let gone = find(&mut menus, head, last)?.clone();
                if head == "file" {
                    self.files.lock().unwrap().remove(gone["name"].as_str().unwrap_or(""));
                }
                menus.get_mut(head).and_then(Value::as_array_mut).unwrap().retain(|r| r[".id"] != last);
                Ok(Value::Null)
            }
            "POST" => self.command(&mut menus, head, last, body),
            _ => trap("unsupported method"),
        }
    }

    /// Refuses what the version does not know. The rules come from the mock router of mt-overseer.
    fn strict(&self, path: &str, body: &Map<String, Value>) -> Result<(), (u16, String)> {
        for (k, v) in body {
            let v = v.as_str().unwrap_or("");
            let ok = match (path, k.as_str()) {
                ("system/ntp/client/set", "servers") => !self.v6,
                ("system/ntp/client/set", "server-dns-names") => self.v6 && !self.ntp_package.load(Ordering::SeqCst),
                ("system/ntp/client/set", "primary-ntp" | "secondary-ntp") => self.v6 && ip(v),
                // 7.17 replaced `no` with `auto`.
                ("ip/cloud/set", "ddns-enabled") => ["yes", if self.v6 { "no" } else { "auto" }].contains(&v),
                ("ip/cloud/set", "ddns-update-interval") => !v.ends_with('s'),
                ("system/leds/settings/set", k) => k == "all-leds-off" && ["never", "immediate", "after-1h", "after-1min"].contains(&v),
                ("ip/settings/set", k) => k == "tcp-syncookies" && ["yes", "no"].contains(&v),
                _ => true,
            };
            if !ok {
                return trap(format!("unknown parameter or value: {k}={v}"));
            }
        }
        Ok(())
    }

    fn command(&self, menus: &mut HashMap<String, Value>, menu: &str, cmd: &str, body: Map<String, Value>) -> Answer {
        let arg = |k: &str| body.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match (menu, cmd) {
            ("interface", "monitor-traffic") => {
                let t = self.started.elapsed().as_secs_f64();
                let rows = arg("interface");
                let rates = rows.split(',').map(|n| {
                    let seed = n.bytes().fold(self.port as u64 % 7, |a, b| a * 31 % 9973 + b as u64) as f64;
                    let iface = menus["interface"].as_array().unwrap().iter().find(|r| r["name"] == n);
                    let on = iface.is_some_and(|r| r["running"] == "true" && r["disabled"] != "true");
                    let top = if on { 2e6 + seed * 9e3 } else { 0.0 };
                    let wave = |p: f64| (top * (1.1 + (t / 6.0 + p).sin() * 0.7 + (t / 1.7 + p * 3.0).sin() * 0.3)) as u64;
                    json!({"name": n, "rx-bits-per-second": wave(seed).to_string(), "tx-bits-per-second": (wave(seed + 2.0) / 5).to_string()})
                });
                Ok(rates.collect::<Vec<_>>().into())
            }
            ("interface/lte", "monitor") => {
                let row = menus.get(menu).and_then(Value::as_array).into_iter().flatten().find(|r| r["name"] == arg("numbers").as_str());
                row.ok_or((400, "no such item".to_string()))?;
                Ok(json!([{"current-operator": "Example Mobile", "access-technology": "Evolved 3G (LTE)", "primary-band": "B3@20Mhz earfcn: 1300 phy-cellid: 251",
                    "session-uptime": "2d3h", "rssi": "-67", "rsrp": "-96", "rsrq": "-9.5", "sinr": "14", "ri": "2"}]))
            }
            ("system/package/update", "check-for-updates") => {
                let now = menus["system/resource"]["version"].as_str().unwrap().split(' ').next().unwrap().to_string();
                let p = menus.get_mut(menu).unwrap().as_object_mut().unwrap();
                p.shift_remove("latest-version");
                if self.fault("no-check") {
                    p.insert("status".into(), "ERROR: could not resolve dns name".into());
                    return Ok(json!([]));
                }
                let new = self.newest.lock().unwrap().clone();
                p.insert("status".into(), if new == now { "System is already up to date" } else { "New version is available" }.into());
                p.insert("latest-version".into(), new.into());
                Ok(json!([]))
            }
            ("system/package/update", "download") => {
                let status = if self.fault("no-download") { "ERROR: not enough disk space" } else { "Downloaded, please reboot router to upgrade it" };
                menus.get_mut(menu).unwrap()["status"] = status.into();
                Ok(json!([]))
            }
            ("system/routerboard", "upgrade") => {
                menus.get_mut(menu).unwrap()["written"] = "true".into();
                if self.fault("lost-upgrade") {
                    self.off.store(true, Ordering::SeqCst);
                }
                Ok(json!([]))
            }
            ("system", "shutdown") => {
                self.off.store(true, Ordering::SeqCst);
                Ok(json!([]))
            }
            ("system", "reboot") if self.fault("no-restart") => Ok(json!([])),
            ("system", "reboot") => {
                let me = self.me.get().unwrap().clone();
                let time = *self.restart.lock().unwrap();
                self.off.store(true, Ordering::SeqCst);
                std::thread::spawn(move || {
                    std::thread::sleep(time);
                    if let Some(me) = me.upgrade().filter(|s| !s.fault("never-back")) {
                        me.started_again();
                    }
                });
                Ok(json!([]))
            }
            ("system/backup", "save") | ("", "export") => {
                let (name, data) = if cmd == "save" {
                    (format!("{}.backup", arg("name")), (0..80_001u32).map(|i| (i * 11 + i / 200) as u8).collect())
                } else {
                    let lines = if self.fault("big-export") { 2000 } else { 20 };
                    (format!("{}.rsc", arg("file")), (0..lines).map(|n| format!("/ip address add address=192.0.2.{}/24\n", n % 250)).collect::<String>().into_bytes())
                };
                self.files.lock().unwrap().insert(name.clone(), data);
                self.growing.lock().unwrap().insert(name.clone(), 0);
                let id = self.next_id.fetch_add(1, Ordering::SeqCst);
                let kind = if cmd == "save" { "backup" } else { "script" };
                // Some RouterOS versions give files ids that are not `*` and hex: the cause of "Bad row id" in 0.7.0.
                let row_id = if self.fault("name-ids") { format!("*{name}") } else { format!("*{id:X}") };
                menus.get_mut("file").unwrap().as_array_mut().unwrap().push(json!({".id": row_id, "name": name, "type": kind, "size": "0"}));
                Ok(json!([]))
            }
            ("user/active", "request-logout") if self.fault("old-logout") => {
                find(menus, menu, &arg("numbers"))?;
                menus.get_mut(menu).unwrap().as_array_mut().unwrap().retain(|r| r[".id"] != arg("numbers").as_str());
                Ok(json!([]))
            }
            ("tool", "fetch") => {
                if self.fault("no-fetch") {
                    return trap("failure: connection timeout");
                }
                let mut data = fetch(&arg("url")).map_err(|e| (400, format!("failure: {e}")))?;
                if self.fault("bad-fetch") {
                    data.pop();
                }
                let name = arg("dst-path");
                let id = self.next_id.fetch_add(1, Ordering::SeqCst);
                menus.get_mut("file").unwrap().as_array_mut().unwrap().push(json!({".id": format!("*{id:X}"), "name": name, "type": file_type(&name), "size": data.len().to_string()}));
                self.files.lock().unwrap().insert(name, data);
                Ok(json!([{"status": "finished"}]))
            }
            ("file", "remove") => {
                let rows = menus.get_mut(menu).unwrap().as_array_mut().unwrap();
                let row = rows.iter().position(|r| if body.contains_key(".id") { !self.fault("no-file-id") && r[".id"] == arg(".id").as_str() } else { r["name"] == arg("numbers").as_str() });
                let row = rows.remove(row.ok_or((404, "no such item".to_string()))?);
                self.files.lock().unwrap().remove(row["name"].as_str().unwrap_or(""));
                Ok(json!([]))
            }
            ("file", "read") if crate::update::version_key(menus["system/resource"]["version"].as_str().unwrap()).0 >= vec![7, 13] => {
                let files = self.files.lock().unwrap();
                let data = files.get(&arg("file")).ok_or((400, "no such file".to_string()))?;
                let size = arg("chunk-size").parse::<usize>().unwrap_or(32768);
                if size > 32768 {
                    return trap("value of chunk-size out of range (1..32768)");
                }
                let data = if self.fault("short-read") { &data[..data.len() - 1] } else { &data[..] };
                let from = arg("offset").parse::<usize>().unwrap_or(0).min(data.len());
                let part: String = data[from..data.len().min(from + size)].iter().map(|&b| b as char).collect();
                Ok(json!([{"data": part}]))
            }
            (_, "set") if menus.get(menu).is_some_and(Value::is_object) => {
                let row = menus.get_mut(menu).unwrap().as_object_mut().unwrap();
                let mut new = row.clone();
                merge(&mut new, body);
                valid(menu, &new)?;
                *row = new;
                Ok(json!([]))
            }
            ("ip/firewall/filter" | "ip/firewall/nat", "unset") => {
                let row = find(menus, menu, &arg("numbers"))?;
                let mut new = row.clone();
                new.shift_remove(&arg("value-name"));
                valid(menu, &new)?;
                *row = new;
                Ok(json!([]))
            }
            ("ip/firewall/filter" | "ip/firewall/nat", "move") => {
                find(menus, menu, &arg("numbers"))?;
                let rows = menus.get_mut(menu).unwrap().as_array_mut().unwrap();
                let at = rows.iter().position(|r| r[".id"] == arg("numbers").as_str()).unwrap();
                let row = rows.remove(at);
                let to = rows.iter().position(|r| r[".id"] == arg("destination").as_str()).unwrap_or(rows.len());
                rows.insert(to, row);
                Ok(json!([]))
            }
            ("ip/dhcp-server/lease", "make-static") => {
                find(menus, menu, &arg(".id"))?.insert("dynamic".into(), "false".into());
                Ok(json!([]))
            }
            ("system/ntp/client", "reset-freq-drift") if !self.v6 => {
                menus.get_mut(menu).unwrap()["status"] = "synchronized".into();
                Ok(json!([]))
            }
            ("ip/cloud", "force-update") => {
                let cloud = menus.get_mut(menu).unwrap();
                if cloud["ddns-enabled"] == "yes" {
                    cloud["dns-name"] = "demo0000.sn.mynetname.net".into();
                    // A documentation address (RFC 5737), never a real one.
                    cloud["public-address"] = "203.0.113.10".into();
                }
                Ok(json!([]))
            }
            ("certificate", "sign") => {
                // The name of this argument differs between versions.
                let key = if self.v6 { "number" } else { "numbers" };
                if !body.contains_key(key) {
                    return trap("unknown parameter");
                }
                let rows = menus.get_mut(menu).unwrap().as_array_mut().unwrap();
                let ca = rows.iter().any(|r| r["name"] == arg("ca").as_str() && r["fingerprint"].is_string());
                let row = rows.iter_mut().find(|r| r["name"] == arg(key).as_str()).ok_or((400, "no such item".to_string()))?;
                if row["key-usage"].as_str().unwrap_or("").contains("tls-server") && !ca {
                    return trap("CA is needed");
                }
                let (config, print) = certificate();
                self.signed.lock().unwrap().insert(arg(key), config);
                row["fingerprint"] = print.into();
                row["private-key"] = "true".into();
                Ok(json!([]))
            }
            ("certificate", "import") if !self.v6 => self.import(menus, &body),
            ("system/script", "run") => {
                let row = find(menus, menu, &arg(".id"))?;
                let n: u32 = row.get("run-count").and_then(Value::as_str).and_then(|s| s.parse().ok()).unwrap_or(0);
                row.insert("run-count".into(), (n + 1).to_string().into());
                row.insert("last-started".into(), "2026-12-15 23:59:00".into());
                Ok(json!([]))
            }
            _ => trap("no such command"),
        }
    }

    /// `/certificate import`, from `pem=` text or from a file that is deleted afterwards. A certificate becomes a row;
    /// a key is attached to the certificate it belongs to. Answers with the counters RouterOS shows.
    fn import(&self, menus: &mut HashMap<String, Value>, body: &Map<String, Value>) -> Answer {
        let arg = |k: &str| body.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let text = if body.contains_key("pem") {
            if self.fault("no-pem") {
                return trap("unknown parameter pem");
            }
            arg("pem")
        } else {
            let name = arg("file-name");
            let data = self.files.lock().unwrap().remove(&name).ok_or((400, "no such file".to_string()))?;
            menus.get_mut("file").and_then(Value::as_array_mut).unwrap().retain(|r| r["name"] != name.as_str());
            String::from_utf8_lossy(&data).into_owned()
        };
        let blocks = crate::routercert::blocks(&text);
        let (mut certs, mut keys, mut failed) = (0, 0, 0);
        let rows = menus.get_mut("certificate").and_then(Value::as_array_mut).unwrap();
        for b in &blocks {
            if b.label == "CERTIFICATE" {
                let print = fingerprint(&b.der);
                if rows.iter().any(|r| r["fingerprint"] == print.as_str()) {
                    return trap("certificate already exists");
                }
                // A second certificate under one name gets a number, as on RouterOS.
                let mut name = arg("name");
                if name.is_empty() || rows.iter().any(|r| r["name"] == name.as_str()) {
                    name = format!("{}_{}", if name.is_empty() { "cert" } else { &name }, rows.len());
                }
                let id = self.next_id.fetch_add(1, Ordering::SeqCst);
                rows.push(json!({".id": format!("*{id:X}"), "name": name, "fingerprint": print, "private-key": "false", "invalid": "false", "expired": "false",
                    "invalid-after": "2027-12-18 00:00:00"}));
                self.imported.lock().unwrap().insert(name, b.der.clone());
                certs += 1;
            } else if b.label.ends_with("PRIVATE KEY") {
                let encrypted = b.label == "ENCRYPTED PRIVATE KEY" || b.text.contains("ENCRYPTED");
                let key = PrivateKeyDer::from_pem_slice(b.text.as_bytes()).ok();
                // This simulation cannot decrypt keys.
                let (Some(key), false) = (key, encrypted) else {
                    failed += 1;
                    continue;
                };
                if self.fault("no-key") {
                    continue;
                }
                let mut imported = self.imported.lock().unwrap();
                let found = imported.iter().find_map(|(n, der)| {
                    let chain = vec![rustls::pki_types::CertificateDer::from(der.clone())];
                    crate::tls::check_pair(chain, key.clone_key()).ok().map(|c| (n.clone(), c))
                });
                if let Some((name, config)) = found {
                    imported.remove(&name);
                    self.signed.lock().unwrap().insert(name.clone(), config);
                    if let Some(r) = rows.iter_mut().find(|r| r["name"] == name.as_str()) {
                        r["private-key"] = "true".into();
                    }
                    keys += 1;
                }
            }
        }
        Ok(json!([{"certificates-imported": certs.to_string(), "private-keys-imported": keys.to_string(), "files-imported": "1",
            "decryption-failures": failed.to_string(), "keys-with-no-certificate": "0"}]))
    }

    /// Installs what was prepared before the restart.
    fn started_again(&self) {
        let mut menus = self.menus.lock().unwrap();
        let p = menus.get_mut("system/package/update").unwrap();
        if p["status"].as_str().is_some_and(|s| s.starts_with("Downloaded")) {
            let new = if self.fault("wrong-version") { "7.1".into() } else { self.newest.lock().unwrap().clone() };
            p["status"] = "".into();
            let channel = p["channel"].as_str().unwrap().to_string();
            menus.get_mut("system/resource").unwrap()["version"] = format!("{new} ({channel})").into();
            menus.get_mut("system/routerboard").unwrap()["upgrade-firmware"] = new.into();
        }
        let b = menus.get_mut("system/routerboard").unwrap().as_object_mut().unwrap();
        if b.shift_remove("written").is_some() {
            let new = b["upgrade-firmware"].clone();
            b.insert("current-firmware".into(), new);
        }
        drop(menus);
        self.off.store(false, Ordering::SeqCst);
    }

    fn add_contents(&self, row: &mut Value) {
        let files = self.files.lock().unwrap();
        let limit = if self.v6 { 4096 } else { 60 * 1024 };
        if let Some(data) = row["name"].as_str().and_then(|n| files.get(n)).filter(|d| d.len() < limit) {
            row["contents"] = data.iter().map(|&b| b as char).collect::<String>().into();
        }
    }
}

/// `https://host:port/path` as `/tool fetch` gets it with check-certificate=no.
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let (host, path) = url.strip_prefix("https://").and_then(|u| u.split_once('/')).ok_or("bad url")?;
    let tls = native_tls::TlsConnector::builder().danger_accept_invalid_certs(true).danger_accept_invalid_hostnames(true).use_sni(false).build().map_err(|e| e.to_string())?;
    let tcp = std::net::TcpStream::connect(host).map_err(|e| e.to_string())?;
    let mut s = tls.connect("router", tcp).map_err(|e| e.to_string())?;
    s.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes()).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    let _ = s.read_to_end(&mut raw);
    let cut = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or("closed")?;
    if !raw.starts_with(b"HTTP/1.1 200") {
        return Err("404 Not Found".into());
    }
    Ok(raw.split_off(cut + 4))
}

/// The type that RouterOS shows, from the ending of the name.
fn file_type(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((_, "npk")) => "package".into(),
        Some((_, "backup")) => "backup".into(),
        Some((_, "rsc")) => "script".into(),
        Some((_, e)) => format!(".{e} file"),
        None => "file".into(),
    }
}

fn service_name(p: Proto) -> &'static str {
    ["www-ssl", "www", "api-ssl", "api"][p as usize]
}

/// A new self-signed certificate and its fingerprint.
fn certificate() -> (Arc<ServerConfig>, String) {
    let cert = rcgen::generate_simple_self_signed(vec!["router.lan".into()]).expect("certificate");
    let key = PrivateKeyDer::try_from(cert.key_pair.serialize_der()).expect("key");
    #[allow(deprecated)]
    let config = ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("TLS versions")
        .with_no_client_auth()
        .with_single_cert(vec![cert.cert.der().clone()], key)
        .expect("certificate");
    (Arc::new(config), fingerprint(cert.cert.der()))
}

fn find<'a>(menus: &'a mut HashMap<String, Value>, menu: &str, id: &str) -> Result<&'a mut Map<String, Value>, (u16, String)> {
    let rows = menus.get_mut(menu).and_then(Value::as_array_mut);
    let row = rows.into_iter().flatten().find(|r| r[".id"] == id);
    row.and_then(Value::as_object_mut).ok_or((404, "no such item".into()))
}

fn merge(row: &mut Map<String, Value>, new: Map<String, Value>) {
    for (k, v) in new {
        if v == "" {
            row.shift_remove(&k);
        } else {
            row.insert(k, v);
        }
    }
}

fn ip(s: &str) -> bool {
    s.parse::<std::net::IpAddr>().is_ok()
}

/// A few of the checks a real router makes, so that the page has real errors to show.
fn valid(menu: &str, row: &Map<String, Value>) -> Result<(), (u16, String)> {
    let get = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or("");
    let each = |k: &str| get(k).split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect::<Vec<_>>();
    let ok = match menu {
        "ip/address" => get("address").split('/').next().is_some_and(ip),
        "ip/dns" => each("servers").iter().all(|s| ip(s)),
        "ip/route" => get("dst-address").split('/').next().is_some_and(ip),
        "interface/wireguard/peers" => each("allowed-address").iter().all(|a| ip(a.split('/').next().unwrap_or(""))),
        "ip/pool" => each("ranges").iter().all(|r| r.split('-').all(|p| ip(p.split('/').next().unwrap_or("")))),
        "tool/netwatch" => ip(get("host")),
        _ => true,
    };
    let key = |k: &str| get(k).is_empty() || crate::wifi::valid_passphrase(get(k));
    if !["passphrase", "security.passphrase", "wpa2-pre-shared-key", "wpa-pre-shared-key"].iter().all(|k| key(k)) {
        return trap("invalid value for argument passphrase");
    }
    if menu == "interface/wireless" && get("country").chars().any(char::is_uppercase) {
        return trap("input does not match any value of country");
    }
    if !ok {
        let field = match menu {
            "ip/dns" => "servers",
            "ip/pool" => "ranges",
            "tool/netwatch" => "host",
            "ip/route" => "dst-address",
            "interface/wireguard/peers" => "allowed-address",
            _ => "address",
        };
        return trap(format!("invalid value for argument {field}"));
    }
    let ports = !get("dst-port").is_empty() || !get("src-port").is_empty();
    if menu.starts_with("ip/firewall") && ports && !["tcp", "udp"].contains(&get("protocol")) {
        return trap("ports can be specified if proto is tcp,udp,udp-lite,dccp,sctp");
    }
    Ok(())
}

/// What stands for every key that has to stay secret.
pub const SECRET_KEY: &str = "ZGVtbyBwcml2YXRlIGtleSwgbXVzdCBub3Qgc2hvdyE=";

fn defaults(menu: &str) -> Vec<(&'static str, &'static str)> {
    let mut d = vec![("disabled", "false"), ("dynamic", "false")];
    d.extend(match menu {
        "ip/firewall/filter" | "ip/firewall/nat" => vec![("log", "false"), ("bytes", "0"), ("packets", "0")],
        "tool/netwatch" => vec![("status", "unknown"), ("type", "simple"), ("interval", "10s"), ("timeout", "3s")],
        "system/script" => vec![("run-count", "0"), ("owner", USER)],
        "system/scheduler" => vec![("run-count", "0"), ("interval", "0s"), ("start-time", "startup")],
        "interface/bridge" => {
            vec![("running", "true"), ("vlan-filtering", "false"), ("protocol-mode", "rstp"), ("igmp-snooping", "false"), ("pvid", "1")]
        }
        "interface/bridge/port" => vec![("pvid", "1"), ("frame-types", "admit-all"), ("ingress-filtering", "true")],
        "interface/vlan" => vec![("running", "true"), ("mtu", "1500")],
        "ip/dhcp-server" => vec![("lease-time", "30m")],
        "ip/route" => vec![("distance", "1"), ("active", "true"), ("routing-table", "main")],
        // Real routers answer with the private key too. The page must never see it.
        "interface/wireguard" => vec![("running", "true"), ("mtu", "1420"), ("listen-port", "13231"), ("private-key", SECRET_KEY), ("public-key", "bmV3IGRlbW8gcHVibGljIGtleSwgbm90IGEgcmVhbCE=")],
        "interface/wireguard/peers" => vec![("endpoint-port", "0"), ("persistent-keepalive", "0s"), ("rx", "0"), ("tx", "0"), ("last-handshake", "never"), ("private-key", SECRET_KEY)],
        _ => vec![],
    });
    d
}

fn seed(branch: bool) -> (HashMap<String, Value>, HashMap<String, Vec<u8>>) {
    let n = if branch { 20 } else { 10 };
    let mut m: HashMap<String, Value> = HashMap::new();
    let mut id = 0;
    let mut put = |path: &str, rows: Vec<Value>| {
        let rows: Vec<Value> = rows
            .into_iter()
            .map(|r| {
                id += 1;
                let mut row = Map::new();
                row.insert(".id".into(), format!("*{id:X}").into());
                row.extend(r.as_object().unwrap().clone());
                for k in ["disabled", "dynamic"] {
                    row.entry(k).or_insert("false".into());
                }
                row.into()
            })
            .collect();
        m.insert(path.into(), rows.into());
    };
    let net = |rest: &str| format!("192.168.{n}.{rest}");
    let uplink = if branch { "lte1" } else { "ether1" };

    let mut ifs = vec![
        json!({"name": uplink, "type": if branch {"lte"} else {"ether"}, "mtu": "1500", "mac-address": "48:A9:8A:10:00:01", "running": "true", "comment": "Internet"}),
        json!({"name": "ether2", "type": "ether", "mtu": "1500", "mac-address": "48:A9:8A:10:00:02", "running": "true"}),
        json!({"name": "ether3", "type": "ether", "mtu": "1500", "mac-address": "48:A9:8A:10:00:03", "running": "true", "comment": "Access point"}),
        json!({"name": "ether4", "type": "ether", "mtu": "1500", "mac-address": "48:A9:8A:10:00:04", "running": "false"}),
        json!({"name": "ether5", "type": "ether", "mtu": "1500", "mac-address": "48:A9:8A:10:00:05", "running": "false", "disabled": "true"}),
        json!({"name": "bridge", "type": "bridge", "mtu": "auto", "mac-address": "48:A9:8A:10:00:02", "running": "true"}),
        json!({"name": "vlan30", "type": "vlan", "mtu": "1500", "mac-address": "48:A9:8A:10:00:02", "running": "true", "comment": "Guests"}),
    ];
    if branch {
        ifs.remove(4);
    }
    put("interface", ifs);
    put("ip/address", vec![
        json!({"address": net("1/24"), "network": net("0"), "interface": "bridge", "comment": "LAN"}),
        json!({"address": format!("10.30.{n}.1/24"), "network": format!("10.30.{n}.0"), "interface": "vlan30", "comment": "Guests"}),
        json!({"address": format!("100.64.{n}.7/24"), "network": format!("100.64.{n}.0"), "interface": uplink, "dynamic": "true"}),
        json!({"address": format!("10.200.{n}.1/24"), "network": format!("10.200.{n}.0"), "interface": "wg-office", "comment": "WireGuard"}),
    ]);
    put("interface/bridge", vec![
        json!({"name": "bridge", "running": "true", "vlan-filtering": if branch {"false"} else {"true"}, "pvid": "1", "protocol-mode": "rstp", "igmp-snooping": "false", "comment": "LAN"}),
    ]);
    put("interface/bridge/port", ["ether2", "ether3", "ether4"].iter().map(|i| {
        json!({"interface": i, "bridge": "bridge", "pvid": "1", "frame-types": "admit-all", "ingress-filtering": "true"})
    }).collect());
    put("interface/vlan", vec![
        json!({"name": "vlan30", "vlan-id": "30", "interface": "bridge", "mtu": "1500", "running": "true", "comment": "Guests"}),
    ]);
    put("interface/bridge/vlan", vec![
        json!({"bridge": "bridge", "vlan-ids": "30", "tagged": "bridge,ether3", "untagged": "", "current-tagged": "bridge,ether3", "current-untagged": ""}),
        json!({"bridge": "bridge", "vlan-ids": "1", "tagged": "", "untagged": "", "current-tagged": "", "current-untagged": "bridge,ether2,ether3", "dynamic": "true"}),
    ]);
    put("ip/pool", vec![
        json!({"name": "lan-pool", "ranges": format!("{}-{}", net("100"), net("199"))}),
        json!({"name": "guest-pool", "ranges": format!("10.30.{n}.10-10.30.{n}.250")}),
    ]);
    put("ip/dhcp-server", vec![
        json!({"name": "lan", "interface": "bridge", "address-pool": "lan-pool", "lease-time": "30m"}),
        json!({"name": "guests", "interface": "vlan30", "address-pool": "guest-pool", "lease-time": "1h", "disabled": if branch {"true"} else {"false"}}),
    ]);
    put("ip/dhcp-server/network", vec![
        json!({"address": net("0/24"), "gateway": net("1"), "dns-server": net("1"), "domain": "lan"}),
        json!({"address": format!("10.30.{n}.0/24"), "gateway": format!("10.30.{n}.1"), "dns-server": "9.9.9.9"}),
    ]);
    put("ip/dhcp-server/lease", vec![
        json!({"address": net("20"), "mac-address": "00:11:32:AA:00:20", "host-name": "nas", "server": "lan", "status": "bound", "expires-after": "21m10s", "comment": "Storage"}),
        json!({"address": net("101"), "mac-address": "F4:0F:24:BB:01:01", "host-name": "laptop", "server": "lan", "status": "bound", "expires-after": "12m3s", "dynamic": "true"}),
        json!({"address": net("102"), "mac-address": "A0:20:A6:BB:01:02", "host-name": "printer", "server": "lan", "status": "bound", "expires-after": "28m41s", "dynamic": "true"}),
    ]);
    put("ip/dhcp-client", vec![
        json!({"interface": uplink, "status": "bound", "address": format!("100.64.{n}.7/24"), "gateway": format!("100.64.{n}.1"), "dhcp-server": format!("100.64.{n}.1"),
            "primary-dns": format!("100.64.{n}.1"), "use-peer-dns": "true", "add-default-route": "yes", "expires-after": "41m12s", "comment": "Internet"}),
    ]);
    put("ip/route", vec![
        json!({"dst-address": "0.0.0.0/0", "gateway": format!("100.64.{n}.1"), "distance": "1", "active": "true", "dynamic": "true", "routing-table": "main"}),
        json!({"dst-address": net("0/24"), "gateway": "bridge", "distance": "0", "active": "true", "dynamic": "true", "routing-table": "main"}),
        json!({"dst-address": "10.99.0.0/16", "gateway": net("2"), "distance": "1", "active": "true", "routing-table": "main", "comment": "Warehouse"}),
    ]);
    put("ip/dns/static", vec![
        json!({"name": "router.lan", "address": net("1"), "ttl": "1d", "type": "A"}),
        json!({"name": "nas.lan", "address": net("20"), "ttl": "1d", "type": "A", "comment": "Backups"}),
        json!({"name": "files.lan", "cname": "nas.lan", "ttl": "1d", "type": "CNAME", "disabled": "true"}),
    ]);
    put("ip/firewall/filter", vec![
        json!({"chain": "input", "action": "accept", "connection-state": "established,related,untracked", "comment": "Known connections", "log": "false", "bytes": "918273645", "packets": "1290341"}),
        json!({"chain": "input", "action": "drop", "connection-state": "invalid", "comment": "Broken packets", "log": "false", "bytes": "40233", "packets": "812"}),
        json!({"chain": "input", "action": "accept", "protocol": "icmp", "comment": "Ping", "log": "false", "bytes": "77112", "packets": "918"}),
        json!({"chain": "input", "action": "drop", "in-interface-list": "!LAN", "comment": "Nothing else from outside", "log": "false", "bytes": "6120034", "packets": "99120"}),
        json!({"chain": "forward", "action": "accept", "connection-state": "established,related,untracked", "comment": "Known connections", "log": "false", "bytes": "73918273645", "packets": "81290341"}),
        json!({"chain": "forward", "action": "drop", "connection-state": "new", "connection-nat-state": "!dstnat", "in-interface-list": "WAN", "comment": "Only forwarded ports from outside", "log": "false", "bytes": "51002", "packets": "733"}),
        json!({"chain": "forward", "action": "drop", "src-address": format!("10.30.{n}.0/24"), "dst-address": net("0/24"), "comment": "Guests stay out of the LAN", "log": "true", "bytes": "1204", "packets": "14", "disabled": if branch {"true"} else {"false"}}),
    ]);
    put("ip/firewall/nat", vec![
        json!({"chain": "srcnat", "action": "masquerade", "out-interface-list": "WAN", "comment": "Internet access", "log": "false", "bytes": "8123123", "packets": "88123"}),
        json!({"chain": "dstnat", "action": "dst-nat", "protocol": "tcp", "dst-port": "8443", "to-addresses": net("20"), "to-ports": "443", "in-interface": uplink, "comment": "NAS", "log": "false", "bytes": "66120", "packets": "812"}),
    ]);
    put("ip/firewall/address-list", vec![
        json!({"list": "admins", "address": net("5"), "creation-time": "2026-12-01 09:00:00", "comment": "Office PC"}),
        json!({"list": "admins", "address": "198.51.100.0/24", "creation-time": "2026-12-01 09:01:00"}),
        json!({"list": "blocked", "address": "203.0.113.200", "timeout": "23h10m", "creation-time": "2026-12-15 12:00:00", "dynamic": "true"}),
    ]);
    put("interface/wireguard", vec![
        json!({"name": "wg-office", "running": "true", "listen-port": "13231", "mtu": "1420", "private-key": SECRET_KEY, "public-key": format!("ZGVtbyBwdWJsaWMga2V5IG9mIHJvdXRlciBOby4gIC{}=", if branch {"y"} else {"x"}), "comment": "Tunnel of this page"}),
    ]);
    let peer = |name: &str, last: &str, rest: Value| {
        let mut p = json!({"name": name, "interface": "wg-office", "allowed-address": format!("10.200.{n}.{last}/32"), "public-key": format!("ZGVtbyBwdWJsaWMga2V5IG9mIGEgcGVlciwgTm8uI{last}="),
            "private-key": SECRET_KEY, "preshared-key": SECRET_KEY, "endpoint-address": "", "endpoint-port": "0", "persistent-keepalive": "0s", "rx": "0", "tx": "0"});
        p.as_object_mut().unwrap().extend(rest.as_object().unwrap().clone());
        p
    };
    put("interface/wireguard/peers", vec![
        peer("server", "22", json!({"current-endpoint-address": "203.0.113.5", "current-endpoint-port": "13231", "endpoint-address": "vpn.example.com", "endpoint-port": "13231", "persistent-keepalive": "25s",
            "last-handshake": "1m12s", "rx": "48210344", "tx": "120398112", "comment": "Server of this page"})),
        peer("laptop", "33", json!({"current-endpoint-address": "198.51.100.71", "current-endpoint-port": "51820", "last-handshake": "2d3h14m", "rx": "9120331", "tx": "30112938", "comment": "Laptop at home"})),
        peer("phone", "44", json!({"last-handshake": if branch {"24s"} else {"0s"}, "rx": if branch {"188212"} else {"0"}, "comment": "Phone"})),
    ]);
    put("tool/netwatch", vec![
        json!({"host": "1.1.1.1", "type": "icmp", "interval": "10s", "timeout": "3s", "status": "up", "since": "2026-12-11 08:12:44", "comment": "Internet"}),
        json!({"host": net("20"), "type": "simple", "interval": "1m", "timeout": "1s", "status": if branch {"down"} else {"up"}, "since": "2026-12-14 19:02:10", "comment": "NAS", "down-script": ":log warning \"NAS is down\""}),
    ]);
    let lan = net("0/24");
    let service = |name: &str, port: &str, off: &str, from: &str| json!({"name": name, "port": port, "disabled": off, "available-from": from});
    put("ip/service", vec![
        // An open connection, listed under the same name since 7.19.
        json!({"name": "www", "port": "80", "dynamic": "true", "available-from": ""}),
        service("telnet", "23", "true", ""), service("ftp", "21", "true", ""), service("www", "80", "true", ""),
        service("ssh", "22", "false", &lan), service("www-ssl", "443", "true", ""), service("api", "8728", "true", ""),
        service("winbox", "8291", "false", &lan), service("api-ssl", "8729", "true", ""),
    ]);
    put("certificate", vec![]);
    put("user", vec![
        json!({"name": USER, "group": "full", "password": PASSWORD, "address": "", "last-logged-in": "2026-12-15 23:58:12", "comment": "Login of this page"}),
        json!({"name": "admin", "group": "full", "password": "demo-only", "address": "", "last-logged-in": "2026-11-02 09:14:40", "disabled": "true"}),
        json!({"name": "anna", "group": "read", "password": "demo-only", "address": format!("192.168.{n}.0/24"), "last-logged-in": "2026-12-14 16:20:03", "comment": "Office"}),
    ]);
    let all = ["local", "telnet", "ssh", "ftp", "reboot", "read", "write", "policy", "test", "winbox", "password", "web", "sniff", "sensitive", "api", "romon", "rest-api"];
    let group = |name: &str, not: &[&str]| json!({"name": name, "skin": "default", "policy": all.iter().map(|p| if not.contains(p) { format!("!{p}") } else { p.to_string() }).collect::<Vec<_>>().join(",")});
    put("user/group", vec![
        group("read", &["ftp", "write", "policy"]), group("write", &["ftp", "policy"]), group("full", &[]),
        group("backup", &["local", "telnet", "ftp", "reboot", "write", "policy", "winbox", "password", "web", "sniff", "romon"]),
    ]);
    put("user/active", vec![
        json!({"when": "2026-12-15 23:58:12", "name": USER, "address": net("5"), "via": "api", "group": "full"}),
        json!({"when": "2026-12-15 21:03:55", "name": "anna", "address": net("101"), "via": "winbox", "group": "read"}),
    ]);
    put("system/logging/action", vec![json!({"name": "memory", "target": "memory", "memory-lines": "1000"}), json!({"name": "echo", "target": "echo"})]);
    put("system/logging", [("info", "memory"), ("error", "memory"), ("warning", "memory"), ("critical", "echo")].into_iter().map(|(t, a)| {
        json!({"topics": t, "action": a, "disabled": if t == "warning" { "true" } else { "false" }})
    }).collect());
    if branch {
        // Two radios, one configured by profiles, and a virtual guest network.
        put("interface/wifi/channel", vec![json!({"name": "ch-2g", "band": "2ghz-ax", "width": "20mhz", "frequency": "2437"})]);
        put("interface/wifi/security", vec![
            json!({"name": "sec-home", "authentication-types": "wpa2-psk,wpa3-psk", "passphrase": "home-Pass-word"}),
            json!({"name": "sec-guest", "authentication-types": "wpa2-psk", "passphrase": "guest-Pass-word"}),
        ]);
        put("interface/wifi/configuration", vec![
            json!({"name": "cfg-2g", "ssid": "Branch", "country": "Austria", "mode": "ap", "channel": "ch-2g", "security": "sec-home"}),
        ]);
        let bands = "5ghz-a:20mhz,5ghz-n:20mhz,20/40mhz,5ghz-ax:20mhz,20/40mhz,20/40/80mhz";
        put("interface/wifi/radio", vec![
            json!({"interface": "wifi1", "radio-mac": "48:A9:8A:10:00:11", "bands": bands}),
            json!({"interface": "wifi2", "radio-mac": "48:A9:8A:10:00:12", "bands": "2ghz-g:20mhz,2ghz-n:20mhz,20/40mhz,2ghz-ax:20mhz,20/40mhz"}),
        ]);
        put("interface/wifi", vec![
            json!({"name": "wifi1", "radio-mac": "48:A9:8A:10:00:11", "configuration.ssid": "Branch", "configuration.country": "Austria",
                "channel.width": "20/40/80mhz", "security": "sec-home", "running": "true"}),
            json!({"name": "wifi2", "radio-mac": "48:A9:8A:10:00:12", "configuration": "cfg-2g", "running": "true"}),
            json!({"name": "guest", "master-interface": "wifi2", "configuration.ssid": "Branch guests", "security": "sec-guest", "running": "false"}),
        ]);
        put("interface/lte", vec![json!({"name": "lte1", "running": "true"}), json!({"name": "lte2", "running": "false", "disabled": "true"})]);
    }
    put("system/script", vec![
        json!({"name": "daily-backup", "owner": "admin", "policy": "read,write,test,sensitive", "source": "/system backup save name=daily dont-encrypt=no\n:log info \"backup done\"", "run-count": "41", "last-started": "2026-12-15 03:00:00"}),
        json!({"name": "hello", "owner": "admin", "policy": "read", "source": ":log info \"hello\"", "run-count": "0"}),
    ]);
    put("system/scheduler", vec![
        json!({"name": "backup", "start-date": "2026-01-01", "start-time": "03:00:00", "interval": "1d", "on-event": "daily-backup", "policy": "read,write,test,sensitive", "run-count": "41", "next-run": "2026-12-16 03:00:00"}),
    ]);

    let mut files = HashMap::new();
    files.insert("daily.backup".to_string(), (0..70_001u32).map(|i| (i * 7 + i / 256) as u8).collect::<Vec<u8>>());
    files.insert("notes.txt".to_string(), format!("Notes for router {n}\nCaf\u{e9} port is ether3\n").into_bytes());
    let mut rows = vec![json!({"name": "skins", "type": "directory", "last-modified": "2026-01-01 10:00:00"})];
    for (name, kind) in [("daily.backup", "backup"), ("notes.txt", ".txt file")] {
        rows.push(json!({"name": name, "type": kind, "size": files[name].len().to_string(), "last-modified": "2026-12-15 03:00:01"}));
    }
    put("file", rows);
    if branch {
        // Last, so that the ids of the other rows stay as they are.
        put("interface/wifi/registration-table", vec![
            json!({"interface": "wifi1", "ssid": "Branch", "mac-address": "02:00:5E:10:00:21", "uptime": "3h12m5s", "last-activity": "10ms", "signal": "-52", "auth-type": "wpa3-psk",
                "band": "5ghz-ax", "tx-rate": "1200900000", "rx-rate": "960700000", "packets": "81233,40210", "bytes": "98234112,7340032", "authorized": "true"}),
            json!({"interface": "wifi1", "ssid": "Branch", "mac-address": "02:00:5E:10:00:22", "uptime": "41m8s", "last-activity": "1s250ms", "signal": "-67", "auth-type": "wpa2-psk",
                "band": "5ghz-ac", "tx-rate": "433300000", "rx-rate": "390000000", "packets": "9120,5011", "bytes": "10485760,1048576", "authorized": "true"}),
            json!({"interface": "wifi2", "ssid": "Branch", "mac-address": "02:00:5E:10:00:23", "uptime": "2d4h", "last-activity": "320ms", "signal": "-71", "auth-type": "wpa2-psk",
                "band": "2ghz-n", "tx-rate": "72200000", "rx-rate": "65000000", "packets": "1200,980", "bytes": "524288,262144", "authorized": "true"}),
        ]);
    }

    // Rows with ids of their own, so that the ids above stay as they are.
    m.insert("interface/list/member".into(), json!([{".id": "*E1", "list": "WAN", "interface": uplink, "disabled": "false", "dynamic": "false"},
        {".id": "*E2", "list": "LAN", "interface": "bridge", "disabled": "false", "dynamic": "false"}]));
    m.get_mut("ip/service").and_then(Value::as_array_mut).unwrap().push(
        json!({".id": "*E3", "name": "reverse-proxy", "port": "443", "certificate": "none", "disabled": "true", "dynamic": "false", "available-from": ""}));

    let one = [
        ("system/identity", json!({"name": if branch {"Branch"} else {"Office"}})),
        ("system/resource", json!({"version": "7.26 (stable)", "board-name": if branch {"hAP ax lite LTE6"} else {"RB5009UG+S+"},
            "architecture-name": if branch {"arm"} else {"arm64"}, "build-time": "2026-12-02 09:14:11", "factory-software": "7.8", "platform": "MikroTik",
            "cpu": if branch {"ARM"} else {"ARM64"}, "cpu-frequency": if branch {"800"} else {"1400"}, "bad-blocks": "0", "write-sect-since-reboot": "18230", "write-sect-total": "2381920", "cpu-count": if branch {"2"} else {"4"},
            "free-memory": if branch {"61865984"} else {"812646400"}, "total-memory": if branch {"268435456"} else {"1073741824"},
            "free-hdd-space": if branch {"9437184"} else {"972029952"}, "total-hdd-space": if branch {"134217728"} else {"1073741824"}})),
        ("system/routerboard", json!({"routerboard": "true", "model": if branch {"L41G-2axD&FG621-EA"} else {"RB5009UG+S+"}, "serial-number": "DEMO000000", "current-firmware": "7.26", "upgrade-firmware": "7.26"})),
        ("system/health", json!([{".id": "*F1", "name": "temperature", "value": if branch {"47"} else {"41"}, "type": "C"}])),
        ("system/ntp/client", json!({"enabled": "false", "servers": "", "status": "stopped"})),
        ("ip/cloud", json!({"ddns-enabled": "auto", "update-time": "true"})),
        ("system/package/update", json!({"channel": "stable", "status": ""})),
        ("tool/romon", json!({"enabled": "false"})),
        ("system/leds/settings", json!({"all-leds-off": "never"})),
        // Security check: the second kind of router has more weak points.
        ("tool/bandwidth-server", json!({"enabled": if branch {"true"} else {"false"}, "authenticate": "true"})),
        ("tool/mac-server", json!({"allowed-interface-list": if branch {"all"} else {"LAN"}})),
        ("tool/mac-server/mac-winbox", json!({"allowed-interface-list": if branch {"all"} else {"LAN"}})),
        ("ip/neighbor/discovery-settings", json!({"discover-interface-list": if branch {"!dynamic"} else {"LAN"}})),
        ("ip/socks", json!({"enabled": "false", "port": "1080"})),
        ("ip/proxy", json!({"enabled": "false", "port": "8080"})),
        ("ip/upnp", json!({"enabled": if branch {"true"} else {"false"}})),
        ("snmp", json!({"enabled": "false"})),
        ("snmp/community", json!([{".id": "*F2", "name": "public", "disabled": "false"}])),
        ("ip/settings", json!({"ip-forward": "true", "tcp-syncookies": "false"})),
        ("ip/dns", json!({"servers": if branch {"9.9.9.9"} else {"1.1.1.1,9.9.9.9"}, "dynamic-servers": format!("100.64.{n}.1"), "allow-remote-requests": "true", "cache-size": "2048", "cache-used": "131"})),
    ];
    m.extend(one.into_iter().map(|(k, v)| (k.to_string(), v)));
    (m, files)
}

/// The older `wireless` package, for version 6 and for version 7 before 7.13.
pub fn use_wireless(m: &mut HashMap<String, Value>) {
    m.retain(|k, _| !k.starts_with("interface/wifi"));
    m.insert("interface/wireless/security-profiles".into(), json!([
        {".id": "*0", "name": "default", "mode": "none", "authentication-types": ""},
        {".id": "*1", "name": "house", "mode": "dynamic-keys", "authentication-types": "wpa2-psk", "wpa2-pre-shared-key": "house-Pass-word"},
    ]));
    m.insert("interface/wireless".into(), json!([
        {".id": "*1", "name": "wlan1", "band": "2ghz-b/g/n", "channel-width": "20/40mhz-XX", "frequency": "auto", "mode": "ap-bridge", "ssid": "Workshop",
            "country": "austria", "security-profile": "house", "running": "true", "disabled": "false"},
        {".id": "*2", "name": "wlan2", "band": "5ghz-a/n/ac", "channel-width": "20/40/80mhz-XXXX", "frequency": "auto", "mode": "ap-bridge", "ssid": "Workshop 5",
            "country": "austria", "security-profile": "house", "running": "true", "disabled": "false"},
        {".id": "*3", "name": "wlan-guest", "master-interface": "wlan1", "mode": "ap-bridge", "ssid": "Open guests",
            "country": "austria", "security-profile": "default", "running": "false", "disabled": "true"},
    ]));
    m.insert("interface/wireless/registration-table".into(), json!([
        {".id": "*1", "interface": "wlan1", "mac-address": "02:00:5E:20:00:31", "ap": "false", "uptime": "1h2m3s", "last-activity": "20ms", "signal-strength": "-61dBm@6Mbps",
            "authentication-type": "wpa2-psk", "tx-rate": "144.4Mbps-20MHz/2S/SGI", "rx-rate": "130Mbps-20MHz/2S", "packets": "5100,4100", "bytes": "2097152,1048576", "last-ip": "192.168.20.31"},
    ]));
}

/// Turns the version 7 data into what version 6 has.
fn as_version_6(m: &mut HashMap<String, Value>) {
    m.retain(|k, _| !k.starts_with("interface/wireguard"));
    m.get_mut("ip/service").and_then(Value::as_array_mut).unwrap().retain(|s| s["name"] != "reverse-proxy");
    use_wireless(m);
    let resource = m.get_mut("system/resource").unwrap();
    resource["version"] = "6.49.18 (long-term)".into();
    resource["board-name"] = "hAP ac lite".into();
    resource["architecture-name"] = "mipsbe".into();
    let board = m.get_mut("system/routerboard").unwrap();
    for (k, v) in [("model", "RB952Ui-5ac2nD"), ("current-firmware", "6.49.18"), ("upgrade-firmware", "6.49.18")] {
        board[k] = v.into();
    }
    m.get_mut("system/package/update").unwrap()["channel"] = "long-term".into();
    // One entry with all sensors instead of one row each.
    m.insert("system/health".into(), json!({"voltage": "24.1", "temperature": "38"}));
    for r in m.get_mut("tool/netwatch").and_then(Value::as_array_mut).unwrap() {
        r.as_object_mut().unwrap().shift_remove("type");
        r["since"] = "dec/14/2026 19:02:10".into();
    }
    for r in m.get_mut("file").and_then(Value::as_array_mut).unwrap() {
        r.as_object_mut().unwrap().shift_remove("last-modified");
        r["creation-time"] = "dec/15/2026 03:00:01".into();
    }
    for r in m.get_mut("system/scheduler").and_then(Value::as_array_mut).unwrap() {
        r["start-date"] = "jan/01/2026".into();
        r["next-run"] = "dec/16/2026 03:00:00".into();
    }
}
