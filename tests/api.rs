//! The automatic checks of the program. Everything goes over real sockets, to simulated routers.
use mt_web::client::fingerprint;
use mt_web::config::{Config, Limits, Release};
use mt_web::http::Request;
use mt_web::status::Status;
use mt_web::store::{Customer, Device, Proto, Store};
use mt_web::{api::App, auth, server, sim, sim::Sim, tls};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const LOGIN: &str = "keeper";
const LOGIN_PASSWORD: &str = "page-Secret-0815";

struct Web {
    port: u16,
    dir: PathBuf,
    app: Arc<App>,
    cookie: OnceLock<String>,
}

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

impl Web {
    fn start(name: &str, devices: &[(&str, &Sim)]) -> Web {
        let web = Web::with(name, devices, Limits::default());
        web.log_in();
        web
    }

    fn with(name: &str, devices: &[(&str, &Sim)], limits: Limits) -> Web {
        Web::with_site(name, devices, limits, "")
    }

    /// `site` stands in for the page where MikroTik publishes versions. Empty means that nobody is asked.
    fn with_site(name: &str, devices: &[(&str, &Sim)], limits: Limits, site: &str) -> Web {
        Web::with_config(name, devices, limits, site, |_, _| {})
    }

    /// `adjust` may change the settings before the program starts; it gets the data folder too.
    fn with_config(name: &str, devices: &[(&str, &Sim)], limits: Limits, site: &str, adjust: impl FnOnce(&mut Config, &PathBuf)) -> Web {
        let dir = folder(name);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut config = Config { port, data: dir.clone(), limits, hosts: vec!["routers.example".into()], newest: site.into(), release: Release { latest: String::new(), ..Release::default() }, ..Config::default() };
        adjust(&mut config, &dir);
        let (server, _) = tls::load(&config).unwrap();
        auth::set_login(&dir, LOGIN, LOGIN_PASSWORD).unwrap();
        let app = Arc::new(App::new(&config, false).unwrap());
        app.add_client(Customer { id: "c1".into(), name: "First".into() }).unwrap();
        for (id, s) in devices {
            app.add_device(device(id, s)).unwrap();
        }
        let run = app.clone();
        std::thread::spawn(move || server::run(run, listener, server));
        Web { port, dir, app, cookie: OnceLock::new() }
    }

    /// The same data folder in a new program, as after a restart of the server. Not logged in.
    fn restarted(&self, limits: Limits) -> Web {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let config = Config { port, data: self.dir.clone(), limits, hosts: vec!["routers.example".into()], newest: String::new(), ..Config::default() };
        let (server, _) = tls::load(&config).unwrap();
        let app = Arc::new(App::new(&config, false).unwrap());
        let run = app.clone();
        std::thread::spawn(move || server::run(run, listener, server));
        Web { port, dir: self.dir.clone(), app, cookie: OnceLock::new() }
    }

    /// One HTTPS request. Returns the status, the headers and the body.
    fn full(&self, method: &str, path: &str, headers: &str, body: &str) -> (u16, String, Vec<u8>) {
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut roots = rustls::RootCertStore::empty();
        use rustls::pki_types::{pem::PemObject, CertificateDer};
        roots.add(CertificateDer::from_pem_file(self.dir.join("tls/cert.pem")).unwrap()).unwrap();
        let config = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let conn = rustls::ClientConnection::new(Arc::new(config), "localhost".try_into().unwrap()).unwrap();
        let mut s = rustls::StreamOwned::new(conn, TcpStream::connect(("127.0.0.1", self.port)).unwrap());
        let msg = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n{headers}\r\n{body}", body.len());
        s.write_all(msg.as_bytes()).unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).unwrap();
        let cut = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8(raw[..cut].to_vec()).unwrap();
        (head[9..12].parse().unwrap(), head, raw[cut + 4..].to_vec())
    }

    fn send(&self, method: &str, path: &str, headers: &str, body: &str) -> (u16, Vec<u8>) {
        let (status, _, body) = self.full(method, path, headers, body);
        (status, body)
    }

    fn try_login(&self, password: &str) -> (u16, String, Value) {
        let headers = format!("Host: 127.0.0.1:{}\r\nX-MT-Web: 1\r\n", self.port);
        let (status, head, body) = self.full("POST", "/api/login", &headers, &json!({"user": LOGIN, "password": password}).to_string());
        (status, head, serde_json::from_slice(&body).unwrap())
    }

    fn log_in(&self) {
        let (status, head, v) = self.try_login(LOGIN_PASSWORD);
        assert_eq!(status, 200, "{v}");
        let cookie = head.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).expect("cookie");
        for flag in ["__Host-", "Secure", "HttpOnly", "SameSite=Strict", "Path=/"] {
            assert!(cookie.contains(flag), "{cookie}");
        }
        self.cookie.set(cookie.split(';').next().unwrap().into()).unwrap();
    }

    fn own(&self) -> String {
        let cookie = self.cookie.get().map(|c| format!("Cookie: {c}\r\n")).unwrap_or_default();
        format!("Host: 127.0.0.1:{}\r\nX-MT-Web: 1\r\n{cookie}", self.port)
    }

    fn api(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let body = if body.is_null() { String::new() } else { body.to_string() };
        let (status, raw) = self.send(method, &format!("/api/{path}"), &self.own(), &body);
        (status, serde_json::from_slice(&raw).unwrap())
    }

    fn check(&self, device: &str) -> (u16, Value) {
        self.api("POST", "check", json!({"device": device}))
    }

    fn card(&self, n: usize) -> Value {
        let (status, v) = self.api("GET", "cards", Value::Null);
        assert_eq!(status, 200, "{v}");
        v["cards"][n].clone()
    }

    fn rows(&self, table: &str, device: &str) -> Vec<Value> {
        let (status, v) = self.api("GET", &format!("rows/{table}?device={device}"), Value::Null);
        assert_eq!(status, 200, "{v}");
        v["results"][0]["rows"].as_array().unwrap_or_else(|| panic!("{table}: {v}")).clone()
    }

    fn row(&self, table: &str, device: &str, key: &str, value: &str) -> Value {
        let rows = self.rows(table, device);
        rows.iter().find(|r| r[key] == value).unwrap_or_else(|| panic!("no {key}={value} in {table}")).clone()
    }

    fn change(&self, table: &str, op: &str, device: &str, row: &Value, extra: Value) -> (u16, Value) {
        let mut body = json!({"device": device, "id": row[".id"], "original": row});
        body.as_object_mut().unwrap().extend(extra.as_object().cloned().unwrap_or_default());
        self.api("POST", &format!("rows/{table}/{op}"), body)
    }
}

fn device(id: &str, s: &Sim) -> Device {
    Device {
        id: id.into(),
        name: id.into(),
        client: "c1".into(),
        location: "Cellar".into(),
        kind: "router".into(),
        label: "WireGuard".into(),
        host: "127.0.0.1".into(),
        port: s.port,
        proto: s.proto,
        user: sim::USER.into(),
        password: sim::PASSWORD.into(),
        fingerprint: s.fingerprint.clone(),
    }
}

/// RouterOS 7 over all four protocols and version 6 over both that it has, all with the same data.
fn every_kind() -> Vec<(String, Arc<Sim>)> {
    let v7 = Proto::ALL.into_iter().map(|p| (false, p));
    let v6 = [Proto::ApiSsl, Proto::Api].into_iter().map(|p| (true, p));
    v7.chain(v6).map(|(v6, p)| (format!("v{}-{}", if v6 { 6 } else { 7 }, p.name()), Sim::open(false, v6, p))).collect()
}

fn tables() -> Vec<Value> {
    let schema: Vec<Value> = serde_json::from_str(include_str!("../web/schema.json")).unwrap();
    // WiFi and LTE have tests of their own: not every router has them.
    schema.iter().flat_map(|s| s["tables"].as_array().unwrap().clone()).filter(|t| t["custom"] != true).collect()
}

/// The tables that this router has: version 6 has no WireGuard.
fn tables_of(s: &Sim) -> Vec<Value> {
    tables().into_iter().filter(|t| !s.v6 || !t["path"].as_str().unwrap().starts_with("interface/wireguard")).collect()
}

#[test]
fn every_section_loads_from_both_routers() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("sections-{name}"), &[("a", &s)]);
        for t in tables_of(&s) {
            assert!(!web.rows(t["key"].as_str().unwrap(), "a").is_empty(), "{} of {name}", t["key"]);
        }
        let (status, v) = web.check("a");
        assert_eq!(status, 200, "{name}: {v}");
        assert!(v["version"].as_str().unwrap().starts_with(&name[1..2]), "{name}: {v}");
        assert_eq!((&v["name"], &v["temperature"]), (&json!("Office"), &json!(if s.v6 { "38" } else { "41" })), "{name}");
        assert!(v["memory"][1].as_u64() > v["memory"][0].as_u64() && v["disk"][1].as_u64() > v["disk"][0].as_u64(), "{name}: {v}");
        assert!(v["cpu"].is_u64() && v["model"].is_string() && v["uptime"].is_string(), "{name}: {v}");
        let (_, v) = web.api("GET", "traffic", Value::Null);
        assert!(v["results"][0]["rates"]["ether1"][0].as_f64().unwrap() > 0.0, "{name}");
    }
    let (a, b) = (Sim::start(false, false), Sim::start(true, true));
    let web = Web::start("sections", &[("a", &a), ("b", &b)]);
    for t in tables() {
        let (status, v) = web.api("GET", &format!("rows/{}", t["key"].as_str().unwrap()), Value::Null);
        let results = v["results"].as_array().unwrap();
        assert_eq!((status, results.len()), (200, 2));
        for (r, id) in results.iter().zip(["a", "b"]) {
            assert_eq!(r["device"], id);
            assert!(!r["rows"].as_array().expect("rows").is_empty(), "{} of {id}: {r}", t["key"]);
        }
    }
    assert_eq!(web.check("a").1["name"], "Office");
    assert_eq!(web.check("b").1["version"], "7.26 (stable)");
    let (_, v) = web.api("GET", "traffic", Value::Null);
    assert!(v["results"][0]["rates"]["ether1"][0].as_f64().unwrap() > 0.0);
    assert!(v["results"][1]["rates"]["lte1"][0].as_f64().unwrap() > 0.0);
}

/// Adds a row with every required field, edits its first free-text field, and removes it again.
#[test]
fn add_edit_remove_where_allowed() {
    for (name, s) in every_kind() {
        add_edit_remove(&name, &s);
    }
}

fn add_edit_remove(name: &str, a: &Sim) {
    let web = Web::start(&format!("crud-{name}"), &[("a", a)]);
    let sample = |t: &str, f: &str| match (t, f) {
        ("address", "address") => "172.16.0.1/24",
        ("route", "dst-address") | ("wireguard-peer", "allowed-address") => "172.16.0.0/24",
        ("netwatch", "host") | ("dhcp-lease", "address") => "172.16.0.9",
        ("dhcp-network", "address") | ("address-list", "address") => "172.16.0.0/24",
        ("pool", "ranges") => "172.16.0.10-172.16.0.20",
        ("vlan", "vlan-id") | ("bridge-vlan", "vlan-ids") => "77",
        ("forward", "dst-port") => "9000",
        ("forward", "to-addresses") => "192.168.10.50",
        (_, "protocol") => "tcp",
        (_, "action") => "accept",
        (_, "chain") => "forward",
        (_, "bridge") => "bridge",
        (_, "interface") => "ether5",
        (_, "mac-address") => "02:00:00:00:00:09",
        _ => "test-row",
    };
    let mut tested = 0;
    for t in tables_of(a) {
        let key = t["key"].as_str().unwrap();
        let can = |c: &str| t["can"].as_array().unwrap().iter().any(|x| x == c);
        let (status, v) = web.api("POST", &format!("rows/{key}/add"), json!({"device": "a", "values": {}}));
        assert_eq!(status, 400, "an empty {key} must be refused: {v}");
        if !can("add") {
            continue;
        }
        let before = web.rows(key, "a").len();
        let mut values = json!({});
        for f in t["fields"].as_array().unwrap().iter().filter(|f| f["required"] == true) {
            let f = f["name"].as_str().unwrap();
            values[f] = sample(key, f).into();
        }
        let (status, v) = web.api("POST", &format!("rows/{key}/add"), json!({"device": "a", "values": values}));
        assert_eq!(status, 200, "add {key}: {v}");
        let row = v["row"].clone();
        assert_eq!(web.rows(key, "a").len(), before + 1);

        let (field, value) = if key == "pool" { ("ranges", "172.16.0.30-172.16.0.40") } else { ("comment", "edited") };
        let (status, v) = web.change(key, "edit", "a", &row, json!({"values": {field: value}}));
        assert_eq!(status, 200, "edit {key}: {v}");
        assert_eq!(v["row"][field], value);
        let mut row = v["row"].clone();
        if can("disable") {
            let (status, v) = web.change(key, "disable", "a", &row, json!({"disabled": true}));
            assert_eq!((status, &v["row"]["disabled"]), (200, &json!("true")), "disable {key}");
            row = v["row"].clone();
        }
        let (status, v) = web.change(key, "remove", "a", &row, json!({}));
        assert_eq!(status, 200, "remove {key}: {v}");
        assert_eq!(web.rows(key, "a").len(), before);
        tested += 1;
    }
    assert_eq!(tested, if a.v6 { 19 } else { 21 });
}

#[test]
fn special_changes() {
    for (name, s) in every_kind() {
        special(&name, &s);
    }
}

fn special(name: &str, a: &Sim) {
    let web = Web::start(&format!("special-{name}"), &[("a", a)]);

    // Settings without rows: DNS and the router name.
    let dns = web.rows("dns", "a")[0].clone();
    let (status, _) = web.change("dns", "edit", "a", &dns, json!({"values": {"servers": "9.9.9.9,1.1.1.1"}}));
    assert_eq!((status, &web.rows("dns", "a")[0]["servers"]), (200, &json!("9.9.9.9,1.1.1.1")));
    let (status, v) = web.change("dns", "edit", "a", &web.rows("dns", "a")[0], json!({"values": {"servers": "nonsense"}}));
    assert_eq!(status, 502);
    assert!(v["error"].as_str().unwrap().contains("invalid value for argument servers"), "{v}");
    let name = web.rows("identity", "a")[0].clone();
    assert_eq!(web.change("identity", "edit", "a", &name, json!({"values": {"name": "New"}})).0, 200);
    assert_eq!(web.rows("identity", "a")[0]["name"], "New");

    // Move a rule down to the end and back up.
    let order = || web.rows("filter", "a").iter().map(|r| r[".id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let start = order();
    let n = start.len();
    let row = web.row("filter", "a", ".id", &start[n - 2]);
    let (status, v) = web.change("filter", "move", "a", &row, json!({"direction": "down", "neighbour": start[n - 1]}));
    assert_eq!(status, 200, "{v}");
    assert_eq!(order()[n - 1], start[n - 2]);
    assert_eq!(web.change("filter", "move", "a", &row, json!({"direction": "up", "neighbour": "*FFFF"})).0, 409);
    assert_eq!(web.change("filter", "move", "a", &row, json!({"direction": "up", "neighbour": start[n - 1]})).0, 200);
    assert_eq!(order(), start);

    // Clearing matchers removes them, keeps the others, and leaves the rule switched on.
    let (_, v) = web.api("POST", "rows/filter/add", json!({"device": "a", "values":
        {"chain": "input", "action": "drop", "protocol": "tcp", "dst-port": "22", "src-address": "10.0.0.1"}}));
    let (status, v) = web.change("filter", "edit", "a", &v["row"], json!({"values": {"protocol": "", "dst-port": "", "comment": "x"}}));
    assert_eq!(status, 200, "{v}");
    assert!(v["row"].get("protocol").is_none() && v["row"].get("dst-port").is_none());
    assert_eq!((&v["row"]["src-address"], &v["row"]["comment"], &v["row"]["disabled"]), (&json!("10.0.0.1"), &json!("x"), &json!("false")));

    // When the router refuses half of such an edit, the old rule comes back.
    let (_, v) = web.api("POST", "rows/filter/add", json!({"device": "a", "values":
        {"chain": "input", "action": "drop", "protocol": "tcp", "src-address": "10.0.0.2"}}));
    let old = v["row"].clone();
    let (status, v) = web.change("filter", "edit", "a", &old, json!({"values": {"protocol": "", "dst-port": "80"}}));
    assert_eq!((status, &v["hint"]), (502, &json!("The old rule was put back.")), "{v}");
    let now = web.row("filter", "a", ".id", old[".id"].as_str().unwrap());
    for k in ["protocol", "src-address", "dst-port", "disabled"] {
        assert_eq!(now.get(k), old.get(k), "{k}");
    }

    // Lease to static, script run, and rows the router owns.
    let lease = web.row("dhcp-lease", "a", "host-name", "laptop");
    assert_eq!(web.change("dhcp-lease", "edit", "a", &lease, json!({"values": {"comment": "x"}})).0, 400);
    assert_eq!(web.change("dhcp-lease", "make-static", "a", &lease, json!({})).0, 200);
    assert_eq!(web.row("dhcp-lease", "a", "host-name", "laptop")["dynamic"], "false");
    let script = web.row("script", "a", "name", "hello");
    assert_eq!(web.change("script", "run", "a", &script, json!({})).1["row"]["run-count"], "1");
    let dynamic = web.row("address", "a", "dynamic", "true");
    assert_eq!(web.change("address", "remove", "a", &dynamic, json!({})).0, 400);

    // Port forwarding shows only forwards, and cannot touch other NAT rules.
    assert!(web.rows("forward", "a").iter().all(|r| r["action"] == "dst-nat"));
    let nat = a.menus.lock().unwrap()["ip/firewall/nat"][0].clone();
    assert_eq!(web.change("forward", "remove", "a", &nat, json!({})).0, 400);
    // The NAT tab has all rules, and the functions of the filter rules: moving, and clearing a matcher.
    let order = || web.rows("nat", "a").iter().map(|r| r[".id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let start = order();
    assert_eq!(start.len(), 2);
    assert_eq!(web.change("nat", "move", "a", &nat, json!({"direction": "down", "neighbour": start[1]})).0, 200);
    assert_eq!(order(), [start[1].clone(), start[0].clone()]);
    let (status, v) = web.change("nat", "edit", "a", &nat, json!({"values": {"out-interface-list": "", "out-interface": "ether1"}}));
    assert_eq!((status, v["row"].get("out-interface-list"), &v["row"]["out-interface"], &v["row"]["disabled"]), (200, None, &json!("ether1"), &json!("false")), "{v}");

    // Routes: the router's own stay as they are, and an emptied distance gets its default.
    let own = web.row("route", "a", "dynamic", "true");
    assert_eq!(web.change("route", "remove", "a", &own, json!({})).0, 400);
    let mine = web.row("route", "a", "comment", "Warehouse");
    let (status, v) = web.change("route", "edit", "a", &mine, json!({"values": {"distance": "5", "gateway": "192.168.10.3"}}));
    assert_eq!((status, &v["row"]["distance"]), (200, &json!("5")), "{v}");
    let (status, v) = web.change("route", "edit", "a", &v["row"], json!({"values": {"distance": ""}}));
    assert_eq!((status, &v["row"]["distance"]), (200, &json!("1")), "{v}");
    let (status, v) = web.api("POST", "rows/route/add", json!({"device": "a", "values": {"dst-address": "172.20.0.0/16", "gateway": "192.168.10.3", "routing-table": "main"}}));
    assert_eq!(status, if a.v6 { 400 } else { 200 }, "{v}");
    // Ids and fields are not passed on unchecked.
    assert_eq!(web.change("pool", "remove", "a", &json!({".id": "*1/../../system"}), json!({})).0, 400);
    let pool = web.rows("pool", "a")[0].clone();
    assert_eq!(web.change("pool", "edit", "a", &pool, json!({"values": {"other": "x"}})).0, 400);
}

/// Peers with their state, changes of both tables, and no key of a router in any answer or in the log.
#[test]
fn wireguard_shows_connections_and_never_a_key() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("wireguard-{name}"), &[("a", &s)]);
        if s.v6 {
            assert_eq!(web.api("GET", "rows/wireguard?device=a", Value::Null).1["results"][0]["kind"], "unsupported", "{name}");
            continue;
        }
        let mut answers = String::new();
        let mut keep = |v: &Value| answers += &v.to_string();
        let wg = web.rows("wireguard", "a");
        keep(&json!(wg));
        assert_eq!((&wg[0]["tunnel-address"], &wg[0]["listen-port"]), (&json!("10.200.10.1/24"), &json!("13231")), "{name}");
        let state = || web.rows("wireguard-peer", "a").iter().map(|p| p["connected"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(state(), ["true", "false", "false"], "{name}: fresh handshake, old one, none at all");
        keep(&json!(web.rows("wireguard-peer", "a")));

        // Change the interface: the answer of the router has its private key.
        let (status, v) = web.change("wireguard", "edit", "a", &wg[0], json!({"values": {"listen-port": "13232", "mtu": ""}}));
        assert_eq!((status, &v["row"]["listen-port"], &v["row"]["mtu"]), (200, &json!("13232"), &json!("1420")), "{name}: {v}");
        keep(&v);
        assert_eq!(web.change("wireguard", "edit", "a", &wg[0], json!({"values": {"private-key": "x"}})).0, 400, "{name}");
        keep(&web.change("wireguard", "edit", "a", &wg[0], json!({"values": {"mtu": "1400"}})).1);
        let (status, v) = web.api("POST", "rows/wireguard/add", json!({"device": "a", "values": {"name": "wg-new"}}));
        assert_eq!(status, 200, "{name}: {v}");
        keep(&v);
        keep(&web.change("wireguard", "remove", "a", &v["row"], json!({})).1);

        // A new preshared key reaches the router and nothing else.
        const PSK: &str = "bmV3IHByZXNoYXJlZCBrZXksIG5vdCBpbiBhIGxvZyE=";
        let peer = web.row("wireguard-peer", "a", "name", "laptop");
        let (status, v) = web.change("wireguard-peer", "edit", "a", &peer, json!({"values": {"preshared-key": PSK, "persistent-keepalive": "25s"}}));
        assert_eq!(status, 200, "{name}: {v}");
        keep(&v);
        assert_eq!(s.menus.lock().unwrap()["interface/wireguard/peers"][1]["preshared-key"], PSK, "{name}");
        let (status, v) = web.change("wireguard-peer", "edit", "a", &v["row"], json!({"values": {"persistent-keepalive": ""}}));
        assert_eq!((status, &v["row"]["persistent-keepalive"]), (200, &json!("0s")), "{name}: {v}");
        keep(&v);
        let server = web.row("wireguard-peer", "a", "name", "server");
        let (status, v) = web.change("wireguard-peer", "disable", "a", &server, json!({"disabled": true}));
        assert_eq!((status, state()[0].as_str()), (200, "false"), "{name}: {v}");
        keep(&v);
        keep(&web.change("wireguard-peer", "remove", "a", &v["row"], json!({})).1);

        let log = std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap();
        assert!(log.contains("interface/wireguard/peers") && log.contains("(key not logged)"), "{name}");
        for key in [sim::SECRET_KEY, PSK] {
            assert!(!answers.contains(key) && !log.contains(key), "{name}: a key got out");
        }
    }
}

#[test]
fn an_offline_router_does_not_block_the_other() {
    let a = Sim::start(false, false);
    let web = Web::start("offline", &[("a", &a)]);
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let gone = json!({"name": "gone", "host": "127.0.0.1", "port": closed, "proto": "http", "client": "First", "user": "x", "password": "y"});
    let (status, gone) = web.api("POST", "devices", gone);
    assert_eq!(status, 200);
    let (status, v) = web.api("GET", "rows/address?device=all", Value::Null);
    assert_eq!(status, 200);
    assert_eq!(v["results"][0]["rows"].as_array().unwrap().len(), 4);
    assert_eq!((&v["results"][1]["device"], &v["results"][1]["kind"]), (&gone["id"], &json!("offline")));
}

#[test]
fn a_row_changed_elsewhere_is_not_overwritten() {
    let a = Sim::start(false, false);
    let web = Web::start("stale", &[("a", &a)]);
    let pool = web.rows("pool", "a")[0].clone();
    a.menus.lock().unwrap().get_mut("ip/pool").unwrap()[0]["ranges"] = "192.168.10.5-192.168.10.6".into();
    for (op, extra) in [("edit", json!({"values": {"ranges": "192.168.10.7-192.168.10.8"}})), ("remove", json!({}))] {
        let (status, v) = web.change("pool", op, "a", &pool, extra);
        assert_eq!((status, &v["kind"], &v["fields"]), (409, &json!("conflict"), &json!(["ranges"])));
        assert_eq!(v["current"]["ranges"], "192.168.10.5-192.168.10.6");
    }
    assert_eq!(web.rows("pool", "a")[0]["ranges"], "192.168.10.5-192.168.10.6");
}

#[test]
fn files_arrive_byte_for_byte() {
    // The second router writes bytes above 127 differently into JSON, see `raw_bytes`.
    let (a, b, c) = (Sim::start(false, false), Sim::start(true, true), Sim::open(false, false, Proto::ApiSsl));
    let web = Web::start("files", &[("a", &a), ("b", &b), ("c", &c)]);
    for (id, s) in [("a", &a), ("b", &b), ("c", &c)] {
        for name in ["daily.backup", "notes.txt"] {
            let row = web.row("file", id, "name", name);
            let path = format!("/api/download?device={id}&id={}", row[".id"].as_str().unwrap());
            let (status, bytes) = web.send("GET", &path, &web.own(), "");
            assert_eq!(status, 200);
            assert!(bytes == s.files.lock().unwrap()[name], "{name} of {id}");
        }
    }
    // The router reports another size than it delivers.
    let row = web.row("file", "a", "name", "daily.backup");
    let path = format!("/api/download?device=a&id={}", row[".id"].as_str().unwrap());
    a.files.lock().unwrap().get_mut("daily.backup").unwrap().pop();
    let (status, body) = web.send("GET", &path, &web.own(), "");
    assert_eq!(status, 502);
    assert!(String::from_utf8(body).unwrap().contains("did not arrive whole"));
}

#[test]
fn other_websites_are_refused() {
    let a = Sim::start(false, false);
    let web = Web::start("origin", &[("a", &a)]);
    let own = web.own();
    let cookie = format!("Cookie: {}\r\n", web.cookie.get().unwrap());
    let port = web.port;
    let get = |h: &str| web.send("GET", "/api/rows/pool", h, "").0;
    let from = |host: &str, origin: &str| get(&format!("Host: {host}\r\nOrigin: {origin}\r\nX-MT-Web: 1\r\n{cookie}"));
    assert_eq!(get(&own), 200);
    // The address on the LAN, a listed name and IPv6 work, each only with its own Origin.
    for host in [format!("127.0.0.1:{port}"), format!("192.168.88.5:{port}"), format!("Routers.example:{port}"), format!("localhost:{port}"), format!("[fd00::5]:{port}")] {
        assert_eq!(from(&host, &format!("https://{host}")), 200, "{host}");
        assert_eq!(from(&host, "https://evil.example"), 403);
        assert_eq!(from(&host, &format!("http://{host}")), 403);
        assert_eq!(from(&host, "null"), 403);
    }
    let before = a.requests.load(Ordering::SeqCst);
    for host in [format!("evil.example:{port}"), format!("192.168.88.5.evil.example:{port}"), "127.0.0.1".into(), "127.0.0.1:1".into(), String::new()] {
        assert_eq!(from(&host, &format!("https://{host}")), 403, "{host}");
        assert_eq!(web.send("GET", "/", &format!("Host: {host}\r\n"), "").0, 403);
    }
    assert_eq!(get(&format!("Host: 127.0.0.1:{port}\r\n{cookie}")), 403, "header is missing");
    assert_eq!(get(&format!("{own}Sec-Fetch-Site: cross-site\r\n")), 403);
    assert_eq!(a.requests.load(Ordering::SeqCst), before);
}

#[test]
fn unknown_and_changed_certificates_get_no_password() {
    certificates(Proto::Https);
    certificates(Proto::ApiSsl);
}

fn certificates(proto: Proto) {
    let (good, other) = (Sim::open(false, false, proto), Sim::open(false, false, proto));
    let web = Web::start(&format!("certificate-{}", proto.name()), &[]);
    let mut form = json!({"name": "r", "host": "127.0.0.1", "port": good.port, "proto": proto.name(), "client": "First", "user": sim::USER, "password": sim::PASSWORD});
    // New: refused, and the fingerprint is shown.
    let (status, v) = web.api("POST", "devices/test", form.clone());
    assert_eq!((status, &v["kind"], &v["fingerprint"]), (502, &json!("certificate"), &json!(good.fingerprint)));
    assert_eq!(good.requests.load(Ordering::SeqCst), 0);
    // Accepted: works.
    form["fingerprint"] = v["fingerprint"].clone();
    assert_eq!(web.api("POST", "devices/test", form.clone()).0, 200);
    // Another certificate in its place: refused before any request arrives.
    form["port"] = other.port.into();
    let (status, d) = web.api("POST", "devices", form);
    assert_eq!(status, 200);
    let (_, v) = web.api("GET", &format!("rows/pool?device={}", d["id"].as_str().unwrap()), Value::Null);
    assert_eq!((&v["results"][0]["kind"], &v["results"][0]["expected"]), (&json!("certificate"), &json!(good.fingerprint)));
    assert_eq!(other.requests.load(Ordering::SeqCst), 0);
}

#[test]
fn passwords_are_never_plain() {
    let a = Sim::start(false, false);
    let web = Web::start("secrets", &[("a", &a)]);
    let script = web.row("script", "a", "name", "hello");
    let source = ":global pw \"script-Secret\"";
    assert_eq!(web.change("script", "edit", "a", &script, json!({"values": {"source": source}})).0, 200);
    let mut seen = String::new();
    assert_eq!(web.check("a").0, 200);
    for path in ["info", "cards", "log", "rows/pool"] {
        seen += &web.api("GET", path, Value::Null).1.to_string();
    }
    // Renaming the device without typing the password keeps it, and does not return it.
    let form = json!({"name": "renamed", "host": "127.0.0.1", "port": a.port, "proto": "http", "client": "First", "user": sim::USER, "password": ""});
    let (status, v) = web.api("PUT", "devices/a", form);
    assert_eq!(status, 200);
    seen += &v.to_string();
    assert_eq!(web.rows("pool", "a").len(), 2);
    for f in std::fs::read_dir(&web.dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.is_file()) {
        seen += &String::from_utf8_lossy(&std::fs::read(f).unwrap());
    }
    assert!(seen.contains("renamed") && seen.contains("(script source not logged)"));
    use base64::{prelude::BASE64_STANDARD, Engine};
    for secret in [sim::PASSWORD.to_string(), BASE64_STANDARD.encode(sim::PASSWORD), LOGIN_PASSWORD.into(), "script-Secret".into()] {
        assert!(!seen.contains(&secret));
    }
    // A restart can read the saved password again.
    let store = Store::open(&web.dir).unwrap();
    assert_eq!(store.data.devices[0].password, sim::PASSWORD);
}

// ---- login and sessions ----

#[test]
fn nothing_works_without_a_login() {
    let a = Sim::start(false, false);
    let web = Web::with("no-session", &[("a", &a)], Limits::default());
    let calls = [
        ("GET", "session"), ("GET", "info"), ("GET", "cards"), ("POST", "check"), ("GET", "log"), ("GET", "traffic"), ("GET", "rows/pool"), ("GET", "download?device=a&id=*1"), ("GET", "passphrase?device=a&id=wifi*1"), ("GET", "basic"), ("POST", "basic"), ("POST", "backup"), ("GET", "backups"), ("GET", "backups/b1"), ("POST", "passphrase"),
        ("GET", "updates"), ("POST", "updates/check"), ("PUT", "hub"), ("POST", "plan"), ("POST", "queue"), ("POST", "queue/stop"),
        ("POST", "rows/pool/add"), ("POST", "devices"), ("POST", "devices/test"), ("PUT", "devices/a"), ("DELETE", "devices/a"), ("POST", "devices/a/secure"),
        ("GET", "users"), ("POST", "users/add"), ("POST", "users/change"), ("POST", "users/remove"), ("GET", "about"), ("POST", "about/check"), ("POST", "about/update"), ("GET", "site"), ("POST", "site"), ("POST", "site/order"),
        ("PUT", "clients/c1"), ("DELETE", "clients/c1"), ("POST", "logout"), ("GET", "unknown"),
    ];
    for (method, path) in calls {
        for cookie in ["", "Cookie: __Host-mt-web=\r\n", "Cookie: __Host-mt-web=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\r\n"] {
            let (status, body) = web.send(method, &format!("/api/{path}"), &format!("{}{cookie}", web.own()), "");
            let v: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!((status, &v["kind"]), (401, &json!("login")), "{method} {path}");
        }
    }
    assert_eq!(a.requests.load(Ordering::SeqCst), 0);
    // The page itself has to load, and it has no data.
    assert_eq!(web.send("GET", "/", &web.own(), "").0, 200);
    // A large body is refused before login.
    assert_eq!(web.send("POST", "/api/login", &web.own(), &"x".repeat(9000)).0, 413);

    web.log_in();
    assert_eq!(web.api("GET", "info", Value::Null).0, 200);
    assert_eq!(web.api("POST", "logout", Value::Null).0, 200);
    assert_eq!(web.api("GET", "info", Value::Null).0, 401);
}

#[test]
fn sessions_end() {
    let limits = |idle, longest| Limits { idle: Duration::from_millis(idle), longest: Duration::from_millis(longest), ..Limits::default() };
    let by_user = |web: &Web| web.send("GET", "/api/session", &format!("{}X-MT-User: 1\r\n", web.own()), "").0;
    let automatic = |web: &Web| web.api("GET", "session", Value::Null).0;
    let wait = |ms| std::thread::sleep(Duration::from_millis(ms));

    // Automatic refresh does not keep the session alive, a user action does.
    let web = Web::with("idle", &[], limits(1500, 60_000));
    web.log_in();
    wait(800);
    assert_eq!(by_user(&web), 200);
    wait(900);
    assert_eq!(automatic(&web), 200, "kept alive by the user");
    wait(800);
    assert_eq!(automatic(&web), 401, "not kept alive by the refresh");
    // The longest time ends it in any case.
    let web = Web::with("longest", &[], limits(60_000, 1200));
    web.log_in();
    assert_eq!(by_user(&web), 200);
    wait(700);
    assert_eq!(by_user(&web), 200);
    wait(700);
    assert_eq!(by_user(&web), 401);
    // A new login set in the terminal ends all sessions.
    let web = Web::start("new-login", &[]);
    assert_eq!(automatic(&web), 200);
    auth::set_login(&web.dir, LOGIN, "another-Password-1").unwrap();
    assert_eq!(automatic(&web), 401);
    assert_eq!(web.try_login(LOGIN_PASSWORD).0, 401);
    assert_eq!(web.try_login("another-Password-1").0, 200);
}

#[test]
fn wrong_passwords_lock_one_address() {
    let web = Web::with("lockout", &[], Limits { lock: Duration::from_secs(3), ..Limits::default() });
    assert_eq!(auth::TRIES, 8);
    for _ in 0..auth::TRIES {
        assert_eq!(web.try_login("wrong-password").0, 401);
    }
    let (status, _, v) = web.try_login(LOGIN_PASSWORD);
    assert_eq!((status, &v["kind"]), (429, &json!("locked")), "the right password is refused too");
    // Another address is not locked. Addresses cannot be chosen over a local socket, so the app is called directly.
    let from = |peer: &str, password: &str| {
        let headers = vec![("host".to_string(), format!("127.0.0.1:{}", web.port)), ("x-mt-web".into(), "1".into())];
        let body = json!({"user": LOGIN, "password": password}).to_string().into_bytes();
        let req = Request { method: "POST".into(), path: "/api/login".into(), query: vec![], headers, body };
        web.app.handle(req, peer.parse::<IpAddr>().unwrap()).status
    };
    assert_eq!(from("127.0.0.1", LOGIN_PASSWORD), 429);
    assert_eq!(from("192.0.2.7", LOGIN_PASSWORD), 200);
    // Many tries at the same moment do not get more than eight.
    let answers: Vec<u16> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..11).map(|_| s.spawn(|| from("192.0.2.9", "wrong-password"))).collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    assert_eq!(answers.iter().filter(|s| **s == 401).count(), auth::TRIES, "{answers:?}");
    std::thread::sleep(Duration::from_millis(3100));
    assert_eq!(web.try_login(LOGIN_PASSWORD).0, 200, "works again after the wait");
    let log = std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap();
    assert!(log.contains("wrong username or password") && log.contains("too many wrong passwords") && !log.contains("wrong-password"));
}

#[test]
fn strangers_cannot_push_entries_out_of_the_log() {
    let web = Web::start("flood", &[]);
    let from = |peer: &str| {
        let headers = vec![("host".to_string(), format!("127.0.0.1:{}", web.port)), ("x-mt-web".into(), "1".into())];
        let body = json!({"user": LOGIN, "password": "wrong-password"}).to_string().into_bytes();
        let req = Request { method: "POST".into(), path: "/api/login".into(), query: vec![], headers, body };
        web.app.handle(req, peer.parse::<IpAddr>().unwrap()).status
    };
    web.app.add_client(Customer { id: "c9".into(), name: "Bakery".into() }).unwrap();
    assert_eq!(web.api("DELETE", "clients/c9", Value::Null).0, 200);
    // One address: eight wrong passwords, then 1,500 refused tries make four lines.
    (0..auth::TRIES + 1500).for_each(|_| assert!(from("192.0.2.50") >= 401));
    let found = web.api("GET", "log?q=192.0.2.50", Value::Null).1;
    assert_eq!(found["count"], auth::TRIES + 4, "{found}");
    assert!(found["lines"][0]["result"].as_str().unwrap().contains("1000 refused tries"), "{found}");

    // Many addresses: the failed logins give way, the real entries stay.
    let log = mt_web::log::Log::open(&web.dir);
    (0..5000).for_each(|n| log.add(json!({"action": "login", "from": format!("stranger {n}"), "result": "wrong username or password"})));
    assert_eq!(log.find("removed Bakery", false, &|_| true)["count"], 1);
    assert_eq!(log.find("stranger 4999", false, &|_| true)["count"], 1, "the newest failed logins are still shown");
    // A log full of real entries keeps the newest ones and some failed logins.
    (0..3000).for_each(|n| log.add(json!({"action": format!("work {n}"), "result": "ok"})));
    let last = log.last(1000, &|_| true)["lines"].as_array().unwrap().clone();
    assert!(last.len() > 300 && last.len() <= 1000 && last[0]["time"].as_str() <= last[last.len() - 1]["time"].as_str(), "more than the page shows, oldest first");
    assert_eq!(log.last(5, &|v| v["action"] != "login")["lines"].as_array().unwrap().len(), 5);
    let left = log.find("", false, &|_| true)["count"].as_u64().unwrap();
    assert!(left <= 1000 && log.find("work 2999", false, &|_| true)["count"] == 1 && log.find("Bakery", false, &|_| true)["count"] == 0, "{left}");
}

#[test]
fn weak_logins_are_refused() {
    let dir = folder("weak");
    assert!(auth::set_login(&dir, "me", "short").is_err());
    assert!(auth::set_login(&dir, "", "long-enough-password").is_err());
    assert!(!auth::has_login(&dir).unwrap());
    auth::set_login(&dir, "me", "long-enough-password").unwrap();
    let saved = std::fs::read_to_string(dir.join("auth.json")).unwrap();
    assert!(saved.contains("$argon2id$v=19$m=19456,t=2,p=1$") && !saved.contains("long-enough-password"));
    std::fs::write(dir.join("auth.json"), "{").unwrap();
    assert!(auth::has_login(&dir).is_err(), "a damaged login is not the same as none");
}

/// Starts the real program.
#[test]
fn without_a_login_only_this_computer_is_served() {
    let dir = folder("program");
    std::fs::create_dir_all(&dir).unwrap();
    let free = || TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let program = |port: u16| {
        let config = dir.join("mt-web.conf");
        let data = dir.join("data");
        std::fs::write(&config, format!("MT_WEB_PORT={port}\nMT_WEB_DATA={}\n", data.display())).unwrap();
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_mt-web"));
        c.arg("--config").arg(config).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped());
        c
    };
    let first_lines = |child: &mut std::process::Child, until: &str| {
        let mut out = std::io::BufReader::new(child.stdout.take().unwrap());
        let mut text = String::new();
        while !text.contains(until) {
            assert!(std::io::BufRead::read_line(&mut out, &mut text).unwrap() > 0, "{text}");
        }
        text
    };
    let mut child = program(free()).spawn().unwrap();
    let text = first_lines(&mut child, "Ctrl+C");
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(text.contains("https://127.0.0.1:") && text.contains("No login has been set"), "{text}");

    let mut child = program(1).args(["set-login", "--stdin"]).spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"me\nlong-enough-password\n").unwrap();
    assert!(child.wait().unwrap().success());
    assert!(auth::has_login(&dir.join("data")).unwrap());
    // The listen address with a login is not tried here: it would open a port to the network.
    assert!(Config::default().listen.is_unspecified());
}

#[test]
fn defaults_follow_the_answers_of_2026_12_17() {
    let l = Limits::default();
    let min = |m: u64| Duration::from_secs(60 * m);
    assert_eq!((l.idle, l.longest, l.lock), (min(30), min(120), min(5)));
    assert_eq!((l.check_often, l.check_seldom, l.check_offline), (Duration::from_secs(10), min(5), min(1)));
    assert!(l.api_keep > l.check_seldom, "one API login lasts while nobody looks at the page");
    let c = Config::parse("MT_WEB_MAX_HOURS=2\nMT_WEB_IDLE_MINUTES=30\n").unwrap();
    assert_eq!((c.limits.longest, c.limits.idle), (min(120), min(30)));
}

#[test]
fn settings_file() {
    let c = Config::parse("# comment\nMT_WEB_PORT = 9000\nMT_WEB_HOSTS=Routers.example, two\nMT_WEB_IDLE_MINUTES=5\n").unwrap();
    assert_eq!((c.port, c.hosts, c.limits.idle.as_secs()), (9000, vec!["routers.example".to_string(), "two".into()], 300));
    for bad in ["MT_WEB_PORT=0", "MT_WEB_PORTS=1", "nonsense", "MT_WEB_CERT=/x.pem", "MT_WEB_LISTEN=lan"] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
}

// ---- the page's own HTTPS ----

#[test]
fn own_certificate_and_plain_http() {
    let web = Web::start("https", &[]);
    let mut s = TcpStream::connect(("127.0.0.1", web.port)).unwrap();
    s.write_all(format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", web.port).as_bytes()).unwrap();
    let mut text = String::new();
    s.read_to_string(&mut text).unwrap();
    assert!(text.contains("only available over https://") && !text.contains("<html"), "{text}");

    // The same certificate after a restart, another one only after `new-cert`.
    let mut config = Config { data: web.dir.clone(), ..Config::default() };
    let first = tls::load(&config).unwrap().1;
    assert_eq!(tls::load(&config).unwrap().1, first);
    tls::new_cert(&config).unwrap();
    assert_ne!(tls::load(&config).unwrap().1, first);

    // An own certificate is used, and a wrong path is an error instead of falling back.
    let own = rcgen::generate_simple_self_signed(vec!["routers.example".into()]).unwrap();
    let (cert, key) = (web.dir.join("own.pem"), web.dir.join("own.key"));
    std::fs::write(&cert, own.cert.pem()).unwrap();
    std::fs::write(&key, own.key_pair.serialize_pem()).unwrap();
    config.cert = Some((cert.clone(), key));
    assert_eq!(tls::load(&config).unwrap().1, fingerprint(own.cert.der()));
    config.cert = Some((cert, web.dir.join("missing.key")));
    assert!(tls::load(&config).err().unwrap().contains("missing.key"));
}

// ---- saved data ----

#[test]
fn the_key_protects_saved_passwords() {
    let a = Sim::start(false, false);
    let web = Web::start("key", &[("a", &a), ("b", &a)]);
    let (list, key) = (web.dir.join("devices.json"), web.dir.join("secret.key"));
    let (good_list, good_key) = (std::fs::read_to_string(&list).unwrap(), std::fs::read_to_string(&key).unwrap());
    let error = || Store::open(&web.dir).err().expect("refused");

    std::fs::remove_file(&key).unwrap();
    assert!(error().contains("is missing"));
    assert!(!key.exists(), "no new key replaces a lost one");
    let other = folder("key-other");
    Store::open(&other).unwrap();
    std::fs::copy(other.join("secret.key"), &key).unwrap();
    assert!(error().contains("cannot be decrypted"));
    std::fs::write(&key, &good_key).unwrap();
    assert_eq!(Store::open(&web.dir).unwrap().data.devices[1].password, sim::PASSWORD);

    // The same password looks different in each entry, and entries cannot be swapped.
    let mut v: Value = serde_json::from_str(&good_list).unwrap();
    let (x, y) = (v["devices"][0]["password"].clone(), v["devices"][1]["password"].clone());
    assert_ne!(x, y);
    v["devices"][0]["password"] = y;
    v["devices"][1]["password"] = x;
    std::fs::write(&list, v.to_string()).unwrap();
    assert!(error().contains("cannot be decrypted"));

    // A list of the older program is refused and left alone.
    std::fs::write(&list, "[]").unwrap();
    assert!(error().contains("older Windows version"));
    assert_eq!(std::fs::read_to_string(&list).unwrap(), "[]");

    #[cfg(unix)]
    for (f, mode) in [(web.dir.clone(), 0o700), (key, 0o600), (web.dir.join("auth.json"), 0o600), (web.dir.join("tls/key.pem"), 0o600), (web.dir.join("log.jsonl"), 0o600)] {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, mode, "{}", f.display());
    }
}

#[test]
fn clients_and_devices() {
    let web = Web::start("clients", &[]);
    let form = |name: &str, client: &str| json!({"name": name, "client": client, "location": "Attic", "label": "Public IP",
        "host": "127.0.0.1", "port": 1, "proto": "http", "user": "x", "password": "y"});
    let (_, one) = web.api("POST", "devices", form("one", "Bakery"));
    let (_, two) = web.api("POST", "devices", form("two", " bakery "));
    assert_eq!((&one["client"], &one["location"], &one["label"]), (&two["client"], &json!("Attic"), &json!("Public IP")), "same client");
    assert_eq!(web.api("POST", "devices", form("three", "")).0, 400);
    let mut wrong = form("four", "Bakery");
    wrong["proto"] = "ftp".into();
    assert_eq!(web.api("POST", "devices", wrong).0, 400);
    // A saved password is never sent to another address.
    let mut moved = form("one", "Bakery");
    moved["host"] = "localhost".into();
    moved["password"] = "".into();
    moved["id"] = one["id"].clone();
    assert_eq!(web.api("POST", "devices/test", moved).0, 400);

    let (_, first) = web.api("POST", "devices", form("four", "First"));
    let id = one["client"].as_str().unwrap();
    assert_eq!(web.api("PUT", &format!("clients/{id}"), json!({"name": "first"})).0, 400, "name is taken");
    assert_eq!(web.api("PUT", &format!("clients/{id}"), json!({"name": "Mill"})).0, 200);
    let (_, info) = web.api("GET", "info", Value::Null);
    assert_eq!((&info["clients"][0]["name"], info["devices"].as_array().unwrap().len()), (&json!("Mill"), 3));
    assert_eq!(web.api("DELETE", &format!("clients/{id}"), Value::Null).0, 200);
    let data = Store::open(&web.dir).unwrap().data;
    assert_eq!((data.clients.len(), data.devices.len()), (1, 1));
    assert_eq!(web.api("DELETE", &format!("clients/{}", first["client"].as_str().unwrap()), Value::Null).0, 200);

    // A client goes with its last device, whether that is removed or moved to another client.
    let names = || web.api("GET", "info", Value::Null).1["clients"].as_array().unwrap().iter().map(|c| c["name"].clone()).collect::<Vec<_>>();
    let (_, a) = web.api("POST", "devices", form("a", "Farm"));
    web.api("POST", "devices", form("b", "Farm"));
    let path = format!("devices/{}", a["id"].as_str().unwrap());
    assert_eq!(web.api("PUT", &path, form("a", "Shop")).0, 200);
    assert_eq!(names(), ["Farm", "Shop"]);
    assert_eq!(web.api("PUT", &path, form("a", "Farm")).0, 200);
    assert_eq!(names(), ["Farm"], "moved away");
    let ids: Vec<Value> = web.api("GET", "info", Value::Null).1["devices"].as_array().unwrap().iter().map(|d| d["id"].clone()).collect();
    for id in ids {
        assert_eq!(web.api("DELETE", &format!("devices/{}", id.as_str().unwrap()), Value::Null).0, 200);
    }
    assert!(names().is_empty(), "removed");
}

/// Version 0.13.0: what older versions left in the file goes when it is read.
#[test]
fn leftovers_of_older_versions_are_tidied_up() {
    let web = Web::start("tidy", &[]);
    web.api("POST", "devices", json!({"name": "one", "client": "Kept", "host": "127.0.0.1", "port": 1, "proto": "http", "user": "x", "password": "y"}));
    let file = web.dir.join("devices.json");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    v["clients"].as_array_mut().unwrap().push(json!({"id": "c9", "name": "Deleted long ago"}));
    v["basic-password"] = "old".into();
    v["basic"]["user"] = "helper".into();
    std::fs::write(&file, v.to_string()).unwrap();
    let data = Store::open(&web.dir).unwrap().data;
    assert_eq!((data.clients.len(), data.clients[0].name.as_str(), data.devices.len()), (1, "Kept", 1));
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(!saved.contains("Deleted long ago") && !saved.contains("basic-password") && !saved.contains("helper"));
}

/// Version 0.5.2: the connection label "Public IP" became "Public IP or Cloud address".
/// A list saved by an older version is changed once, at start; a label typed later is kept.
#[test]
fn public_ip_label_is_renamed_once() {
    let web = Web::start("public-ip", &[]);
    let form = |name: &str, label: &str| json!({"name": name, "client": "First", "location": "Attic", "label": label,
        "host": "127.0.0.1", "port": 1, "proto": "http", "user": "x", "password": "y"});
    for (name, label) in [("one", "Public IP"), ("two", " public ip "), ("three", "Public IP 2"), ("four", "WireGuard")] {
        assert_eq!(web.api("POST", "devices", form(name, label)).0, 200);
    }
    let list = web.dir.join("devices.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&list).unwrap()).unwrap();
    assert_eq!((&saved["public-ip-renamed"], &saved["version"]), (&json!(true), &json!(2)), "every save writes the marker");
    // As written by version 0.5.1, which had no marker.
    saved.as_object_mut().unwrap().remove("public-ip-renamed");
    std::fs::write(&list, saved.to_string()).unwrap();

    let labels = |w: &Web| -> Vec<String> {
        let info = w.api("GET", "info", Value::Null).1;
        info["devices"].as_array().unwrap().iter().map(|d| d["label"].as_str().unwrap().to_string()).collect()
    };
    let web = web.restarted(Limits::default());
    web.log_in();
    assert_eq!(labels(&web), ["Public IP or Cloud address", "Public IP or Cloud address", "Public IP 2", "WireGuard"]);
    let saved: Value = serde_json::from_slice(&std::fs::read(&list).unwrap()).unwrap();
    assert_eq!(saved["public-ip-renamed"], true, "saved at once");
    assert_eq!(saved["devices"][0]["label"], "Public IP or Cloud address", "the file equals the page");
    assert_eq!(Store::open(&web.dir).unwrap().data.devices[1].password, "y", "passwords survive the conversion");

    // "Public IP" typed on purpose after the conversion stays.
    let id = saved["devices"][0]["id"].as_str().unwrap().to_string();
    let mut edit = form("one", "Public IP");
    edit["id"] = id.clone().into();
    edit["password"] = "".into();
    let (status, v) = web.api("PUT", &format!("devices/{id}"), edit);
    assert_eq!(status, 200, "{v}");
    let again = web.restarted(Limits::default());
    again.log_in();
    assert_eq!(labels(&again)[0], "Public IP");
}

// ---- binary API and version 6 ----

#[test]
fn version_6_needs_the_api() {
    for proto in [Proto::Https, Proto::Http] {
        let old = Sim::open(false, true, proto);
        let web = Web::start(&format!("rest-on-6-{}", proto.name()), &[("a", &old)]);
        let (_, r) = web.check("a");
        assert!(r["error"].as_str().unwrap().contains("no REST API") && r["hint"].as_str().unwrap().contains("API-SSL"), "{r}");
    }
}

#[test]
fn api_logins() {
    let a = Sim::open(false, true, Proto::Api);
    let web = Web::start("api-logins", &[("a", &a)]);
    // Many requests share one connection, so the router's log is not filled with logins.
    for _ in 0..5 {
        web.rows("pool", "a");
    }
    assert_eq!(a.logins.load(Ordering::SeqCst), 1);
    // Before 6.43 the router sends a challenge.
    let old = Sim::open(false, true, Proto::Api);
    old.old_login.store(true, Ordering::SeqCst);
    let form = |password: &str, port: u16| json!({"host": "127.0.0.1", "port": port, "proto": "api", "user": sim::USER, "password": password});
    assert_eq!(web.api("POST", "devices/test", form(sim::PASSWORD, old.port)).0, 200);
    for port in [a.port, old.port] {
        let (status, v) = web.api("POST", "devices/test", form("wrong", port));
        assert_eq!((status, &v["status"]), (502, &json!(401)));
        assert!(v["error"].as_str().unwrap().contains("Wrong username or password"), "{v}");
    }
}

#[test]
fn a_late_answer_is_unknown_and_never_mixed_up() {
    for proto in [Proto::Http, Proto::Api] {
        let a = Sim::open(false, false, proto);
        let limits = Limits { answer: Duration::from_millis(700), ..Limits::default() };
        let web = Web::with(&format!("late-{}", proto.name()), &[("a", &a)], limits);
        web.log_in();
        let pool = web.rows("pool", "a")[0].clone();
        let part = if proto == Proto::Http { "PATCH /rest/ip/pool/" } else { "ip/pool/set" };
        *a.late.lock().unwrap() = Some((part.into(), Duration::from_millis(1500)));
        let (status, v) = web.change("pool", "edit", "a", &pool, json!({"values": {"ranges": "192.168.10.7-192.168.10.8"}}));
        assert_eq!((status, &v["kind"]), (502, &json!("unknown")), "{v}");
        assert_eq!(web.rows("pool", "a")[0]["ranges"], "192.168.10.7-192.168.10.8", "it was applied");
        std::thread::sleep(Duration::from_millis(1000));
        // The late answer must not be taken for one of these.
        assert!(web.rows("dns", "a")[0]["servers"].is_string());
        assert_eq!(web.rows("address", "a").len(), 4);
    }
}

#[test]
fn version_6_hands_over_small_files_only() {
    let a = Sim::open(false, true, Proto::Api);
    let web = Web::start("files-6", &[("a", &a)]);
    let get = |name: &str| {
        let row = web.row("file", "a", "name", name);
        web.send("GET", &format!("/api/download?device=a&id={}", row[".id"].as_str().unwrap()), &web.own(), "")
    };
    assert_eq!(get("notes.txt"), (200, a.files.lock().unwrap()["notes.txt"].clone()));
    let (status, body) = get("daily.backup");
    assert_eq!(status, 400);
    assert!(String::from_utf8(body).unwrap().contains("Copy this file with WinBox"));
}

#[test]
fn missing_features_and_missing_permission_are_different() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("missing-{name}"), &[("a", &s)]);
        s.menus.lock().unwrap().remove("tool/netwatch");
        s.forbidden.lock().unwrap().push("ip/pool".into());
        let answer = |t: &str| web.api("GET", &format!("rows/{t}?device=a"), Value::Null).1["results"][0].clone();
        assert_eq!(answer("netwatch")["kind"], "unsupported", "{name}");
        let refused = answer("pool");
        assert_eq!(refused["kind"], "router", "{name}");
        assert!(refused["hint"].as_str().unwrap().contains("lacks a policy"), "{name}: {refused}");
    }
    // A single field that only version 7 has.
    let old = Sim::open(false, true, Proto::Api);
    let web = Web::start("missing-field", &[("a", &old)]);
    let (status, v) = web.api("POST", "rows/netwatch/add", json!({"device": "a", "values": {"host": "10.0.0.1", "type": "icmp"}}));
    assert_eq!((status, &v["error"]), (400, &json!("Check type is not available on RouterOS 6")));
    assert_eq!(web.api("GET", "rows/netwatch", Value::Null).1["results"][0]["v6"], true);
}

// ---- cards and log ----

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("timeout: {what}");
}

#[test]
fn cards_never_wait_for_a_router() {
    // One router accepts the connection and then says nothing.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let a = Sim::start(false, false);
    let limits = Limits { check_often: Duration::from_millis(300), answer: Duration::from_secs(3), ..Limits::default() };
    let web = Web::with("cards", &[("a", &a), ("b", &a)], limits);
    web.app.add_device(Device { port: silent.local_addr().unwrap().port(), ..device("silent", &a) }).unwrap();
    web.log_in();
    assert_eq!(web.card(0)["checked"], Value::Null, "nobody knows yet");
    App::watch(&web.app);
    wait_for("the good ones", || web.card(0)["seen"].is_u64() && web.card(1)["seen"].is_u64());
    let start = std::time::Instant::now();
    let card = web.card(2);
    assert!(start.elapsed() < Duration::from_secs(1), "answers at once");
    assert_eq!((&card["checked"], &card["busy"]), (&Value::Null, &json!(true)), "still being asked");
    wait_for("the silent one", || web.card(2)["error"]["kind"] == "offline");
    assert_eq!(web.card(2)["seen"], Value::Null);
    // The background keeps asking the others.
    let n = a.requests.load(Ordering::SeqCst);
    wait_for("another round", || a.requests.load(Ordering::SeqCst) > n + 8);
}

/// Answer 6: no answer at all means a new try every `check_offline`, page open or not.
/// A refused login waits `check_seldom`, so the router's log is not filled with failed logins.
#[test]
fn offline_routers_are_retried_and_refusals_wait() {
    // This "router" accepts and closes at once, and counts the tries.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = silent.local_addr().unwrap().port();
    let tries = Arc::new(AtomicUsize::new(0));
    let counted = tries.clone();
    std::thread::spawn(move || {
        for conn in silent.incoming() {
            counted.fetch_add(1, Ordering::SeqCst);
            drop(conn);
        }
    });
    let b = Sim::start(false, false);
    let ms = Duration::from_millis;
    let limits = Limits { check_often: ms(50), check_offline: ms(500), check_seldom: Duration::from_secs(60), ..Limits::default() };
    let web = Web::with("offline-retry", &[], limits);
    web.app.add_device(Device { port, ..device("gone", &b) }).unwrap();
    web.app.add_device(Device { password: "not-the-password".into(), ..device("refuses", &b) }).unwrap();
    web.log_in();
    App::watch(&web.app);
    // Page closed: nobody asks for cards.
    wait_for("the first tries", || tries.load(Ordering::SeqCst) >= 1 && b.requests.load(Ordering::SeqCst) >= 1);
    std::thread::sleep(ms(1300));
    let closed = tries.load(Ordering::SeqCst);
    assert!((3..=4).contains(&closed), "about every 500 ms with the page closed: {closed}");
    // Page open: cards are asked for often, the offline router still only every `check_offline`.
    let start = tries.load(Ordering::SeqCst);
    for _ in 0..13 {
        web.card(0);
        std::thread::sleep(ms(100));
    }
    let open = tries.load(Ordering::SeqCst) - start;
    assert!((2..=4).contains(&open), "about every 500 ms with the page open: {open}");
    let cards = web.api("GET", "cards", Value::Null).1;
    assert_eq!(cards["cards"][0]["error"]["kind"], "offline", "{cards}");
    assert_ne!(cards["cards"][1]["error"]["kind"], "offline", "{cards}");
    assert_eq!(b.requests.load(Ordering::SeqCst), 1, "the refusing router was asked once only");
}

/// Answer 7: with the page closed, background checks over the API reuse one login.
#[test]
fn api_connections_stay_open() {
    let a = Sim::open(false, true, Proto::Api);
    let limits = Limits { check_seldom: Duration::from_millis(200), ..Limits::default() };
    let web = Web::with("api-keep", &[("a", &a)], limits);
    App::watch(&web.app);
    // The first round may log in twice, because the daily update check runs beside the normal check.
    wait_for("the first checks", || a.logins.load(Ordering::SeqCst) >= 1 && a.requests.load(Ordering::SeqCst) >= 8);
    std::thread::sleep(Duration::from_millis(300));
    let (logins, requests) = (a.logins.load(Ordering::SeqCst), a.requests.load(Ordering::SeqCst));
    assert!(logins <= 2, "{logins}");
    wait_for("several more background checks", || a.requests.load(Ordering::SeqCst) >= requests + 20);
    assert_eq!(a.logins.load(Ordering::SeqCst), logins, "no new login for later checks");
}

#[test]
fn cards_show_cloud_address_and_public_ip() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("cloud-{name}"), &[("a", &s)]);
        let set = |fields: Value| {
            let mut m = s.menus.lock().unwrap();
            let cloud = m.get_mut("ip/cloud").unwrap();
            for (k, v) in fields.as_object().unwrap() {
                cloud[k] = v.clone();
            }
        };
        // DDNS on: REST of version 7 says `true`, the API and version 6 say `yes`.
        let on = if name.starts_with("v7-http") { "true" } else { "yes" };
        set(json!({"ddns-enabled": on, "dns-name": "demo1234.sn.mynetname.net", "public-address": "203.0.113.7"}));
        let (status, v) = web.check("a");
        assert_eq!(status, 200, "{name}: {v}");
        assert_eq!(v["cloud"], json!({"name": "demo1234.sn.mynetname.net", "ip": "203.0.113.7", "ddns": true}), "{name}");
        assert_eq!(web.card(0)["last"]["cloud"]["ip"], "203.0.113.7", "{name}: the card keeps it");
        // DDNS off (`auto` from 7.17 on is off too): no name, no address.
        s.menus.lock().unwrap().insert("ip/cloud".into(), json!({"ddns-enabled": if s.v6 { "no" } else { "auto" }}));
        let (status, v) = web.check("a");
        assert_eq!((status, &v["cloud"]), (200, &json!({"name": "", "ip": "", "ddns": false})), "{name}: {v}");
        // A router without the menu is still online; the card only has no Cloud lines.
        s.menus.lock().unwrap().remove("ip/cloud");
        let (status, v) = web.check("a");
        assert_eq!((status, &v["cloud"]), (200, &Value::Null), "{name}: {v}");
        assert_eq!((&web.card(0)["error"], &web.card(0)["last"]["cloud"]), (&Value::Null, &Value::Null), "{name}");
    }
}

#[test]
fn an_offline_router_keeps_its_card() {
    let a = Sim::start(false, false);
    let web = Web::start("last-seen", &[("a", &a)]);
    assert_eq!(web.check("a").0, 200);
    let seen = web.card(0)["seen"].as_u64().unwrap();
    // It goes away: the port is closed now.
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    a.off.store(true, Ordering::SeqCst);
    let (status, v) = web.check("a");
    assert_eq!((status, &v["kind"]), (502, &json!("offline")), "{v}");
    let card = web.card(0);
    assert_eq!((&card["error"]["kind"], card["seen"].as_u64().unwrap() >= seen, &card["last"]["model"]), (&json!("offline"), true, &json!("RB5009UG+S+")));
    // The log has the moment once, and the state survives a restart.
    web.check("a");
    let (_, log) = web.api("GET", "log?q=does+not+answer", Value::Null);
    assert_eq!(log["count"], 1, "{log}");
    let again = Status::open(&web.dir, &Limits::default()).cards(&["a".into()]);
    let again = &again["cards"][0];
    assert_eq!((&again["seen"], &again["last"]["model"], &again["checked"]), (&card["seen"], &json!("RB5009UG+S+"), &Value::Null));
    a.off.store(false, Ordering::SeqCst);
    assert_eq!(web.check("a").0, 200);
    assert_eq!(web.card(0)["error"], Value::Null);
    assert_eq!(web.api("GET", "log?q=answers+again", Value::Null).1["count"], 1);
    // Another address is another router, so nothing old is shown for it.
    let form = json!({"name": "a", "host": "localhost", "port": closed, "proto": "http", "client": "First", "user": "x", "password": "y"});
    assert_eq!(web.api("PUT", "devices/a", form).0, 200);
    assert_eq!((&web.card(0)["seen"], &web.card(0)["last"]), (&Value::Null, &Value::Null));
}

#[test]
fn the_log_can_be_searched() {
    let a = Sim::start(false, false);
    let web = Web::start("log", &[("a", &a)]);
    let pool = web.rows("pool", "a")[0].clone();
    assert_eq!(web.change("pool", "edit", "a", &pool, json!({"values": {"ranges": "192.168.10.7-192.168.10.8"}})).0, 200);
    assert_eq!(web.change("pool", "edit", "a", &web.rows("pool", "a")[0], json!({"values": {"ranges": "nonsense"}})).0, 502);
    let find = |q: &str| web.api("GET", &format!("log?{q}"), Value::Null).1;
    assert_eq!(find("q=lan-pool")["count"], 2);
    let one = find("q=LAN-pool+192.168.10.7-192.168.10.8+first");
    assert_eq!((&one["count"], &one["lines"][0]["new"]["ranges"]), (&json!(2), &json!("nonsense")), "newest first: {one}");
    assert_eq!(find("q=lan-pool&problems=1")["count"], 1);
    assert_eq!(find("q=no-such-thing")["count"], 0);
    assert_eq!(find("q=client")["count"], 0, "names of fields are not found");
}

// ---- turning on encryption ----

#[test]
fn encryption_can_be_turned_on() {
    for (v6, from, to) in [(false, Proto::Http, "https"), (false, Proto::Api, "api-ssl"), (true, Proto::Api, "api-ssl")] {
        let name = format!("secure-{v6}-{}", from.name());
        let a = Sim::open(false, v6, from);
        let web = Web::start(&name, &[("a", &a)]);
        let (status, v) = web.api("POST", "devices/a/secure", Value::Null);
        assert_eq!((status, &v["device"]["proto"]), (200, &json!(to)), "{name}: {v}");
        assert!(v["notes"][0].as_str().unwrap().contains("limited to 192.168.10.0/24"), "the limit of WinBox is copied: {v}");
        assert_eq!(web.rows("pool", "a").len(), 2, "{name}: works over the new connection");
        // The new protocol, its port and the fingerprint are saved.
        let d = Store::open(&web.dir).unwrap().data.devices[0].clone();
        assert_eq!((d.proto.name(), d.fingerprint.is_some(), d.port != a.port), (to, true, true));
        {
            let menus = a.menus.lock().unwrap();
            let www = mt_web::secure::service(&menus["ip/service"], "www").unwrap();
            assert_eq!(www["disabled"], "true", "{name}");
            // Plain API is turned off too, once the encrypted one works.
            let api = mt_web::secure::service(&menus["ip/service"], "api").unwrap();
            assert_eq!(api["disabled"], "true", "{name}");
            assert_eq!(menus["certificate"].as_array().unwrap().len(), 2);
        }
        assert_eq!(web.api("POST", "devices/a/secure", Value::Null).0, 400, "already encrypted");
        assert_eq!(web.api("GET", "log?q=enabled+limited", Value::Null).1["count"], 1);
    }
}

#[test]
fn encryption_is_not_used_when_something_is_wrong() {
    // The router lists one certificate, but another one answers on the new port.
    let a = Sim::start(false, false);
    let web = Web::start("secure-wrong", &[("a", &a)]);
    let wrong = "ab".repeat(32);
    a.menus.lock().unwrap().insert("certificate".into(), json!([
        {".id": "*A1", "name": "mt-overseer-ca", "fingerprint": wrong}, {".id": "*A2", "name": "mt-overseer-https", "fingerprint": wrong}]));
    // Without the certificate's key the router refuses the service.
    let (status, v) = web.api("POST", "devices/a/secure", Value::Null);
    assert_eq!((status, &v["kind"]), (502, &json!("router")), "{v}");
    a.swap_certificate();
    let (status, v) = web.api("POST", "devices/a/secure", Value::Null);
    assert_eq!((status, &v["kind"]), (502, &json!("certificate")), "{v}");
    assert!(v["hint"].as_str().unwrap().contains("still uses the old connection"), "{v}");
    let d = Store::open(&web.dir).unwrap().data.devices[0].clone();
    assert_eq!((d.proto, d.port), (Proto::Http, a.port));
    assert_eq!(mt_web::secure::service(&a.menus.lock().unwrap()["ip/service"], "www").unwrap()["disabled"], "false");
}

// ---- WiFi and LTE ----

/// Version 7 with the new package, version 7 and 6 with the old one.
fn wifi_routers() -> Vec<(String, Arc<Sim>, bool)> {
    let mut all = Vec::new();
    for proto in [Proto::Http, Proto::Api] {
        all.push((format!("new-{}", proto.name()), Sim::open(true, false, proto), true));
        let old = Sim::open(true, false, proto);
        sim::use_wireless(&mut old.menus.lock().unwrap());
        all.push((format!("old-{}", proto.name()), old, false));
    }
    all.push(("old-6".into(), Sim::open(true, true, Proto::Api), false));
    all
}

#[test]
fn wifi_of_both_packages() {
    for (name, s, new) in wifi_routers() {
        let web = Web::start(&format!("wifi-{name}"), &[("a", &s)]);
        let rows = web.rows("wifi", "a");
        let look = |r: &Value, keys: &[&str]| keys.iter().map(|k| r[*k].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" | ");
        let keys = ["name", "band", "width", "mode", "ssid", "country", "authentication", "running", "disabled", "master-interface", "shared-with"];
        let seen: Vec<String> = rows.iter().map(|r| look(r, &keys)).collect();
        let want = if new {
            ["wifi1 | 5 GHz ax | 20/40/80mhz | ap | Branch | Austria | wpa2-psk,wpa3-psk | true | false |  | wifi2",
             "wifi2 | 2.4 GHz ax | 20mhz | ap | Branch | Austria | wpa2-psk,wpa3-psk | true | false |  | wifi1",
             "guest | 2.4 GHz ax | auto | ap | Branch guests |  | wpa2-psk | true | false | wifi2 | "]
        } else {
            ["wlan1 | 2.4 GHz b/g/n | 20/40mhz-XX | ap-bridge | Workshop | austria | wpa2-psk | true | false |  | wlan2",
             "wlan2 | 5 GHz a/n/ac | 20/40/80mhz-XXXX | ap-bridge | Workshop 5 | austria | wpa2-psk | true | false |  | wlan1",
             "wlan-guest | 2.4 GHz b/g/n |  | ap-bridge | Open guests | austria | none (open) | false | true | wlan1 | "]
        };
        assert_eq!(seen, want, "{name}");
        assert!(!json!(rows).to_string().contains("Pass-word"), "no passphrase in the list");

        // SSID and country on the interface itself, in the words of each package.
        let (status, v) = web.change("wifi", "edit", "a", &rows[0], json!({"values": {"ssid": "New \u{10c}ebela", "country": "Slovenia"}}));
        assert_eq!((status, &v["row"]["ssid"]), (200, &json!("New \u{10c}ebela")), "{name}: {v}");
        {
            let menus = s.menus.lock().unwrap();
            let stored = if new { &menus["interface/wifi"][0] } else { &menus["interface/wireless"][0] };
            assert_eq!(stored[if new { "configuration.country" } else { "country" }], if new { "Slovenia" } else { "slovenia" });
        }
        assert_eq!(web.change("wifi", "edit", "a", &rows[0], json!({"values": {"ssid": "x"}})).0, 409, "changed meanwhile");
        let (status, v) = web.change("wifi", "disable", "a", &web.rows("wifi", "a")[1], json!({"disabled": true}));
        assert_eq!((status, &v["row"]["disabled"]), (200, &json!("true")), "{v}");
        for bad in [json!({"ssid": ""}), json!({"ssid": "x".repeat(33)}), json!({"mode": "station"}), json!({})] {
            assert_eq!(web.change("wifi", "edit", "a", &web.rows("wifi", "a")[2], json!({"values": bad})).0, 400, "{bad}");
        }
        assert_eq!(web.change("wifi", "remove", "a", &rows[0], json!({})).0, 400);
    }
}

#[test]
fn wifi_passphrases_stay_secret() {
    for (name, s, new) in wifi_routers() {
        let web = Web::start(&format!("passphrase-{name}"), &[("a", &s)]);
        let row = web.rows("wifi", "a")[1].clone();
        let id = row[".id"].as_str().unwrap();
        let (status, v) = web.api("GET", &format!("passphrase?device=a&id={id}"), Value::Null);
        let (old, source, other) = if new { ("home-Pass-word", "security profile \"sec-home\"", "wifi1") } else { ("house-Pass-word", "security profile \"house\"", "wlan1") };
        assert_eq!((status, &v["passphrase"], &v["source"], &v["shared"]), (200, &json!(old), &json!(source), &json!(other)), "{name}");
        let set = |pass: &str, shared: &str| web.api("POST", "passphrase", json!({"device": "a", "id": id, "source": source, "shared": shared, "passphrase": pass}));
        for bad in ["short", "with-\u{e9}-accent", ""] {
            assert_eq!(set(bad, other).0, 400);
        }
        assert_eq!(set("new-Pass-word-1", "").0, 409, "somebody else uses it too");
        assert_eq!(set("new-Pass-word-1", other), (200, json!({})), "{name}");
        assert_eq!(web.api("GET", &format!("passphrase?device=a&id={id}"), Value::Null).1["passphrase"], "new-Pass-word-1");
        // A lost answer or a refusal must not write it to the log either.
        s.forbidden.lock().unwrap().push(if new { "interface/wifi/security/" } else { "interface/wireless/security-profiles/" }.into());
        assert_eq!(set("new-Pass-word-2", other).0, 502);
        let log = std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap();
        assert!(log.contains("WiFi passphrase changed") && log.contains("WiFi passphrase shown") && !log.contains("Pass-word"), "{log}");
    }
}

#[test]
fn registered_devices_of_both_packages() {
    for (name, s, new) in wifi_routers() {
        let web = Web::start(&format!("registered-{name}"), &[("a", &s)]);
        let keys = ["interface", "ssid", "mac-address", "last-ip", "signal", "band", "authentication", "uptime", "tx-rate", "rx-rate", "tx", "rx"];
        let seen: Vec<String> = web.rows("wifi-client", "a").iter().map(|r| keys.map(|k| r[k].as_str().unwrap()).join(" | ")).collect();
        let (count, want) = if new {
            (3, "wifi1 | Branch | 02:00:5E:10:00:21 |  | -52 dBm | 5 GHz ax | wpa3-psk | 3h12m5s | 1200900000 | 960700000 | 98234112 | 7340032")
        } else {
            (1, "wlan1 | Workshop | 02:00:5E:20:00:31 | 192.168.20.31 | -61 dBm | 2.4 GHz b/g/n | wpa2-psk | 1h2m3s | 144.4Mbps-20MHz/2S/SGI | 130Mbps-20MHz/2S | 2097152 | 1048576")
        };
        assert_eq!((seen.len(), seen[0].as_str()), (count, want), "{name}");
        assert_eq!(web.change("wifi-client", "remove", "a", &json!({".id": "wifi*1"}), json!({})).0, 400, "only shown");

        // Nobody connected is an empty table. A router without WiFi has none.
        let package = if new { "interface/wifi" } else { "interface/wireless" };
        s.menus.lock().unwrap().insert(format!("{package}/registration-table"), json!([]));
        let ask = || web.api("GET", "rows/wifi-client?device=a", Value::Null).1["results"][0].clone();
        assert_eq!((&ask()["missing"], &ask()["rows"]), (&json!(false), &json!([])), "{name}");
        s.menus.lock().unwrap().retain(|k, _| !k.starts_with(package));
        assert_eq!((&ask()["missing"], &ask()["rows"]), (&json!(true), &json!([])), "{name}");
        s.forbidden.lock().unwrap().push(package.into());
        assert!(ask()["error"].as_str().unwrap().contains("not enough permissions"), "{name}: {}", ask());
    }
}

#[test]
fn routers_without_wifi_and_lte_values() {
    let (a, b) = (Sim::start(false, false), Sim::open(true, true, Proto::Api));
    let web = Web::start("lte", &[("a", &a), ("b", &b)]);
    assert!(web.rows("wifi", "a").is_empty() && web.rows("lte", "a").is_empty(), "nothing is not an error");
    let lte = web.rows("lte", "b");
    assert_eq!((&lte[0]["rssi"], &lte[0]["rsrq"], &lte[0]["session-uptime"]), (&json!("-67 dBm"), &json!("-9.5 dB"), &json!("2d3h")));
    assert_eq!((&lte[1]["disabled"], &lte[1]["rssi"]), (&json!("true"), &Value::Null), "a disabled modem is not asked");
    // Missing permission is an error, not "no WiFi".
    b.forbidden.lock().unwrap().push("interface/wireless".into());
    let (_, v) = web.api("GET", "rows/wifi?device=b", Value::Null);
    assert!(v["results"][0]["error"].as_str().unwrap().contains("not enough permissions"), "{v}");
}

// ---- Basic settings ----

fn push(web: &Web, what: &[&str], form: Value) -> (u16, Value) {
    let mut all = json!({"ntp": ["192.0.2.1", "192.0.2.2"], "interval": "5m", "lines": 2000, "script": ""});
    all.as_object_mut().unwrap().extend(form.as_object().unwrap().clone());
    web.api("POST", "basic", json!({"device": "a", "what": what, "form": all}))
}

fn flip(web: &Web, what: &str, on: bool, more: Value) -> (u16, Value) {
    let mut all = json!({"device": "a", "switch": what, "on": on, "interval": "5m"});
    all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let (status, v) = web.api("POST", "basic", all);
    (status, if status == 200 { v["results"][0].clone() } else { v })
}

#[test]
fn reverse_proxy_is_switched_unless_another_service_has_its_port() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("proxy-{name}"), &[("a", &s)]);
        let shown = || web.api("GET", "basic/now?device=a", Value::Null).1["results"][0]["services"]["reverse-proxy"].clone();
        let set = |n: &str, port: &str, disabled: &str| {
            let mut menus = s.menus.lock().unwrap();
            let row = menus.get_mut("ip/service").unwrap().as_array_mut().unwrap().iter_mut().find(|x| x["name"] == n).unwrap();
            (row["port"], row["disabled"]) = (port.into(), disabled.into());
        };
        let turn = |on: bool| flip(&web, "service", on, json!({"service": "reverse-proxy"})).1;
        if s.v6 {
            assert!(shown().is_null() && turn(true)["error"].is_string(), "{name}: RouterOS 6 does not have it");
            continue;
        }
        set("www-ssl", "443", "false");
        assert_eq!(shown(), false);
        assert!(turn(true)["error"].as_str().unwrap().contains("the same as www-ssl"), "{name}");
        assert_eq!(shown(), false, "{name}");
        set("www-ssl", "8443", "false");
        assert!(turn(true)["text"].is_string(), "{name}");
        assert_eq!(shown(), true);
        assert!(turn(false)["text"].is_string(), "{name}");
        assert_eq!(shown(), false);
    }
}

#[test]
fn dns_from_the_internet_is_blocked_at_the_top_and_only_once() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("dns-block-{name}"), &[("a", &s)]);
        let push = || web.api("POST", "basic", json!({"device": "a", "what": ["dns"], "form": {"ntp": ["192.0.2.1"], "interval": "5m", "lines": 1000, "script": "x"}}));
        let input = || s.menus.lock().unwrap()["ip/firewall/filter"].as_array().unwrap().iter().filter(|r| r["chain"] == "input").cloned().collect::<Vec<_>>();
        let shown = || web.api("GET", "basic/now?device=a", Value::Null).1["results"][0]["dns"].clone();
        let before = input();
        assert_eq!(shown(), false, "{name}");
        let (status, v) = push();
        assert!(status == 200 && v["results"][0]["text"].as_str().is_some_and(|t| t.contains("UDP rule added at the top")), "{name}: {v}");
        let after = input();
        assert_eq!(after.len(), before.len() + 2, "{name}");
        for r in &after[..2] {
            assert_eq!((&r["action"], &r["dst-port"], &r["in-interface-list"], r.get("place-before")), (&json!("drop"), &json!("53"), &json!("WAN"), None), "{name}: {r}");
        }
        let mut protocols = [after[0]["protocol"].clone(), after[1]["protocol"].clone()].map(|p| p.as_str().unwrap().to_string());
        protocols.sort();
        assert_eq!(protocols, ["tcp", "udp"], "{name}");
        assert_eq!(shown(), true, "{name}");
        // Again: nothing is doubled. A rule that was turned off is turned on.
        push();
        assert_eq!(input(), after, "{name}");
        let udp = after.iter().find(|r| r["protocol"] == "udp" && r["dst-port"] == "53").unwrap();
        s.menus.lock().unwrap().get_mut("ip/firewall/filter").unwrap().as_array_mut().unwrap().iter_mut().find(|r| r[".id"] == udp[".id"]).unwrap()["disabled"] = "true".into();
        assert_eq!(shown(), false, "{name}");
        push();
        assert_eq!((input().len(), shown()), (after.len(), json!(true)), "{name}");
        // Without a WAN list the rules would do nothing.
        s.menus.lock().unwrap().insert("interface/list/member".into(), json!([]));
        assert!(push().1["results"][0]["error"].as_str().unwrap().contains("WAN"), "{name}");
        assert_eq!(input().len(), after.len(), "{name}");
    }
}

#[test]
fn dns_is_on_wherever_udp_53_is_dropped() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("dns-where-{name}"), &[("a", &s)]);
        let rows = s.menus.lock().unwrap()["ip/firewall/filter"].clone();
        let shown = |menu: &str, rule: Value| {
            let mut all = json!({".id": "*FFE", "chain": "input", "action": "drop", "protocol": "udp", "dst-port": "53", "disabled": "false", "dynamic": "false"});
            all.as_object_mut().unwrap().extend(rule.as_object().unwrap().clone());
            let mut m = s.menus.lock().unwrap();
            m.insert("ip/firewall/filter".into(), rows.clone());
            m.insert("ip/firewall/raw".into(), json!([]));
            m.get_mut(menu).unwrap().as_array_mut().unwrap().push(all);
            drop(m);
            web.api("GET", "basic/now?device=a", Value::Null).1["results"][0]["dns"].clone()
        };
        let filter = "ip/firewall/filter";
        for rule in [json!({"in-interface-list": "WAN"}), json!({"in-interface": "ether1"}), json!({"in-interface": "pppoe-out1"}), json!({}), json!({"dst-port": "53,123"}), json!({"dst-port": "50-60", "action": "reject"})] {
            assert_eq!(shown(filter, rule.clone()), true, "{name}: {rule}");
        }
        assert_eq!(shown("ip/firewall/raw", json!({"chain": "prerouting", "in-interface": "ether1"})), true, "{name}");
        for rule in [json!({"action": "accept"}), json!({"disabled": "true"}), json!({"protocol": "tcp"}), json!({"chain": "forward"}), json!({"dst-port": "5353"}), json!({"dst-port": "!53"})] {
            assert_eq!(shown(filter, rule.clone()), false, "{name}: {rule}");
        }
    }
}

#[test]
fn addresses_have_names_that_are_kept() {
    let s = Sim::start(false, false);
    let web = Web::start("address-names", &[("a", &s)]);
    let name = |address: &str, name: &str| web.api("POST", "basic/name", json!({"address": address, "name": name}));
    assert_eq!(name("198.51.100.7/32", " Head office ").1["names"], json!({"198.51.100.7": "Head office"}));
    assert_eq!(web.api("GET", "basic", Value::Null).1["names"]["198.51.100.7"], "Head office");
    assert_eq!(Store::open(&web.dir).unwrap().data.names["198.51.100.7"], "Head office", "saved");
    for (a, n) in [("", "x"), ("<b>", "x"), ("198.51.100.7", "a\nb")] {
        assert_eq!(name(a, n).0, 400, "{a} {n}");
    }
    assert_eq!(name("198.51.100.7", "").1["names"], json!({}), "an empty name removes it");
    assert!(s.commands.lock().unwrap().is_empty(), "nothing is changed on the router");
}

#[test]
fn static_dns_entries_are_read() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("dns-static-{name}"), &[("a", &s)]);
        let (status, v) = web.api("GET", "dns-static?device=a", Value::Null);
        let rows = v["results"][0]["rows"].as_array().unwrap();
        assert_eq!((status, rows.len(), &rows[0]["name"], &rows[2]["cname"]), (200, 3, &json!("router.lan"), &json!("nas.lan")), "{name}: {v}");
    }
}

#[test]
fn enable_and_disable_buttons_on_every_kind_of_router() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("switch-{name}"), &[("a", &s)]);
        let own = mt_web::basic::in_use(s.proto);
        let row = |n: &str| mt_web::secure::service(&s.menus.lock().unwrap()["ip/service"], n).unwrap().clone();
        let shown = |n: &str| web.api("GET", "basic/now?device=a", Value::Null).1["results"][0]["services"][n].clone();
        assert_eq!((shown("telnet"), shown("ssh"), shown(own)), (json!(false), json!(true), json!(true)), "{name}");
        for n in mt_web::basic::SERVICES.into_iter().filter(|n| *n != "reverse-proxy") {
            // Twice: the second time it is so already.
            for again in [false, true] {
                let on = flip(&web, "service", true, json!({"service": n})).1;
                assert!(on["text"].as_str().is_some_and(|t| t.starts_with(n) && t.contains(" on")), "{name} {n} {again}: {on}");
                assert_eq!((&row(n)["disabled"], shown(n)), (&json!("false"), json!(true)), "{name} {n}");
            }
            if n.ends_with("-ssl") && n != own {
                assert_eq!(row(n)["certificate"], "mt-overseer-https", "{name}: {n} has a certificate to answer with");
            }
            let off = flip(&web, "service", false, json!({"service": n})).1;
            assert_eq!(row(n)["disabled"], if n == own { "false" } else { "true" }, "{name} {n}: {off}");
            assert_eq!(off["error"].as_str().is_some_and(|e| e.contains("stays on, because this page uses it")), n == own, "{name} {n}: {off}");
        }
        for (what, menu, key) in [("romon", "tool/romon", "enabled"), ("leds", "system/leds/settings", "all-leds-off"), ("syncookies", "ip/settings", "tcp-syncookies")] {
            for (on, word) in [(true, "yes"), (false, "no")] {
                assert!(flip(&web, what, on, json!({})).1["text"].is_string(), "{name} {what}");
                let word = if what != "leds" { word } else if on { "never" } else { "immediate" };
                assert_eq!(s.menus.lock().unwrap()[menu][key], word, "{name} {what}");
            }
        }
        let cloud = || s.menus.lock().unwrap()["ip/cloud"].clone();
        let on = flip(&web, "cloud", true, json!({"interval": "10m"})).1;
        assert!(on["text"].as_str().is_some_and(|t| t.contains("mynetname.net, every 10m")), "{name}: {on}");
        let c = cloud();
        assert_eq!((&c["ddns-enabled"], &c["ddns-update-interval"], &c["update-time"]), (&json!("yes"), &json!("10m"), &json!("yes")), "{name}");
        let commands = s.commands.lock().unwrap().clone();
        let at = |what: &str| commands.iter().position(|c| c == what).unwrap();
        assert!(at("ip/cloud/set") < at("ip/cloud/force-update"), "the update needs DDNS to be on");
        let off = flip(&web, "cloud", false, json!({})).1;
        let c = cloud();
        assert_eq!((&c["ddns-enabled"], &c["ddns-update-interval"], &c["update-time"]), (&json!(if s.v6 { "no" } else { "auto" }), &json!("none"), &json!("yes")), "{name}: {off}");
        // Only the interval is remembered, and every click is in the log.
        assert_eq!(web.api("GET", "basic", Value::Null).1["form"]["interval"], "10m");
        let log = std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap();
        for t in ["IP services", "Cloud", "RoMON", "TCP SynCookies"] {
            assert!(log.contains(&format!("Basic settings: {t}")), "{t}");
        }
        // Nothing is sent for a request that is not right.
        let before = s.requests.load(Ordering::SeqCst);
        for (what, more) in [("service", json!({"service": "winbox"})), ("service", json!({})), ("reboot", json!({})), ("cloud", json!({"interval": ""})), ("cloud", json!({"interval": "5 m"})), ("romon", json!({"on": "yes"}))] {
            assert_eq!(flip(&web, what, true, more.clone()).0, 400, "{what} {more}");
        }
        assert_eq!(s.requests.load(Ordering::SeqCst), before);
    }
}

#[test]
fn api_ssl_works_after_enable() {
    // The reported case: a router over HTTPS, api-ssl off, "Connection refused".
    let s = Sim::open(false, false, Proto::Https);
    let web = Web::start("enable-api-ssl", &[("a", &s)]);
    assert!(flip(&web, "service", true, json!({"service": "api-ssl"})).1["text"].as_str().unwrap().contains("with the certificate mt-overseer-https"));
    let row = mt_web::secure::service(&s.menus.lock().unwrap()["ip/service"], "api-ssl").unwrap().clone();
    // A certificate that somebody chose is kept.
    assert_eq!(flip(&web, "service", false, json!({"service": "api-ssl"})).0, 200);
    let on = flip(&web, "service", true, json!({"service": "api-ssl"})).1;
    assert!(!on["text"].as_str().unwrap().contains("with the certificate"), "{on} {row}");
}

#[test]
fn cloud_errors_are_shown() {
    let s = Sim::open(false, false, Proto::Api);
    let web = Web::start("cloud-errors", &[("a", &s)]);
    s.forbidden.lock().unwrap().push("ip/cloud/force-update".into());
    let on = flip(&web, "cloud", true, json!({})).1;
    assert!(on["error"].as_str().unwrap().contains("Force Update failed: not enough permissions"), "{on}");
    // A router reached by its Cloud address would be lost.
    let d = json!({"name": "Far", "host": "abc123.sn.mynetname.net", "port": 443, "proto": "http", "client": "First", "user": "x", "password": "y"});
    let id = web.api("POST", "devices", d).1["id"].clone();
    let off = web.api("POST", "basic", json!({"device": id, "switch": "cloud", "on": false})).1["results"][0].clone();
    assert!(off["error"].as_str().unwrap().contains("by its Cloud address"), "{off}");
}

#[test]
fn the_address_list_script_can_be_edited() {
    let s = Sim::open(false, false, Proto::Api);
    let web = Web::start("basic-script", &[("a", &s)]);
    let source = || s.menus.lock().unwrap()["system/script"].as_array().unwrap().iter().find(|r| r["name"] == "si_ipv4_update").unwrap()["source"].clone();
    let form = |web: &Web| web.api("GET", "basic", Value::Null).1["form"]["script"].clone();
    push(&web, &["script"], json!({"script": mt_web::basic::SCRIPT}));
    assert_eq!((source(), form(&web)), (json!(mt_web::basic::SCRIPT), json!("")), "the original is not saved as an edit");
    push(&web, &["script"], json!({"script": ":log info \"mine\"\r\n:delay 1s"}));
    assert_eq!((source(), form(&web)), (json!(":log info \"mine\"\n:delay 1s"), json!(":log info \"mine\"\n:delay 1s")));
    let log = std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap();
    assert!(!log.contains("mine"), "script text is not logged");
    assert_eq!(push(&web, &["script"], json!({"script": "a\u{7}b"})).0, 400);
    push(&web, &["script"], json!({"script": ""}));
    assert_eq!(source(), mt_web::basic::SCRIPT, "empty is the original again");
}

#[test]
fn basic_settings_on_every_kind_of_router() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("basic-{name}"), &[("a", &s)]);
        // Twice: the second time everything is there already.
        for round in 0..2 {
            let (status, v) = push(&web, &["ntp", "logging", "script"], json!({}));
            let results = v["results"].as_array().unwrap();
            assert_eq!((status, results.len()), (200, 3), "{name}: {v}");
            assert!(results.iter().all(|r| r["text"].is_string()), "{name}: {v}");
            assert_eq!(results[2]["text"].as_str().unwrap().contains("added"), round == 0, "{v}");
        }
        let m = s.menus.lock().unwrap();
        let ntp = &m["system/ntp/client"];
        assert_eq!((&ntp["enabled"], &ntp[if s.v6 { "server-dns-names" } else { "servers" }]), (&json!("yes"), &json!("192.0.2.1,192.0.2.2")), "{name}");
        assert_eq!((&m["tool/romon"]["enabled"], m["ip/cloud"].get("dns-name")), (&json!("false"), None), "Push all leaves RoMON and Cloud alone");
        assert_eq!(m["system/logging/action"][0]["memory-lines"], "2000");
        let logs: Vec<_> = m["system/logging"].as_array().unwrap().iter().filter(|r| r["action"] == "memory" && r["disabled"] == "false").collect();
        assert_eq!(logs.len(), 4, "{logs:?}");
        assert!(m["system/script"].as_array().unwrap().iter().filter(|r| r["name"] == "si_ipv4_update").count() == 1);
        drop(m);
        // Single buttons that belong only to the page of one setting.
        assert!(flip(&web, "cloud", true, json!({})).1["text"].is_string());
        let drift = push(&web, &["drift"], json!({})).1["results"][0].clone();
        assert_eq!(if s.v6 { &drift["kind"] } else { &drift["text"] }, if s.v6 { "unsupported" } else { "Drift reset. State now: synchronized" });

        // The form is remembered.
        assert_eq!(web.api("GET", "basic", Value::Null).1["form"]["lines"], 2000);
        // What the tables of the page show.
        let now = web.api("GET", "basic/now?device=a", Value::Null).1["results"][0].clone();
        assert_eq!((&now["identity"], &now["ntp"], &now["lines"], &now["leds"]), (&json!("Office"), &json!({"on": true, "servers": "192.0.2.1,192.0.2.2"}), &json!("2000"), &json!(true)), "{name}: {now}");
        assert_eq!((&now["romon"], &now["syncookies"], &now["cloud"]["on"]), (&json!(false), &json!(false), &json!(true)), "{name}: {now}");
        // A router without LEDs has no state for them, and says so when they are switched.
        s.menus.lock().unwrap().remove("system/leds/settings");
        assert_eq!(web.api("GET", "basic/now?device=a", Value::Null).1["results"][0]["leds"], Value::Null);
        assert_eq!(flip(&web, "leds", false, json!({})).1["kind"], "unsupported", "{name}");
    }
}

#[test]
fn basic_settings_refused_and_lost() {
    let a = Sim::open(false, false, Proto::Api);
    let limits = Limits { answer: Duration::from_millis(600), ..Limits::default() };
    let web = Web::with("basic-lost", &[("a", &a)], limits);
    web.log_in();
    // A refusal does not stop the others.
    a.forbidden.lock().unwrap().push("system/logging".into());
    let (_, v) = push(&web, &["logging", "script", "ntp"], json!({}));
    let r = v["results"].as_array().unwrap();
    assert!(r[1]["error"].as_str().unwrap().contains("not enough permissions"), "{v}");
    assert!(r[2]["text"].is_string(), "{v}");
    assert_eq!(r[0]["text"], "NTP client is on: 192.0.2.1,192.0.2.2");
    // A lost connection stops, and names what was not pushed.
    a.forbidden.lock().unwrap().clear();
    *a.late.lock().unwrap() = Some(("system/logging/action/set".into(), Duration::from_millis(1500)));
    let (_, v) = push(&web, &["ntp", "logging", "script"], json!({}));
    let r = v["results"].as_array().unwrap();
    assert_eq!((r.len(), &r[0]["title"], &r[1]["kind"]), (3, &json!("NTP client"), &json!("unknown")), "{v}");
    assert_eq!(r[2]["error"], "Not pushed, because the connection was lost: SI address list");
    // Nothing is sent for a form that is not complete.
    let before = a.requests.load(Ordering::SeqCst);
    for (what, form) in [("ntp", json!({"ntp": []})), ("ntp", json!({"ntp": ["a b"]})), ("services", json!({})), ("romon", json!({})),
        ("logging", json!({"lines": 0})), ("user", json!({})), ("cloud", json!({})), ("reboot", json!({}))] {
        assert_eq!(push(&web, &[what], form.clone()).0, 400, "{what} {form}");
    }
    assert_eq!(a.requests.load(Ordering::SeqCst), before);
    // Version 6 with the ntp package takes only IP addresses.
    let old = Sim::open(false, true, Proto::Api);
    old.ntp_package.store(true, Ordering::SeqCst);
    let web = Web::start("basic-ntp", &[("a", &old)]);
    let (_, v) = push(&web, &["ntp"], json!({"ntp": ["localhost"]}));
    assert!(v["results"][0]["text"].as_str().unwrap().contains("127.0.0.1. This router takes only IP addresses"), "{v}");
}

// ---- backups ----

fn quick() -> Limits {
    Limits { file_wait: Duration::from_millis(400), file_poll: Duration::from_millis(10), ..Limits::default() }
}

fn quick_web(name: &str, devices: &[(&str, &Sim)]) -> Web {
    let web = Web::with(name, devices, quick());
    web.log_in();
    web
}

fn back_up(web: &Web, kind: &str) -> (u16, Value) {
    web.api("POST", "backup", json!({"device": "a", "kind": kind}))
}

fn saved(web: &Web) -> Vec<Value> {
    web.api("GET", "backups", Value::Null).1["files"].as_array().unwrap().clone()
}

#[test]
fn backups_are_copied_byte_for_byte() {
    for (name, s) in every_kind().into_iter().filter(|(_, s)| !s.v6) {
        let web = quick_web(&format!("backup-{name}"), &[("a", &s)]);
        assert_eq!(web.card(0)["backup"], Value::Null);
        for kind in ["backup", "rsc"] {
            let (status, v) = back_up(&web, kind);
            assert_eq!((status, &v["copied"]), (200, &json!(true)), "{name}: {v}");
            let e = saved(&web)[0].clone();
            assert_eq!(e, v["entry"]);
            let (status, bytes) = web.send("GET", &format!("/api/backups/{}", e["id"].as_str().unwrap()), &web.own(), "");
            let on_router = s.files.lock().unwrap()[e["name"].as_str().unwrap()].clone();
            assert!(status == 200 && bytes == on_router && bytes.len() > 500, "{name} {kind}");
            assert_eq!(std::fs::read(web.dir.join("backups/c1-First").join(e["name"].as_str().unwrap())).unwrap(), on_router);
        }
        assert!(web.card(0)["backup"].is_u64());
        // A new client name keeps the folder, and a deleted file leaves the list.
        assert_eq!(web.api("PUT", "clients/c1", json!({"name": "../Second"})).0, 200);
        assert_eq!(back_up(&web, "rsc").0, 200);
        let all = saved(&web);
        assert!(all.len() == 3 && all.iter().all(|e| e["folder"] == "c1-First"), "{all:?}");
        std::fs::remove_file(web.dir.join("backups/c1-First").join(all[0]["name"].as_str().unwrap())).unwrap();
        assert_eq!(saved(&web).len(), 2);
        assert_eq!(web.api("GET", "backups/..%2Findex.json", Value::Null).0, 404);
        // The list survives a restart.
        assert_eq!(mt_web::backup::Shelf::open(&web.dir).unwrap().list(|_| true)["files"].as_array().unwrap().len(), 2);
    }
}

#[test]
fn backups_are_found_by_name_with_short_names() {
    for (proto, s) in every_kind().into_iter().filter(|(_, s)| !s.v6) {
        s.faults.lock().unwrap().push("name-ids");
        let web = quick_web(&format!("backup-names-{proto}"), &[("a", &s)]);
        let day = mt_web::backup::short_date(&mt_web::log::utc_now());
        for (kind, want) in [("backup", format!("-{day}.backup")), ("rsc", format!("-{day}.rsc")), ("rsc", format!("-{day}-2.rsc"))] {
            let (status, v) = back_up(&web, kind);
            assert_eq!((status, &v["copied"]), (200, &json!(true)), "{proto}: {v}");
            let name = v["entry"]["name"].as_str().unwrap();
            assert!(name.ends_with(&want) && !name.contains('Z'), "{proto}: {name} should end with {want}");
        }
    }
}

#[test]
fn one_backup_is_deleted_from_this_server_only() {
    let s = Sim::start(false, false);
    let web = quick_web("backup-delete", &[("a", &s)]);
    for kind in ["backup", "rsc"] {
        assert_eq!(back_up(&web, kind).0, 200);
    }
    let all = saved(&web);
    let (id, name) = (all[0]["id"].as_str().unwrap(), all[0]["name"].as_str().unwrap());
    assert_eq!(web.api("DELETE", &format!("backups/{id}"), Value::Null).0, 200);
    assert_eq!(saved(&web), all[1..], "the other one stays");
    assert!(!web.dir.join("backups/c1-First").join(name).exists());
    assert!(s.files.lock().unwrap().contains_key(name), "the file on the router stays");
    assert_eq!(web.api("DELETE", &format!("backups/{id}"), Value::Null).0, 404);
    assert_eq!(web.api("DELETE", "backups/..%2Findex.json", Value::Null).0, 404);
    assert_eq!(mt_web::backup::Shelf::open(&web.dir).unwrap().list(|_| true)["files"].as_array().unwrap().len(), 1);
    assert!(std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap().contains("backup deleted from this server"));
}

#[test]
fn files_are_deleted_on_the_router() {
    for (kind, s) in every_kind() {
        let web = Web::start(&format!("file-delete-{kind}"), &[("a", &s)]);
        let row = web.row("file", "a", "name", "notes.txt");
        let mut other = row.clone();
        other["size"] = "1".into();
        assert_eq!(web.change("file", "remove", "a", &other, json!({})).0, 409, "{kind}: changed meanwhile");
        other["size"] = row["size"].clone();
        other["name"] = "daily.backup".into();
        assert_eq!(web.change("file", "remove", "a", &other, json!({})).0, 409, "{kind}: another file under this id");
        let folder = web.row("file", "a", "name", "skins");
        assert_eq!(web.change("file", "remove", "a", &folder, json!({})).0, 400, "{kind}: folders stay");
        assert_eq!(web.rows("file", "a").len(), 3, "{kind}");
        let (status, v) = web.change("file", "remove", "a", &row, json!({}));
        assert_eq!(status, 200, "{kind}: {v}");
        let left: Vec<Value> = web.rows("file", "a").iter().map(|r| r["name"].clone()).collect();
        assert_eq!(left, ["skins", "daily.backup"], "{kind}");
        assert_eq!(web.change("file", "remove", "a", &row, json!({})).0, 409, "{kind}: already gone");
    }
    // Ids that are not `*` and hex, and a router that takes only the name.
    let s = Sim::start(false, false);
    s.menus.lock().unwrap().get_mut("file").unwrap()[2][".id"] = "*notes.txt".into();
    s.faults.lock().unwrap().push("no-file-id");
    let web = Web::start("file-delete-name", &[("a", &s)]);
    let row = web.row("file", "a", "name", "notes.txt");
    let (status, v) = web.change("file", "remove", "a", &row, json!({}));
    assert_eq!(status, 200, "{v}");
    assert_eq!(web.rows("file", "a").len(), 2);
}

#[test]
fn routers_restart_and_shut_down() {
    for (kind, s) in every_kind() {
        *s.restart.lock().unwrap() = Duration::from_millis(300);
        let web = Web::start(&format!("power-{kind}"), &[("a", &s)]);
        let power = |action: &str| web.api("POST", "devices/a/power", json!({"action": action}));
        assert_eq!(power("format").0, 400);
        assert!(ran(&s, "system/reboot").is_none() && ran(&s, "system/shutdown").is_none());
        let (status, v) = power("restart");
        assert_eq!(status, 200, "{kind}: {v}");
        assert!(ran(&s, "system/reboot").is_some(), "{kind}");
        wait_for("the router is back", || web.check("a").0 == 200);
        let (status, v) = power("shutdown");
        assert_eq!(status, 200, "{kind}: {v}");
        assert!(ran(&s, "system/shutdown").is_some(), "{kind}");
        assert_eq!(web.check("a").0, 502, "{kind}: it is off");
        assert_eq!(power("restart").0, 502, "{kind}: an unreachable router is an error, not a success");
        let log = std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap();
        assert!(log.contains(r#""action":"restart""#) && log.contains(r#""action":"shutdown""#), "{log}");
    }
}

#[test]
fn device_types_are_saved() {
    let web = Web::start("types", &[]);
    let form = |kind: Value| json!({"name": "one", "client": "Bakery", "type": kind, "host": "127.0.0.1", "port": 1, "proto": "http", "user": "x", "password": "y"});
    let (_, d) = web.api("POST", "devices", form(Value::Null));
    assert_eq!(d["type"], "router", "without a type it is a router");
    let path = format!("devices/{}", d["id"].as_str().unwrap());
    assert_eq!(web.api("PUT", &path, form(json!("toaster"))).0, 400);
    assert_eq!(web.api("PUT", &path, form(json!("switch"))).1["type"], "switch");
    assert_eq!(web.api("PUT", &path, form(Value::Null)).1["type"], "switch", "it stays when nothing is said");
    assert_eq!(web.api("GET", "info", Value::Null).1["devices"][0]["type"], "switch");
    assert_eq!(Store::open(&web.dir).unwrap().data.devices[0].kind, "switch");
    // A list from before 0.9.0 has no types.
    let file = web.dir.join("devices.json");
    let mut old: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    old["devices"][0].as_object_mut().unwrap().remove("type");
    std::fs::write(&file, old.to_string()).unwrap();
    assert_eq!(Store::open(&web.dir).unwrap().data.devices[0].kind, "router");
}

#[test]
fn backups_of_older_versions_stay_on_the_router() {
    let old7 = Sim::open(false, false, Proto::Http);
    old7.menus.lock().unwrap().get_mut("system/resource").unwrap()["version"] = "7.12.1 (stable)".into();
    for (name, s) in [("v6", Sim::open(false, true, Proto::Api)), ("v7.12", old7)] {
        s.menus.lock().unwrap().get_mut("file").unwrap().as_array_mut().unwrap().push(json!({".id": "*F", "name": "flash", "type": "directory"}));
        let web = quick_web(&format!("backup-old-{name}"), &[("a", &s)]);
        let (status, v) = back_up(&web, "rsc");
        assert_eq!((status, &v["copied"]), (200, &json!(true)), "a small one is copied: {v}");
        assert!(v["text"].as_str().unwrap().starts_with("flash/Office-"), "{v}");
        s.faults.lock().unwrap().push("big-export");
        std::thread::sleep(Duration::from_millis(1100));
        for kind in ["backup", "rsc"] {
            let (status, v) = back_up(&web, kind);
            if kind == "backup" || s.v6 {
                assert_eq!((status, &v["copied"]), (200, &json!(false)), "{name} {kind}: {v}");
                assert!(v["text"].as_str().unwrap().contains("only on the router"));
            }
        }
        assert!(saved(&web).iter().all(|e| e["kind"] == "rsc"));
        s.faults.lock().unwrap().push("empty-file");
        assert!(back_up(&web, "backup").1["error"].as_str().unwrap().contains("still empty"));
    }
}

#[test]
fn bad_backups_are_refused() {
    for proto in [Proto::Http, Proto::Api] {
        let s = Sim::open(false, false, proto);
        let web = quick_web(&format!("backup-bad-{}", proto as usize), &[("a", &s)]);
        for (fault, text) in [("short-read", "could not be copied here"), ("empty-file", "still empty")] {
            *s.faults.lock().unwrap() = vec![fault];
            let (status, v) = back_up(&web, "backup");
            assert!(status == 502 && v["error"].as_str().unwrap().contains(text), "{v}");
        }
        s.faults.lock().unwrap().clear();
        for (menu, kind) in [("system/backup", "backup"), ("export", "rsc")] {
            *s.forbidden.lock().unwrap() = vec![menu.into()];
            let (status, v) = back_up(&web, kind);
            assert!(status >= 400 && v["error"].as_str().unwrap().contains("not enough permissions"), "{v}");
        }
        s.forbidden.lock().unwrap().clear();
        assert!(saved(&web).is_empty() && web.card(0)["backup"].is_null());
        assert_eq!(std::fs::read_dir(web.dir.join("backups")).unwrap().count(), 0, "nothing half is left");
        assert_eq!(back_up(&web, "zip").0, 400);
        // The folder of the client cannot be made, because a file is in its place.
        std::fs::write(web.dir.join("backups/c1-First"), "x").unwrap();
        assert_eq!(back_up(&web, "backup").0, 500);
        std::fs::remove_file(web.dir.join("backups/c1-First")).unwrap();
        // While it runs, nothing else touches the router.
        *s.late.lock().unwrap() = Some((if proto == Proto::Http { "system/backup/save" } else { "/system/backup/save" }.into(), Duration::from_millis(900)));
        let dns = web.row("dns", "a", "cache-size", "2048");
        std::thread::scope(|t| {
            let job = t.spawn(|| back_up(&web, "backup"));
            std::thread::sleep(Duration::from_millis(400));
            let (status, v) = back_up(&web, "rsc");
            assert_eq!((status, &v["kind"]), (409, &json!("busy")), "{v}");
            assert_eq!(web.change("dns", "edit", "a", &dns, json!({"values": {"servers": "9.9.9.9"}})).0, 409);
            assert_eq!(web.api("DELETE", "devices/a", Value::Null).0, 409);
            assert_eq!(web.api("DELETE", "clients/c1", Value::Null).0, 409);
            assert_eq!(job.join().unwrap().0, 200);
        });
        assert_eq!(back_up(&web, "rsc").0, 200);
        let log = std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap();
        assert!(log.contains("BACKUP saved") && log.contains("not enough permissions"));
    }
}

// ---- updates and the queue ----

fn update_limits() -> Limits {
    let ms = Duration::from_millis;
    Limits { download_wait: ms(800), download_poll: ms(10), restart_wait: ms(2500), restart_poll: ms(40), ..quick() }
}

fn update_web(name: &str, devices: &[(&str, &Sim)]) -> Web {
    for (_, s) in devices {
        *s.restart.lock().unwrap() = Duration::from_millis(150);
    }
    let web = Web::with(name, devices, update_limits());
    web.log_in();
    web
}

fn look(web: &Web, id: &str) -> Value {
    let (status, v) = web.api("POST", "updates/check", json!({"device": id}));
    assert_eq!(status, 200, "{v}");
    v
}

/// Asks for the plan and confirms exactly that.
fn confirm(web: &Web, what: Value) -> (u16, Value) {
    let (status, plan) = web.api("POST", "plan", what.clone());
    assert_eq!((status, &plan["problem"]), (200, &Value::Null), "{plan}");
    let mut body = what;
    body["steps"] = plan["steps"].clone();
    web.api("POST", "queue", body)
}

fn queue(web: &Web) -> Value {
    web.api("GET", "updates", Value::Null).1["queue"].clone()
}

/// The final state of every router in the queue, such as `t=updated`.
fn finished(web: &Web) -> (String, Value) {
    wait_for("end of the queue", || queue(web)["active"] == false);
    let q = queue(web);
    assert!(q["ended"].is_u64());
    let states: Vec<String> = q["steps"].as_array().unwrap().iter().map(|s| format!("{}={}", s["device"].as_str().unwrap(), s["state"].as_str().unwrap())).collect();
    (states.join(" "), q)
}

fn ran(s: &Sim, command: &str) -> Option<usize> {
    s.commands.lock().unwrap().iter().position(|c| c.ends_with(command))
}

fn untouched(s: &Sim) -> bool {
    ["update/download", "routerboard/upgrade", "system/reboot"].iter().all(|c| ran(s, c).is_none())
}

fn set_newest(s: &Sim, v: &str) {
    *s.newest.lock().unwrap() = v.into();
}

fn with_new_firmware(s: &Sim) {
    s.menus.lock().unwrap().get_mut("system/routerboard").unwrap()["upgrade-firmware"] = if s.v6 { "6.49.19" } else { "7.27" }.into();
}

#[test]
fn update_checks() {
    for (name, s) in every_kind() {
        let web = update_web(&format!("check-{name}"), &[("a", &s)]);
        assert_eq!(web.card(0)["update"], Value::Null, "not checked yet");
        let (old, new) = if s.v6 { ("6.49.18", "6.49.19") } else { ("7.26", "7.27") };
        let v = look(&web, "a");
        assert_eq!((&v["installed"], &v["latest"], &v["state"], &v["firmware-available"]), (&json!(old), &json!(new), &json!("available"), &json!(false)), "{name}");
        assert_eq!(web.card(0)["update"], v, "the card shows it");
        with_new_firmware(&s);
        assert_eq!(look(&web, "a")["firmware-available"], true);
        // A router without RouterBOARD firmware, such as a virtual one.
        s.menus.lock().unwrap().insert("system/routerboard".into(), json!({"routerboard": "false"}));
        assert_eq!(look(&web, "a")["firmware"], Value::Null);
        set_newest(&s, old);
        assert_eq!(look(&web, "a")["state"], "current");
        // Never from 6 to 7, or 7 to 8, also when somebody sends the steps by hand.
        let next = if s.v6 { "7.27" } else { "8.0" };
        set_newest(&s, next);
        assert_eq!(look(&web, "a")["state"], "major");
        let (_, plan) = web.api("POST", "plan", json!({"devices": ["a"]}));
        assert!(plan["steps"] == json!([]) && plan["excluded"][0]["why"].as_str().unwrap().contains("major upgrade"), "{plan}");
        assert_eq!(web.api("POST", "queue", json!({"devices": ["a"], "steps": [{"device": "a", "from": old, "to": next}]})).0, 400);
        assert!(untouched(&s));
    }
}

#[test]
fn versions_from_the_website_when_a_router_cannot_check() {
    let site = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/routeros", site.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut s in site.incoming().flatten() {
            let mut buf = [0; 1000];
            let n = s.read(&mut buf).unwrap();
            let text = String::from_utf8_lossy(&buf[..n]).into_owned();
            let answer = if text.starts_with("GET /routeros/NEWESTa7.stable ") { "HTTP/1.1 200 OK\r\n\r\n7.28 1760000000" } else { "HTTP/1.1 404 Not Found\r\n\r\n" };
            let _ = s.write_all(answer.as_bytes());
        }
    });
    let (a, b) = (Sim::start(false, false), Sim::open(false, true, Proto::Api));
    for s in [&a, &b] {
        s.faults.lock().unwrap().push("no-check");
    }
    let web = Web::with_site("website", &[("a", &a), ("b", &b)], update_limits(), &address);
    web.log_in();
    let v = look(&web, "a");
    assert_eq!((&v["latest"], &v["self"], &v["state"]), (&json!("7.28"), &json!(false), &json!("available")), "{v}");
    assert!(v["note"].as_str().unwrap().contains("could not resolve dns name"), "{v}");
    let v = look(&web, "b");
    assert_eq!((&v["latest"], &v["state"]), (&json!(""), &json!("unknown")), "no such file: {v}");
    // It could not download either, so it is left out, with the reason.
    let (_, plan) = web.api("POST", "plan", json!({"devices": ["a", "b"]}));
    assert!(plan["steps"] == json!([]) && plan["excluded"].as_array().unwrap().len() == 2, "{plan}");
}

#[test]
fn install_and_firmware_with_backups_first() {
    for (name, s) in every_kind() {
        let web = update_web(&format!("install-{name}"), &[("a", &s)]);
        look(&web, "a");
        let (status, v) = confirm(&web, json!({"devices": ["a"]}));
        assert_eq!(status, 200, "{name}: {v}");
        let (states, q) = finished(&web);
        assert_eq!(states, "a=updated", "{name}: {q}");
        let order: Vec<_> = ["backup/save", "export", "update/download", "system/reboot"].iter().map(|c| ran(&s, c).expect(c)).collect();
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{name}: {order:?}");
        assert_eq!(saved(&web).len(), if s.v6 { 1 } else { 2 }, "{name}: version 6 hands over only the small RSC");
        // The new version brings new firmware, which is a button of its own.
        wait_for("the check after the update", || web.card(0)["update"]["firmware-available"] == true && web.card(0)["last"]["version"].as_str().unwrap().contains("27") | s.v6);
        s.commands.lock().unwrap().clear();
        wait_for("free again", || confirm(&web, json!({"devices": ["a"], "kind": "firmware"})).0 == 200);
        let (states, q) = finished(&web);
        assert_eq!(states, "a=updated", "{name}: {q}");
        assert!(ran(&s, "export") < ran(&s, "routerboard/upgrade") && ran(&s, "backup/save") < ran(&s, "routerboard/upgrade"), "{name}");
        let board = s.menus.lock().unwrap()["system/routerboard"].clone();
        assert_eq!(board["current-firmware"], board["upgrade-firmware"], "{name}");
        wait_for("the firmware is current", || web.card(0)["update"]["firmware-available"] == false);
        let (_, plan) = web.api("POST", "plan", json!({"devices": ["a"], "kind": "firmware"}));
        assert!(plan["problem"].as_str().unwrap().contains("No newer firmware"), "{plan}");
    }
}

#[test]
fn nothing_is_updated_without_a_backup() {
    for (v6, proto) in [(false, Proto::Https), (false, Proto::Api), (true, Proto::ApiSsl)] {
        for (n, (fault, menu)) in [("empty-file", ""), ("short-read", ""), ("", "system/backup"), ("", "export")].into_iter().enumerate() {
            // Version 6 cannot copy its files, so only the router itself can fail there.
            if v6 && fault == "short-read" {
                continue;
            }
            let (a, b) = (Sim::open(false, v6, proto), Sim::open(true, v6, proto));
            let web = update_web(&format!("no-backup-{v6}-{}-{n}", proto as usize), &[("a", &a), ("b", &b)]);
            with_new_firmware(&a);
            look(&web, "a");
            look(&web, "b");
            a.faults.lock().unwrap().push(fault);
            a.forbidden.lock().unwrap().extend(Some(menu.to_string()).filter(|m| !m.is_empty()));
            assert_eq!(web.api("PUT", "hub", json!({"hub": "none"})).0, 200);
            for what in [json!({"devices": ["a"]}), json!({"devices": ["a"], "kind": "firmware"}), json!({"devices": ["a", "b"], "test": "a"})] {
                wait_for("free", || confirm(&web, what.clone()).0 == 200);
                let (states, q) = finished(&web);
                assert!(states.starts_with("a=failed") && !states.contains("updated"), "{what}: {q}");
                assert!(q["steps"][0]["text"].as_str().unwrap().starts_with("Not updated, because the "), "{q}");
                assert!(untouched(&a) && untouched(&b), "{what}");
                wait_for("free", || web.api("POST", "updates/check", json!({"device": "a"})).0 == 200);
            }
        }
    }
}

#[test]
fn the_queue_goes_in_order() {
    let sims = [Sim::open(false, false, Proto::ApiSsl), Sim::open(true, true, Proto::Api), Sim::start(false, true), Sim::start(true, false)];
    let web = update_web("queue-order", &[("hub", &sims[0]), ("old", &sims[1]), ("t", &sims[2]), ("left", &sims[3])]);
    for id in ["hub", "old", "t", "left"] {
        look(&web, id);
    }
    let what = json!({"devices": ["hub", "old", "t"], "test": "t"});
    let (_, plan) = web.api("POST", "plan", what.clone());
    assert!(plan["problem"].as_str().unwrap().contains("Choose the WireGuard hub"), "{plan}");
    assert_eq!(web.api("POST", "queue", json!({"devices": ["hub", "old", "t"], "test": "t", "steps": plan["steps"]})).0, 400);
    assert_eq!(web.api("PUT", "hub", json!({"hub": "nobody"})).0, 404);
    assert_eq!(web.api("PUT", "hub", json!({"hub": "hub"})).0, 200);
    assert_eq!(Store::open(&web.dir).unwrap().data.hub, "hub", "kept after a restart");
    let (_, plan) = web.api("POST", "plan", what.clone());
    let copied: Vec<bool> = plan["steps"].as_array().unwrap().iter().map(|s| s["copied"].as_bool().unwrap()).collect();
    assert_eq!(copied, [true, false, true], "the confirmation says where the backups stay");
    assert!(plan["warnings"].to_string().contains("WireGuard routers also need an update and are not chosen: left"), "{plan}");
    // Something else than what was confirmed is not started.
    let mut wrong = what.clone();
    wrong["steps"] = plan["steps"].clone();
    wrong["steps"][1]["to"] = "6.49.20".into();
    assert_eq!(web.api("POST", "queue", wrong).0, 409);
    assert!(sims.iter().all(|s| untouched(s)));

    let dns = web.rows("dns", "hub")[0].clone();
    assert_eq!(confirm(&web, what.clone()).0, 200);
    // Waiting routers are kept free of other work, and there is only one queue.
    assert_eq!(web.change("dns", "edit", "hub", &dns, json!({"values": {"servers": "9.9.9.9"}})).0, 409);
    assert_eq!(web.api("DELETE", "devices/hub", Value::Null).0, 409);
    assert_eq!(confirm(&web, what).0, 409);
    let (states, q) = finished(&web);
    assert_eq!(states, "t=updated old=updated hub=updated", "{q}");
    let (_, log) = web.api("GET", "log?q=RouterOS+update", Value::Null);
    let order: Vec<&str> = log["lines"].as_array().unwrap().iter().rev().filter_map(|l| l["device"].as_str()).collect();
    assert_eq!(order, ["t", "old", "hub"], "{log}");
    assert!(sims[1].menus.lock().unwrap()["system/resource"]["version"].as_str().unwrap().starts_with("6.49.19"));
    assert!(untouched(&sims[3]));
    // A removed hub has to be chosen again.
    wait_for("free", || web.api("DELETE", "devices/hub", Value::Null).0 == 200);
    assert_eq!(web.api("GET", "updates", Value::Null).1["hub"], "");
}

#[test]
fn the_queue_stops_at_the_first_failure() {
    let cases = [("no-download", "", "The download failed: ERROR: not enough disk space"), ("wrong-version", "", "came back on 7.1 instead of 7.27"), ("never-back", "", "did not come back"),
        ("no-restart", "", "still on 7.26"), ("", "system/reboot", "refused to restart"), ("", "system/package/update/download", "did not start")];
    for (n, (fault, menu, text)) in cases.into_iter().enumerate() {
        let proto = [Proto::Https, Proto::Api][n % 2];
        let (a, b) = (Sim::open(false, false, proto), Sim::open(true, false, proto));
        let web = update_web(&format!("queue-fails-{n}"), &[("b", &b), ("t", &a)]);
        web.api("PUT", "hub", json!({"hub": "none"}));
        look(&web, "t");
        look(&web, "b");
        a.faults.lock().unwrap().push(fault);
        a.forbidden.lock().unwrap().extend(Some(menu.to_string()).filter(|m| !m.is_empty()));
        assert_eq!(confirm(&web, json!({"devices": ["b", "t"], "test": "t"})).0, 200);
        let (states, q) = finished(&web);
        assert_eq!(states, "t=failed b=cancelled", "{fault}{menu}: {q}");
        assert!(q["steps"][0]["text"].as_str().unwrap().contains(text), "{q}");
        assert!(q["steps"][1]["text"].as_str().unwrap().contains("because t failed"), "{q}");
        assert!(untouched(&b) && ran(&b, "backup/save").is_none());
    }
    // The router now offers another version than the confirmed one.
    let a = Sim::start(false, false);
    let web = update_web("queue-newer", &[("a", &a)]);
    look(&web, "a");
    set_newest(&a, "7.28");
    assert_eq!(confirm(&web, json!({"devices": ["a"]})).0, 200);
    let (states, q) = finished(&web);
    assert!(states == "a=failed" && q["steps"][0]["text"].as_str().unwrap().contains("now offers 7.28, but 7.27 was confirmed"), "{q}");
    assert!(untouched(&a));
    // Nobody heard whether the firmware was written.
    let a = Sim::start(false, false);
    let web = update_web("queue-lost", &[("a", &a)]);
    with_new_firmware(&a);
    look(&web, "a");
    a.faults.lock().unwrap().push("lost-upgrade");
    assert_eq!(confirm(&web, json!({"devices": ["a"], "kind": "firmware"})).0, 200);
    let (states, q) = finished(&web);
    assert_eq!(states, "a=unknown", "{q}");
    assert!(ran(&a, "system/reboot").is_none(), "no restart after an unknown result");
}

#[test]
fn stop_finishes_one_and_cancels_the_rest() {
    let (a, b) = (Sim::start(false, false), Sim::start(true, true));
    let web = update_web("queue-stop", &[("a", &a), ("b", &b)]);
    *a.restart.lock().unwrap() = Duration::from_millis(900);
    web.api("PUT", "hub", json!({"hub": "none"}));
    look(&web, "a");
    look(&web, "b");
    assert_eq!(web.api("POST", "queue/stop", Value::Null).0, 409, "nothing runs");
    assert_eq!(confirm(&web, json!({"devices": ["a", "b"], "test": "a"})).0, 200);
    wait_for("the restart", || ran(&a, "system/reboot").is_some());
    let (status, q) = web.api("POST", "queue/stop", Value::Null);
    assert_eq!((status, &q["active"], &q["steps"][1]["state"]), (200, &json!(true), &json!("cancelled")), "{q}");
    // The cancelled router is free at once. Another queue has to wait for the one that still runs.
    assert_eq!(web.change("dns", "edit", "b", &web.rows("dns", "b")[0], json!({"values": {"servers": "9.9.9.8"}})).0, 200);
    assert_eq!(confirm(&web, json!({"devices": ["b"]})).0, 409);
    let (states, _) = finished(&web);
    assert_eq!(states, "a=updated b=cancelled");
    assert!(untouched(&b));
}

/// A new queue may start while the thread of the old one still looks at its last router. That thread must not help with it.
#[test]
fn two_queues_never_run_at_once() {
    let (a, b, c) = (Sim::start(false, false), Sim::start(true, true), Sim::start(false, true));
    let web = update_web("queue-twice", &[("a", &a), ("b", &b), ("c", &c)]);
    web.api("PUT", "hub", json!({"hub": "none"}));
    for id in ["a", "b", "c"] {
        look(&web, id);
    }
    *a.restart.lock().unwrap() = Duration::from_millis(600);
    *b.restart.lock().unwrap() = Duration::from_millis(1800);
    assert_eq!(confirm(&web, json!({"devices": ["a"]})).0, 200);
    wait_for("the restart", || ran(&a, "system/reboot").is_some());
    *a.late.lock().unwrap() = Some(("check-for-updates".into(), Duration::from_millis(900)));
    assert_eq!(finished(&web).0, "a=updated");
    assert_eq!(confirm(&web, json!({"devices": ["b", "c"], "test": "b"})).0, 200);
    wait_for("the old thread is done", || a.late.lock().unwrap().is_none() && web.api("POST", "backup", json!({"device": "a", "kind": "rsc"})).0 == 200);
    std::thread::sleep(Duration::from_millis(200));
    let q = queue(&web);
    assert_eq!((&q["steps"][0]["state"], &q["steps"][1]["state"]), (&json!("running"), &json!("waiting")), "{q}");
    assert_eq!(finished(&web).0, "b=updated c=updated");
}

#[test]
fn an_interrupted_queue_is_not_continued() {
    let dir = folder("queue-cut");
    std::fs::create_dir_all(&dir).unwrap();
    let step = |id: &str, state: &str| json!({"device": id, "name": id, "client": "First", "state": state, "text": "Waiting for the restart"});
    let cut = json!({"kind": "routeros", "ended": null, "steps": [step("a", "updated"), step("b", "running"), step("c", "waiting")]});
    std::fs::write(dir.join("queue.json"), cut.to_string()).unwrap();
    let log = mt_web::log::Log::open(&dir);
    let q = mt_web::queue::Queue::open(&dir, &log).view();
    let states: Vec<&str> = q["steps"].as_array().unwrap().iter().map(|s| s["state"].as_str().unwrap()).collect();
    assert_eq!((states, &q["active"], q["ended"].is_u64()), (vec!["updated", "unknown", "cancelled"], &json!(false), true));
    assert_eq!(log.find("cut off", false, &|_| true)["count"], 2);
    // Once told, it is not told again.
    mt_web::queue::Queue::open(&dir, &log);
    assert_eq!(log.find("cut off", false, &|_| true)["count"], 2);
}

#[test]
fn routers_are_checked_for_updates_by_themselves() {
    let a = Sim::start(false, false);
    let web = Web::with("daily", &[("a", &a)], Limits { check_often: Duration::from_millis(200), ..Limits::default() });
    web.log_in();
    App::watch(&web.app);
    wait_for("the first check", || web.card(0)["update"]["state"] == "available");
    let n = || a.commands.lock().unwrap().iter().filter(|c| c.ends_with("check-for-updates")).count();
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(n(), 1, "and not again before a day is over");
}

/// Answer 11: the page chooses 1000, 2000, 3000, 5000 or 10000 lines. The default is 1000.
#[test]
fn log_size_is_chosen_in_the_page() {
    let web = Web::start("log-size", &[]);
    let (_, v) = web.api("GET", "log", Value::Null);
    assert_eq!((&v["keep"], &v["sizes"]), (&json!(1000), &json!([1000, 2000, 3000, 5000, 10000])), "{v}");
    // Others are refused, and so is a change without a login.
    assert_eq!(web.api("PUT", "settings", json!({"log_lines": 1500})).0, 400);
    let stranger = Web::with("log-size-stranger", &[], Limits::default());
    assert_eq!(stranger.api("PUT", "settings", json!({"log_lines": 3000})).0, 401);
    // 3000 is saved and survives a restart.
    let (status, v) = web.api("PUT", "settings", json!({"log_lines": 3000}));
    assert_eq!((status, &v["deleted"]), (200, &json!(0)), "{v}");
    let saved: Value = serde_json::from_slice(&std::fs::read(web.dir.join("settings.json")).unwrap()).unwrap();
    assert_eq!(saved["log_lines"], 3000);
    let log = mt_web::log::Log::open(&web.dir);
    assert_eq!(log.size().0, 3000);
    // The change is logged.
    assert_eq!(web.api("GET", "log?q=log+size+changed", Value::Null).1["count"], 1);
    // Fill it to 2,500 lines, then go down to 1,000: the oldest lines go at once.
    for n in 0..2500 {
        log.add(json!({"action": format!("filler {n}"), "result": "ok"}));
    }
    drop(log);
    let web = Web::start("log-size-again", &[]);
    std::fs::copy(folder_file("log-size", "log.jsonl"), web.dir.join("log.jsonl")).unwrap();
    std::fs::copy(folder_file("log-size", "settings.json"), web.dir.join("settings.json")).unwrap();
    let log = mt_web::log::Log::open(&web.dir);
    let (keep, stored) = log.size();
    assert_eq!(keep, 3000);
    assert!(stored > 2500, "{stored}");
    assert_eq!(log.set_size(1000).unwrap(), stored - 1000);
    let lines = std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap();
    assert_eq!(lines.lines().count(), 1000);
    assert!(lines.contains("filler 2499") && !lines.contains("filler 1499\""));
    // The search never shows more than the chosen size, even if the file is longer for a moment.
    let found = log.find("filler", false, &|_| true);
    assert_eq!((&found["count"], &found["keep"]), (&json!(1000), &json!(1000)));
    let mut long = lines.clone();
    for n in 0..100 {
        long.push_str(&format!("{}\n", json!({"time": "x", "action": format!("extra {n}")})));
    }
    std::fs::write(web.dir.join("log.jsonl"), long).unwrap();
    assert_eq!(log.find("", false, &|_| true)["count"], 1000);
}

fn folder_file(name: &str, file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name).join(file)
}

/// Answer 12: no resume, but the page shows clearly what was updated, what failed and what was not started.
#[test]
fn a_cut_queue_is_shown_clearly_and_can_be_dismissed() {
    let (a, b, c) = (Sim::start(false, false), Sim::start(false, false), Sim::start(false, false));
    let web = Web::start("queue-cut-page", &[("a", &a), ("b", &b), ("c", &c)]);
    for id in ["a", "b", "c"] {
        assert_eq!(web.check(id).0, 200);
    }
    let version = web.card(1)["last"]["version"].clone();
    assert!(version.is_string(), "{version}");
    let step = |id: &str, state: &str| json!({"device": id, "name": id, "client": "First", "from": "7.26", "to": "7.27", "state": state, "text": "Downloading RouterOS"});
    let cut = json!({"run": "q1", "kind": "routeros", "started": 1, "ended": null, "stopped": false,
        "steps": [step("a", "updated"), step("b", "running"), step("c", "waiting")]});
    std::fs::write(web.dir.join("queue.json"), cut.to_string()).unwrap();
    let asked = b.requests.load(Ordering::SeqCst);

    let web = web.restarted(Limits::default());
    web.log_in();
    let q = web.api("GET", "updates", Value::Null).1["queue"].clone();
    let states: Vec<&str> = q["steps"].as_array().unwrap().iter().map(|s| s["state"].as_str().unwrap()).collect();
    assert_eq!(states, ["updated", "unknown", "cancelled"], "{q}");
    assert!(q["cut"].is_u64() && q["seen"].is_null() && q["active"] == false, "{q}");
    assert!(q["steps"][0]["now"].is_null() && q["steps"][2]["now"].is_null(), "only on failed and unknown rows");
    assert_eq!(q["steps"][2]["text"], "Not started, because this program stopped");
    assert_eq!(b.requests.load(Ordering::SeqCst), asked, "nothing is sent to the router, nothing continues");
    // The next background check fills in the version the router has now.
    assert_eq!(web.check("b").0, 200);
    let q = web.api("GET", "updates", Value::Null).1["queue"].clone();
    assert_eq!((&q["steps"][1]["now"], q["steps"][1]["checked"].is_u64()), (&version, true), "the version of the last check");

    let (status, q) = web.api("POST", "queue/dismiss", Value::Null);
    assert!(status == 200 && q["seen"].is_u64(), "{q}");
    let again = web.restarted(Limits::default());
    again.log_in();
    let q2 = again.api("GET", "updates", Value::Null).1["queue"].clone();
    assert_eq!((&q2["cut"], &q2["seen"]), (&q["cut"], &q["seen"]), "Dismiss is saved and the queue is not cut twice");
}

/// Answer 2: `mt-web use-cert CERT KEY` makes your own certificate easy to use, and it survives updates.
#[test]
fn use_cert_copies_checks_and_sets_your_own_certificate() {
    let dir = folder("use-cert");
    std::fs::create_dir_all(dir.join("data")).unwrap();
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let conf = dir.join("mt-web.conf");
    let settings = format!("# my notes\nMT_WEB_PORT={port}\nMT_WEB_DATA={}\nMT_WEB_IDLE_MINUTES=45\n#MT_WEB_CERT=/etc/mt-web/cert.pem\n", dir.join("data").display());
    std::fs::write(&conf, &settings).unwrap();
    let pair = |name: &str| {
        let own = rcgen::generate_simple_self_signed(vec!["routers.example".into()]).unwrap();
        let (cert, key) = (dir.join(format!("{name}.crt")), dir.join(format!("{name}.key")));
        std::fs::write(&cert, own.cert.pem()).unwrap();
        std::fs::write(&key, own.key_pair.serialize_pem()).unwrap();
        (cert, key, fingerprint(own.cert.der()))
    };
    let (cert, key, print) = pair("mine");
    let (_, other_key, _) = pair("other");
    let run = |args: &[&std::ffi::OsStr]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_mt-web")).args(args).arg("--config").arg(&conf).output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr))
    };
    let tls_dir = dir.join("data").join("tls");

    // A key that does not belong to the certificate changes nothing.
    let (ok, text) = run(&["use-cert".as_ref(), cert.as_os_str(), other_key.as_os_str()]);
    assert!(!ok && text.contains("Nothing was changed"), "{text}");
    assert_eq!(std::fs::read_to_string(&conf).unwrap(), settings);
    assert!(!tls_dir.join("own-cert.pem").exists() && !tls_dir.join("own-key.pem").exists());
    assert!(std::fs::read_dir(&tls_dir).map_or(true, |d| d.flatten().all(|f| !f.file_name().to_string_lossy().ends_with(".new"))), "no leftovers");
    // A missing file changes nothing either.
    let (ok, _) = run(&["use-cert".as_ref(), cert.as_os_str(), dir.join("missing.key").as_os_str()]);
    assert!(!ok);
    assert_eq!(std::fs::read_to_string(&conf).unwrap(), settings);

    // A matching pair is copied and set. Every other line stays.
    let (ok, text) = run(&["use-cert".as_ref(), cert.as_os_str(), key.as_os_str()]);
    assert!(ok, "{text}");
    assert!(text.contains(&print) && text.contains("sudo systemctl restart mt-web"), "{text}");
    let (own_cert, own_key) = (tls_dir.join("own-cert.pem"), tls_dir.join("own-key.pem"));
    assert_eq!(std::fs::read(&own_cert).unwrap(), std::fs::read(&cert).unwrap());
    assert_eq!(std::fs::read(&own_key).unwrap(), std::fs::read(&key).unwrap());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for f in [&own_cert, &own_key] {
            assert_eq!(std::fs::metadata(f).unwrap().permissions().mode() & 0o777, 0o600, "{}", f.display());
        }
    }
    let now = std::fs::read_to_string(&conf).unwrap();
    for line in settings.lines() {
        assert!(now.lines().any(|l| l == line), "kept: {line}");
    }
    let config = Config::read(&conf).unwrap();
    assert_eq!(config.cert, Some((std::path::absolute(&own_cert).unwrap(), std::path::absolute(&own_key).unwrap())));
    // The originals may go away: the copies in the data folder are used.
    std::fs::remove_file(&cert).unwrap();
    std::fs::remove_file(&key).unwrap();
    let (ok, text) = run(&["fingerprint".as_ref()]);
    assert!(ok && text.trim() == print, "{text}");

    // The server serves exactly that certificate.
    let (server, _) = tls::load(&config).unwrap();
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    let app = Arc::new(App::new(&config, false).unwrap());
    std::thread::spawn(move || server::run(app, listener, server));
    let connector = native_tls::TlsConnector::builder().danger_accept_invalid_certs(true).danger_accept_invalid_hostnames(true).build().unwrap();
    let tls = connector.connect("127.0.0.1", TcpStream::connect(("127.0.0.1", port)).unwrap()).unwrap();
    let served = tls.peer_certificate().unwrap().unwrap().to_der().unwrap();
    assert_eq!(fingerprint(&served), print);

    // Running it again replaces the pair, and the settings still name each file once.
    let (cert2, key2, print2) = pair("renewed");
    let (ok, text) = run(&["use-cert".as_ref(), cert2.as_os_str(), key2.as_os_str()]);
    assert!(ok && text.contains(&print2), "{text}");
    let now = std::fs::read_to_string(&conf).unwrap();
    assert_eq!((now.matches("\nMT_WEB_CERT=").count(), now.matches("\nMT_WEB_KEY=").count()), (1, 1), "{now}");
}

// ---- your own certificate on a router ----

/// A new certificate for `name`: PEM certificate, PEM key and SHA-256 fingerprint.
fn pem_pair(name: &str) -> (String, String, String) {
    let c = rcgen::generate_simple_self_signed(vec![name.into()]).unwrap();
    (c.cert.pem(), c.key_pair.serialize_pem(), fingerprint(c.cert.der()))
}

fn cert_web(name: &str, s: &Sim) -> Web {
    let web = Web::with(name, &[("a", s)], Limits { cert_probe: Duration::from_secs(2), ..Limits::default() });
    web.log_in();
    web
}

fn push_cert(web: &Web, cert: &str, key: &str, passphrase: &str) -> (u16, Value) {
    web.api("POST", "devices/a/router-cert", json!({"source": "upload", "cert": cert, "key": key, "passphrase": passphrase}))
}

/// What the router serves on a port, seen by a fresh handshake.
fn served(port: u16) -> String {
    mt_web::client::probe("127.0.0.1", port).unwrap()
}

fn www_ssl(s: &Sim) -> Value {
    mt_web::secure::service(&s.menus.lock().unwrap()["ip/service"], "www-ssl").unwrap().clone()
}

fn cert_rows(s: &Sim) -> Vec<Value> {
    s.menus.lock().unwrap()["certificate"].as_array().unwrap().clone()
}

/// Nothing from this run is left: www-ssl uses the old certificate, which is still there, and no custom rows or PEM files.
fn nothing_left(s: &Sim) {
    assert_eq!(www_ssl(s)["certificate"], "mt-overseer-https");
    let names: Vec<String> = cert_rows(s).iter().map(|r| r["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(names, ["mt-overseer-ca", "mt-overseer-https"]);
    assert!(!s.files.lock().unwrap().keys().any(|f| f.ends_with(".pem")));
}

fn steps(v: &Value) -> String {
    v["steps"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect::<Vec<_>>().join("\n")
}

#[test]
fn router_cert_over_https_switches_and_repins() {
    let a = Sim::start(false, true);
    let web = cert_web("rc-https", &a);
    let old = a.fingerprint.clone().unwrap();
    assert_eq!(served(a.port), old);
    let (cert, key, print) = pem_pair("router.example");
    let (status, v) = push_cert(&web, &cert, &key, "");
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["fingerprint"], print.as_str());
    let s = steps(&v);
    for want in ["connected", "www-ssl now uses mt-overseer-https on port", "(1 certificate, 1 key)", "key present and fingerprint matches", "www-ssl set",
        "the router now serves the new certificate", "this page now trusts the new fingerprint"] {
        assert!(s.contains(want), "{want}: {s}");
    }
    assert_eq!(served(a.port), print);
    assert!(www_ssl(&a)["certificate"].as_str().unwrap().starts_with("custom-"));
    let new = cert_rows(&a).into_iter().find(|r| r["fingerprint"] == print.as_str()).unwrap();
    assert_eq!((&new["private-key"], &new["name"]), (&json!("true"), &v["new"]));
    assert!(cert_rows(&a).iter().any(|r| r["name"] == "mt-overseer-https"), "the old one is kept");
    assert_eq!(Store::open(&web.dir).unwrap().data.devices[0].fingerprint, Some(print.clone()));
    let (status, v) = web.check("a");
    assert_eq!(status, 200, "{v}");
    // The key went as text, so no file was made.
    assert!(!a.files.lock().unwrap().keys().any(|f| f.ends_with(".pem")));
    // The same certificate again changes nothing.
    let (status, v) = push_cert(&web, &cert, &key, "");
    assert_eq!(status, 400, "{v}");
    assert!(v["error"].as_str().unwrap().contains("already serves"), "{v}");
}

#[test]
fn router_cert_over_api_ssl_switches_without_repin() {
    let a = Sim::open(false, false, Proto::ApiSsl);
    let web = cert_web("rc-api-ssl", &a);
    let port: u16 = www_ssl(&a)["port"].as_str().unwrap().parse().unwrap();
    let (cert, key, print) = pem_pair("router.example");
    let (status, v) = push_cert(&web, &cert, &key, "");
    assert_eq!(status, 200, "{v}");
    assert!(!steps(&v).contains("trusts the new fingerprint"), "{v}");
    assert_eq!(served(port), print);
    // API-SSL keeps its certificate, and so does this page's pin.
    assert_eq!(served(a.port), a.fingerprint.clone().unwrap());
    assert_eq!(Store::open(&web.dir).unwrap().data.devices[0].fingerprint, a.fingerprint);
    assert_eq!(web.check("a").0, 200);
}

#[test]
fn router_cert_wrong_key_is_refused_before_any_call() {
    let a = Sim::start(false, true);
    let web = cert_web("rc-wrong-key", &a);
    let (cert, _, _) = pem_pair("router.example");
    let (_, other, _) = pem_pair("other.example");
    let (status, v) = push_cert(&web, &cert, &other, "");
    assert_eq!(status, 400, "{v}");
    assert!(v["error"].as_str().unwrap().contains("do not belong together"), "{v}");
    for (c, k, why) in [("", &other, "no PEM certificate"), (&cert, &String::new(), "No private key"), ("MIIB not pem", &other, "no PEM certificate")] {
        let (status, v) = push_cert(&web, c, k, "");
        assert_eq!(status, 400, "{v}");
        assert!(v["error"].as_str().unwrap().contains(why), "{why}: {v}");
    }
    let big = format!("{cert}{}", cert.repeat(60));
    let (_, key, _) = pem_pair("x");
    let (status, v) = push_cert(&web, &big, &key, "");
    assert_eq!(status, 400, "{v}");
    // Nothing reached the router: no command, no new certificate.
    assert!(a.commands.lock().unwrap().is_empty(), "{:?}", a.commands.lock().unwrap());
    nothing_left(&a);
}

#[test]
fn router_cert_encrypted_key_needs_passphrase() {
    let a = Sim::start(false, true);
    let web = cert_web("rc-encrypted", &a);
    let (cert, _, print) = pem_pair("router.example");
    let key = "-----BEGIN ENCRYPTED PRIVATE KEY-----\nMIIFHDBOBgkqhkiG9w0BBQ0wQTApBgkqhkiG9w0BBQwwHAQI\n-----END ENCRYPTED PRIVATE KEY-----\n";
    let (status, v) = push_cert(&web, &cert, key, "");
    assert_eq!(status, 400, "{v}");
    assert!(v["error"].as_str().unwrap().contains("passphrase"), "{v}");
    let (status, v) = web.api("POST", "devices/a/router-cert", json!({"source": "upload", "cert": cert, "key": key, "passphrase": "key-Secret-42", "check": true}));
    assert_eq!(status, 200, "{v}");
    assert_eq!((&v["encrypted"], &v["fingerprint"]), (&json!(true), &json!(print)));
    // The simulated router cannot decrypt it, like a wrong passphrase: the key is missing, so nothing is switched.
    let (status, v) = push_cert(&web, &cert, key, "key-Secret-42");
    assert_eq!(status, 502, "{v}");
    assert!(v["error"].as_str().unwrap().contains("Is the passphrase right?"), "{v}");
    nothing_left(&a);
}

#[test]
fn router_cert_rolls_back_when_router_ignores_switch() {
    let a = Sim::start(false, true);
    let web = cert_web("rc-ignored", &a);
    a.faults.lock().unwrap().push("ignore-switch");
    let (cert, key, _) = pem_pair("router.example");
    let (status, v) = push_cert(&web, &cert, &key, "");
    assert_eq!(status, 502, "{v}");
    assert!(v["error"].as_str().unwrap().contains("the old one was put back"), "{v}");
    let s = steps(&v);
    assert!(s.contains("check failed") && s.contains("set back to mt-overseer-https \u{2192} old certificate served again"), "{s}");
    assert_eq!(served(a.port), a.fingerprint.clone().unwrap());
    assert_eq!(Store::open(&web.dir).unwrap().data.devices[0].fingerprint, a.fingerprint);
    nothing_left(&a);
    assert_eq!(web.check("a").0, 200);
}

#[test]
fn router_cert_without_key_flag_does_not_switch() {
    let a = Sim::start(false, true);
    let web = cert_web("rc-no-key", &a);
    a.faults.lock().unwrap().push("no-key");
    let (cert, key, _) = pem_pair("router.example");
    let (status, v) = push_cert(&web, &cert, &key, "");
    assert_eq!(status, 502, "{v}");
    assert!(v["error"].as_str().unwrap().contains("not its key"), "{v}");
    assert!(!steps(&v).contains("www-ssl set"), "{v}");
    assert!(!a.commands.lock().unwrap().iter().any(|c| c.starts_with("ip/service")));
    nothing_left(&a);
}

#[test]
fn router_cert_falls_back_to_file_when_pem_unknown() {
    let a = Sim::start(false, true);
    let web = cert_web("rc-file", &a);
    a.faults.lock().unwrap().push("no-pem");
    let (cert, key, print) = pem_pair("router.example");
    let (status, v) = push_cert(&web, &cert, &key, "");
    assert_eq!(status, 200, "{v}");
    assert!(steps(&v).contains("files are used"), "{v}");
    assert!(a.commands.lock().unwrap().iter().any(|c| c == "file"), "a file was made");
    assert!(!a.files.lock().unwrap().keys().any(|f| f.ends_with(".pem")), "and deleted by the import");
    assert_eq!(served(a.port), print);
}

#[test]
fn router_cert_refused_on_routeros_6() {
    let a = Sim::open(false, true, Proto::ApiSsl);
    let web = cert_web("rc-v6", &a);
    let (cert, key, _) = pem_pair("router.example");
    let (status, v) = push_cert(&web, &cert, &key, "");
    assert_eq!((status, &v["kind"]), (400, &json!("unsupported")), "{v}");
    assert!(v["error"].as_str().unwrap().contains("WinBox"), "{v}");
    assert!(a.commands.lock().unwrap().is_empty());
}

#[test]
fn router_cert_refused_on_plain_connection() {
    let a = Sim::start(false, false);
    let web = cert_web("rc-plain", &a);
    let (cert, key, _) = pem_pair("router.example");
    let (status, v) = push_cert(&web, &cert, &key, "");
    assert_eq!(status, 400, "{v}");
    assert!(v["error"].as_str().unwrap().contains("Enable HTTPS first"), "{v}");
    assert!(a.commands.lock().unwrap().is_empty());
}

#[test]
fn router_cert_log_has_no_secrets() {
    let a = Sim::start(false, true);
    let web = cert_web("rc-log", &a);
    let (cert, key, print) = pem_pair("router.example");
    assert_eq!(push_cert(&web, &cert, &key, "").0, 200);
    let encrypted = "-----BEGIN ENCRYPTED PRIVATE KEY-----\nMIIFHDBOBgkqhkiG9w0BBQ0wQTApBgkqhkiG9w0BBQwwHAQI\n-----END ENCRYPTED PRIVATE KEY-----\n";
    let (cert2, _, _) = pem_pair("second.example");
    assert_eq!(push_cert(&web, &cert2, encrypted, "key-Secret-42").0, 502);
    let log = std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap();
    assert!(log.contains("HTTPS certificate replaced") && log.contains(&print), "{log}");
    let key_line = key.lines().nth(1).unwrap();
    for secret in ["BEGIN", "key-Secret-42", key_line, "MIIFHDBOBgkqhkiG9w0BBQ0w"] {
        assert!(!log.contains(secret), "{secret} in the log");
    }
    let (status, v) = web.api("GET", "log?q=certificate+replaced", Value::Null);
    assert_eq!((status, v["count"].as_u64()), (200, Some(2)), "{v}");
}

#[test]
fn router_cert_webpage_source_needs_use_cert() {
    let a = Sim::start(false, true);
    let web = cert_web("rc-webpage-none", &a);
    assert_eq!(web.api("GET", "info", Value::Null).1["webpage-cert"], false);
    let (status, v) = web.api("POST", "devices/a/router-cert", json!({"source": "webpage"}));
    assert_eq!(status, 400, "{v}");
    assert!(v["error"].as_str().unwrap().contains("use-cert"), "{v}");

    // With its own certificate, this page can hand the same one to the router.
    // The test client trusts tls/cert.pem for the name localhost, so the page's own certificate is put there.
    let (cert, key, print) = pem_pair("localhost");
    let b = Sim::start(false, true);
    let web = Web::with_config("rc-webpage", &[("a", &b)], Limits { cert_probe: Duration::from_secs(2), ..Limits::default() }, "", |config, dir| {
        std::fs::create_dir_all(dir.join("tls")).unwrap();
        let (c, k) = (dir.join("tls/cert.pem"), dir.join("tls/key.pem"));
        std::fs::write(&c, &cert).unwrap();
        std::fs::write(&k, &key).unwrap();
        config.cert = Some((c, k));
    });
    web.log_in();
    assert_eq!(web.api("GET", "info", Value::Null).1["webpage-cert"], true);
    let (status, v) = web.api("POST", "devices/a/router-cert", json!({"source": "webpage", "check": true}));
    assert_eq!((status, &v["fingerprint"]), (200, &json!(print)), "{v}");
    let (status, v) = web.api("POST", "devices/a/router-cert", json!({"source": "webpage"}));
    assert_eq!(status, 200, "{v}");
    assert_eq!(served(b.port), print);
}

// ---- updates page data ----
// What the page "Updates and backups" reads: GET updates, GET backups and GET info, in the states a real server meets.

/// The shapes web/app.js relies on: `checks` an object, `queue` null or an object with a `steps` list, `files` a list.
fn page_shapes(web: &Web) -> (Value, Value, Value) {
    let (s1, updates) = web.api("GET", "updates", Value::Null);
    let (s2, backups) = web.api("GET", "backups", Value::Null);
    let (s3, info) = web.api("GET", "info", Value::Null);
    assert_eq!((s1, s2, s3), (200, 200, 200), "{updates} {backups} {info}");
    assert!(updates["checks"].is_object(), "checks: {updates}");
    let q = &updates["queue"];
    assert!(q.is_null() || (q.is_object() && q["steps"].is_array()), "queue: {q}");
    assert!(backups["files"].is_array() && backups["bytes"].is_u64() && backups["folder"].is_string(), "backups: {backups}");
    assert!(info["devices"].is_array() && info["clients"].is_array(), "info: {info}");
    (updates, backups, info)
}

fn form_at(name: &str, client: &str, host: &str) -> Value {
    json!({"name": name, "client": client, "location": "Hall", "label": "Public IP", "host": host, "port": 8729, "proto": "api-ssl", "user": "x", "password": "y"})
}

#[test]
fn updates_with_no_routers() {
    let web = Web::start("upd-none", &[]);
    let (updates, backups, info) = page_shapes(&web);
    assert_eq!((&updates["checks"], &updates["queue"]), (&json!({}), &Value::Null));
    assert_eq!((&backups["files"], &backups["bytes"]), (&json!([]), &json!(0)));
    assert_eq!(info["devices"], json!([]));
}

#[test]
fn updates_after_first_router_added() {
    let web = Web::start("upd-first", &[]);
    // A documentation address (TEST-NET-1): nothing answers there.
    let (status, d) = web.api("POST", "devices", form_at("Test router", "Test client", "192.0.2.1"));
    assert_eq!(status, 200, "{d}");
    let id = d["id"].as_str().unwrap();
    let (updates, _, info) = page_shapes(&web);
    assert_eq!(updates["checks"], json!({ id: null }), "not checked yet");
    assert_eq!(info["devices"].as_array().unwrap().len(), 1);
}

#[test]
fn odd_queue_files_are_no_queue() {
    let first = Web::start("upd-queue", &[]);
    for odd in ["null", "{}", r#"{"steps":null}"#, r#"{"run":"x"}"#, r#"{"steps":{"a":1}}"#, "[]", "\"text\"", "not json"] {
        std::fs::write(first.dir.join("queue.json"), odd).unwrap();
        let web = first.restarted(Limits::default());
        web.log_in();
        let (updates, _, _) = page_shapes(&web);
        assert_eq!(updates["queue"], Value::Null, "{odd}");
        // Dismiss on no queue changes nothing and writes no file that looks like a queue.
        assert_eq!(web.api("POST", "queue/dismiss", Value::Null).0, 200, "{odd}");
        assert_eq!(page_shapes(&web).0["queue"], Value::Null, "{odd}");
    }
    // A queue of the right shape is still read, and one cut off by a restart is shown as such.
    let good = json!({"run": "q1", "kind": "routeros", "started": 1, "ended": null, "stopped": false,
        "steps": [{"device": "gone", "name": "Old", "client": "First", "from": "7.1", "to": "7.2", "state": "running", "text": "Downloading RouterOS", "role": "normal"}]});
    std::fs::write(first.dir.join("queue.json"), good.to_string()).unwrap();
    let web = first.restarted(Limits::default());
    web.log_in();
    let q = page_shapes(&web).0["queue"].clone();
    assert_eq!((&q["steps"][0]["state"], q["cut"].is_u64(), &q["active"]), (&json!("unknown"), true, &json!(false)), "{q}");
}

#[test]
fn removed_backup_files_are_left_out() {
    let s = Sim::start(false, true);
    let web = quick_web("upd-backups", &[("a", &s)]);
    assert_eq!(back_up(&web, "rsc").0, 200);
    let kept = saved(&web);
    assert_eq!(kept.len(), 1);
    // An entry in the list whose file is gone, as when somebody cleaned the folder by hand.
    let index = web.dir.join("backups/index.json");
    let mut all: Vec<Value> = serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
    let mut gone = all[0].clone();
    gone["id"] = "bgone".into();
    gone["name"] = "removed.rsc".into();
    all.push(gone);
    std::fs::write(&index, serde_json::to_string(&all).unwrap()).unwrap();
    let web = web.restarted(quick());
    web.log_in();
    let (_, backups, _) = page_shapes(&web);
    assert_eq!(backups["files"], json!(kept), "only the real file");
    // An empty backups folder without index.json.
    let empty = Web::start("upd-backups-empty", &[]);
    std::fs::create_dir_all(empty.dir.join("backups")).unwrap();
    assert_eq!(page_shapes(&empty).1["files"], json!([]));
}

#[test]
fn read_user_sees_updates_and_backups() {
    let web = Web::start("upd-read", &[]);
    let (status, d) = web.api("POST", "devices", form_at("Test router", "Test client", "192.0.2.1"));
    assert_eq!(status, 200);
    // A new user gets no router by itself: this one is given the router.
    assert_eq!(web.api("POST", "users/add", json!({"user": "viewer", "password": "viewer-password-1", "group": "read", "routers": [d["id"]]})).0, 200);
    let reader = Web { port: web.port, dir: web.dir.clone(), app: web.app.clone(), cookie: OnceLock::new() };
    let headers = format!("Host: 127.0.0.1:{}\r\nX-MT-Web: 1\r\n", reader.port);
    let (status, head, _) = reader.full("POST", "/api/login", &headers, &json!({"user": "viewer", "password": "viewer-password-1"}).to_string());
    assert_eq!(status, 200);
    let cookie = head.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).unwrap();
    reader.cookie.set(cookie.split(';').next().unwrap().into()).unwrap();
    let (updates, _, info) = page_shapes(&reader);
    assert_eq!((info["group"].as_str(), updates["checks"].as_object().unwrap().len()), (Some("read"), 1));
}

// ---- uploads ----

impl Web {
    /// Sends raw bytes, as the tab Upload does.
    fn upload(&self, device: &str, name: &str, data: &[u8]) -> (u16, Value) {
        let connector = native_tls::TlsConnector::builder().danger_accept_invalid_certs(true).danger_accept_invalid_hostnames(true).build().unwrap();
        let mut s = connector.connect("localhost", TcpStream::connect(("127.0.0.1", self.port)).unwrap()).unwrap();
        s.write_all(format!("POST /api/upload?device={device}&name={name} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n{}\r\n", data.len(), self.own()).as_bytes()).unwrap();
        s.write_all(data).unwrap();
        let mut raw = Vec::new();
        let _ = s.read_to_end(&mut raw);
        let cut = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (std::str::from_utf8(&raw[9..12]).unwrap().parse().unwrap(), serde_json::from_slice(&raw[cut + 4..]).unwrap())
    }
}

#[test]
fn files_are_uploaded_to_every_kind_of_router() {
    let binary: Vec<u8> = (0..150_000u32).map(|i| (i * 13 + i / 251) as u8).collect();
    for (name, s) in every_kind() {
        let web = Web::start(&format!("upload-{name}"), &[("a", &s)]);
        for (file, data) in [("setup.rsc", b"/ip address print\r\n# \"quoted\" caf\xc3\xa9\n".to_vec()), ("skins/packet.npk", binary.clone())] {
            let (status, v) = web.upload("a", file, &data);
            assert_eq!(status, 200, "{name} {file}: {v}");
            assert!(s.files.lock().unwrap()[file] == data, "{name} {file}: the same bytes");
            let compared = v["text"].as_str().unwrap().contains("identical");
            assert_eq!(compared, !s.v6, "{name} {file}: {v}");
            assert_eq!(web.row("file", "a", "name", file)["size"], data.len().to_string());
            // A file is never replaced.
            let (status, v) = web.upload("a", file, b"other");
            assert_eq!((status, &v["kind"]), (409, &json!("exists")), "{name}: {v}");
            assert!(s.files.lock().unwrap()[file] == data);
        }
        let ran = s.commands.lock().unwrap().iter().filter(|c| *c == "tool/fetch").count();
        assert_eq!(ran, if s.v6 { 2 } else { 1 }, "{name}: a short text needs no way back to this server");
        let log = std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap();
        assert!(log.contains("file uploaded") && !log.contains("/upload/"), "{name}");
    }
}

#[test]
fn a_failed_upload_leaves_nothing_behind() {
    let s = Sim::start(false, true);
    let web = Web::start("upload-fails", &[("a", &s)]);
    let binary = vec![0u8, 1, 2, 3];
    let count = || s.menus.lock().unwrap()["file"].as_array().unwrap().len();
    let before = count();
    s.faults.lock().unwrap().push("no-fetch");
    let (status, v) = web.upload("a", "x.bin", &binary);
    let said = v["error"].as_str().unwrap();
    assert!(status == 502 && said.contains("could not get the file from this server") && said.contains("connection timeout"), "{v}");
    assert!(v["hint"].as_str().unwrap().contains(&format!("127.0.0.1:{}", web.port)), "{} {v}", web.port);
    assert!(!v.to_string().contains("/upload/"), "{v}");
    *s.faults.lock().unwrap() = vec!["bad-fetch"];
    let (status, v) = web.upload("a", "x.bin", &binary);
    assert!(status == 502 && v["error"].as_str().unwrap().contains("has 3 instead of 4 bytes"), "{v}");
    assert_eq!(count(), before, "the part that arrived is deleted");
    // A router that makes no files from text gets them the other way.
    *s.faults.lock().unwrap() = vec!["no-contents"];
    assert_eq!(web.upload("a", "text.txt", b"hello").0, 200);
    // Nothing is sent for names and files that are not right.
    let requests = s.requests.load(Ordering::SeqCst);
    for (name, data) in [("", &b"x"[..]), ("..%2Fx", b"x"), ("%2Fx", b"x"), ("a%22b", b"x"), ("ok.txt", b"")] {
        assert_eq!(web.upload("a", name, data).0, 400, "{name}");
    }
    assert_eq!(s.requests.load(Ordering::SeqCst), requests);
    s.menus.lock().unwrap().get_mut("system/resource").unwrap()["free-hdd-space"] = "3".into();
    assert!(web.upload("a", "big.bin", &binary).1["error"].as_str().unwrap().contains("not enough free space"));
}

#[test]
fn uploads_are_closed_to_strangers() {
    let s = Sim::start(false, false);
    let web = Web::start("upload-closed", &[("a", &s)]);
    let host = format!("Host: 127.0.0.1:{}\r\n", web.port);
    for path in ["/upload/", "/upload/0", "/upload/000000000000000000000000000000000000000000000000"] {
        assert_eq!(web.send("GET", path, &host, "").0, 404, "{path}");
    }
    let stranger = format!("{host}X-MT-Web: 1\r\n");
    assert_eq!(web.send("POST", "/api/upload?device=a&name=x", &stranger, "x").0, 401);
    // Over the size of a login, a stranger is not even listened to. A user may send more than usual only here.
    assert_eq!(web.send("POST", "/api/upload?device=a&name=x", &stranger, &"x".repeat(9000)).0, 413);
    assert_eq!(web.upload("a", "large.npk", &vec![7u8; 6 * 1024 * 1024]).0, 200);
}

// ---- users of the router ----

#[test]
fn an_admin_user_is_pushed_once() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("admin-user-{name}"), &[("a", &s)]);
        let push = |user: &str, password: &str| web.api("POST", "admin-user", json!({"device": "a", "user": user, "password": password}));
        let stored = |n: &str| s.menus.lock().unwrap()["user"].as_array().unwrap().iter().filter(|u| u["name"] == n).cloned().collect::<Vec<_>>();
        let good = "aB3$aaaaaaa-";
        let (status, v) = push("chief", good);
        assert_eq!((status, &v), (200, &json!({"skipped": false})), "{name}");
        assert_eq!((stored("chief").len(), &stored("chief")[0]["group"], &stored("chief")[0]["password"]), (1, &json!("full"), &json!(good)));
        // Who is there already is not changed, also not the login of this page.
        for user in ["chief", "anna", sim::USER] {
            let before = stored(user);
            assert_eq!(push(user, "Other-Pass-123").1, json!({"skipped": true}), "{name} {user}");
            assert_eq!(stored(user), before, "{name} {user}");
        }
        let long = format!("aB3$%#!?_-{}", "x".repeat(20));
        assert_eq!(push("longest", &long).0, 200, "30 characters: {name}");
        let before = s.requests.load(Ordering::SeqCst);
        for (user, password) in [("x", "aB3$aaaaaaa"), ("x", &format!("{long}x")), ("x", "ab3$aaaaaaaaa"), ("x", "AB3$AAAAAAAAA"), ("x", "aBc$aaaaaaaaa"), ("x", "aB3aaaaaaaaaa"),
            ("x", "aB3$aaaa aaaa"), ("x", "aB3$aaaa&aaaa"), ("x", ""), ("", good), ("-x", good), ("a b", good), ("a;b", good), (&"x".repeat(65), good)] {
            assert_eq!(push(user, password).0, 400, "{name}: {user} {password}");
        }
        assert_eq!(s.requests.load(Ordering::SeqCst), before, "no router was asked");
        let log = std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap();
        assert!(log.contains("chief") && !log.contains(good) && !log.contains(&long) && !log.contains("Other-Pass"), "{name}");
    }
}

#[test]
fn the_login_is_replaced_only_after_it_was_tested() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("replace-admin-{name}"), &[("a", &s)]);
        let good = "aB3$bbbbbbb-";
        let replace = |user: &str, password: &str| web.api("POST", "replace-admin", json!({"device": "a", "user": user, "password": password}));
        let stored = |n: &str| s.menus.lock().unwrap()["user"].as_array().unwrap().iter().find(|u| u["name"] == n).cloned();
        let login = || web.api("GET", "info", Value::Null).1["devices"][0]["user"].clone();
        let old = stored(sim::USER);
        let untouched = |why: &str| {
            assert_eq!((login(), stored(sim::USER)), (json!(sim::USER), old.clone()), "{name}: {why}");
            assert_eq!(web.check("a").0, 200, "{name}: {why}: the page still gets in");
        };
        // Refused before anything is changed.
        for (user, password, status) in [("admin", good, 400), ("Admin", good, 400), (sim::USER, good, 400), ("anna", good, 409), ("a b", good, 400), ("chief", "weak", 400)] {
            assert_eq!(replace(user, password).0, status, "{name}: {user}");
            untouched(user);
        }
        assert!(stored("chief").is_none());
        // The new login is refused at once, or after some of its requests. Every time the old one stays, and the new user goes.
        let steps = if s.proto == Proto::Https || s.proto == Proto::Http { 0..6 } else { 0..1 };
        for n in steps {
            s.others.store(n, Ordering::SeqCst);
            let (status, v) = replace("chief", good);
            assert!(status != 200, "{name} {n}: {v}");
            assert_eq!(v["keep"], false, "{name} {n}: {v}");
            assert!(stored("chief").is_none(), "{name} {n}: removed again");
            assert!(!v.to_string().contains(good), "{name} {n}");
            untouched("the new login fails");
        }
        s.others.store(usize::MAX, Ordering::SeqCst);
        // An address limit of the old login goes to the new one.
        let set = |k: &str, v: &str| s.menus.lock().unwrap().get_mut("user").unwrap().as_array_mut().unwrap().iter_mut().find(|u| u["name"] == sim::USER).unwrap()[k] = v.into();
        set("address", "127.0.0.0/8");
        let (status, v) = replace("chief", good);
        assert_eq!((status, &v["old"]), (200, &json!(sim::USER)), "{name}: {v}");
        let chief = stored("chief").unwrap();
        assert_eq!((&chief["group"], &chief["password"], &chief["address"]), (&json!("full"), &json!(good), &json!("127.0.0.0/8")), "{name}");
        assert_eq!(login(), "chief", "{name}");
        assert!(stored(sim::USER).unwrap()["disabled"] != "true", "{name}: the old user is the way back");
        // The page works without the old user, also after a restart, and protects its new login.
        set("disabled", "true");
        assert_eq!(web.check("a").0, 200, "{name}");
        let me = web.row("router-user", "a", "name", "chief");
        assert_eq!(web.change("router-user", "remove", "a", &me, json!({})).0, 400, "{name}");
        let again = web.restarted(Limits::default());
        again.log_in();
        assert_eq!(again.check("a").0, 200, "{name}: the new password was saved");
        for file in ["log.jsonl", "devices.json"] {
            assert!(!std::fs::read_to_string(web.dir.join(file)).unwrap().contains(good), "{name}: {file}");
        }
    }
}

/// The new login stops working after each possible number of requests, also after it was saved. There is always a way in.
#[test]
fn a_replaced_login_that_stops_working_is_taken_back() {
    let s = Sim::open(false, false, Proto::Https);
    let web = Web::start("replace-admin-steps", &[("a", &s)]);
    let login = || web.api("GET", "info", Value::Null).1["devices"][0]["user"].clone();
    let mut put_back = 0;
    for n in 0..200 {
        s.others.store(n, Ordering::SeqCst);
        let (status, v) = web.api("POST", "replace-admin", json!({"device": "a", "user": "chief", "password": "aB3$bbbbbbb-"}));
        s.others.store(usize::MAX, Ordering::SeqCst);
        if status == 200 {
            assert_eq!(login(), "chief");
            assert!(n > 8 && put_back > 0, "{n} {put_back}");
            return assert_eq!(web.check("a").0, 200);
        }
        put_back += usize::from(v["error"].as_str().unwrap().contains("the old ones were put back"));
        assert_eq!((login(), &v["keep"]), (json!(sim::USER), &json!(false)), "{n}: {v}");
        assert!(!s.menus.lock().unwrap()["user"].as_array().unwrap().iter().any(|u| u["name"] == "chief"), "{n}");
        assert_eq!(web.check("a").0, 200, "{n}");
    }
    panic!("it never worked");
}

#[test]
fn router_users_groups_and_logins() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("router-users-{name}"), &[("a", &s)]);
        // A password never comes back and is never logged.
        let new = json!({"device": "a", "values": {"name": "bob", "group": "backup", "password": "bobs-Secret-77"}});
        let (status, v) = web.api("POST", "rows/router-user/add", new);
        assert_eq!(status, 200, "{name}: {v}");
        assert!(!v.to_string().contains("bobs-Secret-77"));
        let bob = web.row("router-user", "a", "name", "bob");
        assert!(bob.get("password").is_none());
        assert_eq!(web.change("router-user", "edit", "a", &bob, json!({"values": {"password": "bobs-Secret-88"}})).0, 200, "{name}");
        let stored = |n: &str| s.menus.lock().unwrap()["user"].as_array().unwrap().iter().find(|u| u["name"] == n).unwrap().clone();
        assert_eq!(stored("bob")["password"], "bobs-Secret-88");
        assert_eq!(web.change("router-user", "disable", "a", &bob, json!({"disabled": true})).0, 200);
        assert_eq!(stored("bob")["disabled"], "true");
        assert!(!std::fs::read_to_string(web.dir.join("log.jsonl")).unwrap().contains("bobs-Secret"), "{name}");
        // The login of this page is safe: only its comment can be changed.
        let own = web.row("router-user", "a", "name", sim::USER);
        for (op, more) in [("disable", json!({"disabled": true})), ("remove", json!({})), ("edit", json!({"values": {"password": "x"}})), ("edit", json!({"values": {"group": "read"}})),
            ("edit", json!({"values": {"address": "192.0.2.0/24"}})), ("edit", json!({"values": {"name": "other"}}))] {
            let (status, v) = web.change("router-user", op, "a", &own, more);
            assert!(status == 400 && v["error"].as_str().unwrap().contains("logs in as"), "{name} {op}: {v}");
        }
        assert_eq!(web.change("router-user", "edit", "a", &own, json!({"values": {"comment": "page"}})).0, 200);
        // So is its group.
        let full = web.row("router-group", "a", "name", "full");
        assert_eq!(web.change("router-group", "edit", "a", &full, json!({"values": {"policy": "read"}})).0, 400);
        assert_eq!(web.change("router-group", "remove", "a", &full, json!({})).0, 400);
        let backup = web.row("router-group", "a", "name", "backup");
        assert_eq!(web.change("router-group", "edit", "a", &backup, json!({"values": {"policy": "read,ssh"}})).0, 200);
        assert_eq!(web.change("router-group", "disable", "a", &backup, json!({"disabled": true})).0, 400, "RouterOS cannot do that");
        // One login ends. A login that is not the one on the page stays.
        let anna = web.row("router-active", "a", "name", "anna");
        let mut other = anna.clone();
        other["when"] = "2026-12-01 00:00:00".into();
        assert_eq!(web.change("router-active", "remove", "a", &other, json!({})).0, 409);
        let (status, v) = web.change("router-active", "remove", "a", &anna, json!({}));
        if s.v6 {
            assert_eq!(v["kind"], "unsupported", "{v}");
            s.faults.lock().unwrap().push("old-logout");
            assert_eq!(web.change("router-active", "remove", "a", &anna, json!({})).0, 200, "with the older command");
        } else {
            assert_eq!(status, 200, "{name}: {v}");
        }
        assert_eq!(web.rows("router-active", "a").len(), 1);
    }
}

// ---- automatic backups ----

fn timer(more: Value) -> Value {
    let mut t = json!({"name": "Nightly", "every": "day", "step": 1, "time": "03:00", "rsc": 2, "backup": 1});
    t.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    t
}

fn timers(web: &Web) -> Vec<Value> {
    let (status, v) = web.api("GET", "timers", Value::Null);
    assert_eq!((status, &v["max"]), (200, &json!(10)), "{v}");
    v["timers"].as_array().unwrap().clone()
}

/// Waits until the timer has finished, and returns it.
fn timer_done(web: &Web, id: &str) -> Value {
    let find = || timers(web).into_iter().find(|t| t["id"] == id).unwrap();
    wait_for("the automatic backup", || find()["running"].is_null() && find()["last"]["end"].is_u64());
    find()
}

fn run_timer(web: &Web, id: &str) -> Value {
    let (status, v) = web.api("POST", &format!("timers/{id}/run"), Value::Null);
    assert_eq!(status, 200, "{v}");
    timer_done(web, id)
}

fn timer_web(name: &str, devices: &[(&str, &Sim)]) -> Web {
    let web = Web::with(name, devices, quick());
    web.log_in();
    web
}

#[test]
fn automatic_backups_keep_only_their_own_newest_copies() {
    for (name, s) in every_kind().into_iter().filter(|(_, s)| !s.v6) {
        let web = timer_web(&format!("timer-{name}"), &[("a", &s)]);
        assert_eq!(back_up(&web, "rsc").0, 200, "one made by hand");
        let by_hand = saved(&web)[0]["id"].clone();
        let files = || s.files.lock().unwrap().len();
        let on_router = files();
        let (status, v) = web.api("POST", "timers", timer(json!({})));
        assert_eq!(status, 200, "{v}");
        let id = v["timers"][0]["id"].as_str().unwrap().to_string();
        let mut seen = Vec::new();
        for _ in 0..4 {
            let t = run_timer(&web, &id);
            assert_eq!((&t["last"]["ok"], &t["last"]["failed"], &t["last"]["error"]), (&json!(1), &json!([]), &Value::Null), "{name}: {t}");
            seen.push(saved(&web).iter().filter(|e| e["kind"] == "rsc" && e["timer"] == id.as_str()).map(|e| e["id"].clone()).next().unwrap());
        }
        let mine = |kind: &str| saved(&web).iter().filter(|e| e["kind"] == kind && e["timer"] == id.as_str()).map(|e| e["id"].clone()).collect::<Vec<_>>();
        assert_eq!(mine("rsc"), [seen[3].clone(), seen[2].clone()], "{name}: the newest two");
        assert_eq!((mine("backup").len(), &timers(&web)[0]["copies"]), (1, &json!(3)), "{name}");
        assert!(saved(&web).iter().any(|e| e["id"] == by_hand), "{name}: a copy made by hand is never deleted");
        assert_eq!(files(), on_router, "{name}: nothing is left on the router");
        // Every remaining copy can still be read whole.
        for e in saved(&web) {
            assert_eq!(web.send("GET", &format!("/api/backups/{}", e["id"].as_str().unwrap()), &web.own(), "").0, 200);
        }
        // Without the timer, its copies stay.
        assert_eq!(web.api("DELETE", &format!("timers/{id}"), Value::Null).0, 200);
        assert_eq!((timers(&web).len(), saved(&web).len()), (0, 4));
    }
}

#[test]
fn a_failed_automatic_backup_deletes_nothing_and_is_not_tried_again() {
    let (a, b) = (Sim::open(false, false, Proto::Https), Sim::open(true, false, Proto::Http));
    let web = timer_web("timer-fail", &[("a", &a), ("b", &b)]);
    let v = web.api("POST", "timers", timer(json!({"rsc": 1, "backup": 0}))).1;
    let id = v["timers"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(run_timer(&web, &id)["last"]["ok"], 2);
    let old: Vec<Value> = saved(&web);
    a.commands.lock().unwrap().clear();
    a.faults.lock().unwrap().push("short-read");
    let t = run_timer(&web, &id);
    assert_eq!((&t["last"]["ok"], t["last"]["failed"].as_array().unwrap().len()), (&json!(1), 1), "{t}");
    assert!(t["last"]["failed"][0]["error"].as_str().unwrap().starts_with("RSC: "), "{t}");
    assert_eq!(a.commands.lock().unwrap().iter().filter(|c| *c == "export").count(), 1, "no second try");
    assert!(old.iter().filter(|e| e["device"] == "a").all(|e| saved(&web).contains(e)), "the good old copy stays");
    assert!(!a.files.lock().unwrap().keys().any(|k| k.ends_with(".rsc")), "a broken file does not stay on the router");
    let log = web.api("GET", "log?problems=1", Value::Null).1.to_string();
    assert!(log.contains("automatic backup failed") && log.contains("1 of 2 routers failed"), "{log}");
    // The log of the page has a line for each router and each run, the newest first.
    let lines = || web.api("GET", "timers", Value::Null).1["log"].as_array().unwrap().clone();
    let all = lines();
    assert_eq!(all.len(), 4, "{all:?}");
    let of = |id: &str| all.iter().find(|l| l["device"] == id).unwrap();
    assert!(of("a")["ok"] == false && of("a")["text"].as_str().unwrap().starts_with("RSC: ") && of("a")["name"] == "Nightly", "{all:?}");
    assert!(of("b")["ok"] == true && of("b")["text"] == "RSC saved" && of("b")["time"].is_u64(), "{all:?}");
    // Forget empties it and the last results. The backups, the plan and the Log of the webpage stay.
    let files = saved(&web);
    let (status, v) = web.api("DELETE", "timers/log", Value::Null);
    assert_eq!((status, &v["log"], &v["timers"][0]["last"], v["timers"][0]["on"] == true), (200, &json!([]), &Value::Null, true), "{v}");
    assert_eq!(saved(&web), files);
    assert!(web.api("GET", "log?problems=1", Value::Null).1.to_string().contains("automatic backup failed"));
    // Only the chosen routers, and a router that is gone is no error of the others.
    a.faults.lock().unwrap().clear();
    let form = timer(json!({"rsc": 1, "backup": 0, "routers": ["b"]}));
    let (status, v) = web.api("PUT", &format!("timers/{id}"), form);
    assert_eq!((status, v["timers"].as_array().unwrap().len()), (200, 1), "{v}");
    let before = a.commands.lock().unwrap().len();
    assert_eq!(run_timer(&web, &id)["last"]["ok"], 1);
    assert_eq!(a.commands.lock().unwrap().len(), before);
    assert_eq!(web.api("DELETE", "devices/b", Value::Null).0, 200);
    assert_eq!(run_timer(&web, &id)["last"]["error"], "There is no router to back up");
}

#[test]
fn routers_that_cannot_hand_over_files_are_reported_and_not_filled() {
    let s = Sim::open(false, true, Proto::Api);
    let web = timer_web("timer-old", &[("a", &s)]);
    let id = web.api("POST", "timers", timer(json!({"rsc": 0}))).1["timers"][0]["id"].as_str().unwrap().to_string();
    let files = s.files.lock().unwrap().len();
    let t = run_timer(&web, &id);
    assert!(t["last"]["failed"][0]["error"].as_str().unwrap().contains("need RouterOS 7.13 or newer"), "{t}");
    assert_eq!((s.files.lock().unwrap().len(), saved(&web).len()), (files, 0));
}

#[test]
fn automatic_backups_are_checked_and_limited_to_ten() {
    let s = Sim::open(false, false, Proto::Http);
    let web = timer_web("timer-form", &[("a", &s)]);
    for wrong in [json!({"name": " "}), json!({"every": "hour"}), json!({"time": "25:00"}), json!({"time": ""}), json!({"step": 0}), json!({"step": 31}), json!({"every": "week"}),
        json!({"every": "week", "days": [9]}), json!({"every": "week", "days": [1], "step": 13}), json!({"every": "month", "monthday": 32}), json!({"every": "once"}),
        json!({"every": "once", "date": "2020-01-01"}), json!({"every": "once", "date": "2030-02-30"}), json!({"rsc": 0, "backup": 0}), json!({"rsc": 51}), json!({"rsc": -1}),
        json!({"routers": []}), json!({"routers": ["nobody"]})] {
        assert_eq!(web.api("POST", "timers", timer(wrong.clone())).0, 400, "{wrong}");
    }
    assert!(timers(&web).is_empty());
    let kinds = [json!({"every": "week", "days": [5, 1, 1], "step": 2}), json!({"every": "month", "monthday": 31}), json!({"every": "once", "date": "2100-01-31"})];
    let plans = ["Every 2 weeks on Monday, Friday at 03:00", "Every month on day 31 at 03:00", "Once, on 2100-01-31 at 03:00"];
    for n in 0..10 {
        let mut t = timer(kinds.get(n).cloned().unwrap_or(json!({})));
        t["name"] = format!("Timer {n}").into();
        assert_eq!(web.api("POST", "timers", t).0, 200);
    }
    let all = timers(&web);
    assert_eq!(all.iter().take(3).map(|t| t["plan"].as_str().unwrap()).collect::<Vec<_>>(), plans);
    let now = mt_web::log::unix_now();
    assert!(all.iter().all(|t| t["on"] == true && t["next"].as_u64().unwrap() > now));
    let (status, v) = web.api("POST", "timers", timer(json!({"name": "Eleven"})));
    assert!(status == 400 && v["error"].as_str().unwrap().contains("already 10"), "{v}");
    let id = all[4]["id"].as_str().unwrap();
    assert_eq!(web.api("PUT", &format!("timers/{id}"), timer(json!({"name": "TIMER 5"}))).0, 400, "a name only once");
    assert_eq!(web.api("PUT", "timers/none", timer(json!({}))).0, 404);
    // Off and on again. The list survives a restart.
    assert_eq!(web.api("POST", &format!("timers/{id}/switch"), json!({"on": false})).1["timers"][4]["on"], false);
    let again = web.restarted(quick());
    again.log_in();
    assert_eq!((timers(&again).len(), &timers(&again)[4]["on"]), (10, &json!(false)));
}

#[test]
fn a_timer_runs_when_its_time_comes_and_catches_up_after_a_stop() {
    let s = Sim::open(false, false, Proto::Http);
    let web = timer_web("timer-due", &[("a", &s)]);
    for (name, rest) in [("Daily", json!({})), ("One day", json!({"every": "once", "date": "2100-01-31"})), ("Paused", json!({}))] {
        let mut t = timer(rest);
        t["name"] = name.into();
        assert_eq!(web.api("POST", "timers", t).0, 200);
    }
    // As if the server had been off at the time of all three. The third one is turned off, and the first one was cut off.
    let file = web.dir.join("timers.json");
    let mut all: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    for t in all.as_array_mut().unwrap() {
        t["next"] = 1000.into();
    }
    all[0]["running"] = "Office (1 of 1)".into();
    all[2]["on"] = false.into();
    std::fs::write(&file, all.to_string()).unwrap();
    let web = web.restarted(quick());
    web.log_in();
    assert_eq!(timers(&web)[0]["last"]["error"], "Interrupted, because this program stopped");
    assert_eq!(web.api("GET", "timers", Value::Null).1["log"][0]["text"], "Interrupted, because this program stopped");
    App::watch(&web.app);
    wait_for("both timers", || timers(&web).iter().take(2).all(|t| t["last"]["ok"] == 1 && t["last"]["end"].is_u64()));
    let all = timers(&web);
    let now = mt_web::log::unix_now();
    assert!(all[0]["on"] == true && all[0]["next"].as_u64().unwrap() > now, "{}", all[0]);
    assert!(all[1]["on"] == false && all[1]["next"].is_null(), "once is once: {}", all[1]);
    assert!(all[2]["last"].is_null(), "{}", all[2]);
    assert_eq!(saved(&web).len(), 4, "each ran only once");
}

// ---- security check ----

#[test]
fn the_security_check_reads_every_kind_of_router_and_changes_nothing() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("security-{name}"), &[("a", &s)]);
        let look = || {
            let (status, v) = web.api("POST", "security", json!({"device": "a"}));
            assert_eq!(status, 200, "{name}: {v}");
            v["findings"].as_array().unwrap().clone()
        };
        let has = |all: &[Value], level: &str, words: &str| all.iter().any(|f| f["level"] == level && f["title"].as_str().unwrap().contains(words));
        s.commands.lock().unwrap().clear();
        let all = look();
        assert!(has(&all, "good", "The user admin is disabled") && has(&all, "warn", "TCP SynCookies are off") && has(&all, "good", "DNS from the internet (UDP and TCP) is blocked"), "{name}: {all:#?}");
        assert!(has(&all, "good", "Unknown connections from the internet to the router are dropped"), "{name}: {all:#?}");
        assert!(s.commands.lock().unwrap().is_empty(), "{name}: only reading");
        {
            let mut menus = s.menus.lock().unwrap();
            let rows = |m: &mut std::collections::HashMap<String, Value>, k: &str| m.get_mut(k).unwrap().as_array_mut().unwrap().clone();
            let mut users = rows(&mut menus, "user");
            users.iter_mut().filter(|u| u["name"] == "admin").for_each(|u| u["disabled"] = "false".into());
            menus.insert("user".into(), users.into());
            let mut services = rows(&mut menus, "ip/service");
            services.iter_mut().filter(|x| ["telnet", "ftp"].contains(&x["name"].as_str().unwrap())).for_each(|x| x["disabled"] = "false".into());
            menus.insert("ip/service".into(), services.into());
            // An accept rule for everything at the top of the chain input.
            let mut rules = rows(&mut menus, "ip/firewall/filter");
            rules.insert(0, json!({".id": "*FFF", "chain": "input", "action": "accept", "disabled": "false", "dynamic": "false"}));
            menus.insert("ip/firewall/filter".into(), rules.into());
            menus.insert("ip/settings".into(), json!({"tcp-syncookies": "true"}));
        }
        let all = look();
        for words in ["The user admin is active", "telnet is on, on its default port 23", "ftp is on, on its default port 21", "DNS over UDP and TCP is open to the internet", "Input rule 1 accepts everything"] {
            assert!(has(&all, "bad", words), "{name}: {words}: {all:#?}");
        }
        assert!(has(&all, "warn", "Rules in the wrong order: 2 (hidden behind 1)") && has(&all, "good", "TCP SynCookies are on"), "{name}: {all:#?}");
        assert!(!serde_json::to_string(&all).unwrap().contains(sim::PASSWORD));
    }
}

#[test]
fn who_reaches_winbox_is_said_on_both_pages() {
    for (name, s) in every_kind() {
        let web = Web::start(&format!("winbox-{name}"), &[("a", &s)]);
        let look = || {
            let v = web.api("POST", "security", json!({"device": "a"})).1;
            let found = v["findings"].as_array().unwrap().iter().find(|f| f["title"].as_str().unwrap().starts_with("winbox is on")).cloned().unwrap_or(Value::Null);
            (found, web.api("GET", "basic/winbox?device=a", Value::Null).1["results"][0]["winbox"].clone())
        };
        let rows = |menu: &str, change: &dyn Fn(&mut Vec<Value>)| change(s.menus.lock().unwrap().get_mut(menu).unwrap().as_array_mut().unwrap());
        let (found, card) = look();
        assert_eq!((&found["level"], &card["state"]), (&json!("note"), &json!("none")), "{name}: {found} {card}");

        // A rule for an address list, and no limit of the service.
        rows("ip/service", &|all| for x in all.iter_mut().filter(|x| x["name"] == "winbox") {
            for k in ["address", "available-from"] {
                if x.get(k).is_some() {
                    x[k] = "".into();
                }
            }
        });
        let rule = json!({".id": "*FFE", "chain": "input", "action": "accept", "protocol": "tcp", "dst-port": "8291", "src-address-list": "admins", "disabled": "false", "dynamic": "false"});
        rows("ip/firewall/filter", &|all| all.insert(0, rule.clone()));
        let (found, card) = look();
        assert_eq!((&found["level"], &card["state"]), (&json!("warn"), &json!("some")), "{name}: {found} {card}");
        for v in [&found, &card] {
            assert_eq!((&v["open"][0]["list"], &v["open"][0]["items"][0]["address"], &v["open"][0]["total"]), (&json!("admins"), &json!("198.51.100.0/24"), &json!(1)), "{name}: {v}");
        }
        rows("ip/firewall/filter", &|all| { all[0].as_object_mut().unwrap().remove("src-address-list"); });
        let (found, card) = look();
        assert_eq!((&found["level"], &card["state"], &card["by"]), (&json!("bad"), &json!("all"), &json!(1)), "{name}: {found} {card}");
        rows("ip/service", &|all| all.iter_mut().filter(|x| x["name"] == "winbox").for_each(|x| x["disabled"] = "true".into()));
        let (found, card) = look();
        assert!(found.is_null() && card["state"] == "off", "{name}: {found} {card}");
        assert!(s.commands.lock().unwrap().is_empty(), "{name}: only reading");
    }
}

/// One slow menu, such as an address list with thousands of entries, must not take the other settings with it.
#[test]
fn a_slow_menu_leaves_the_rest_of_basic_settings_alone() {
    for (name, s) in every_kind() {
        let limits = Limits { answer: Duration::from_millis(700), ..Limits::default() };
        let web = Web::with(&format!("slow-{name}"), &[("a", &s)], limits);
        web.log_in();
        let get = |what: &str| web.api("GET", &format!("basic/{what}?device=a"), Value::Null).1["results"][0].clone();
        let rule = json!({".id": "*FFE", "chain": "input", "action": "accept", "protocol": "tcp", "dst-port": "8291", "src-address-list": "admins", "disabled": "false", "dynamic": "false"});
        s.menus.lock().unwrap().get_mut("ip/firewall/filter").unwrap().as_array_mut().unwrap().insert(0, rule);
        let late = |menu: &str| *s.late.lock().unwrap() = Some((menu.into(), Duration::from_millis(1500)));

        late("ip/firewall/address-list");
        let now = get("now");
        assert!(now["error"].is_null() && now["services"]["ssh"].is_boolean() && now["romon"].is_boolean(), "{name}: {now}");
        // The list may take longer than a normal answer, and only the one in the rule is read.
        let card = get("winbox");
        assert_eq!((&card["winbox"]["local"][0]["list"], &card["winbox"]["local"][0]["total"]), (&json!("admins"), &json!(1)), "{name}: {card}");

        // A slow setting is the only one that is unknown, and says why.
        late("tool/romon");
        let now = get("now");
        assert_eq!(now["romon"]["error"], "The router did not answer in time", "{name}: {now}");
        assert!(now["services"]["ssh"].is_boolean() && now["syncookies"].is_boolean() && now["dns"].is_boolean() && now["identity"].is_string(), "{name}: {now}");
    }
}
