//! Users and groups of the page, and updates of the program from a simulated GitHub.
use mt_web::config::{Config, Limits, Release};
use mt_web::http::Request;
use mt_web::store::{Customer, Device};
use mt_web::{api::App, auth, sim, sim::Sim};
use base64::{prelude::BASE64_STANDARD, Engine};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

const PASSWORD: &str = "page-Secret-0815";

struct Page {
    app: Arc<App>,
    dir: PathBuf,
}

fn page(name: &str, release: impl FnOnce(&PathBuf) -> Release) -> Page {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("users-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    auth::set_login(&dir, "owner", PASSWORD).unwrap();
    let config = Config { data: dir.clone(), limits: Limits::default(), newest: String::new(), release: release(&dir), ..Config::default() };
    Page { app: Arc::new(App::new(&config, false).unwrap()), dir }
}

impl Page {
    /// Returns status, cookie and body.
    fn full(&self, cookie: &str, method: &str, path: &str, body: &Value) -> (u16, String, Value) {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let query = query.split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
        let headers = vec![("host".into(), "127.0.0.1:8480".into()), ("x-mt-web".into(), "1".into()), ("cookie".into(), cookie.into())];
        let body = if body.is_null() { vec![] } else { body.to_string().into_bytes() };
        let r = self.app.handle(Request { method: method.into(), path: format!("/api/{path}"), query, headers, body }, "192.0.2.7".parse().unwrap());
        let cookie = r.headers.iter().find(|(k, _)| k == "Set-Cookie").map(|(_, v)| v.split(';').next().unwrap().to_string()).unwrap_or_default();
        (r.status, cookie, serde_json::from_slice(&r.body).unwrap_or_default())
    }
    fn api(&self, cookie: &str, method: &str, path: &str, body: Value) -> (u16, Value) {
        let (status, _, v) = self.full(cookie, method, path, &body);
        (status, v)
    }
    fn login(&self, user: &str, password: &str) -> Result<String, u16> {
        let (status, cookie, _) = self.full("", "POST", "login", &json!({"user": user, "password": password}));
        if status == 200 { Ok(cookie) } else { Err(status) }
    }
    fn alive(&self, cookie: &str) -> bool {
        self.api(cookie, "GET", "session", Value::Null).0 == 200
    }
}

#[test]
fn users_are_added_changed_and_removed() {
    let p = page("manage", |_| Release::default());
    let owner = p.login("owner", PASSWORD).unwrap();
    let post = |cookie: &str, op: &str, b: Value| p.api(cookie, "POST", &format!("users/{op}"), b);
    for (b, why) in [
        (json!({"user": "ana", "password": "short", "group": "read"}), "12 characters"),
        (json!({"user": " ana", "password": "ana-password-1", "group": "read"}), "spaces"),
        (json!({"user": "OWNER", "password": "ana-password-1", "group": "read"}), "already"),
        (json!({"user": "ana", "password": "ana-password-1", "group": "admin"}), "group"),
        (json!({"user": "ana", "password": "ana-password-1"}), "group"),
    ] {
        let (status, v) = post(&owner, "add", b);
        assert!(status == 400 && v["error"].as_str().unwrap().contains(why), "{v}");
    }
    assert_eq!(post(&owner, "add", json!({"user": "ana", "password": "ana-password-1", "group": "full", "admin": true})).0, 200);
    // The webpage settings are only for the group full, and routers that do not exist are left out.
    let (_, v) = post(&owner, "add", json!({"user": "bor", "password": "bor-password-1", "group": "read", "admin": true, "routers": ["nothing"]}));
    assert_eq!(v["users"], json!([{"user": "owner", "group": "full", "admin": true, "routers": null, "main": true, "you": true},
        {"user": "ana", "group": "full", "admin": true, "routers": null, "main": false, "you": false},
        {"user": "bor", "group": "read", "admin": false, "routers": [], "main": false, "you": false}]));
    assert!(p.alive(&owner), "adding users logs nobody out");
    let saved = std::fs::read_to_string(p.dir.join("auth.json")).unwrap();
    assert!(!saved.contains("ana-password") && saved.matches("$argon2id$").count() == 3);

    let (ana, bor) = (p.login("ana", "ana-password-1").unwrap(), p.login("bor", "bor-password-1").unwrap());
    assert_eq!(p.login("bor", "ana-password-1"), Err(401), "the password of another user");
    assert_eq!(p.login("nobody", PASSWORD), Err(401));
    // Somebody of the group full may do the same as the owner, and nobody can lock out the owner or cut off themself.
    assert_eq!(post(&ana, "remove", json!({"user": "owner"})).0, 400);
    assert_eq!(post(&ana, "change", json!({"user": "owner", "group": "read"})).0, 400);
    assert_eq!(post(&ana, "remove", json!({"user": "ana"})).0, 400);
    assert_eq!(post(&ana, "change", json!({"user": "ana", "group": "read"})).0, 400);
    assert_eq!(post(&ana, "change", json!({"user": "bor"})).0, 400);

    // A new password or group ends the sessions of that user only.
    assert_eq!(post(&ana, "change", json!({"user": "bor", "password": "bor-password-2"})).0, 200);
    assert!(!p.alive(&bor) && p.alive(&ana) && p.alive(&owner));
    assert_eq!(p.login("bor", "bor-password-1"), Err(401));
    let bor = p.login("bor", "bor-password-2").unwrap();
    assert_eq!(post(&ana, "change", json!({"user": "bor", "group": "full", "admin": true})).0, 200);
    assert!(!p.alive(&bor));
    let bor = p.login("bor", "bor-password-2").unwrap();
    assert_eq!(post(&bor, "remove", json!({"user": "ana"})).0, 200);
    assert!(!p.alive(&ana));
    assert_eq!(p.login("ana", "ana-password-1"), Err(401));
    assert_eq!(post(&owner, "remove", json!({"user": "ana"})).0, 400);

    // The terminal changes only the main login, and takes a name that was added in the page.
    assert_eq!(auth::set_login(&p.dir, "owner", "new-Secret-0815").unwrap(), ["bor (full)"]);
    assert!(!p.alive(&owner) && p.alive(&bor));
    assert!(auth::set_login(&p.dir, "Bor", "new-Secret-0815").unwrap().is_empty());
    assert!(!p.alive(&bor) && p.login("owner", "new-Secret-0815") == Err(401) && p.login("Bor", "new-Secret-0815").is_ok());

    let log = std::fs::read_to_string(p.dir.join("log.jsonl")).unwrap();
    assert!(log.contains(r#""user":"ana","action":"webpage user password changed","notes":["bor: new password"]"#), "{log}");
    assert!(!log.contains("password-"), "{log}");
}

#[test]
fn the_user_log_says_who_did_what_and_when() {
    let p = page("history", |_| Release::default());
    let s = Sim::start(false, true);
    add_router(&p, "da", "A", &s);
    let owner = p.login("owner", PASSWORD).unwrap();
    let post = |cookie: &str, path: &str, b: Value| assert_eq!(p.api(cookie, "POST", path, b).0, 200, "{path}");
    let log = |q: &str| p.api(&owner, "GET", &format!("users/log?{q}"), Value::Null).1;
    // Newest first, as "user | action | notes".
    let short = |v: &Value| v["lines"].as_array().unwrap().iter().map(|e| {
        format!("{} | {} | {}", e["user"].as_str().unwrap_or("-"), e["action"].as_str().unwrap(), e["notes"][0].as_str().unwrap_or("-"))
    }).collect::<Vec<_>>();

    post(&owner, "users/add", json!({"user": "bor", "password": "bor-password-1", "group": "read"}));
    let bor = p.login("bor", "bor-password-1").unwrap();
    post(&owner, "users/change", json!({"user": "bor", "group": "full", "admin": false, "routers": ["da"]}));
    assert!(!p.alive(&bor));
    let bor = p.login("bor", "bor-password-1").unwrap();
    post(&bor, "check", json!({"device": "da"}));
    // A change on a router by this user, and a login that fails.
    post(&bor, "basic", json!({"device": "da", "switch": "service", "service": "ftp", "on": false}));
    assert_eq!(p.login("bor", "wrong-password-1"), Err(401));
    post(&bor, "logout", Value::Null);
    post(&owner, "users/remove", json!({"user": "bor"}));

    let all = short(&log(""));
    let expected = [
        "owner | webpage user removed | bor",
        "bor | logout | -",
        "- | login | -",
        "bor | Basic settings: ",
        "bor | login | -",
        "bor | logged out automatically | the password or the rights were changed",
        "owner | webpage user rights changed | bor: group: read → full, routers: none → Router da",
        "bor | login | -",
        "owner | webpage user added | bor, group read, routers: none",
        "owner | login | -",
    ];
    assert!(all.len() == expected.len() && all.iter().zip(expected).all(|(a, e)| a.starts_with(e)), "{all:#?}");

    // By user (also what others did to them), by kind, and by time.
    assert_eq!(log("user=bor")["count"], 8);
    assert_eq!(short(&log("kind=users")).len(), 3);
    let routers = log("kind=routers");
    assert!(routers["count"] == 1 && routers["lines"][0]["device"] == "Router da" && routers["lines"][0]["time"].is_string(), "{routers}");
    assert_eq!(log("kind=login")["count"], 6);
    assert_eq!(log("from=2020-01-01T00:00:00Z&to=2020-01-02T00:00:00Z")["count"], 0);
    assert_eq!(log("from=2020-01-01T00:00:00Z")["count"], 10);
    assert_eq!(log("user=bor")["names"], json!(["bor", "owner"]), "also users that were removed");

    // A new main login from the terminal is nobody's act in the page.
    auth::set_login(&p.dir, "owner", "new-Secret-0815").unwrap();
    let owner = p.login("owner", "new-Secret-0815").unwrap();
    let v = p.api(&owner, "GET", "users/log", Value::Null).1;
    assert!(short(&v).contains(&"- | main login set on the server | owner, with mt-web set-login".to_string()), "{v}");
    assert!(!std::fs::read_to_string(p.dir.join("log.jsonl")).unwrap().contains("password-1"), "no passwords in the log");

    // Only with the webpage settings.
    post(&owner, "users/add", json!({"user": "jan", "password": "jan-password-1", "group": "full"}));
    let jan = p.login("jan", "jan-password-1").unwrap();
    assert_eq!(p.api(&jan, "GET", "users/log", Value::Null).0, 403);
}

#[test]
fn a_login_that_is_not_used_is_logged_out_in_the_log() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("users-idle");
    let _ = std::fs::remove_dir_all(&dir);
    auth::set_login(&dir, "owner", PASSWORD).unwrap();
    let limits = Limits { idle: Duration::from_millis(300), ..Limits::default() };
    let app = Arc::new(App::new(&Config { data: dir.clone(), limits, release: Release { latest: String::new(), ..Release::default() }, ..Config::default() }, false).unwrap());
    App::watch(&app);
    let p = Page { app, dir };
    p.login("owner", PASSWORD).unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(10);
    let read = || std::fs::read_to_string(p.dir.join("log.jsonl")).unwrap();
    while !read().contains("logged out automatically") && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    let log = read();
    assert!(log.contains(r#""action":"logged out automatically","user":"owner","notes":["not used for too long"#), "{log}");
    assert_eq!(log.matches("logged out automatically").count(), 1);
}

#[test]
fn the_group_read_changes_nothing() {
    let p = page("read", |_| Release::default());
    let s = Sim::start(false, false);
    p.app.add_client(Customer { id: "c1".into(), name: "First".into() }).unwrap();
    p.app.add_device(Device { id: "a".into(), name: "a".into(), client: "c1".into(), location: String::new(), kind: String::new(), label: String::new(), host: "127.0.0.1".into(),
        port: s.port, proto: s.proto, user: sim::USER.into(), password: sim::PASSWORD.into(), fingerprint: s.fingerprint.clone() }).unwrap();
    let owner = p.login("owner", PASSWORD).unwrap();
    p.api(&owner, "POST", "users/add", json!({"user": "bor", "password": "bor-password-1", "group": "read", "routers": ["a"]}));
    let bor = p.login("bor", "bor-password-1").unwrap();

    for (method, path, body) in [
        ("GET", "session", Value::Null), ("GET", "info", Value::Null), ("GET", "cards", Value::Null), ("GET", "updates", Value::Null), ("GET", "backups", Value::Null),
        ("GET", "log", Value::Null), ("GET", "traffic?device=a", Value::Null), ("GET", "rows/pool?device=a", Value::Null), ("GET", "basic", Value::Null),
        ("GET", "about", Value::Null), ("POST", "check", json!({"device": "a"})), ("POST", "updates/check", json!({"device": "a"})), ("POST", "security", json!({"device": "a"})),
    ] {
        let (status, v) = p.api(&bor, method, path, body);
        assert_eq!(status, 200, "{method} {path}: {v}");
    }
    let v = p.api(&bor, "GET", "info", Value::Null).1;
    let keys: Vec<&str> = v["sections"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap()).collect();
    assert!(v["group"] == "read" && keys.contains(&"firewall") && keys.contains(&"about") && !keys.contains(&"site") && !keys.contains(&"users"), "{keys:?}");
    assert!(p.api(&bor, "GET", "about", Value::Null).1.get("update").is_none());
    assert!(p.api(&owner, "GET", "about", Value::Null).1.get("update").is_some());

    let before = s.requests.load(Ordering::SeqCst);
    let saved = std::fs::read(p.dir.join("devices.json")).unwrap();
    for (method, path) in [
        ("POST", "rows/pool/add"), ("POST", "rows/pool/edit"), ("POST", "rows/pool/remove"), ("POST", "rows/filter/move"), ("POST", "rows/script/run"), ("POST", "devices"),
        ("POST", "devices/test"), ("PUT", "devices/a"), ("DELETE", "devices/a"), ("POST", "devices/a/secure"), ("POST", "devices/a/router-cert"), ("PUT", "clients/c1"),
        ("DELETE", "clients/c1"), ("POST", "backup"), ("GET", "backups/b1"), ("DELETE", "backups/b1"), ("POST", "devices/a/power"), ("POST", "rows/file/remove"), ("GET", "download?device=a&id=*1"), ("GET", "passphrase?device=a&id=*1"), ("POST", "passphrase"),
        ("PUT", "hub"), ("POST", "plan"), ("POST", "queue"), ("POST", "queue/stop"), ("POST", "queue/dismiss"), ("POST", "basic"), ("POST", "admin-user"), ("POST", "replace-admin"), ("PUT", "settings"), ("GET", "site"),
        ("POST", "site"), ("POST", "site/order"), ("GET", "users"), ("POST", "users/add"), ("POST", "users/change"), ("POST", "users/remove"), ("POST", "about/check"),
        ("POST", "about/update"), ("GET", "unknown"),
    ] {
        let (status, v) = p.api(&bor, method, path, json!({"device": "a", "user": "bor", "group": "full", "password": "bor-password-9"}));
        assert_eq!((status, &v["kind"]), (403, &json!("readonly")), "{method} {path}");
    }
    assert_eq!(s.requests.load(Ordering::SeqCst), before, "no router was asked");
    assert_eq!(std::fs::read(p.dir.join("devices.json")).unwrap(), saved);
    assert_eq!(p.api(&bor, "POST", "logout", Value::Null).0, 200);
    assert!(!p.alive(&bor));
}

/// A simulated GitHub: the newest release, and its files behind a redirect as in reality.
fn github(answer: Option<(&str, Vec<u8>, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (b, answer) = (base.clone(), answer.map(|(v, deb, sig)| (v.to_string(), deb, sig)));
    std::thread::spawn(move || {
        for tcp in listener.incoming() {
            let mut r = BufReader::new(tcp.unwrap());
            let (mut start, mut line) = (String::new(), String::new());
            r.read_line(&mut start).unwrap();
            while { line.clear(); r.read_line(&mut line).unwrap() > 2 } {}
            let path = start.split(' ').nth(1).unwrap();
            let (head, body) = match &answer {
                None => ("404 Not Found".to_string(), b"{}".to_vec()),
                Some((v, deb, sig)) => match path {
                    "/latest" => {
                        let file = |end: &str| json!({"name": format!("mt-web_{v}-1_amd64.deb{end}"), "browser_download_url": format!("{b}/go/deb{end}")});
                        ("200 OK".into(), json!({"tag_name": format!("v{v}"), "body": "News", "html_url": "https://github.com/x", "assets": [file(""), file(".sig")]}).to_string().into_bytes())
                    }
                    "/go/deb" | "/go/deb.sig" => (format!("302 Found\r\nLocation: {b}{}", &path[3..]), vec![]),
                    "/deb" => ("200 OK".into(), deb.clone()),
                    _ => ("200 OK".into(), sig.clone()),
                },
            };
            let w = r.get_mut();
            let _ = w.write_all(format!("HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes()).and_then(|_| w.write_all(&body));
        }
    });
    base
}

fn release(dir: &PathBuf, base: &str, key: &Ed25519KeyPair) -> Release {
    std::fs::write(dir.join("helper"), "").unwrap();
    Release { latest: format!("{base}/latest"), key: BASE64_STANDARD.encode(key.public_key()), helper: dir.join("helper"), request: dir.join("update.ready"),
        result: dir.join("result.json"), start_wait: Duration::from_secs(3), wait: Duration::from_secs(20), ..Release::default() }
}

fn ended(p: &Page, cookie: &str) -> Value {
    for _ in 0..200 {
        let v = p.api(cookie, "GET", "about", Value::Null).1["update"].clone();
        if v["step"].is_null() {
            return v;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the update did not end");
}

#[test]
fn updates_are_found_checked_and_handed_over() {
    let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    // Larger than the limit for ordinary answers.
    let deb: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
    let sig = key.sign(&deb).as_ref().to_vec();

    let p = page("update", |d| release(d, &github(Some(("99.0.0", deb.clone(), sig.clone()))), &key));
    let owner = p.login("owner", PASSWORD).unwrap();
    assert_eq!(p.api(&owner, "POST", "about/update", json!({"version": "99.0.0"})).0, 409, "not looked for yet");
    let (status, v) = p.api(&owner, "POST", "about/check", Value::Null);
    assert_eq!((status, &v["update"]["found"]["version"], &v["update"]["found"]["newer"], &v["update"]["why-not"]), (200, &json!("99.0.0"), &json!(true), &Value::Null));
    assert_eq!(p.api(&owner, "POST", "about/update", json!({"version": "98.0.0"})).0, 409, "another version than shown");

    // A stand-in for the helper.
    let dir = p.dir.clone();
    let helper = std::thread::spawn(move || {
        while !dir.join("update.ready").exists() {
            std::thread::sleep(Duration::from_millis(20));
        }
        let id = std::fs::read_to_string(dir.join("update.ready")).unwrap();
        let got = (std::fs::read(dir.join("update.deb")).unwrap(), std::fs::read(dir.join("update.sig")).unwrap());
        std::fs::write(dir.join("result.json"), json!({"id": id, "state": "failed", "text": "dpkg says no", "time": 1}).to_string()).unwrap();
        got
    });
    assert_eq!(p.api(&owner, "POST", "about/update", json!({"version": "99.0.0"})).0, 200);
    assert_eq!(p.api(&owner, "POST", "about/update", json!({"version": "99.0.0"})).0, 409, "only one at a time");
    assert!(helper.join().unwrap() == (deb.clone(), sig.clone()));
    assert_eq!(ended(&p, &owner)["error"], "dpkg says no");
    // Nobody answers: the request is taken back.
    std::fs::remove_file(p.dir.join("update.ready")).unwrap();
    p.api(&owner, "POST", "about/update", json!({"version": "99.0.0"}));
    assert!(ended(&p, &owner)["error"].as_str().unwrap().contains("did not start"));
    assert!(!p.dir.join("update.ready").exists());

    // Changed on the way, or signed by somebody else.
    let mut bad = deb.clone();
    bad[5] ^= 1;
    let p = page("forged", |d| release(d, &github(Some(("99.0.0", bad, sig))), &key));
    let owner = p.login("owner", PASSWORD).unwrap();
    p.api(&owner, "POST", "about/check", Value::Null);
    p.api(&owner, "POST", "about/update", json!({"version": "99.0.0"}));
    assert!(ended(&p, &owner)["error"].as_str().unwrap().contains("not signed"));
    assert!(!p.dir.join("update.ready").exists() && !p.dir.join("update.deb").exists());
}

#[test]
fn the_server_looks_for_updates_by_itself() {
    let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    assert_eq!(Limits::default().release_check, Duration::from_secs(3600));
    for (version, dot) in [("99.0.0", json!("99.0.0")), ("0.4.0", Value::Null)] {
        let p = page(&format!("by-itself-{version}"), |d| release(d, &github(Some((version, vec![1], vec![2]))), &key));
        let owner = p.login("owner", PASSWORD).unwrap();
        assert_eq!(p.api(&owner, "GET", "updates", Value::Null).1["program"], Value::Null);
        App::watch(&p.app);
        for _ in 0..100 {
            if p.api(&owner, "GET", "about", Value::Null).1["update"]["checked"].is_u64() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(p.api(&owner, "GET", "about", Value::Null).1["update"]["checked"].is_u64(), "asked without a click");
        assert_eq!(p.api(&owner, "GET", "updates", Value::Null).1["program"], dot);
    }
}

#[test]
fn no_release_an_old_one_and_other_installations() {
    let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let p = page("none", |d| release(d, &github(None), &key));
    let owner = p.login("owner", PASSWORD).unwrap();
    let v = p.api(&owner, "POST", "about/check", Value::Null).1;
    assert!(v["update"]["found"].is_null() && v["update"]["error"] == "" && v["update"]["checked"].is_u64(), "{v}");

    let p = page("old", |d| Release { helper: d.join("missing"), ..release(d, &github(Some(("0.4.0", vec![1], vec![2]))), &key) });
    let owner = p.login("owner", PASSWORD).unwrap();
    let v = p.api(&owner, "POST", "about/check", Value::Null).1;
    assert_eq!(v["update"]["found"]["newer"], false);
    assert!(v["update"]["why-not"].as_str().unwrap().contains("Ubuntu package"), "{v}");
    assert!(v["changes"][0]["version"] == env!("CARGO_PKG_VERSION") && v["changes"][0]["lines"].as_array().unwrap().len() > 2, "{v}");
    assert_eq!(p.api(&owner, "POST", "about/update", json!({"version": "0.4.0"})).0, 409);
}

#[test]
fn about_names_the_author_the_license_and_the_source() {
    let p = page("about", |_| Release::default());
    let owner = p.login("owner", PASSWORD).unwrap();
    p.api(&owner, "POST", "users/add", json!({"user": "reader", "password": "reader-password-1", "group": "read"}));
    let reader = p.login("reader", "reader-password-1").unwrap();
    for cookie in [&owner, &reader] {
        let (status, v) = p.api(cookie, "GET", "about", Value::Null);
        assert_eq!(status, 200);
        assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(v["owner"], "Urajmal");
        assert_eq!(v["owner-page"], "https://github.com/Urajmal");
        assert_eq!(v["license"], "MIT");
        assert_eq!(v["license-page"], "https://github.com/Urajmal/mt-web-overseer/blob/main/LICENSE");
        assert_eq!(v["license-files"], "/usr/share/doc/mt-web/copyright");
        assert_eq!(v["source"], "https://github.com/Urajmal/mt-web-overseer");
        assert_eq!(v["manual"], format!("https://github.com/Urajmal/mt-web-overseer/releases/tag/v{}", env!("CARGO_PKG_VERSION")));
        assert_eq!(v["changes"][0]["version"], env!("CARGO_PKG_VERSION"), "the newest changelog entry is this version");
        assert_eq!(v["changes"].as_array().unwrap().len(), 10, "the last ten versions");
    }
}

fn add_router(p: &Page, id: &str, client: &str, s: &Sim) {
    let _ = p.app.add_client(Customer { id: client.into(), name: format!("Client {client}") });
    p.app.add_device(Device { id: id.into(), name: format!("Router {id}"), client: client.into(), location: "Town".into(), kind: "ap".into(), label: String::new(), host: "127.0.0.1".into(),
        port: s.port, proto: s.proto, user: sim::USER.into(), password: sim::PASSWORD.into(), fingerprint: s.fingerprint.clone() }).unwrap();
}

fn ids(v: &Value, list: &str, key: &str) -> Vec<String> {
    v[list].as_array().unwrap().iter().map(|x| x[key].as_str().unwrap().to_string()).collect()
}

#[test]
fn users_see_only_their_routers() {
    let p = page("routers", |_| Release::default());
    let (sa, sb) = (Sim::start(false, false), Sim::start(false, false));
    add_router(&p, "da", "c1", &sa);
    add_router(&p, "db", "c2", &sb);
    let owner = p.login("owner", PASSWORD).unwrap();
    let add = |user: &str, b: Value| {
        let mut b = b;
        b["user"] = user.into();
        b["password"] = format!("{user}-password-1").into();
        assert_eq!(p.api(&owner, "POST", "users/add", b).0, 200);
        p.login(user, &format!("{user}-password-1")).unwrap()
    };
    let robert = add("robert", json!({"group": "full", "routers": ["da"]}));
    let jan = add("jan", json!({"group": "read", "routers": ["db"]}));
    let eva = add("eva", json!({"group": "full"}));

    let info = |c: &str| p.api(c, "GET", "info", Value::Null).1;
    assert_eq!((ids(&info(&robert), "devices", "id"), ids(&info(&robert), "clients", "id")), (vec!["da".to_string()], vec!["c1".to_string()]));
    assert_eq!(ids(&info(&jan), "devices", "id"), ["db"]);
    assert!(ids(&info(&eva), "devices", "id").is_empty() && ids(&info(&eva), "clients", "id").is_empty(), "a new user gets no router by itself");
    assert_eq!(ids(&info(&owner), "devices", "id"), ["da", "db"]);
    let keys = ids(&info(&robert), "sections", "key");
    assert!(info(&robert)["admin"] == false && keys.contains(&"about".to_string()) && !keys.iter().any(|k| ["timers", "site", "users", "export", "os"].contains(&k.as_str())), "{keys:?}");

    assert_eq!(ids(&p.api(&robert, "GET", "cards", Value::Null).1, "cards", "device"), ["da"]);
    assert_eq!(ids(&p.api(&robert, "GET", "rows/pool", Value::Null).1, "results", "device"), ["da"], "all = all of this user");
    assert_eq!(p.api(&robert, "GET", "rows/pool?device=da", Value::Null).0, 200);
    assert_eq!(p.api(&robert, "POST", "check", json!({"device": "da"})).0, 200);
    assert_eq!(p.api(&jan, "POST", "check", json!({"device": "db"})).0, 200);
    let checks = p.api(&robert, "GET", "updates", Value::Null).1;
    assert_eq!(checks["checks"].as_object().unwrap().keys().collect::<Vec<_>>(), ["da"]);
    assert!(checks["queue"].is_null(), "no queue stays null: {checks}");

    // A script typed by a user with chosen routers runs on these, but is not kept for everybody's Push all.
    let form = json!({"ntp": [], "interval": "5m", "lines": 1000, "user": "", "script": ":log info robert"});
    let v = p.api(&robert, "POST", "basic", json!({"device": "da", "what": ["script"], "form": form.clone()})).1;
    assert!(v["results"][0]["text"].is_string(), "{v}");
    assert_eq!(p.api(&owner, "GET", "basic", Value::Null).1["form"]["script"], "");
    p.api(&owner, "POST", "basic", json!({"device": "da", "what": ["script"], "form": form}));
    assert_eq!(p.api(&owner, "GET", "basic", Value::Null).1["form"]["script"], ":log info robert");

    let before = sb.requests.load(Ordering::SeqCst);
    for (method, path, body) in [
        ("GET", "rows/pool?device=db", Value::Null), ("GET", "traffic?device=db", Value::Null), ("POST", "check", json!({"device": "db"})),
        ("POST", "rows/pool/add", json!({"device": "db", "values": {}})), ("PUT", "devices/db", json!({})), ("DELETE", "devices/db", Value::Null),
        ("POST", "devices/db/power", json!({"action": "restart"})), ("POST", "rows/file/remove", json!({"device": "db"})),
        ("POST", "devices/db/secure", Value::Null), ("POST", "backup", json!({"device": "db", "kind": "rsc"})), ("POST", "updates/check", json!({"device": "db"})),
        ("POST", "plan", json!({"devices": ["da", "db"]})), ("POST", "basic", json!({"device": "db"})), ("POST", "admin-user", json!({"device": "db", "user": "x", "password": "aB3$aaaaaaaa"})), ("POST", "replace-admin", json!({"device": "db", "user": "x", "password": "aB3$aaaaaaaa"})), ("GET", "download?device=db&id=*1", Value::Null),
        // Only with the webpage settings:
        ("GET", "users", Value::Null), ("POST", "users/add", json!({})), ("GET", "site", Value::Null), ("POST", "export", json!({})), ("POST", "import", json!({})),
        ("GET", "os", Value::Null), ("POST", "os", json!({"command": "update"})), ("GET", "timers", Value::Null), ("POST", "timers", json!({"name": "x"})), ("POST", "timers/t1/run", Value::Null), ("DELETE", "timers/t1", Value::Null),
        ("PUT", "hub", json!({"hub": "none"})), ("PUT", "settings", json!({"log_lines": 1000})),
        ("PUT", "clients/c1", json!({"name": "x"})), ("DELETE", "clients/c1", Value::Null), ("POST", "about/check", Value::Null), ("POST", "about/update", Value::Null),
    ] {
        let (status, v) = p.api(&robert, method, path, body);
        assert_eq!((status, &v["kind"]), (403, &json!("refused")), "{method} {path}: {v}");
    }
    assert_eq!(sb.requests.load(Ordering::SeqCst), before, "the router of another user was not asked");

    // A router that Robert adds is his, and he stays logged in.
    let s = Sim::start(false, false);
    let (status, d) = p.api(&robert, "POST", "devices", json!({"name": "New", "client": "Client c1", "host": "127.0.0.1", "port": s.port, "proto": s.proto.name(),
        "user": sim::USER, "password": sim::PASSWORD, "fingerprint": s.fingerprint}));
    assert_eq!(status, 200, "{d}");
    assert!(p.alive(&robert));
    assert_eq!(ids(&info(&robert), "devices", "id"), ["da", d["id"].as_str().unwrap()]);
    let users = p.api(&owner, "GET", "users", Value::Null).1;
    assert_eq!(users["users"][1]["routers"], json!(["da", d["id"]]));

    // The log shows a user without all routers only what concerns them.
    let lines = p.api(&jan, "GET", "log", Value::Null).1;
    assert!(lines["lines"].as_array().unwrap().iter().all(|e| e["device"] == "Router db" || e["user"] == "jan"), "{lines}");
    assert!(p.api(&owner, "GET", "log?q=New", Value::Null).1["count"].as_u64().unwrap() >= 1);

    // More rights end the sessions of that user only. With the webpage settings, all routers.
    assert_eq!(p.api(&owner, "POST", "users/change", json!({"user": "robert", "admin": true})).0, 200);
    assert!(!p.alive(&robert) && p.alive(&jan));
    let robert = p.login("robert", "robert-password-1").unwrap();
    assert!(info(&robert)["admin"] == true && ids(&info(&robert), "devices", "id").len() == 3);
    assert_eq!(p.api(&robert, "GET", "users", Value::Null).0, 200);
    // Without them again: only what is ticked, which is nothing.
    assert_eq!(p.api(&owner, "POST", "users/change", json!({"user": "robert", "admin": false})).0, 200);
    let robert = p.login("robert", "robert-password-1").unwrap();
    assert!(ids(&info(&robert), "devices", "id").is_empty());
    assert_eq!(p.api(&owner, "POST", "users/change", json!({"user": "robert", "routers": ["db", "unknown"]})).1["users"][1]["routers"], json!(["db"]));
    // Nobody changes their own rights, and the main login keeps everything.
    assert_eq!(p.api(&owner, "POST", "users/change", json!({"user": "owner", "routers": []})).0, 400);
    assert_eq!(p.api(&owner, "POST", "users/change", json!({"user": "owner", "admin": false})).0, 400);
}

#[test]
fn users_from_before_keep_their_rights() {
    let p = page("old-users", |_| Release::default());
    // auth.json as 0.5.0 wrote it: no "admin", no "routers".
    let mut v: Value = serde_json::from_slice(&std::fs::read(p.dir.join("auth.json")).unwrap()).unwrap();
    let hash = v["hash"].clone();
    v["users"] = json!([{"user": "ana", "hash": hash, "group": "full"}, {"user": "bor", "hash": hash, "group": "read"}]);
    std::fs::write(p.dir.join("auth.json"), v.to_string()).unwrap();
    let owner = p.login("owner", PASSWORD).unwrap();
    let users = p.api(&owner, "GET", "users", Value::Null).1;
    assert_eq!((&users["users"][1]["admin"], &users["users"][1]["routers"]), (&json!(true), &Value::Null));
    assert_eq!((&users["users"][2]["admin"], &users["users"][2]["routers"]), (&json!(false), &Value::Null));
    let ana = p.login("ana", PASSWORD).unwrap();
    assert_eq!(p.api(&ana, "GET", "users", Value::Null).0, 200);
}

#[test]
fn routers_are_exported_and_imported_with_passwords() {
    let p = page("export", |_| Release::default());
    let (sa, sb) = (Sim::start(false, false), Sim::start(false, false));
    add_router(&p, "da", "c1", &sa);
    add_router(&p, "db", "c2", &sb);
    let owner = p.login("owner", PASSWORD).unwrap();
    let (status, k) = p.api(&owner, "POST", "export", json!({}));
    let key = k["key"].as_str().unwrap().to_string();
    assert!(status == 200 && k.get("file").is_none() && key.len() == 29 && key.matches('-').count() == 4, "{k}");
    assert_eq!(p.api(&owner, "POST", "export", json!({"key": "ABCDE"})).0, 400);
    let (status, e) = p.api(&owner, "POST", "export", json!({"key": key.to_lowercase().replace('-', " ")}));
    assert!(status == 200 && e["routers"] == 2 && e["name"].as_str().unwrap().ends_with(".mtwo"), "{e}");
    let file = e["file"].as_str().unwrap().to_string();
    assert!(!file.contains(sim::PASSWORD) && !file.contains("Router da") && !file.contains("127.0.0.1"), "nothing readable in the file");

    let import = |b: Value| p.api(&owner, "POST", "import", b);
    let wrong = import(json!({"file": file, "key": "ABCDE-FGHJK-MNPQR-STUVW-XYZ23", "check": true}));
    assert!(wrong.0 == 400 && wrong.1["error"].as_str().unwrap().contains("Wrong export key"), "{wrong:?}");
    let mut changed: Value = serde_json::from_str(&file).unwrap();
    let data = changed["data"].as_str().unwrap().to_string();
    changed["data"] = format!("{}{}", if data.starts_with('A') { "B" } else { "A" }, &data[1..]).into();
    assert_eq!(import(json!({"file": changed.to_string(), "key": key, "check": true})).0, 400, "a changed file is refused");
    assert_eq!(import(json!({"file": "{}", "key": key, "check": true})).0, 400);

    // Everything is there: checking changes nothing.
    let (status, v) = import(json!({"file": file, "key": key, "check": true}));
    assert!(status == 200 && v["routers"].as_array().unwrap().iter().all(|r| r["replaces"] != "new"), "{v}");
    // Router db removed here, then imported again: back, with its password, so it answers.
    assert_eq!(p.api(&owner, "DELETE", "devices/db", Value::Null).0, 200);
    let (status, v) = import(json!({"file": file, "key": key}));
    assert_eq!((status, v["routers"][1]["replaces"].as_str()), (200, Some("new")), "{v}");
    let info = p.api(&owner, "GET", "info", Value::Null).1;
    assert_eq!(ids(&info, "devices", "id"), ["da", "db"], "the same ids, so users keep their routers");
    assert_eq!(p.api(&owner, "POST", "check", json!({"device": "db"})).0, 200, "the imported password works");

    // Replace: a router that is not in the file is removed.
    let s = Sim::start(false, false);
    add_router(&p, "dc", "c1", &s);
    let (status, v) = import(json!({"file": file, "key": key, "mode": "replace", "check": true}));
    assert_eq!((status, &v["removed"]), (200, &json!(["Router dc"])));
    assert_eq!(ids(&p.api(&owner, "GET", "info", Value::Null).1, "devices", "id").len(), 3, "check changes nothing");
    assert_eq!(import(json!({"file": file, "key": key, "mode": "replace"})).0, 200);
    assert_eq!(ids(&p.api(&owner, "GET", "info", Value::Null).1, "devices", "id"), ["da", "db"]);
    let log = std::fs::read_to_string(p.dir.join("log.jsonl")).unwrap();
    assert!(log.contains("routers exported") && log.contains("routers imported") && !log.contains(sim::PASSWORD) && !log.contains(&key));
}

#[test]
fn os_commands_are_only_requested() {
    let p = page("os", |d| Release { os_helper: d.join("os-helper"), os_request: d.join("os.request"), os_dir: d.join("os"), ..Release::default() });
    let owner = p.login("owner", PASSWORD).unwrap();
    let (status, v) = p.api(&owner, "GET", "os", Value::Null);
    assert!(status == 200 && v["available"] == false && v["commands"].as_array().unwrap().len() == 10, "{v}");
    assert_eq!(p.api(&owner, "POST", "os", json!({"command": "update"})).1["kind"], "unsupported");
    std::fs::write(p.dir.join("os-helper"), "").unwrap();
    assert_eq!(p.api(&owner, "POST", "os", json!({"command": "rm -rf /"})).0, 400);
    let (status, v) = p.api(&owner, "POST", "os", json!({"command": "update"}));
    assert!(status == 200 && v["pending"] == true, "{v}");
    let asked: Value = serde_json::from_slice(&std::fs::read(p.dir.join("os.request")).unwrap()).unwrap();
    assert_eq!(asked["command"], "update", "only the name of the command is handed over");
    assert_eq!(p.api(&owner, "POST", "os", json!({"command": "clean"})).0, 409, "one at a time");
    std::fs::remove_file(p.dir.join("os.request")).unwrap();
    // Restart, shutdown and a new release need the name of the server.
    let (status, v) = p.api(&owner, "POST", "os", json!({"command": "reboot", "confirm": "wrong"}));
    assert!(status == 400 && v["error"].as_str().unwrap().contains("name of the server"), "{v}");
    assert!(!p.dir.join("os.request").exists());
    // What the helper wrote is shown.
    std::fs::create_dir_all(p.dir.join("os")).unwrap();
    std::fs::write(p.dir.join("os/state.json"), json!({"command": "update", "state": "ok", "started": 1, "exit": 0}).to_string()).unwrap();
    std::fs::write(p.dir.join("os/output.txt"), "$ sudo apt update\nHit:1 http://archive.ubuntu.com\n").unwrap();
    let v = p.api(&owner, "GET", "os", Value::Null).1;
    assert!(v["last"]["state"] == "ok" && v["last"]["output"].as_str().unwrap().contains("Hit:1"), "{v}");
    let log = std::fs::read_to_string(p.dir.join("log.jsonl")).unwrap();
    assert!(log.contains(r#""action":"OS command started","notes":["sudo apt update"]"#), "{log}");
}
