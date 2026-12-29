//! Everything the web page can ask for.
use crate::backup::{self, Kind, Shelf};
use crate::basic;
use crate::auth::{Auth, Group, Refused, Who, COOKIE};
use crate::client::{Client, Error};
use crate::config::{computer_name, Acme, Config, Limits};
use crate::files::random_id;
use crate::http::{Headers, Request, Response, MAX_BODY};
use crate::log::{Log, Wanted};
use crate::queue::Queue;
use crate::release::Updater;
use crate::routercert;
use crate::secure;
use crate::security;
use crate::site::Site;
use crate::status::Status;
use crate::store::{Customer, Data, Device, Proto, Store, KINDS};
use crate::timers::Timers;
use crate::upload::{self, MAX_UPLOAD};
use crate::wifi;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const SCHEMA: &str = include_str!("../web/schema.json");
const CHUNK: usize = 32768;
const MAX_FILE: usize = 512 * 1024 * 1024;

pub struct App {
    pub(crate) demo: bool,
    /// Certificate and port chosen in the page.
    pub(crate) site: Site,
    pub(crate) acme: Acme,
    /// Newer versions of this program.
    pub(crate) updater: Updater,
    /// OS Update of the server.
    pub(crate) os: crate::os::Os,
    /// Names the page may be opened with, in lower case. IP addresses are always accepted.
    hosts: Vec<String>,
    auth: Auth,
    /// How long a router may take for a normal answer.
    answer: Duration,
    pub(crate) limits: Limits,
    pub(crate) log: Log,
    pub(crate) shelf: Shelf,
    /// The automatic backups.
    pub(crate) timers: Timers,
    /// Routers with a job that nothing else may disturb, and what it is.
    pub(crate) jobs: Mutex<HashMap<String, String>>,
    pub(crate) queue: Queue,
    pub(crate) newest: String,
    /// Update checks that the server started by itself.
    checking: AtomicUsize,
    schema: Value,
    pub(crate) status: Status,
    store: Mutex<Store>,
    pub(crate) clients: Mutex<HashMap<String, Arc<Client>>>,
    /// Files that a router is getting from this server right now, by their secret address.
    pub(crate) uploads: Mutex<HashMap<String, Arc<Vec<u8>>>>,
    /// This page's own certificate and key files, when one was set with `mt-web use-cert`.
    own_cert: Option<(std::path::PathBuf, std::path::PathBuf)>,
}

/// An answer other than success: HTTP status and JSON body.
pub(crate) type Fail = (u16, Value);
pub(crate) type Res<T> = Result<T, Fail>;

pub(crate) fn fail<T>(status: u16, kind: &str, message: impl Into<String>) -> Res<T> {
    Err((status, json!({"kind": kind, "error": message.into()})))
}

pub(crate) fn describe(e: Error) -> Fail {
    let body = match e {
        Error::Cert { fingerprint, expected: None } => json!({"kind": "certificate", "fingerprint": fingerprint,
            "error": "This router's certificate has not been accepted yet",
            "hint": "Open the device settings and press Test connection to check and accept it."}),
        Error::Cert { fingerprint, expected } => json!({"kind": "certificate", "fingerprint": fingerprint, "expected": expected,
            "error": "The router's certificate has changed. The password was not sent",
            "hint": "If you did not replace the certificate yourself, another machine may be answering in its place."}),
        Error::Net { message, .. } => json!({"kind": "offline", "error": message}),
        Error::Router { status, message } => {
            let low = message.to_lowercase();
            if status != 401 && ["no such command", "unknown command", "bad command name"].iter().any(|m| low.contains(m)) {
                return (502, json!({"kind": "unsupported", "error": "Not available on this router",
                    "hint": "Its RouterOS version or packages do not have this feature.", "detail": message}));
            }
            let hint = if status == 401 {
                Some("Check the username and password. Changes, updates and backups need a user of the group full.")
            } else if low.contains("not enough permissions") || status == 403 {
                Some("The router user lacks a policy. Changes, updates and backups need a user of the group full.")
            } else {
                None
            };
            json!({"kind": "router", "status": status, "error": message, "hint": hint})
        }
    };
    (502, body)
}

pub(crate) fn router<T>(r: Result<T, Error>) -> Res<T> {
    r.map_err(describe)
}

/// For changes: when the connection broke after sending, nobody knows whether it was applied.
pub(crate) fn written<T>(r: Result<T, Error>) -> Res<T> {
    r.map_err(|e| match e {
        Error::Net { message, sent: true } => (
            502,
            json!({"kind": "unknown", "error": message,
                   "hint": "The router may have applied the change. Reload and check before trying again."}),
        ),
        e => describe(e),
    })
}

pub(crate) fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

pub(crate) fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

/// Sections only for users with the webpage settings ("Webpage admin").
const ADMIN_ONLY: [&str; 5] = ["timers", "site", "users", "export", "os"];

/// What only users with the webpage settings may do: it concerns all routers or the server itself.
fn admin_only(method: &str, parts: &[&str]) -> bool {
    matches!(parts, ["users", ..] | ["site", ..] | ["export", ..] | ["import", ..] | ["os", ..] | ["timers", ..] | ["settings"] | ["hub"] | ["clients", ..])
        || (method == "POST" && matches!(parts, ["about", _]))
}

/// Everything the group read may ask for. What is not in this list is refused, so a new function is closed until it is added here.
/// Left out on purpose: files and backups of routers, and WiFi passphrases.
fn may_read(method: &str, parts: &[&str]) -> bool {
    matches!(
        (method, parts),
        ("GET", ["session" | "info" | "cards" | "updates" | "backups" | "log" | "traffic" | "basic" | "about"] | ["basic", "now" | "winbox"] | ["rows", _])
            | ("POST", ["logout" | "check" | "security"] | ["updates", "check"])
    )
}

fn is_id(s: &str) -> bool {
    s.len() > 1 && s.starts_with('*') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// A short text from a form: trimmed, without control characters.
fn short(b: &Value, key: &str, what: &str) -> Res<String> {
    let s = text(b, key).trim();
    if s.chars().count() > 100 || s.chars().any(char::is_control) {
        return fail(400, "input", format!("The {what} is too long or has unusual characters"));
    }
    Ok(s.into())
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Keeps everything else away from a router until it is dropped.
pub(crate) struct Hold<'a>(&'a App, String);

impl Drop for Hold<'_> {
    fn drop(&mut self) {
        self.0.jobs.lock().unwrap().remove(&self.1);
    }
}

impl App {
    pub fn new(config: &Config, demo: bool) -> Result<App, String> {
        let mut hosts = vec!["localhost".to_string()];
        hosts.extend(computer_name());
        hosts.extend(config.hosts.iter().map(|h| h.to_lowercase()));
        let log = Log::open(&config.data);
        Ok(App {
            demo,
            queue: Queue::open(&config.data, &log),
            newest: config.newest.clone(),
            checking: AtomicUsize::new(0),
            site: Site::open(config),
            acme: config.acme.clone(),
            updater: Updater::new(&config.release),
            os: crate::os::Os::new(&config.release),
            hosts,
            auth: Auth::new(&config.data, config.limits.clone()),
            answer: config.limits.answer,
            limits: config.limits.clone(),
            log,
            shelf: Shelf::open(&config.data)?,
            timers: Timers::open(&config.data)?,
            jobs: Mutex::default(),
            status: Status::open(&config.data, &config.limits),
            schema: serde_json::from_str(SCHEMA).expect("schema.json"),
            store: Mutex::new(Store::open(&config.data)?),
            clients: Mutex::new(HashMap::new()),
            uploads: Mutex::default(),
            own_cert: config.cert.clone(),
        })
    }

    pub fn add_client(&self, c: Customer) -> Result<(), String> {
        let mut store = self.store();
        let mut data = store.data.clone();
        data.clients.push(c);
        store.replace(data)
    }

    pub fn add_device(&self, d: Device) -> Result<(), String> {
        let mut store = self.store();
        let mut data = store.data.clone();
        data.devices.push(d);
        store.replace(data)
    }

    /// Checks the routers in the background until the app is gone.
    pub fn watch(app: &Arc<App>) {
        let weak = Arc::downgrade(app);
        std::thread::spawn(move || {
            let mut rounds = 0u32;
            while let Some(app) = weak.upgrade() {
                // Every ten seconds is enough for a certificate.
                if rounds % 40 == 0 {
                    app.renew_cert();
                }
                // Once a second, so that the log has the right time of an automatic logout.
                if rounds % 4 == 0 {
                    app.log_events();
                    app.start_due_timers();
                }
                rounds = rounds.wrapping_add(1);
                if !app.demo && app.updater.due(app.limits.release_check) {
                    let app = app.clone();
                    std::thread::spawn(move || drop(app.look_for_update()));
                }
                for id in app.status.due(&app.device_ids()) {
                    app.status.begin(&id);
                    let app = app.clone();
                    std::thread::spawn(move || app.check(&id));
                }
                // Once a day, and at most ten at the same time.
                let room = 10usize.saturating_sub(app.checking.load(Ordering::SeqCst));
                for id in app.status.updates_due(&app.device_ids(), app.limits.update_check, room) {
                    app.checking.fetch_add(1, Ordering::SeqCst);
                    let app = app.clone();
                    std::thread::spawn(move || {
                        let _ = app.check_update(&id);
                        app.checking.fetch_sub(1, Ordering::SeqCst);
                    });
                }
                drop(app);
                std::thread::sleep(Duration::from_millis(250));
            }
        });
    }

    /// Writes down the sessions that ended by themselves.
    fn log_events(&self) {
        self.auth.events().into_iter().for_each(|e| self.log.add(e));
    }

    fn device_ids(&self) -> Vec<String> {
        self.store().data.devices.iter().map(|d| d.id.clone()).collect()
    }

    /// Refuses when a job is running on this router.
    pub(crate) fn idle(&self, id: &str) -> Res<()> {
        match self.jobs.lock().unwrap().get(id) {
            Some(what) => fail(409, "busy", format!("{what} is running on this router. Nothing else was done")),
            None => Ok(()),
        }
    }

    pub(crate) fn hold(&self, id: &str, what: &str) -> Res<Hold<'_>> {
        let mut jobs = self.jobs.lock().unwrap();
        if let Some(what) = jobs.get(id) {
            return fail(409, "busy", format!("{what} is running on this router. Nothing else was done"));
        }
        jobs.insert(id.into(), what.into());
        Ok(Hold(self, id.into()))
    }

    /// Asks one router now and remembers the result for the cards.
    pub(crate) fn check(&self, id: &str) -> Res<Value> {
        self.status.begin(id);
        let (device, client) = self.device(id).inspect_err(|_| self.status.forget(id))?;
        let result = self.status.limited(|| overview(&client));
        // With new settings in the meantime, this answer is about the old ones.
        if !self.clients.lock().unwrap().get(id).is_some_and(|c| Arc::ptr_eq(c, &client)) {
            return result;
        }
        let kept = result.clone().map_err(|(_, e)| e);
        if self.status.done(id, &kept) {
            self.log.add(json!({"action": if kept.is_ok() { "router answers again" } else { "router does not answer" },
                "client": self.client_name(&device.client), "device": device.name, "host": device.host,
                "result": kept.err().map_or(json!("ok"), |e| e["error"].clone())}));
        }
        result
    }

    pub(crate) fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap()
    }

    /// Strangers may only send something as small as a login.
    pub fn max_body(&self, method: &str, target: &str, headers: &Headers) -> usize {
        match self.auth.check(crate::http::find(headers, "cookie"), false) {
            None => 8192,
            Some(who) if who.group == Group::Full && method == "POST" && target.starts_with("/api/upload?") => MAX_UPLOAD,
            Some(_) => MAX_BODY,
        }
    }

    /// An IP address is safe, because a foreign website can only point its own *name* at this server.
    fn own_host(&self, host: &str) -> bool {
        let (name, port) = match host.rsplit_once(':') {
            Some((name, port)) if !host.ends_with(']') => (name, port.parse().ok()),
            _ => (host, Some(443)),
        };
        let v6 = name.strip_prefix('[').and_then(|n| n.strip_suffix(']')).is_some_and(|n| n.parse::<std::net::Ipv6Addr>().is_ok());
        if self.site.has_name(name) {
            return port.is_some();
        }
        port.is_some_and(|p| self.site.has_port(p)) && (v6 || name.parse::<std::net::Ipv4Addr>().is_ok() || self.hosts.contains(&name.to_lowercase()))
    }

    pub fn handle(self: &Arc<App>, req: Request, peer: IpAddr) -> Response {
        let refuse = |why: &str| Response::json(403, &json!({"kind": "refused", "error": why}));
        let host = req.header("host").unwrap_or("");
        let mut res = if !self.own_host(host) {
            refuse("This name is not allowed for this page. Open it with the IP address, or add the name to MT_WEB_HOSTS in the settings file")
        } else if req.path.starts_with(upload::PATH) {
            self.offered(&req.method, &req.path)
        } else if !req.path.starts_with("/api/") {
            page(&req)
        } else if req.header("origin").is_some_and(|o| !o.eq_ignore_ascii_case(&format!("https://{host}")))
            || req.header("sec-fetch-site").is_some_and(|s| s != "same-origin")
        {
            refuse("Requests from other websites are not accepted")
        } else if req.header("x-mt-web") != Some("1") {
            refuse("The X-MT-Web header is missing")
        } else {
            self.api(req, peer).unwrap_or_else(|(status, body)| Response::json(status, &body))
        };
        for (k, v) in [
            ("Cache-Control", "no-store"),
            ("X-Content-Type-Options", "nosniff"),
            ("X-Frame-Options", "DENY"),
            ("Referrer-Policy", "no-referrer"),
            ("Cross-Origin-Resource-Policy", "same-origin"),
            ("Content-Security-Policy", "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"),
        ] {
            res.headers.push((k.into(), v.into()));
        }
        res
    }

    fn api(self: &Arc<App>, mut req: Request, peer: IpAddr) -> Res<Response> {
        // The body of an upload is the file itself.
        let file = if req.path == "/api/upload" { std::mem::take(&mut req.body) } else { Vec::new() };
        let req = &req;
        let body: Value = if req.body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&req.body).or_else(|_| fail(400, "input", "The request is not valid JSON"))?
        };
        let parts: Vec<&str> = req.path.trim_start_matches("/api/").split('/').collect();
        let ok = |v: Value| Ok(Response::json(200, &v));
        let cookies = req.header("cookie");
        if (req.method.as_str(), parts.as_slice()) == ("POST", &["login"]) {
            return self.login(&body, peer);
        }
        // Everything below this line needs a login.
        let Some(who) = self.auth.check(cookies, req.header("x-mt-user") == Some("1")) else {
            if !self.auth.has_login() {
                return fail(401, "setup", "No login has been set yet");
            }
            return fail(401, "login", "Please log in");
        };
        if who.group == Group::Read && !may_read(&req.method, &parts) {
            return fail(403, "readonly", "Your user has the group read, so it can look at everything but change nothing");
        }
        if !who.admin && admin_only(&req.method, &parts) {
            return fail(403, "refused", "Only a user with the webpage settings may do this");
        }
        // A user with chosen routers may only name these.
        if who.routers.is_some() {
            let mut asked: Vec<String> = Vec::new();
            asked.extend(req.param("device").filter(|d| *d != "all").map(String::from));
            asked.extend(body["device"].as_str().map(String::from));
            asked.extend(list(&body["devices"]).filter_map(|d| Some(d.as_str()?.to_string())));
            match (req.method.as_str(), parts.as_slice()) {
                (_, ["devices", "test"]) => {}
                (_, ["devices", id, ..]) => asked.push(id.to_string()),
                ("GET" | "DELETE", ["backups", id]) => asked.extend(self.shelf.device_of(id)),
                ("POST", ["queue", "stop" | "dismiss"]) => {
                    let q = self.queue.view();
                    asked.extend(list(&q["steps"]).map(|s| text(s, "device").to_string()));
                }
                _ => {}
            }
            if asked.iter().any(|d| !who.may(d)) {
                return fail(403, "refused", "This router is not one of the routers of your user");
            }
        }
        // The log names the user from here on.
        let _acting = crate::log::acting(Some(who.user.clone()));
        match (req.method.as_str(), parts.as_slice()) {
            ("POST", ["logout"]) => {
                self.auth.logout(cookies);
                self.log.add(json!({"action": "logout", "from": peer.to_canonical().to_string(), "result": "ok"}));
                let mut r = Response::json(200, &json!({}));
                r.headers.push(("Set-Cookie".into(), format!("{COOKIE}=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0")));
                Ok(r)
            }
            ("GET", ["session"]) => ok(json!({})),
            ("GET", ["info"]) => {
                let data = self.store().data.clone();
                let mine: Vec<&Device> = data.devices.iter().filter(|d| who.may(&d.id)).collect();
                let clients = data.clients.iter().filter(|c| who.admin || mine.iter().any(|d| d.client == c.id));
                ok(json!({"demo": self.demo, "version": env!("CARGO_PKG_VERSION"), "user": who.user, "group": who.group.name(), "admin": who.admin,
                "sections": list(&self.schema).filter(|s| who.admin || !ADMIN_ONLY.contains(&text(s, "key"))).collect::<Vec<_>>(),
                "webpage-cert": self.own_cert.is_some(), "cert-warning": if who.admin { self.site.warning().into() } else { Value::Null },
                "clients": clients.map(|c| json!({"id": c.id, "name": c.name})).collect::<Vec<_>>(),
                "devices": mine.into_iter().map(Device::public).collect::<Vec<_>>()}))
            }
            ("PUT", ["clients", id]) => ok(self.rename_client(id, &body)?),
            ("DELETE", ["clients", id]) => ok(self.delete_client(id)?),
            ("POST", ["devices"]) => {
                let d = self.save_device(None, &body)?;
                if who.routers.is_some() {
                    self.auth.grant(&who.user, text(&d, "id")).or_else(|e| fail(500, "local", e))?;
                }
                ok(d)
            }
            ("POST", ["devices", "test"]) => ok(self.test_device(&body)?),
            ("PUT", ["devices", id]) => ok(self.save_device(Some(id), &body)?),
            ("POST", ["devices", id, "secure"]) => ok(self.secure(id)?),
            ("POST", ["devices", id, "power"]) => ok(self.power(id, text(&body, "action"))?),
            ("POST", ["devices", id, "router-cert"]) => ok(self.router_cert(id, &body)?),
            ("DELETE", ["devices", id]) => {
                let device = self.device(id)?.0;
                self.idle(id)?;
                self.update(|data| data.devices.retain(|d| d.id != *id))?;
                self.clients.lock().unwrap().remove(*id);
                self.status.forget(id);
                self.log.add(json!({"action": "device removed from this page", "device": device.name, "result": "ok"}));
                ok(json!({}))
            }
            ("GET", ["cards"]) => {
                let ids: Vec<String> = self.device_ids().into_iter().filter(|d| who.may(d)).collect();
                let mut v = self.status.cards(&ids);
                for c in v["cards"].as_array_mut().into_iter().flatten() {
                    c["backup"] = self.shelf.newest(text(c, "device")).into();
                }
                ok(v)
            }
            ("POST", ["backup"]) => {
                let Some(kind) = Kind::parse(text(&body, "kind")) else { return fail(400, "input", "Unknown kind of backup") };
                let (device, client) = self.device(text(&body, "device"))?;
                let _hold = self.hold(&device.id, "A backup")?;
                ok(self.back_up(&device, &client, kind)?)
            }
            ("GET", ["updates"]) => {
                let mut v = self.updates();
                // A newer version of this program, for those who can install it.
                if who.admin {
                    v["program"] = self.updater.waiting().into();
                }
                if who.routers.is_some() {
                    v["checks"].as_object_mut().into_iter().for_each(|m| m.retain(|k, _| who.may(k)));
                    // Not v["queue"]["steps"]: indexing a null queue would make it {"steps": null}, and the page then fails.
                    let steps = v.get_mut("queue").and_then(|q| q.get_mut("steps")).and_then(Value::as_array_mut);
                    steps.into_iter().for_each(|s| s.retain(|x| who.may(text(x, "device"))));
                }
                ok(v)
            }
            ("POST", ["updates", "check"]) => ok(self.check_update(text(&body, "device"))?),
            ("PUT", ["hub"]) => ok(self.set_hub(text(&body, "hub"))?),
            ("POST", ["plan"]) => ok(self.plan(&body)?),
            ("POST", ["queue"]) => ok(self.start_queue(&body)?),
            ("POST", ["queue", "stop"]) => ok(self.stop_queue()?),
            ("POST", ["queue", "dismiss"]) => {
                self.queue.dismiss();
                ok(self.queue.view())
            }
            ("GET", ["backups"]) => ok(self.shelf.list(|d| who.may(d))),
            ("GET", ["backups", id]) => Ok(Response::new(200, "application/octet-stream", self.shelf.read(id)?)),
            ("DELETE", ["backups", id]) => {
                let e = self.shelf.remove(id)?;
                self.log.add(json!({"action": "backup deleted from this server", "client": e["client-name"], "device": e["device-name"], "notes": [e["name"]], "result": "ok"}));
                ok(json!({}))
            }
            ("GET", ["timers"]) => ok(self.timers_view()),
            ("POST", ["timers"]) => ok(self.save_timer(None, &body)?),
            ("PUT", ["timers", id]) => ok(self.save_timer(Some(id), &body)?),
            ("DELETE", ["timers", "log"]) => ok(self.forget_timer_log()?),
            ("DELETE", ["timers", id]) => ok(self.remove_timer(id)?),
            ("POST", ["timers", id, "run"]) => ok(self.run_timer(id)?),
            ("POST", ["timers", id, "switch"]) => {
                let Some(on) = body["on"].as_bool() else { return fail(400, "input", "Say whether to turn it on or off") };
                ok(self.switch_timer(id, on)?)
            }
            ("POST", ["security"]) => {
                let (device, client) = self.device(text(&body, "device"))?;
                ok(security::check(&client, &device, &self.status.update_of(&device.id))?)
            }
            ("POST", ["check"]) => ok(self.check(text(&body, "device"))?),
            ("GET", ["log"]) => {
                // Without all routers: what this user did, and what concerns the routers of this user.
                let names: Vec<String> = self.store().data.devices.iter().filter(|d| who.may(&d.id)).map(|d| d.name.clone()).collect();
                let keep = |e: &Value| who.routers.is_none() || e["user"] == who.user.as_str() || names.iter().any(|n| e["device"] == n.as_str());
                // For the download: the newest lines, without the search.
                if let Some(n) = req.param("last") {
                    return ok(self.log.last(n.parse().unwrap_or(1000).min(1000), &keep));
                }
                ok(self.log.find(req.param("q").unwrap_or(""), req.param("problems") == Some("1"), &keep))
            }
            ("PUT", ["settings"]) => {
                let Some(keep) = body["log_lines"].as_u64() else { return fail(400, "input", "log_lines is missing") };
                let (was, _) = self.log.size();
                let deleted = self.log.set_size(keep as usize).or_else(|e| fail(400, "input", e))?;
                if was != keep as usize {
                    self.log.add(json!({"action": "log size changed", "from": was, "to": keep, "deleted": deleted, "result": "ok"}));
                }
                ok(json!({"keep": keep, "deleted": deleted}))
            }
            ("GET", ["users"]) => ok(self.users(&who)),
            ("GET", ["users", "log"]) => {
                self.log_events();
                let p = |k: &str| req.param(k).unwrap_or("");
                ok(self.log.history(&Wanted { user: p("user"), kind: p("kind"), from: p("from"), to: p("to") }))
            }
            ("POST", ["users", op]) => ok(self.change_users(&who, op, &body)?),
            ("GET", ["about"]) => ok(self.about(who.admin)),
            ("POST", ["about", "check"]) => ok(self.look_for_update()?),
            ("POST", ["about", "update"]) => ok(self.update_program(text(&body, "version"))?),
            ("POST", ["export"]) => ok(self.export(&body)?),
            ("POST", ["import"]) => ok(self.import(&body)?),
            ("GET", ["os"]) => ok(self.os_view()),
            ("POST", ["os"]) => ok(self.os_run(&body)?),
            ("GET", ["site"]) => ok(self.site_view()),
            ("POST", ["site"]) => ok(self.save_site(&body)?),
            ("POST", ["site", "order"]) => ok(self.order_again()?),
            ("GET", ["traffic"]) => ok(self.each(req, &who, traffic)?),
            ("GET", ["rows", table]) => {
                let t = self.table(table)?;
                ok(self.each(req, &who, |c| {
                    if t["custom"] == true {
                        let rows = match *table {
                            "lte" => wifi::lte(c)?,
                            "wifi-client" => wifi::registrations(c)?,
                            _ => wifi::interfaces(c)?.map(|all| all.into_iter().map(|i| i.row).collect()),
                        };
                        // `missing`: the router has nothing of this kind, which is not the same as an empty table.
                        return Ok(json!({"missing": rows.is_none(), "rows": rows.unwrap_or_default()}));
                    }
                    let rows = router(rows(c, t))?;
                    // The page hides fields that version 6 does not have.
                    let old = list(&t["fields"]).any(|f| f["v7"] == true) && c.is_v6();
                    Ok(json!({"rows": rows, "v6": old}))
                })?)
            }
            ("POST", ["rows", table, op]) => ok(self.change(self.table(table)?, op, &body)?),
            ("POST", ["admin-user"]) => ok(self.add_admin(&body)?),
            ("POST", ["replace-admin"]) => ok(self.replace_admin(&body)?),
            ("GET", ["basic"]) => {
                let store = self.store();
                ok(json!({"form": store.data.basic, "script": basic::SCRIPT, "names": store.data.names}))
            }
            ("POST", ["basic", "name"]) => ok(self.name_address(&body)?),
            // Shown in the form of the DNS settings.
            ("GET", ["dns-static"]) => ok(self.each(req, &who, |c| Ok(json!({"rows": router(c.get("ip/dns/static"))?})))?),
            // What each router has now, for the tables of Basic settings.
            ("GET", ["basic", "now"]) => ok(self.each(req, &who, basic::now)?),
            ("GET", ["basic", "winbox"]) => ok(self.each(req, &who, basic::reach)?),
            ("POST", ["basic"]) => ok(if body.get("switch").is_some() { self.switch_basic(&body)? } else { self.push_basic(&body, who.admin)? }),
            ("GET", ["passphrase"]) => ok(self.show_passphrase(req.param("device").unwrap_or(""), req.param("id").unwrap_or(""))?),
            ("POST", ["passphrase"]) => ok(self.set_passphrase(&body)?),
            ("POST", ["upload"]) => ok(self.upload(req.param("device").unwrap_or(""), req.param("name").unwrap_or(""), file)?),
            ("GET", ["download"]) => {
                let (_, client) = self.device(req.param("device").unwrap_or(""))?;
                let bytes = download(&client, req.param("id").unwrap_or(""))?;
                Ok(Response::new(200, "application/octet-stream", bytes))
            }
            _ => fail(404, "input", "Unknown address"),
        }
    }

    fn login(&self, b: &Value, peer: IpAddr) -> Res<Response> {
        let from = peer.to_canonical().to_string();
        match self.auth.login(peer, text(b, "user"), text(b, "password")) {
            Ok(id) => {
                self.log.add(json!({"action": "login", "user": text(b, "user"), "from": from, "result": "ok"}));
                let mut r = Response::json(200, &json!({}));
                r.headers.push(("Set-Cookie".into(), format!("{COOKIE}={id}; Path=/; Secure; HttpOnly; SameSite=Strict")));
                Ok(r)
            }
            Err(Refused::NoLogin) => fail(401, "setup", "No login has been set yet"),
            Err(Refused::Busy) => fail(503, "busy", "Too many logins at the same moment. Try again"),
            Err(Refused::Wrong) => {
                // The typed name is left out: people sometimes type the password there.
                self.log.add(json!({"action": "login", "from": from, "result": "wrong username or password"}));
                fail(401, "wrong", "Wrong username or password")
            }
            Err(Refused::Locked(secs, tries)) => {
                // Only the 1st, 10th, 100th ... refusal is logged, so that nobody can fill the log.
                if tries == 10u64.pow(tries.ilog10()) {
                    let more = if tries > 1 { format!(" ({tries} refused tries so far)") } else { String::new() };
                    self.log.add(json!({"action": "login", "from": from, "result": format!("refused, too many wrong passwords{more}")}));
                }
                let minutes = secs.div_ceil(60);
                fail(429, "locked", format!("Too many wrong passwords. Try again in {minutes} minute{}", if minutes == 1 { "" } else { "s" }))
            }
        }
    }

    // ---- users of this page ----

    fn users(&self, who: &Who) -> Value {
        let all = self.auth.users().into_iter().enumerate();
        json!({"users": all.map(|(i, u)| json!({"user": u.user, "group": u.group.name(), "admin": u.admin, "routers": u.routers, "main": i == 0, "you": u.user == who.user})).collect::<Vec<_>>()})
    }

    fn change_users(&self, who: &Who, op: &str, b: &Value) -> Res<Value> {
        let (user, password) = (text(b, "user"), text(b, "password"));
        let group = match text(b, "group") {
            "" => None,
            g => Some(Group::parse(g).map_or_else(|| fail(400, "input", "Unknown group"), Ok)?),
        };
        let admin = b["admin"].as_bool();
        // Only routers that exist. None ticked is allowed: such a user sees nothing yet.
        let routers = b["routers"].as_array().map(|l| {
            let data = self.store().data.clone();
            l.iter().filter_map(Value::as_str).filter(|id| data.devices.iter().any(|d| d.id == *id)).map(String::from).collect::<Vec<String>>()
        });
        if user == who.user && (op == "remove" || group.is_some_and(|g| g != who.group) || admin == Some(false) || routers.is_some()) {
            return fail(400, "input", "You cannot remove yourself or change your own rights. Another user with the webpage settings can do it");
        }
        let names = |r: &Option<Vec<String>>| {
            let data = self.store().data.clone();
            r.as_ref().map(|l| l.iter().filter_map(|id| data.devices.iter().find(|d| d.id == *id)).map(|d| d.name.clone()).collect::<Vec<_>>().join(", "))
        };
        let old = self.auth.users().into_iter().find(|u| u.user == user);
        let (action, notes, done) = match op {
            "add" => {
                let Some(g) = group else { return fail(400, "input", "Choose a group") };
                let admin = admin.unwrap_or(false) && g == Group::Full;
                let rights = if admin { "webpage settings and all routers".to_string() } else { format!("routers: {}", names(&routers).filter(|n| !n.is_empty()).unwrap_or("none".into())) };
                ("webpage user added", format!("{user}, group {}, {rights}", g.name()), self.auth.add_user(user, password, g, admin, routers.clone().unwrap_or_default()))
            }
            "change" if group.is_none() && password.is_empty() && admin.is_none() && routers.is_none() => return fail(400, "input", "Nothing was changed"),
            "change" => {
                let done = self.auth.change_user(user, group, Some(password).filter(|p| !p.is_empty()), admin, routers.clone());
                // From what is saved before and after, so that the log says what really changed.
                let seen = |u: &Who| [u.group.name().to_string(), if u.admin { "yes" } else { "no" }.into(),
                    names(&u.routers).map_or("all".into(), |n| if n.is_empty() { "none".into() } else { n })];
                let new = self.auth.users().into_iter().find(|u| u.user == user);
                let mut what: Vec<String> = match (&old, &new) {
                    (Some(a), Some(b)) => ["group", "webpage settings", "routers"].iter().zip(seen(a).iter().zip(&seen(b)))
                        .filter(|(_, (a, b))| a != b).map(|(k, (a, b))| format!("{k}: {a} → {b}")).collect(),
                    _ => Vec::new(),
                };
                let action = if !what.is_empty() || password.is_empty() { "webpage user rights changed" } else { "webpage user password changed" };
                if !password.is_empty() {
                    what.push("new password".into());
                } else if what.is_empty() {
                    what.push("saved without a change".into());
                }
                (action, format!("{user}: {}", what.join(", ")), done)
            }
            "remove" => ("webpage user removed", user.to_string(), self.auth.remove_user(user)),
            _ => return fail(404, "input", "Unknown address"),
        };
        done.or_else(|e| fail(400, "input", e))?;
        self.log.add(json!({"action": action, "notes": [notes], "about": user, "result": "ok"}));
        // The sessions that this ended come right after it.
        self.log_events();
        Ok(self.users(who))
    }

    // ---- clients and devices ----

    /// Changes the saved list. Nothing changes in memory when it cannot be saved.
    pub(crate) fn update<T>(&self, f: impl FnOnce(&mut Data) -> T) -> Res<T> {
        let mut store = self.store();
        let mut data = store.data.clone();
        let out = f(&mut data);
        data.drop_empty_clients();
        // A hub that was removed has to be chosen again.
        if data.hub != "none" && !data.devices.iter().any(|d| d.id == data.hub) {
            data.hub.clear();
        }
        store.replace(data).or_else(|e| fail(500, "local", e))?;
        Ok(out)
    }

    fn rename_client(&self, id: &str, b: &Value) -> Res<Value> {
        let name = short(b, "name", "client name")?;
        if name.is_empty() {
            return fail(400, "input", "Enter a name for the client");
        }
        let clients = self.store().data.clients.clone();
        let Some(old) = clients.iter().find(|c| c.id == id) else { return fail(404, "input", "Unknown client") };
        if clients.iter().any(|c| c.id != id && same(&c.name, &name)) {
            return fail(400, "input", "Another client already has this name");
        }
        self.update(|data| data.clients.iter_mut().filter(|c| c.id == id).for_each(|c| c.name = name.clone()))?;
        if old.name != name {
            self.log.add(json!({"action": "client renamed", "client": name, "notes": [format!("{} → {name}", old.name)], "result": "ok"}));
        }
        Ok(json!({"id": id, "name": name}))
    }

    fn delete_client(&self, id: &str) -> Res<Value> {
        let (name, gone) = {
            let store = self.store();
            let Some(c) = store.data.clients.iter().find(|c| c.id == id) else { return fail(404, "input", "Unknown client") };
            let gone: Vec<String> = store.data.devices.iter().filter(|d| d.client == id).map(|d| d.id.clone()).collect();
            (c.name.clone(), gone)
        };
        gone.iter().try_for_each(|d| self.idle(d))?;
        self.update(|data| {
            data.clients.retain(|c| c.id != id);
            data.devices.retain(|d| d.client != id);
        })?;
        self.clients.lock().unwrap().retain(|d, _| !gone.contains(d));
        gone.iter().for_each(|d| self.status.forget(d));
        self.log.add(json!({"action": "client removed from this page", "client": name, "devices": gone.len(), "result": "ok"}));
        Ok(json!({}))
    }

    pub(crate) fn client_name(&self, id: &str) -> String {
        self.store().data.clients.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default()
    }

    pub(crate) fn device(&self, id: &str) -> Res<(Device, Arc<Client>)> {
        let store = self.store();
        let Some(d) = store.data.devices.iter().find(|d| d.id == id) else { return fail(404, "input", "Unknown device") };
        Ok((d.clone(), self.clients.lock().unwrap().entry(id.into()).or_insert_with(|| Arc::new(Client::new(d, self.answer).keeping(self.limits.api_keep))).clone()))
    }

    /// Reads the device form. An empty password keeps the saved one. `client` stays empty here.
    fn device_form(&self, id: Option<&str>, b: &Value) -> Res<Device> {
        let old = match id {
            Some(id) => Some(self.device(id)?.0),
            None => None,
        };
        let Some(proto) = Proto::parse(text(b, "proto")) else { return fail(400, "input", "Choose the protocol") };
        let host = short(b, "host", "address")?;
        if host.is_empty() || !host.bytes().all(|c| c.is_ascii_alphanumeric() || b".-:_".contains(&c)) {
            return fail(400, "input", "Enter the router's IP address or host name, without http:// and without a port");
        }
        let port = match &b["port"] {
            Value::Null => Some(proto.port()),
            p => p.as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0),
        };
        let Some(port) = port else { return fail(400, "input", "The port must be between 1 and 65535") };
        let user = short(b, "user", "username")?;
        if user.is_empty() || user.contains(':') {
            return fail(400, "input", "Enter a username without a colon");
        }
        let mut password = text(b, "password").to_string();
        if password.is_empty() {
            // The saved password is only for the router it was entered for.
            if old.as_ref().is_some_and(|d| d.host != host && !d.password.is_empty()) {
                return fail(400, "input", "The address has changed. Enter the router's password again");
            }
            password = old.as_ref().map(|d| d.password.clone()).unwrap_or_default();
        }
        let name = Some(short(b, "name", "name")?).filter(|n| !n.is_empty()).unwrap_or_else(|| host.clone());
        let kind = match text(b, "type") {
            "" => old.as_ref().map_or("router".into(), |d| d.kind.clone()),
            k if KINDS.contains(&k) => k.into(),
            _ => return fail(400, "input", "Choose the device type: router, access point or switch"),
        };
        let fingerprint = b["fingerprint"].as_str().filter(|f| proto.encrypted() && !f.is_empty()).map(String::from);
        Ok(Device {
            id: old.map(|d| d.id).unwrap_or_else(|| random_id('d')),
            name,
            client: String::new(),
            location: short(b, "location", "location")?,
            kind,
            label: short(b, "label", "connection label")?,
            host,
            port,
            proto,
            user,
            password,
            fingerprint,
        })
    }

    /// The form has the client's name. A new name makes a new client.
    fn save_device(&self, id: Option<&str>, b: &Value) -> Res<Value> {
        id.map_or(Ok(()), |id| self.idle(id))?;
        let mut d = self.device_form(id, b)?;
        let old = id.and_then(|id| Some(self.device(id).ok()?.0)).map(|d| (self.client_name(&d.client), d));
        let client = short(b, "client", "client name")?;
        if client.is_empty() {
            return fail(400, "input", "Enter the client this device belongs to");
        }
        self.update(|data| {
            d.client = match data.clients.iter().find(|c| same(&c.name, &client)) {
                Some(c) => c.id.clone(),
                None => {
                    let new = Customer { id: random_id('c'), name: client.clone() };
                    data.clients.push(new.clone());
                    new.id
                }
            };
            match data.devices.iter_mut().find(|x| x.id == d.id) {
                Some(x) => *x = d.clone(),
                None => data.devices.push(d.clone()),
            }
        })?;
        self.clients.lock().unwrap().remove(&d.id);
        self.status.forget(&d.id);
        self.log.add(json!({"action": if id.is_some() { "device settings changed" } else { "device added" },
            "client": client, "device": d.name, "host": d.host, "notes": [device_changes(old, &client, &d)], "result": "ok"}));
        Ok(d.public())
    }

    fn test_device(&self, b: &Value) -> Res<Value> {
        overview(&Client::new(&self.device_form(b["id"].as_str(), b)?, self.answer))
    }

    /// Restarts a router or switches it off.
    fn power(&self, id: &str, action: &str) -> Res<Value> {
        let (command, title) = match action {
            "restart" => ("system/reboot", "restart"),
            "shutdown" => ("system/shutdown", "shutdown"),
            _ => return fail(400, "input", "Choose restart or shutdown"),
        };
        let (d, client) = self.device(id)?;
        let _hold = self.hold(id, if action == "restart" { "A restart" } else { "A shutdown" })?;
        // Asked first, so that only a router that answers now can count as restarted without a confirmation.
        router(client.get("system/identity"))?;
        // Many routers go down before they answer. Then the command arrived, but nobody confirmed it.
        let result = match client.call("POST", command, Some(&json!({})), false) {
            Err(Error::Net { sent: true, .. }) => Ok(json!({"confirmed": false})),
            r => router(r).map(|_| json!({"confirmed": true})),
        };
        self.log.add(json!({"action": title, "client": self.client_name(&d.client), "device": d.name, "host": d.host,
            "notes": if result.as_ref().is_ok_and(|v| v["confirmed"] == false) { json!(["The router did not confirm the command before the connection ended"]) } else { Value::Null },
            "result": match &result { Ok(_) => json!("ok"), Err((_, e)) => e["error"].clone() }}));
        result
    }

    /// Turns on HTTPS or API-SSL, proves that it works, and only then uses it from now on.
    fn secure(&self, id: &str) -> Res<Value> {
        let (old, client) = self.device(id)?;
        let _hold = self.hold(id, "Turning on encryption")?;
        let proto = match old.proto {
            Proto::Http => Proto::Https,
            Proto::Api => Proto::ApiSsl,
            _ => return fail(400, "input", "This connection is already encrypted"),
        };
        let result = self.switch(&old, &client, proto);
        self.log.add(json!({"action": format!("{} enabled", if proto == Proto::Https { "HTTPS" } else { "API-SSL" }),
            "client": self.client_name(&old.client), "device": old.name, "host": old.host,
            "notes": result.as_ref().map(|v| v["notes"].clone()).unwrap_or_default(),
            "result": match &result { Ok(_) => json!("ok"), Err((_, e)) => e["error"].clone() }}));
        result
    }

    fn switch(&self, old: &Device, client: &Client, proto: Proto) -> Res<Value> {
        let done = secure::enable(client, proto == Proto::ApiSsl, &old.host)?;
        let new = Device { proto, port: done.port, fingerprint: Some(done.fingerprint), ..old.clone() };
        let fresh = Client::new(&new, self.answer);
        // The fingerprint was read from the router itself, so another machine in between is noticed here.
        overview(&fresh).map_err(|(status, mut e)| {
            e["error"] = format!("The router is ready, but connecting the new way failed: {}", text(&e, "error")).into();
            e["hint"] = format!("Does the firewall of the router allow port {}? This page still uses the old connection.", new.port).into();
            (status, e)
        })?;
        let mut notes = done.notes;
        self.update(|data| {
            // Other settings may have been edited meanwhile.
            for d in data.devices.iter_mut().filter(|d| d.id == new.id && d.host == new.host) {
                (d.proto, d.port, d.fingerprint) = (new.proto, new.port, new.fingerprint.clone());
            }
        })?;
        self.clients.lock().unwrap().remove(&new.id);
        self.status.forget(&new.id);
        let (name, plain) = if proto == Proto::Https { ("Plain HTTP (www)", "www") } else { ("Plain API (api)", "api") };
        notes.push(match secure::disable_plain(&fresh, plain) {
            Ok(true) => format!("{name} is off"),
            Ok(false) => format!("{name} was off already"),
            Err((_, e)) => format!("{name} could not be turned off: {}", text(&e, "error")),
        });
        Ok(json!({"notes": notes, "device": new.public()}))
    }

    /// Puts the user's own certificate on the router's www-ssl service. With `check: true` only the files are checked.
    fn router_cert(&self, id: &str, b: &Value) -> Res<Value> {
        let (device, client) = self.device(id)?;
        let (cert, key) = match text(b, "source") {
            "upload" => (text(b, "cert").to_string(), text(b, "key").to_string()),
            "webpage" => {
                let Some((c, k)) = &self.own_cert else {
                    return fail(400, "input", "This webpage uses its self-signed certificate. Set your own with mt-web use-cert first, or upload the files");
                };
                let read = |f: &std::path::Path| std::fs::read_to_string(f).or_else(|e| fail(500, "local", format!("Cannot read {}: {e}", f.display())));
                (read(c)?, read(k)?)
            }
            _ => return fail(400, "input", "Choose where the certificate comes from"),
        };
        let up = routercert::prepare(&cert, &key, text(b, "passphrase"))?;
        if b["check"] == true {
            return Ok(up.summary());
        }
        if !device.proto.encrypted() {
            return fail(400, "input", "Enable HTTPS first. The private key is only sent over an encrypted connection");
        }
        if client.is_v6() {
            return fail(400, "unsupported", "RouterOS 6 cannot import a certificate this way. In WinBox: drag the files into Files, \
                then System > Certificates > Import (certificate first, then the key), and choose it under IP > Services > www-ssl");
        }
        self.not_queued(id)?;
        let _hold = self.hold(id, "Replacing the HTTPS certificate")?;
        let https = device.proto == Proto::Https;
        let name = routercert::new_name();
        let mut job = routercert::Job { device: &device, wait: self.answer, probe_wait: self.limits.cert_probe, probe_port: https.then_some(device.port), steps: Vec::new() };
        // Over HTTPS, this page must reach the router with the new pin before anything is saved.
        let confirm = |print: &str| -> Res<()> {
            if !https {
                return Ok(());
            }
            let fresh = Client::new(&Device { fingerprint: Some(print.to_string()), ..device.clone() }, self.answer);
            overview(&fresh).map(|_| ()).map_err(|(s, mut e)| {
                e["error"] = format!("this page cannot connect with the new certificate: {}", text(&e, "error")).into();
                (s, e)
            })
        };
        let result = job.run(&client, &up, &name, &confirm);
        if result.is_ok() && https {
            {
                self.update(|data| {
                    for d in data.devices.iter_mut().filter(|d| d.id == device.id && d.host == device.host) {
                        d.fingerprint = Some(up.fingerprint.clone());
                    }
                })?;
                self.clients.lock().unwrap().remove(&device.id);
                self.status.forget(&device.id);
                job.steps.push("this page now trusts the new fingerprint".into());
            }
        }
        let steps = job.steps.clone();
        self.log.add(json!({"action": "HTTPS certificate replaced", "client": self.client_name(&device.client), "device": device.name, "host": device.host,
            "old": result.as_ref().map(|d| d.old.clone()).ok(), "new": result.as_ref().map(|d| d.new.clone()).ok(),
            "fingerprint": up.fingerprint, "notes": steps,
            "result": match &result { Ok(_) => json!("ok"), Err((_, e)) => e["error"].clone() }}));
        match result {
            Ok(done) => {
                let now = self.device(id).map(|d| d.0.public()).unwrap_or(Value::Null);
                Ok(json!({"steps": steps, "fingerprint": up.fingerprint, "old": done.old, "new": done.new, "device": now}))
            }
            Err((status, mut e)) => {
                e["steps"] = json!(steps);
                Err((status, e))
            }
        }
    }

    /// Runs `f` for the chosen device, or for all of them at once. One failure does not stop the others.
    fn each(&self, req: &Request, who: &Who, f: impl Fn(&Client) -> Res<Value> + Sync) -> Res<Value> {
        let want = req.param("device").unwrap_or("all");
        let ids: Vec<String> = if want == "all" {
            self.store().data.devices.iter().filter(|d| who.may(&d.id)).map(|d| d.id.clone()).collect()
        } else {
            vec![self.device(want)?.0.id]
        };
        let f = &f;
        let results: Vec<Value> = std::thread::scope(|s| {
            let jobs: Vec<_> = ids.iter().map(|id| s.spawn(move || self.device(id).and_then(|(_, c)| f(&c)))).collect();
            jobs.into_iter()
                .zip(&ids)
                .map(|(job, id)| {
                    let mut v = match job.join() {
                        Ok(Ok(v)) => v,
                        Ok(Err((_, e))) => e,
                        Err(_) => json!({"kind": "local", "error": "Internal error"}),
                    };
                    v["device"] = id.as_str().into();
                    v
                })
                .collect()
        });
        Ok(json!({"results": results}))
    }

    // ---- changes ----

    fn table(&self, key: &str) -> Res<&Value> {
        let found = list(&self.schema).flat_map(|s| list(&s["tables"])).find(|t| t["key"] == key);
        found.map_or_else(|| fail(404, "input", "Unknown table"), Ok)
    }

    /// Push admin user: a new user of the group full on one router. A user that exists already is never changed.
    fn add_admin(&self, b: &Value) -> Res<Value> {
        let (user, password) = (text(b, "user").trim(), text(b, "password"));
        good_username(user)?;
        strong_password(password)?;
        let (device, client) = self.device(text(b, "device"))?;
        self.idle(&device.id)?;
        let users = router(client.get("user"))?;
        if list(&users).any(|u| u["name"] == user) {
            return Ok(json!({"skipped": true}));
        }
        self.change(self.table("router-user")?, "add", &json!({"device": device.id, "values": {"name": user, "group": "full", "password": password}}))?;
        Ok(json!({"skipped": false}))
    }

    fn not_queued(&self, id: &str) -> Res<()> {
        let q = self.queue.view();
        if q["active"] == true && list(&q["steps"]).any(|s| s["device"] == id && (s["state"] == "waiting" || s["state"] == "running")) {
            return fail(409, "busy", "An update queue includes this router. Wait until it has finished");
        }
        Ok(())
    }

    /// Replace admin user: gives this page a new login on one router. The old user stays on the router, so there is
    /// always a way back. When an answer has `keep`, the new user may exist, so the page shows its password.
    fn replace_admin(&self, b: &Value) -> Res<Value> {
        let (user, password) = (text(b, "user").trim(), text(b, "password"));
        good_username(user)?;
        strong_password(password)?;
        let id = text(b, "device");
        self.device(id)?;
        self.not_queued(id)?;
        let _hold = self.hold(id, "Replacing the login")?;
        // Read again, now that nothing else can change it.
        let (old, client) = self.device(id)?;
        if same(user, "admin") || same(user, &old.user) {
            return fail(400, "input", format!("Choose another username than admin and {}, the login of now", old.user));
        }
        if password == old.password {
            return fail(400, "input", "The new password is the same as the old one");
        }
        let result = self.new_login(&old, &client, user, password).map_err(|e| without(e, password));
        self.log.add(json!({"action": "login of this page replaced", "client": self.client_name(&old.client), "device": old.name, "host": old.host,
            "notes": [format!("{} → {user}", old.user)],
            "result": match &result { Ok(_) => json!("ok"), Err((_, e)) => format!("{}. {}", text(e, "error"), text(e, "hint")).into() }}));
        result
    }

    fn new_login(&self, old: &Device, client: &Client, user: &str, password: &str) -> Res<Value> {
        let users = router(client.get("user"))?;
        if list(&users).any(|u| same(text(u, "name"), user)) {
            return fail(409, "exists", format!("This router already has a user {user}. Nothing was changed"));
        }
        let Some(own) = list(&users).find(|u| u["name"] == old.user.as_str()) else {
            return fail(409, "input", format!("The login of now, {}, is not in the router's own list of users. Nothing was changed", old.user));
        };
        let mut new = json!({"name": user, "group": "full", "password": password});
        // The old login may only come from some addresses. The new one gets the same limit.
        if !text(own, "address").is_empty() {
            new["address"] = own["address"].clone();
        }
        match written(client.call("PUT", "user", Some(&new), false)) {
            // Nobody knows whether it was made. The test below finds out.
            Err((_, e)) if e["kind"] == "unknown" => {}
            r => drop(r?),
        }

        // Nothing is saved until the new login has read and changed something on the router by itself.
        let next = Device { user: user.into(), password: password.into(), ..old.clone() };
        let test = || prove_admin(&Client::new(&next, self.answer), user);
        let proof = test().or_else(|_| {
            std::thread::sleep(Duration::from_secs(1));
            test()
        });
        if let Err(e) = proof {
            return Err(take_back(client, old, user, e, "The new login did not pass the test"));
        }

        // Only when the device settings are still the ones that were tested.
        let is = |d: &Device, u: &Device| d.id == u.id && d.host == u.host && d.port == u.port && d.proto == u.proto && d.user == u.user && d.password == u.password;
        let store = |from: &Device, to: &Device| -> Res<bool> {
            let done = self.update(|data| match data.devices.iter_mut().find(|d| is(d, from)) {
                Some(d) => {
                    (d.user, d.password) = (to.user.clone(), to.password.clone());
                    true
                }
                None => false,
            });
            self.clients.lock().unwrap().remove(&old.id);
            self.status.forget(&old.id);
            done
        };
        match store(old, &next) {
            Ok(true) => {}
            Ok(false) => return Err(take_back(client, old, user, (409, json!({"kind": "conflict", "error": "somebody changed them in the meantime"})), "The device settings were not changed")),
            Err(e) => return Err(take_back(client, old, user, e, "The device settings could not be saved")),
        }

        // The last look goes the way that every request of this page goes from now on.
        if let Err(e) = self.device(&old.id).and_then(|(_, c)| overview(&c)) {
            if matches!(store(&next, old), Ok(true)) {
                return Err(take_back(client, old, user, e, "The router did not answer with the new device settings, so the old ones were put back"));
            }
            let (status, mut e) = e;
            e["error"] = format!("The new login is saved in the device settings, but the last check failed: {}", text(&e, "error")).into();
            e["hint"] = format!("The new login worked a moment before. The old user {} is still on the router too", old.user).into();
            e["keep"] = true.into();
            return Err((status, e));
        }
        Ok(json!({"old": old.user, "text": format!("This page logs in as {user} now, tested. The old user {} is still on the router", old.user)}))
    }

    fn change(&self, t: &Value, op: &str, b: &Value) -> Res<Value> {
        let action = list(&t["actions"]).find(|a| a["key"] == op);
        if action.is_none() && !list(&t["can"]).any(|c| c == op) {
            return fail(400, "input", "This change is not available here");
        }
        let (device, client) = self.device(text(b, "device"))?;
        self.idle(&device.id)?;
        if t["custom"] == true {
            return self.change_wifi(&device, &client, t, op, b);
        }
        let path = text(t, "path");
        let values = form_values(t, b)?;
        if let Some(f) = list(&t["fields"]).find(|f| f["v7"] == true && values.contains_key(text(f, "name"))) {
            if client.is_v6() {
                return fail(400, "input", format!("{} is not available on RouterOS 6", text(f, "label")));
            }
        }

        if op == "add" {
            let mut new: Map<String, Value> = t["fixed"].as_object().cloned().unwrap_or_default();
            new.extend(values.into_iter().filter(|(_, v)| v != ""));
            for f in list(&t["fields"]).filter(|f| f["required"] == true) {
                if !new.contains_key(text(f, "name")) {
                    return fail(400, "input", format!("{} is required", text(f, "label")));
                }
            }
            let new = Value::Object(new);
            let result = written(client.call("PUT", path, Some(&new), false)).map(|row| open_row(t, row)).map_err(|e| hidden(t, &new, e));
            self.record(&device, t, op, &Value::Null, &new, &result);
            return Ok(json!({"row": result?}));
        }

        if path == "user/active" {
            let result = close_session(&client, b);
            self.record(&device, t, op, &b["original"], &Value::Null, &result);
            return result;
        }

        if path == "file" {
            let result = delete_file(&client, b);
            self.record(&device, t, op, &json!({".id": b["id"], "name": b["original"]["name"]}), &Value::Null, &result);
            return result;
        }

        // Every other change works on a row that exists, and that still looks as it did on the page.
        let single = t["single"] == true;
        let id = text(b, "id");
        if !single && !is_id(id) {
            return fail(400, "input", "Bad row id");
        }
        let item = if single { path.to_string() } else { format!("{path}/{id}") };
        let cur = match client.get(&item) {
            Err(Error::Router { status: 404, .. }) => return fail(409, "conflict", "This row no longer exists on the router"),
            r => open_row(t, router(r)?),
        };
        let allowed_dynamic = action.is_some_and(|a| a["dynamic"] == true);
        if cur["dynamic"] == "true" && !allowed_dynamic {
            return fail(400, "input", "The router created this row itself, so it cannot be changed here");
        }
        if t["fixed"].as_object().is_some_and(|f| f.iter().any(|(k, v)| cur[k] != *v)) {
            return fail(400, "input", "This row does not belong to this table");
        }
        unchanged(t, b, &cur)?;

        own_account(&device, &client, path, op, &cur, &values)?;

        let (new, result) = match op {
            "edit" | "disable" => {
                let mut new = if op == "edit" { values } else { Map::new() };
                if op == "disable" {
                    let Some(off) = b["disabled"].as_bool() else { return fail(400, "input", "Say whether to disable") };
                    new.insert("disabled".into(), off.to_string().into());
                }
                // Some settings have no empty value: an emptied field gets its default instead.
                for f in list(&t["fields"]).filter(|f| f["empty"].is_string()) {
                    if let Some(v) = new.get_mut(text(f, "name")).filter(|v| *v == "") {
                        *v = f["empty"].clone();
                    }
                }
                new.retain(|k, v| v.as_str() != Some(text(&cur, k)));
                for f in list(&t["fields"]).filter(|f| f["required"] == true) {
                    if new.get(text(f, "name")).is_some_and(|v| v == "") {
                        return fail(400, "input", format!("{} is required", text(f, "label")));
                    }
                }
                if new.is_empty() {
                    return fail(400, "input", "Nothing was changed");
                }
                let result = self.save(&client, t, &item, id, &cur, &new);
                let new = Value::Object(new);
                let result = result.map_err(|e| hidden(t, &new, e));
                (new, result)
            }
            "remove" => (Value::Null, written(client.call("DELETE", &item, None, false))),
            "move" => {
                let result = move_row(&client, t, id, b);
                (json!({"move": b["direction"]}), result)
            }
            _ => {
                let command = text(action.expect("checked above"), "command");
                let body = json!({".id": id});
                // A script may run for a while; RouterOS itself stops REST commands after 60 seconds.
                let r = client.call_wait("POST", &format!("{path}/{command}"), Some(&body), false, Duration::from_secs(65));
                (json!({"command": command}), written(r))
            }
        };
        self.record(&device, t, op, &cur, &new, &result);
        result?;
        // Show what the router really stored. The change itself is already done, so a failure here is no error.
        Ok(json!({"row": if op == "remove" { Value::Null } else { open_row(t, client.get(&item).unwrap_or(Value::Null)) }}))
    }

    fn save(&self, client: &Client, t: &Value, item: &str, id: &str, cur: &Value, new: &Map<String, Value>) -> Res<Value> {
        let path = text(t, "path");
        if t["single"] == true {
            return written(client.call("POST", &format!("{path}/set"), Some(&json!(new)), false));
        }
        // Firewall matchers have no empty value: they are removed with `unset`.
        let (clear, set): (Map<_, _>, Map<_, _>) =
            new.clone().into_iter().partition(|(k, v)| t["unset"] == true && v == "" && k != "comment");
        if clear.is_empty() {
            return written(client.call("PATCH", item, Some(&json!(set)), false));
        }
        // Between the steps the rule would match more than intended, so it is switched off meanwhile.
        // A rule that is already off stays off.
        let was_on = text(cur, "disabled") != "true";
        let patch = |v: Value| written(client.call("PATCH", item, Some(&v), false));
        if was_on {
            patch(json!({"disabled": "true"}))?;
        }
        // Ports depend on the protocol, so the protocol goes last.
        let mut names: Vec<&String> = clear.keys().collect();
        names.sort_by_key(|n| *n == "protocol");
        let steps = || -> Res<()> {
            for n in &names {
                let body = json!({"numbers": id, "value-name": n});
                written(client.call("POST", &format!("{path}/unset"), Some(&body), false))?;
            }
            if !set.is_empty() {
                patch(json!(set))?;
            }
            Ok(())
        };
        let outcome = steps().and_then(|_| if was_on { patch(json!({"disabled": "false"})).map(|_| ()) } else { Ok(()) });
        let Err((status, mut e)) = outcome else { return Ok(Value::Null) };
        // Put the old values back, and only then switch the rule on again.
        let mut old: Map<String, Value> = Map::new();
        for k in new.keys().filter(|k| !text(cur, k).is_empty()) {
            old.insert(k.clone(), cur[k].clone());
        }
        let mut restored = old.is_empty() || patch(json!(old)).is_ok();
        for k in new.keys().filter(|k| text(cur, k).is_empty() && *k != "comment" && new[*k] != "") {
            let now = client.get(item).ok();
            if now.is_none_or(|r| !text(&r, k).is_empty()) {
                let body = json!({"numbers": id, "value-name": k});
                restored &= client.call("POST", &format!("{path}/unset"), Some(&body), false).is_ok();
            }
        }
        if restored && was_on {
            restored = patch(json!({"disabled": "false"})).is_ok();
        }
        e["hint"] = if restored {
            "The old rule was put back.".into()
        } else {
            "The rule is only partly changed and may be switched off now. Check it in WinBox.".into()
        };
        Err((status, e))
    }

    /// Changes SSID, country or the on/off state of one WiFi interface.
    fn change_wifi(&self, device: &Device, c: &Client, t: &Value, op: &str, b: &Value) -> Res<Value> {
        let now = wifi_now(c, text(b, "id"))?;
        unchanged(t, b, &now.row)?;
        let mut new = if op == "edit" { form_values(t, b)? } else { Map::new() };
        if op == "disable" {
            let Some(off) = b["disabled"].as_bool() else { return fail(400, "input", "Say whether to disable") };
            new.insert("disabled".into(), off.to_string().into());
        }
        new.retain(|k, v| v.as_str() != Some(text(&now.row, k)));
        if new.is_empty() {
            return fail(400, "input", "Nothing was changed");
        }
        if new.values().any(|v| v == "") {
            return fail(400, "input", "The SSID and the country cannot be empty");
        }
        if new.get("ssid").and_then(Value::as_str).is_some_and(|s| s.len() > 32) {
            return fail(400, "input", "The SSID is too long: at most 32 bytes, and letters such as \u{e9} count twice");
        }
        // The new package keeps these in the configuration, the old one wants country names in lower case.
        let body: Map<String, Value> = new.iter().map(|(k, v)| match (k.as_str(), now.new_package()) {
            ("ssid" | "country", true) => (format!("configuration.{k}"), v.clone()),
            ("country", false) => (k.clone(), v.as_str().unwrap_or("").to_lowercase().into()),
            _ => (k.clone(), v.clone()),
        }).collect();
        let result = written(c.call("PATCH", &now.item, Some(&Value::Object(body)), false));
        let logged = json!({"path": now.item.rsplit_once('/').map(|x| x.0)});
        self.record(device, &logged, op, &now.row, &Value::Object(new), &result);
        result?;
        Ok(json!({"row": wifi_now(c, text(b, "id")).map_or(Value::Null, |i| i.row)}))
    }

    /// Pushes Basic settings to one router, in a fixed order. A refusal does not stop the rest, a lost connection does.
    /// One Enable or Disable button of Basic settings. Nothing of the form is needed or saved, except the Cloud interval.
    fn switch_basic(&self, b: &Value) -> Res<Value> {
        let (what, name) = (text(b, "switch"), text(b, "service"));
        let Some(on) = b["on"].as_bool() else { return fail(400, "input", "Say whether to enable or disable") };
        if !basic::SWITCHES.contains(&what) || (what == "service" && !basic::SERVICES.contains(&name)) {
            return fail(400, "input", "Unknown setting");
        }
        let interval = basic::clean_interval(b)?;
        if what == "cloud" && on && interval.is_empty() {
            return fail(400, "input", "Enter a Cloud update interval, such as 5m");
        }
        let (device, c) = self.device(text(b, "device"))?;
        let _hold = self.hold(&device.id, "A change of Basic settings")?;
        if what == "cloud" && on && self.store().data.basic["interval"] != interval.as_str() {
            self.update(|data| data.basic["interval"] = interval.as_str().into())?;
        }
        let result = basic::switch(&c, &device, what, on, name, &interval);
        self.log_basic(&device, what, &result);
        Ok(json!({"results": [basic_line(what, result)]}))
    }

    /// Gives an address a name, for the card Winbox port. An empty name removes it. Names are kept on this server only.
    fn name_address(&self, b: &Value) -> Res<Value> {
        let address = basic::plain_address(text(b, "address"));
        if address.is_empty() || address.len() > 64 || !address.bytes().all(|c| c.is_ascii_digit() || b"./-".contains(&c)) {
            return fail(400, "input", "This is not an IP address");
        }
        let name = short(b, "name", "name")?;
        if !name.is_empty() && !self.store().data.names.contains_key(address) && self.store().data.names.len() >= 1000 {
            return fail(400, "input", "There are 1000 names already. Remove one first");
        }
        self.update(|data| {
            if name.is_empty() {
                data.names.shift_remove(address);
            } else {
                data.names.insert(address.into(), name.as_str().into());
            }
        })?;
        self.log.add(json!({"action": "address named", "row": address, "notes": [if name.is_empty() { "The name was removed" } else { name.as_str() }], "result": "ok"}));
        Ok(json!({"names": self.store().data.names}))
    }

    fn log_basic(&self, device: &Device, what: &str, result: &Res<String>) {
        self.log.add(json!({"action": format!("Basic settings: {}", basic::title(what)), "client": self.client_name(&device.client), "device": device.name,
            "host": device.host, "notes": result.as_ref().map(|t| json!([t])).unwrap_or_default(),
            "result": match result { Ok(_) => json!("ok"), Err((_, e)) => e["error"].clone() }}));
    }

    fn push_basic(&self, b: &Value, admin: bool) -> Res<Value> {
        let form = basic::clean_form(&b["form"])?;
        let (device, c) = self.device(text(b, "device"))?;
        let _hold = self.hold(&device.id, "A push of Basic settings")?;
        let asked: Vec<&str> = list(&b["what"]).filter_map(Value::as_str).collect();
        let what: Vec<&str> = ["drift", "dns"].into_iter().chain(basic::ALL).filter(|w| asked.contains(w)).collect();
        if what.is_empty() || what.len() != asked.len() {
            return fail(400, "input", "Unknown setting");
        }
        if let Some(p) = what.iter().find_map(|w| basic::problem(w, &form)) {
            return fail(400, "input", p);
        }
        // The form is remembered for the next time.
        // The script is saved only for users with the webpage settings: somebody else's Push all would run it on all their routers.
        let mut kept = form.clone();
        if !admin {
            kept["script"] = self.store().data.basic["script"].as_str().unwrap_or("").into();
        }
        let changed = self.store().data.basic != kept;
        if changed {
            self.update(|data| data.basic = kept)?;
        }
        let mut results = Vec::new();
        for (i, w) in what.iter().enumerate() {
            let result = basic::push(&c, w, &form);
            self.log_basic(&device, w, &result);
            let stop = result.as_ref().is_err_and(basic::lost);
            results.push(basic_line(w, result));
            let left: Vec<&str> = what[i + 1..].iter().map(|w| basic::title(w)).collect();
            if stop {
                if !left.is_empty() {
                    let text = format!("Not pushed, because the connection was lost: {}", left.join(", "));
                    self.log.add(json!({"action": "Basic settings", "client": self.client_name(&device.client), "device": device.name, "host": device.host, "result": text}));
                    results.push(json!({"title": "The rest", "kind": "offline", "error": text}));
                }
                break;
            }
        }
        Ok(json!({"results": results}))
    }

    /// One file, saved on the router and copied here if the version allows it. Logged either way.
    pub(crate) fn back_up(&self, d: &Device, c: &Client, kind: Kind) -> Res<Value> {
        let client = self.client_name(&d.client);
        let result = backup::make(c, kind, &self.limits, true).and_then(|m| match m.data {
            Some(data) => {
                let e = self.shelf.keep(d, &client, kind, &m.file, &data, None)?;
                Ok(json!({"copied": true, "text": format!("{} is on the router and on this server ({} bytes)", m.file, data.len()), "entry": e}))
            }
            None => Ok(json!({"copied": false, "text": format!("{} is only on the router. Copying it here needs RouterOS 7.13 or newer", m.file)})),
        });
        self.log.add(json!({"action": format!("{} saved", kind.title()), "client": client, "device": d.name, "host": d.host,
            "notes": result.as_ref().map(|v| json!([v["text"]])).unwrap_or_default(),
            "result": match &result { Ok(_) => json!("ok"), Err((_, e)) => e["error"].clone() }}));
        result
    }

    /// One file of an automatic backup: copied here, and deleted on the router. The timer writes the log.
    pub(crate) fn back_up_for_timer(&self, d: &Device, c: &Client, kind: Kind, timer: &str) -> Res<()> {
        let made = backup::make(c, kind, &self.limits, false)?;
        let Some(data) = made.data else {
            return fail(400, "unsupported", "This router cannot hand over the file. Automatic backups need RouterOS 7.13 or newer");
        };
        self.shelf.keep(d, &self.client_name(&d.client), kind, &made.file, &data, Some(timer)).map(|_| ())
    }

    /// The passphrase is asked for only when its window opens, and never logged.
    fn show_passphrase(&self, device: &str, id: &str) -> Res<Value> {
        let (device, c) = self.device(device)?;
        let now = wifi_now(&c, id)?;
        self.log.add(json!({"action": "WiFi passphrase shown", "client": self.client_name(&device.client), "device": device.name,
            "host": device.host, "row": now.row["name"], "result": "ok"}));
        Ok(json!({"passphrase": now.security.passphrase, "source": now.security.source, "changeable": !now.security.item.is_empty(),
            "shared": now.row["shared-with"]}))
    }

    fn set_passphrase(&self, b: &Value) -> Res<Value> {
        let (device, c) = self.device(text(b, "device"))?;
        self.idle(&device.id)?;
        let new = text(b, "passphrase");
        if !wifi::valid_passphrase(new) {
            return fail(400, "input", "The passphrase needs 8 to 63 characters without accents, or exactly 64 hex digits");
        }
        let now = wifi_now(&c, text(b, "id"))?;
        let s = &now.security;
        if s.item.is_empty() {
            return fail(400, "input", "The place of this passphrase was not found on the router");
        }
        if s.source != text(b, "source") || now.row["shared-with"] != b["shared"] {
            return fail(409, "conflict", "This passphrase is now set in another place, or used by other interfaces. Close this window and open it again");
        }
        let body: Map<String, Value> = s.keys.iter().map(|k| (k.to_string(), new.into())).collect();
        let result = written(c.call("PATCH", &s.item, Some(&Value::Object(body)), false)).map_err(|e| without(e, new));
        self.log.add(json!({"action": "WiFi passphrase changed", "client": self.client_name(&device.client), "device": device.name,
            "host": device.host, "row": now.row["name"], "source": s.source,
            "result": match &result { Ok(_) => json!("ok"), Err((_, e)) => e["error"].clone() }}));
        result.map(|_| json!({}))
    }

    /// One JSON line per change. Script sources and keys are left out.
    fn record(&self, d: &Device, t: &Value, op: &str, old: &Value, new: &Value, result: &Res<Value>) {
        let code: Vec<&str> = list(&t["fields"]).filter(|f| f["type"] == "code").map(|f| text(f, "name")).collect();
        let clean = |v: &Value, only: Option<&Value>| -> Value {
            let Some(m) = v.as_object() else { return v.clone() };
            let keep = |k: &str| only.is_none_or(|o| o.get(k).is_some());
            m.iter()
                .filter(|(k, _)| keep(k))
                .map(|(k, v)| (k.clone(), if code.contains(&k.as_str()) { json!("(script source not logged)") } else if is_secret(t, k) { json!("(key not logged)") } else { v.clone() }))
                .collect::<Map<_, _>>()
                .into()
        };
        self.log.add(json!({
            "client": self.client_name(&d.client), "device": d.name, "host": d.host, "table": t["path"], "action": op, "id": old[".id"], "row": label(old),
            "old": clean(old, if op == "edit" || op == "disable" { Some(new) } else { None }), "new": clean(new, None),
            "result": match result { Ok(_) => json!("ok"), Err((_, e)) => e["error"].clone() },
        }));
    }
}

/// One line of the results on the page Basic settings.
fn basic_line(what: &str, result: Res<String>) -> Value {
    match result {
        Ok(t) => json!({"title": basic::title(what), "text": t}),
        Err((_, mut e)) => {
            e["title"] = basic::title(what).into();
            e
        }
    }
}

/// What a saved device form changed, for the log. The password itself is never in it.
fn device_changes(old: Option<(String, Device)>, client: &str, d: &Device) -> String {
    let fields = |client: &str, d: &Device| {
        [("name", d.name.clone()), ("client", client.into()), ("location", d.location.clone()), ("type", d.kind.clone()), ("connection label", d.label.clone()),
            ("address", d.host.clone()), ("port", d.port.to_string()), ("protocol", d.proto.name().into()), ("username", d.user.clone())]
    };
    let Some((was, old)) = old else { return format!("{} {}, port {}, username {}", d.proto.name(), d.host, d.port, d.user) };
    let show = |s: &str| if s.is_empty() { "(empty)".to_string() } else { s.to_string() };
    let mut out: Vec<String> = fields(&was, &old).iter().zip(fields(client, d)).filter(|(a, b)| a.1 != b.1).map(|(a, b)| format!("{}: {} → {}", a.0, show(&a.1), show(&b.1))).collect();
    if old.password != d.password {
        out.push("new router password".into());
    }
    if old.fingerprint != d.fingerprint {
        out.push("other certificate fingerprint".into());
    }
    if out.is_empty() { "saved without a change".into() } else { out.join(", ") }
}

fn label(row: &Value) -> Value {
    ["name", "comment", "address", "host", "interface"].iter().map(|k| &row[*k]).find(|v| v.is_string()).cloned().unwrap_or_default()
}

/// Refuses a change when the row no longer looks as it did on the page.
fn unchanged(t: &Value, b: &Value, cur: &Value) -> Res<()> {
    let Some(seen) = b["original"].as_object() else { return fail(400, "input", "The original row is missing") };
    let differs: Vec<&str> = list(&t["fields"])
        .map(|f| text(f, "name"))
        .chain(["disabled"])
        .filter(|k| seen.get(*k).and_then(Value::as_str).unwrap_or("") != text(cur, k))
        .collect();
    if differs.is_empty() {
        return Ok(());
    }
    Err((409, json!({"kind": "conflict", "current": cur, "fields": differs,
        "error": "This row was changed on the router in the meantime. Nothing was saved"})))
}

/// One WiFi interface as it is now.
fn wifi_now(c: &Client, id: &str) -> Res<wifi::Iface> {
    let all = wifi::interfaces(c)?.unwrap_or_default();
    all.into_iter().find(|i| i.row[".id"] == id).map_or_else(|| fail(409, "conflict", "This interface no longer exists on the router"), Ok)
}

/// A router's error text may repeat what was sent.
fn without((status, mut e): Fail, secret: &str) -> Fail {
    for k in ["error", "hint", "detail"] {
        if let Some(clean) = e[k].as_str().filter(|t| !secret.is_empty() && t.contains(secret)).map(|t| t.replace(secret, "***")) {
            e[k] = clean.into();
        }
    }
    (status, e)
}

/// Takes only fields that the table defines, and only text.
fn form_values(t: &Value, b: &Value) -> Res<Map<String, Value>> {
    let mut out = Map::new();
    for (k, v) in b["values"].as_object().into_iter().flatten() {
        if !list(&t["fields"]).any(|f| f["name"] == *k) {
            return fail(400, "input", format!("Unknown field {k}"));
        }
        let Some(s) = v.as_str() else { return fail(400, "input", format!("{k} must be text")) };
        let code = list(&t["fields"]).any(|f| f["name"] == *k && f["type"] == "code");
        out.insert(k.clone(), if code { s.into() } else { s.trim().into() });
    }
    Ok(out)
}

fn rows(c: &Client, t: &Value) -> Result<Value, Error> {
    let path = text(t, "path");
    let mut v = match t["proplist"].as_str() {
        Some(p) => c.get(&format!("{path}?.proplist={p}"))?,
        None => c.get(path)?,
    };
    if t["single"] == true {
        return Ok(json!([v]));
    }
    v.as_array_mut().into_iter().flatten().for_each(|r| *r = open_row(t, r.take()));
    match text(t, "key") {
        // The address of the tunnel is what the other side needs to know. Without the right to read it, the column stays empty.
        "wireguard" => {
            let all = c.get("ip/address").unwrap_or(Value::Null);
            for r in v.as_array_mut().into_iter().flatten() {
                let own: Vec<&str> = list(&all).filter(|a| a["interface"] == r["name"] && a["disabled"] != "true").map(|a| text(a, "address")).collect();
                r["tunnel-address"] = own.join(",").into();
            }
        }
        "wireguard-peer" => {
            for r in v.as_array_mut().into_iter().flatten() {
                r["connected"] = peer_connected(r).to_string().into();
            }
        }
        _ => {}
    }
    if let (Some(fixed), Some(rows)) = (t["fixed"].as_object(), v.as_array_mut()) {
        rows.retain(|r| fixed.iter().all(|(k, v)| r[k] == *v));
    }
    Ok(if v.is_array() { v } else { json!([]) })
}

fn is_secret(t: &Value, key: &str) -> bool {
    list(&t["secrets"]).any(|s| s == key)
}

/// A row without its keys. They never leave this program, neither to the page nor to the log.
fn open_row(t: &Value, mut row: Value) -> Value {
    if let Some(m) = row.as_object_mut() {
        m.retain(|k, _| !is_secret(t, k));
    }
    row
}

/// An error of the router without the keys that were sent to it.
fn hidden(t: &Value, sent: &Value, e: Fail) -> Fail {
    list(&t["secrets"]).filter_map(Value::as_str).fold(e, |e, k| without(e, text(sent, k)))
}

/// A tunnel that is used makes a new handshake every two minutes, and its keys end after three.
const HANDSHAKE_LIMIT: u64 = 180;

fn peer_connected(peer: &Value) -> bool {
    // Some versions show 0s for a peer that never answered. Such a peer has received nothing.
    let heard = !["", "0"].contains(&text(peer, "rx"));
    peer["disabled"] != "true" && heard && seconds(text(peer, "last-handshake")).is_some_and(|s| s <= HANDSHAKE_LIMIT)
}

/// A time of RouterOS, such as `1w2d3h4m5s` or `1m5s300ms`, in whole seconds. None for `never` and everything else.
fn seconds(t: &str) -> Option<u64> {
    let (mut sum, mut rest) = (0u64, t);
    while !rest.is_empty() {
        let digits = rest.find(|c: char| !c.is_ascii_digit())?;
        let n: u64 = rest[..digits].parse().ok()?;
        let unit = &rest[digits..];
        let letters = unit.find(|c: char| c.is_ascii_digit()).unwrap_or(unit.len());
        let size = match &unit[..letters] {
            "w" => 604_800,
            "d" => 86_400,
            "h" => 3600,
            "m" => 60,
            "s" => 1,
            "ms" | "us" | "ns" => 0,
            _ => return None,
        };
        sum = sum.checked_add(n.checked_mul(size)?)?;
        rest = &unit[letters..];
    }
    (!t.is_empty()).then_some(sum)
}

fn overview(c: &Client) -> Res<Value> {
    let resource = match c.get("system/resource") {
        // Versions without REST answer with a page of WebFig.
        Err(Error::Router { status: 404, .. }) => return Err((502, json!({"kind": "router", "error": "This router has no REST API",
            "hint": "RouterOS 6 and 7.0 need the protocol API-SSL or API. Change it in the device settings."}))),
        r => router(r)?,
    };
    let identity = router(c.get("system/identity"))?;
    let of = |v: &Value, k: &str| v[k].as_str().map(String::from);
    let num = |k: &str| text(&resource, k).parse::<u64>().ok();
    // Virtual routers have no board, and small ones have no sensors.
    let board = c.get("system/routerboard").unwrap_or(Value::Null);
    let health = c.get("system/health").unwrap_or(Value::Null);
    // Version 6 has one entry with all sensors, version 7 one row for each.
    let sensor = |name: &str| of(&health, name).or_else(|| of(list(&health).find(|r| r["name"] == name)?, "value"));
    let warm = ["temperature", "cpu-temperature", "board-temperature1"].into_iter().find_map(sensor);
    // IP Cloud: a failed read only hides the two lines on the card.
    let cloud = c.get("ip/cloud").ok().filter(Value::is_object).map(|v| {
        // REST answers true/false, the API and version 6 yes/no; `auto` counts as off.
        let ddns = matches!(text(&v, "ddns-enabled"), "yes" | "true");
        json!({"name": text(&v, "dns-name"), "ip": text(&v, "public-address"), "ddns": ddns})
    });
    Ok(json!({
        "cloud": cloud,
        "name": identity["name"],
        "model": of(&board, "model").or_else(|| of(&resource, "board-name")),
        "version": resource["version"],
        "uptime": resource["uptime"],
        "cpu": num("cpu-load"),
        "memory": [num("free-memory"), num("total-memory")],
        "disk": [num("free-hdd-space"), num("total-hdd-space")],
        "temperature": warm,
    }))
}

fn traffic(c: &Client) -> Res<Value> {
    let names = router(c.get("interface?.proplist=name"))?;
    let names: Vec<&str> = list(&names).map(|r| text(r, "name")).filter(|n| !n.is_empty()).collect();
    if names.is_empty() {
        return Ok(json!({"rates": {}}));
    }
    let body = json!({"interface": names.join(","), "once": ""});
    let now = router(c.call("POST", "interface/monitor-traffic", Some(&body), true))?;
    let num = |r: &Value, k: &str| text(r, k).parse::<f64>().unwrap_or(0.0);
    let rates: BTreeMap<&str, Value> = list(&now)
        .map(|r| (text(r, "name"), json!([num(r, "rx-bits-per-second"), num(r, "tx-bits-per-second")])))
        .collect();
    Ok(json!({"rates": rates}))
}

/// Moves a rule one place, after checking that its neighbour is the one shown on the page.
fn move_row(c: &Client, t: &Value, id: &str, b: &Value) -> Res<Value> {
    let path = text(t, "path");
    let order = |rows: &Value| -> Vec<String> { list(rows).map(|r| text(r, ".id").to_string()).collect() };
    let now = router(c.get(path))?;
    let ids = order(&now);
    let Some(at) = ids.iter().position(|x| x == id) else { return fail(409, "conflict", "This row no longer exists on the router") };
    let up = match text(b, "direction") {
        "up" => true,
        "down" => false,
        _ => return fail(400, "input", "Unknown direction"),
    };
    let other = if up { at.checked_sub(1) } else { Some(at + 1).filter(|n| *n < ids.len()) };
    let Some(other) = other else { return fail(400, "input", "The rule is already at the end of the list") };
    if ids[other] != text(b, "neighbour") {
        return fail(409, "conflict", "The order was changed on the router in the meantime. Nothing was moved");
    }
    if now[other]["dynamic"] == "true" {
        return fail(400, "input", "The neighbouring rule belongs to the router and cannot be passed");
    }
    // `move` puts the rule before `destination`; without one it goes to the end.
    let before = if up { Some(other) } else { Some(other + 1).filter(|n| *n < ids.len()) };
    let mut body = json!({"numbers": id});
    if let Some(n) = before {
        body["destination"] = ids[n].as_str().into();
    }
    written(c.call("POST", &format!("{path}/move"), Some(&body), false))?;
    let mut want = ids.clone();
    want.swap(at, other);
    let after = written(c.get(path).map_err(|_| Error::Net { message: "The new order could not be read back".into(), sent: true }))?;
    if order(&after) != want {
        return fail(502, "router", "The router accepted the command, but the order is not as expected. Reload and check it");
    }
    Ok(Value::Null)
}

fn good_username(user: &str) -> Res<()> {
    let good = |c: u8| c.is_ascii_alphanumeric() || b"._@*-".contains(&c);
    if user.len() > 64 || !user.starts_with(|c: char| c.is_ascii_alphanumeric()) || !user.bytes().all(good) {
        return fail(400, "input", "The username starts with a letter or digit, and may have letters, digits and . _ @ * -");
    }
    Ok(())
}

/// Shows that a login can do what this page needs: everything of the Overview, the list of users, and a change.
fn prove_admin(c: &Client, user: &str) -> Res<()> {
    overview(c)?;
    let users = router(c.get("user"))?;
    let Some(me) = list(&users).find(|u| u["name"] == user) else { return fail(502, "router", "The new user is not in the list of the router") };
    if me["group"] != "full" || me["disabled"] == "true" {
        return fail(502, "router", "The new user does not have the group full, or is disabled");
    }
    let note = json!({"comment": "Login of MikroTik Web Overseer"});
    written(c.call("PATCH", &format!("user/{}", text(me, ".id")), Some(&note), false)).map(|_| ())
}

/// Removes the new user again with the old login, after something went wrong. `keep` in the answer: it may still be there.
fn take_back(c: &Client, old: &Device, user: &str, (status, mut e): Fail, what: &str) -> Fail {
    let find = || c.get("user").ok().map(|all| list(&all).find(|u| u["name"] == user).map(|u| text(u, ".id").to_string()));
    if let Some(Some(id)) = find() {
        let _ = c.call("DELETE", &format!("user/{id}"), None, false);
    }
    let gone = matches!(find(), Some(None));
    e["error"] = format!("{what}: {}", text(&e, "error")).into();
    e["hint"] = if gone {
        format!("The new user was removed again. This page still logs in as {}", old.user)
    } else {
        format!("This page still logs in as {}. The new user {user} may be on the router: look under Create & Edit Users", old.user)
    }.into();
    e["keep"] = (!gone).into();
    (status, e)
}

/// The password of a pushed admin user, as the generator of the page makes it: 12 to 30 characters, with at least one of each kind.
fn strong_password(p: &str) -> Res<()> {
    const SIGNS: &[u8] = b"$%#!?_-";
    let kinds: [fn(&u8) -> bool; 4] = [u8::is_ascii_lowercase, u8::is_ascii_uppercase, u8::is_ascii_digit, |c| SIGNS.contains(c)];
    if !(12..=30).contains(&p.len()) || !p.bytes().all(|c| kinds.iter().any(|k| k(&c))) || !kinds.iter().all(|k| p.bytes().any(|c| k(&c))) {
        return fail(400, "input", "The password needs 12 to 30 characters of a-z, A-Z, 0-9 and $%#!?_-, with at least one of each kind");
    }
    Ok(())
}

/// The login of this page on the router must keep working: without it, nobody could undo the change from here.
fn own_account(d: &Device, c: &Client, path: &str, op: &str, cur: &Value, values: &Map<String, Value>) -> Res<()> {
    let changes = |k: &&str| values.get(*k).is_some_and(|v| !(k == &"password" && v == "") && v.as_str() != Some(text(cur, k)));
    match path {
        "user" if cur["name"] == d.user.as_str() && (op != "edit" || ["name", "group", "password", "address"].iter().any(|k| changes(&k))) => {
            fail(400, "input", format!("This page itself logs in as {}, so only the comment of this user can be changed here", d.user))
        }
        "user/group" if op == "remove" || ["name", "policy"].iter().any(|k| changes(&k)) => {
            let users = router(c.get("user"))?;
            let own = list(&users).find(|u| u["name"] == d.user.as_str());
            if own.is_some_and(|u| u["group"] == cur["name"]) {
                return fail(400, "input", format!("The login of this page, {}, is in this group, so its name and rights cannot be changed here", d.user));
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Ends one login on the router, after checking that the id still belongs to the login shown on the page.
fn close_session(c: &Client, b: &Value) -> Res<Value> {
    let (id, seen) = (text(b, "id"), &b["original"]);
    let now = router(c.get("user/active"))?;
    if !is_id(id) || !list(&now).any(|r| r[".id"] == id && ["name", "when", "address", "via"].iter().all(|k| r[*k] == seen[*k])) {
        return fail(409, "conflict", "This login has already ended");
    }
    match c.call("DELETE", &format!("user/active/{id}"), None, false) {
        // Versions before 2026 have another command for it.
        Err(Error::Router { status, .. }) if status != 401 => written(c.call("POST", "user/active/request-logout", Some(&json!({"numbers": id})), false))?,
        r => written(r)?,
    };
    Ok(json!({"row": null}))
}

/// Deletes one file on the router, after checking that it is still the one shown on the page, and proves that it is gone.
/// File ids are not always `*` and hex, so the row is found in the router's own list.
fn delete_file(c: &Client, b: &Value) -> Res<Value> {
    let (id, seen) = (text(b, "id"), &b["original"]);
    let files = || c.get("file?.proplist=.id,name,type,size");
    let now = router(files())?;
    let Some(f) = list(&now).find(|f| !id.is_empty() && f[".id"] == id && f["name"] == seen["name"]) else {
        return fail(409, "conflict", "This file no longer exists on the router");
    };
    if ["directory", "disk"].contains(&text(f, "type")) {
        return fail(400, "input", "Folders cannot be deleted here");
    }
    if f["size"] != seen["size"] {
        return fail(409, "conflict", "This file was changed on the router in the meantime. Nothing was deleted");
    }
    let name = text(f, "name");
    let remove = |body: Value| written(c.call("POST", "file/remove", Some(&body), false));
    // Where the id is not accepted, the full name is: it belongs to one file only.
    match remove(json!({".id": id})) {
        Err((_, e)) if e["kind"] == "router" && text(&e, "error").to_lowercase().contains("no such item") => remove(json!({"numbers": name}))?,
        r => r?,
    };
    let after = files().map_err(|_| Error::Net { message: "The list of files could not be read back".into(), sent: true });
    if list(&written(after)?).any(|f| f["name"] == name) {
        return fail(502, "router", format!("The router accepted the command, but {name} is still there"));
    }
    Ok(json!({"row": null}))
}

/// A file by its row id, as the Files page sends it. Newer RouterOS versions give files ids that are not `*` and hex,
/// so any short id is looked up; it is only compared with the router's list.
pub(crate) fn download(c: &Client, id: &str) -> Res<Vec<u8>> {
    if id.is_empty() || id.len() > 200 || id.chars().any(char::is_control) {
        return fail(400, "input", "Bad row id");
    }
    download_where(c, |f| f[".id"] == id)
}

/// A file by its full name, such as `flash/Office-211226-0128.backup`. Used for backups, which know the name.
pub(crate) fn download_named(c: &Client, name: &str) -> Res<Vec<u8>> {
    download_where(c, |f| f["name"] == name)
}

fn download_where(c: &Client, pick: impl Fn(&Value) -> bool) -> Res<Vec<u8>> {
    let files = router(c.get("file?.proplist=.id,name,type,size"))?;
    let Some(f) = list(&files).find(|f| pick(f)) else { return fail(404, "router", "This file no longer exists on the router") };
    let id = text(f, ".id");
    if ["directory", "disk"].contains(&text(f, "type")) {
        return fail(400, "input", "Folders cannot be downloaded");
    }
    let name = text(f, "name");
    let Ok(size) = text(f, "size").parse::<usize>() else {
        return fail(502, "router", "The router did not report a usable file size, so the download cannot be checked");
    };
    if size > MAX_FILE {
        return fail(400, "input", "Files over 512 MiB are not supported here. Use WinBox");
    }
    let mut out = Vec::new();
    while out.len() < size {
        match c.file_part(name, out.len(), CHUNK, CHUNK.min(size - out.len())) {
            Ok(Some(part)) => out.extend(part),
            Ok(None) => return fail(502, "router", format!("The file did not arrive whole (expected {size} bytes), so it was not saved")),
            Err(Error::Router { status, message }) if out.is_empty() && (status == 404 || message.contains("no such command")) => {
                // Before RouterOS 7.13 only small files can be read, as a property.
                let small = if size < 60 * 1024 && is_id(id) { router(c.file_contents(id, size))? } else { None };
                return small.map_or_else(|| fail(400, "unsupported", "This RouterOS version can only hand over small files, so nothing was saved. \
                    Copy this file with WinBox"), Ok);
            }
            Err(e) => return Err(describe(e)),
        }
    }
    Ok(out)
}

fn page(req: &Request) -> Response {
    let (kind, body) = match req.path.as_str() {
        "/" => ("text/html; charset=utf-8", include_str!("../web/index.html")),
        "/app.js" => ("text/javascript; charset=utf-8", include_str!("../web/app.js")),
        "/app.css" => ("text/css; charset=utf-8", include_str!("../web/app.css")),
        "/icon.svg" => ("image/svg+xml", include_str!("../web/icon.svg")),
        _ => return Response::new(404, "text/plain", "Not found"),
    };
    if req.method != "GET" {
        return Response::new(405, "text/plain", "Method not allowed");
    }
    Response::new(200, kind, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_of_routeros() {
        for (t, s) in [("5s", Some(5)), ("1m5s", Some(65)), ("1w2d3h4m5s", Some(788_645)), ("2m59s999ms", Some(179)), ("0s", Some(0)),
            ("", None), ("never", None), ("12", None), ("3x", None), ("99999999999999999999w", None)] {
            assert_eq!(seconds(t), s, "{t}");
        }
    }

    #[test]
    fn a_peer_is_connected_only_after_a_fresh_handshake() {
        let peer = |hand: &str, rx: &str, off: &str| peer_connected(&json!({"last-handshake": hand, "rx": rx, "disabled": off}));
        assert!(peer("3m", "148", "false") && peer("0s", "148", "false"));
        assert!(!peer("3m1s", "148", "false") && !peer("0s", "0", "false") && !peer("never", "148", "false") && !peer("5s", "148", "true"));
        assert!(!peer_connected(&json!({})));
    }
}
