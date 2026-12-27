//! Certificate and port chosen in the page, against a simulated Let's Encrypt and Cloudflare.
//! The simulation checks every signature and nonce, really asks the check port, and signs the key of the request.
#![allow(deprecated)]
use base64::{prelude::BASE64_URL_SAFE_NO_PAD as B64, Engine};
use mt_web::config::{Acme, Config, Limits, Release};
use mt_web::{api::App, auth, client::fingerprint, server, site, tls};
use ring::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_FIXED};
use rustls::pki_types::{pem::PemObject, CertificateDer};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const NAME: &str = "routers.example.com";
const TOKEN: &str = "cf-Token-0815-secret";

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn year_now() -> i32 {
    mt_web::log::utc_now()[..4].parse().unwrap()
}

// ---- the simulation ----

#[derive(Default)]
struct World {
    nonces: Vec<String>,
    /// Public key of the account, from its first request.
    account: Option<(Vec<u8>, String)>,
    passed: bool,
    error: Value,
    chain: String,
    /// TXT records at Cloudflare: name and content.
    records: Vec<(String, String)>,
    made: usize,
    orders: usize,
    refuse_nonce: bool,
    /// The certificates are almost over, so a renewal is due at once.
    old: bool,
    /// For a different name than the one ordered.
    wrong_name: bool,
    http_port: u16,
    seen: Vec<String>,
    /// When set, an order waits here until it is set to false.
    hold: bool,
}

struct Point(Vec<u8>);
impl rcgen::PublicKeyData for Point {
    fn der_bytes(&self) -> &[u8] {
        &self.0
    }
    fn algorithm(&self) -> &rcgen::SignatureAlgorithm {
        &rcgen::PKCS_ECDSA_P256_SHA256
    }
}

type Shared = Arc<Mutex<World>>;

fn start_world() -> (Shared, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let world: Shared = Arc::default();
    let (w, b) = (world.clone(), base.clone());
    std::thread::spawn(move || {
        for tcp in listener.incoming() {
            let (w, b) = (w.clone(), b.clone());
            std::thread::spawn(move || one(tcp.unwrap(), &w, &b));
        }
    });
    (world, base)
}

fn one(tcp: TcpStream, w: &Shared, base: &str) {
    let mut r = BufReader::new(tcp);
    let mut start = String::new();
    r.read_line(&mut start).unwrap();
    let (mut len, mut bearer) = (0, String::new());
    loop {
        let mut l = String::new();
        r.read_line(&mut l).unwrap();
        let l = l.trim();
        if l.is_empty() {
            break;
        }
        let (k, v) = l.split_once(':').unwrap();
        match k.to_lowercase().as_str() {
            "content-length" => len = v.trim().parse().unwrap(),
            "authorization" => bearer = v.trim().into(),
            _ => {}
        }
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).unwrap();
    let mut parts = start.split(' ');
    let (method, path) = (parts.next().unwrap(), parts.next().unwrap().to_string());
    let (status, headers, out) = if let Some(p) = path.strip_prefix("/cf") {
        let (s, v) = cloudflare(method, p, &bearer, &body, w);
        (s, String::new(), v.to_string())
    } else {
        acme(method, &path, &body, w, base)
    };
    let nonce = mt_web::files::random_id('n');
    w.lock().unwrap().nonces.push(nonce.clone());
    let s = r.get_mut();
    // Half of the answers are chunked, like those of real servers.
    let head = format!("HTTP/1.1 {status} X\r\nReplay-Nonce: {nonce}\r\n{headers}");
    if method == "HEAD" {
        write!(s, "{head}Content-Length: 99\r\n\r\n").unwrap();
    } else if out.len() % 2 == 0 && !out.is_empty() {
        let (a, b) = out.split_at(out.len() / 2);
        write!(s, "{head}Transfer-Encoding: chunked\r\n\r\n{:x}\r\n{a}\r\n{:x}\r\n{b}\r\n0\r\n\r\n", a.len(), b.len()).unwrap();
    } else {
        write!(s, "{head}Content-Length: {}\r\n\r\n{out}", out.len()).unwrap();
    }
}

fn acme(method: &str, path: &str, body: &[u8], w: &Shared, base: &str) -> (u16, String, String) {
    let url = |p: &str| format!("{base}{p}");
    if path == "/dir" {
        return (200, String::new(), json!({"newNonce": url("/nonce"), "newAccount": url("/account"), "newOrder": url("/order")}).to_string());
    }
    if path == "/nonce" {
        return (200, String::new(), String::new());
    }
    assert_eq!(method, "POST", "{path}");
    let v: Value = serde_json::from_slice(body).unwrap();
    let part = |k: &str| B64.decode(v[k].as_str().unwrap()).unwrap();
    let head: Value = serde_json::from_slice(&part("protected")).unwrap();
    assert_eq!((&head["alg"], &head["url"]), (&json!("ES256"), &json!(url(path))));
    let problem = |kind: &str, detail: &str| json!({"type": format!("urn:ietf:params:acme:error:{kind}"), "detail": detail});
    {
        let mut w = w.lock().unwrap();
        let nonce = head["nonce"].as_str().unwrap().to_string();
        let known = w.nonces.iter().position(|n| *n == nonce).map(|i| w.nonces.remove(i)).is_some();
        assert!(known, "every nonce is used once");
        if std::mem::take(&mut w.refuse_nonce) {
            return (400, String::new(), problem("badNonce", "old nonce").to_string());
        }
        if path == "/account" {
            let x = |k: &str| B64.decode(head["jwk"][k].as_str().unwrap()).unwrap();
            let thumb = format!("{{\"crv\":\"P-256\",\"kty\":\"EC\",\"x\":{},\"y\":{}}}", head["jwk"]["x"], head["jwk"]["y"]);
            w.account = Some(([vec![4], x("x"), x("y")].concat(), B64.encode(Sha256::digest(thumb))));
        } else {
            assert_eq!(head["kid"], url("/acct/1"));
            assert!(head["jwk"].is_null());
        }
        let key = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, w.account.as_ref().unwrap().0.clone());
        key.verify(format!("{}.{}", v["protected"].as_str().unwrap(), v["payload"].as_str().unwrap()).as_bytes(), &part("signature")).expect("signature");
    }
    let payload = part("payload");
    let state = |w: &World| json!({"status": if !w.error.is_null() { "invalid" } else if !w.passed { "pending" } else if w.chain.is_empty() { "ready" } else { "valid" },
        "authorizations": [url("/authz")], "finalize": url("/finalize"), "certificate": url("/cert"), "error": w.error});
    match path {
        "/account" => {
            assert_eq!(serde_json::from_slice::<Value>(&payload).unwrap()["termsOfServiceAgreed"], true);
            (201, format!("Location: {}\r\n", url("/acct/1")), "{}".into())
        }
        "/order" => {
            while w.lock().unwrap().hold {
                std::thread::sleep(Duration::from_millis(10));
            }
            let mut w = w.lock().unwrap();
            assert_eq!(serde_json::from_slice::<Value>(&payload).unwrap(), json!({"identifiers": [{"type": "dns", "value": NAME}]}));
            (w.passed, w.error, w.chain) = (false, Value::Null, String::new());
            w.orders += 1;
            (201, format!("Location: {}\r\n", url("/order/1")), state(&w).to_string())
        }
        "/order/1" => (200, String::new(), state(&w.lock().unwrap()).to_string()),
        "/authz" => {
            let w = w.lock().unwrap();
            let c = |kind: &str| json!({"type": kind, "token": "tok-EN_1", "url": url(&format!("/{kind}")), "error": w.error});
            let status = if w.passed { "valid" } else if w.error.is_null() { "pending" } else { "invalid" };
            (200, String::new(), json!({"status": status, "challenges": [c("tls-alpn-01"), c("http-01"), c("dns-01")]}).to_string())
        }
        "/http-01" => {
            assert_eq!(payload, b"{}");
            let (port, proof) = {
                let w = w.lock().unwrap();
                (w.http_port, format!("tok-EN_1.{}", w.account.as_ref().unwrap().1))
            };
            let get = |p: &str| ask_http(port, p);
            let found = get("/.well-known/acme-challenge/tok-EN_1");
            let other = [get("/"), get("/api/info"), get("/.well-known/acme-challenge/other")];
            let mut w = w.lock().unwrap();
            match found {
                Some(a) if a.ends_with(&format!("\r\n\r\n{proof}")) => {
                    assert!(other.iter().all(|o| o.as_ref().unwrap().starts_with("HTTP/1.1 404") && o.as_ref().unwrap().ends_with("\r\n\r\n")), "nothing else is answered");
                    w.passed = true;
                }
                Some(a) => w.error = problem("unauthorized", &format!("Invalid response: {a}")),
                None => w.error = problem("connection", "Timeout during connect"),
            }
            (200, String::new(), "{}".into())
        }
        "/dns-01" => {
            let mut w = w.lock().unwrap();
            let want = B64.encode(Sha256::digest(format!("tok-EN_1.{}", w.account.as_ref().unwrap().1)));
            if w.records.contains(&(format!("_acme-challenge.{NAME}"), want)) {
                w.passed = true;
            } else {
                w.error = problem("dns", "No TXT record found");
            }
            (200, String::new(), "{}".into())
        }
        "/finalize" => {
            let mut w = w.lock().unwrap();
            assert!(w.passed);
            let csr = B64.decode(serde_json::from_slice::<Value>(&payload).unwrap()["csr"].as_str().unwrap()).unwrap();
            assert!(csr.windows(NAME.len()).any(|x| x == NAME.as_bytes()));
            let at = csr.windows(4).position(|x| x == [0x03, 0x42, 0x00, 0x04]).unwrap() + 3;
            let name = if w.wrong_name { "other.example.com" } else { NAME };
            w.chain = sign(&csr[at..at + 65], name, w.old);
            (200, String::new(), state(&w).to_string())
        }
        "/cert" => (200, String::new(), w.lock().unwrap().chain.clone()),
        p => panic!("{p}"),
    }
}

fn ask_http(port: u16, path: &str) -> Option<String> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).ok()?;
    write!(s, "GET {path} HTTP/1.1\r\nHost: {NAME}\r\n\r\n").ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    Some(out)
}

fn sign(point: &[u8], name: &str, old: bool) -> String {
    let (ca_key, key) = (rcgen::KeyPair::generate().unwrap(), Point(point.to_vec()));
    let mut ca = rcgen::CertificateParams::new(Vec::<String>::new()).unwrap();
    ca.distinguished_name = rcgen::DistinguishedName::new();
    ca.distinguished_name.push(rcgen::DnType::OrganizationName, "Example Org");
    ca.distinguished_name.push(rcgen::DnType::CommonName, "Test CA 1");
    ca.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    let ca = ca.self_signed(&ca_key).unwrap();
    let mut p = rcgen::CertificateParams::new(vec![name.to_string()]).unwrap();
    let y = year_now();
    (p.not_before, p.not_after) = (rcgen::date_time_ymd(if old { y - 20 } else { y - 1 }, 1, 1), rcgen::date_time_ymd(if old { y + 1 } else { y + 20 }, 12, 31));
    p.signed_by(&key, &ca, &ca_key).unwrap().pem() + &ca.pem()
}

fn cloudflare(method: &str, path: &str, bearer: &str, body: &[u8], w: &Shared) -> (u16, Value) {
    let mut w = w.lock().unwrap();
    w.seen.push(format!("{method} {path}"));
    if bearer != format!("Bearer {TOKEN}") {
        return (403, json!({"success": false, "errors": [{"message": "Invalid access token"}]}));
    }
    let ok = |v: Value| (200, json!({"success": true, "errors": [], "result": v}));
    match (method, path) {
        ("GET", "/zones?name=example.com") => ok(json!([{"id": "zone1"}])),
        ("GET", p) if p.starts_with("/zones?name=") => ok(json!([])),
        ("POST", "/zones/zone1/dns_records") => {
            let v: Value = serde_json::from_slice(body).unwrap();
            assert_eq!(v["type"], "TXT");
            w.records.push((v["name"].as_str().unwrap().into(), v["content"].as_str().unwrap().into()));
            w.made += 1;
            ok(json!({"id": "rec1"}))
        }
        ("DELETE", "/zones/zone1/dns_records/rec1") => {
            w.records.clear();
            ok(json!({"id": "rec1"}))
        }
        other => panic!("{other:?}"),
    }
}

// ---- the page ----

struct Web {
    app: Arc<App>,
    dir: PathBuf,
    port: u16,
    base_print: String,
    cookie: String,
}

/// Accepts every certificate and remembers it.
#[derive(Debug)]
struct Any(Mutex<String>);
impl rustls::client::danger::ServerCertVerifier for Any {
    fn verify_server_cert(&self, cert: &CertificateDer, _: &[CertificateDer], _: &rustls::pki_types::ServerName, _: &[u8], _: rustls::pki_types::UnixTime) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        *self.0.lock().unwrap() = fingerprint(cert);
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer, _: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(&self, _: &[u8], _: &CertificateDer, _: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        rustls::crypto::ring::default_provider().signature_verification_algorithms.supported_schemes()
    }
}

/// One request. Returns the status, the head, the body and the fingerprint of the certificate that the server showed.
fn ask(port: u16, name: &str, host: &str, cookie: &str, method: &str, path: &str, body: &str) -> (u16, String, Value, String) {
    let seen = Arc::new(Any(Mutex::default()));
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(seen.clone())
        .with_no_client_auth();
    let conn = rustls::ClientConnection::new(Arc::new(config), name.to_string().try_into().unwrap()).unwrap();
    let mut s = rustls::StreamOwned::new(conn, TcpStream::connect(("127.0.0.1", port)).unwrap());
    write!(s, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nOrigin: https://{host}\r\nX-MT-Web: 1\r\nCookie: {cookie}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut raw = String::new();
    s.read_to_string(&mut raw).unwrap();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap();
    let print = seen.0.lock().unwrap().clone();
    (head[9..12].parse().unwrap(), head.into(), serde_json::from_str(body).unwrap_or_default(), print)
}

impl Web {
    fn start(test: &str, base: &str, limits: Limits) -> Web {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("site-{test}"));
        let _ = std::fs::remove_dir_all(&dir);
        Web::open(dir, base, limits)
    }

    fn open(dir: PathBuf, base: &str, limits: Limits) -> Web {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let limits = Limits { acme_poll: Duration::from_millis(20), dns_wait: Duration::from_millis(50), ..limits };
        let acme = Acme { live: format!("{base}/dir"), staging: format!("{base}/dir"), cloudflare: format!("{base}/cf") };
        let config = Config { port, listen: [127, 0, 0, 1].into(), data: dir.clone(), limits, newest: String::new(), acme, release: Release { latest: String::new(), ..Release::default() }, ..Config::default() };
        let (server, base_print) = tls::load(&config).unwrap();
        auth::set_login(&dir, "keeper", "page-Secret-0815").unwrap();
        let app = Arc::new(App::new(&config, false).unwrap());
        App::watch(&app);
        let run = app.clone();
        std::thread::spawn(move || server::run(run, listener, server));
        let (status, head, ..) = ask(port, "127.0.0.1", &format!("127.0.0.1:{port}"), "", "POST", "/api/login", r#"{"user":"keeper","password":"page-Secret-0815"}"#);
        assert_eq!(status, 200);
        let cookie = head.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).unwrap().split(';').next().unwrap().to_string();
        Web { app, dir, port, base_print, cookie }
    }

    fn api(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let body = if body.is_null() { String::new() } else { body.to_string() };
        let (status, _, v, _) = ask(self.port, "127.0.0.1", &format!("127.0.0.1:{}", self.port), &self.cookie, method, &format!("/api/{path}"), &body);
        (status, v)
    }

    /// Waits until no order is running.
    fn finished(&self) -> Value {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let (_, v) = self.api("GET", "site", Value::Null);
            if v["step"].is_null() {
                return v;
            }
            assert!(Instant::now() < end, "{v}");
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    fn print_for(&self, name: &str) -> String {
        ask(self.port, name, &format!("127.0.0.1:{}", self.port), "", "GET", "/", "").3
    }

    fn form(&self, more: Value) -> Value {
        let mut v = json!({"mode": "letsencrypt", "domain": NAME, "port": self.port, "check": "http", "http_port": 80, "staging": false, "terms": true});
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        v
    }
}

#[test]
fn http_check_gets_a_certificate_and_closes_the_port() {
    let (world, base) = start_world();
    let web = Web::start("http", &base, Limits::default());
    let http = free_port();
    (world.lock().unwrap().http_port, world.lock().unwrap().refuse_nonce) = (http, true);
    let before = ask(web.port, NAME, NAME, "", "GET", "/", "").0;
    assert_eq!(before, 403, "an unknown name is refused");

    let (status, v) = web.api("POST", "site", web.form(json!({"domain": " Routers.Example.com. ", "http_port": http})));
    assert_eq!(status, 200, "{v}");
    let v = web.finished();
    assert_eq!((&v["error"], &v["complete"], &v["cert"]["issuer"], &v["cert"]["domain"]), (&json!(""), &json!(true), &json!("Test CA 1"), &json!(NAME)), "{v}");
    assert!(TcpStream::connect(("127.0.0.1", http)).is_err(), "the check port is closed again");

    // The name gets the new certificate without a restart. The address and other names keep the old one.
    let new = web.print_for(NAME);
    assert_eq!(v["cert"]["fingerprint"], json!(new));
    assert_ne!(new, web.base_print);
    assert_eq!((web.print_for("127.0.0.1"), web.print_for("localhost")), (web.base_print.clone(), web.base_print.clone()));
    // The page opens with the name, also through another outside port. Foreign names stay refused.
    for (host, want) in [(format!("{NAME}:{}", web.port), 200), (NAME.to_string(), 200), (format!("{NAME}:9443"), 200), (format!("evil.example.com:{}", web.port), 403), ("127.0.0.1:9443".into(), 403)] {
        assert_eq!(ask(web.port, NAME, &host, "", "GET", "/", "").0, want, "{host}");
    }
    let expected = mt_web::tls::about(&CertificateDer::from_pem_file(web.dir.join("tls/site.pem")).unwrap()).unwrap();
    let y = year_now();
    assert!(expected.until > mt_web::log::unix_now() + 19 * 365 * 86400 && expected.until < mt_web::log::unix_now() + 22 * 366 * 86400, "{y}");
    assert!(web.api("GET", "info", Value::Null).1["cert-warning"].is_null());

    // Saving the same again orders nothing. The button does.
    assert_eq!(web.api("POST", "site", web.form(json!({"http_port": http}))).0, 200);
    web.finished();
    assert_eq!(world.lock().unwrap().orders, 1);
    assert_eq!(web.api("POST", "site/order", Value::Null).0, 200);
    web.finished();
    assert_eq!(world.lock().unwrap().orders, 2);
    let second = web.print_for(NAME);
    assert_ne!(second, new, "reinstalled with a new key");

    // After a restart it is still there.
    let again = Web::open(web.dir.clone(), &base, Limits::default());
    assert_eq!(again.print_for(NAME), second);
    // And back to the server's own certificate.
    assert_eq!(again.api("POST", "site", again.form(json!({"mode": "plain"}))).0, 200);
    assert_eq!(again.print_for(NAME), again.base_print);
    assert!(!again.dir.join("tls/site.pem").exists());
}

#[test]
fn a_failed_check_explains_itself_and_keeps_the_old_certificate() {
    let (world, base) = start_world();
    let web = Web::start("failed", &base, Limits::default());
    let http = free_port();
    world.lock().unwrap().http_port = http;
    web.api("POST", "site", web.form(json!({"http_port": http})));
    web.finished();
    let good = web.print_for(NAME);
    assert_ne!(good, web.base_print);

    // Port 80 of the router leads nowhere.
    world.lock().unwrap().http_port = free_port();
    web.api("POST", "site/order", Value::Null);
    let v = web.finished();
    let error = v["error"].as_str().unwrap();
    assert!(error.contains("Timeout during connect") && error.contains("forward port 80"), "{error}");
    assert_eq!(web.print_for(NAME), good);

    // Another program already has the port.
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    web.api("POST", "site", web.form(json!({"http_port": port, "staging": true})));
    let error = web.finished()["error"].as_str().unwrap().to_string();
    assert!(error.contains(&format!("Cannot open port {port}")), "{error}");
    assert_eq!(web.print_for(NAME), good);

    // A certificate for another name is never used.
    (world.lock().unwrap().http_port, world.lock().unwrap().wrong_name) = (http, true);
    web.api("POST", "site", web.form(json!({"http_port": http})));
    web.api("POST", "site/order", Value::Null);
    assert!(web.finished()["error"].as_str().unwrap().contains("not for the name"));
    assert_eq!(web.print_for(NAME), good);
    let (_, log) = web.api("GET", "log?problems=1", Value::Null);
    assert_eq!(log["count"], 3, "{log}");
}

#[test]
fn dns_check_uses_cloudflare_and_hides_the_token() {
    let (world, base) = start_world();
    let web = Web::start("dns", &base, Limits::default());
    let dns = |token: &str| web.form(json!({"check": "dns", "token": token}));
    assert_eq!(web.api("POST", "site", dns("")).0, 400, "a token is needed");
    web.api("POST", "site", dns("wrong-token"));
    let error = web.finished()["error"].as_str().unwrap().to_string();
    assert!(error.contains("Invalid access token") && error.contains("DNS > Edit") && !error.contains("wrong-token"), "{error}");

    web.api("POST", "site", dns(TOKEN));
    let v = web.finished();
    assert_eq!((&v["error"], &v["token"], &v["complete"]), (&json!(""), &json!(true), &json!(true)), "{v}");
    {
        let w = world.lock().unwrap();
        assert_eq!((w.made, w.records.len()), (1, 0), "the record is deleted afterwards");
        assert!(w.seen.contains(&"GET /zones?name=example.com".to_string()));
    }
    // An empty field uses the saved token.
    web.api("POST", "site/order", Value::Null);
    assert_eq!(web.finished()["error"], "");
    // The token is never readable: not in an answer, not in a file.
    for p in ["site", "info", "log"] {
        assert!(!web.api("GET", p, Value::Null).1.to_string().contains(TOKEN), "{p}");
    }
    for f in ["site.json", "log.jsonl"] {
        assert!(!std::fs::read_to_string(web.dir.join(f)).unwrap().contains(TOKEN), "{f}");
    }
    // Without the DNS check it is forgotten.
    web.api("POST", "site", web.form(json!({"mode": "plain"})));
    assert_eq!(web.api("GET", "site", Value::Null).1["token"], false);
}

#[test]
fn renews_by_itself_but_not_again_and_again() {
    let (world, base) = start_world();
    let http = free_port();
    (world.lock().unwrap().http_port, world.lock().unwrap().old) = (http, true);
    let limits = Limits { renew_retry: Duration::from_secs(4), ..Limits::default() };
    let web = Web::start("renew", &base, limits.clone());
    web.api("POST", "site", web.form(json!({"http_port": http})));
    let v = web.finished();
    assert_eq!(v["error"], "", "{v}");
    assert!(web.api("GET", "info", Value::Null).1["cert-warning"].as_str().unwrap().contains("expires in"));
    drop(web);
    // A restart looks at once, but the last order is too fresh.
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("site-renew");
    let early = Web::open(dir.clone(), &base, Limits::default());
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(world.lock().unwrap().orders, 1, "waits after the last try");
    drop(early);
    world.lock().unwrap().old = false;
    std::thread::sleep(Duration::from_secs(5));
    let later = Web::open(dir, &base, limits);
    let end = Instant::now() + Duration::from_secs(15);
    while !later.api("GET", "info", Value::Null).1["cert-warning"].is_null() {
        assert!(Instant::now() < end, "not renewed");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(world.lock().unwrap().orders, 2);
}

#[test]
fn uploads_are_checked() {
    let web = Web::start("upload", "http://127.0.0.1:1", Limits::default());
    let pair = |name: &str, from: i32, until: i32| {
        let key = rcgen::KeyPair::generate().unwrap();
        let mut p = rcgen::CertificateParams::new(vec![name.to_string()]).unwrap();
        (p.not_before, p.not_after) = (rcgen::date_time_ymd(from, 1, 1), rcgen::date_time_ymd(until, 1, 1));
        (p.self_signed(&key).unwrap().pem(), key.serialize_pem())
    };
    let y = year_now();
    let (good, old, wild, other) = (pair(NAME, y - 1, y + 9), pair(NAME, y - 2, y - 1), pair("*.example.com", y - 1, y + 9), pair("else.example.net", y - 1, y + 9));
    let send = |cert: &str, key: &str| web.api("POST", "site", web.form(json!({"mode": "upload", "cert": cert, "key": key})));
    for (cert, key, want) in [(&old.0, &old.1, "expired"), (&other.0, &other.1, "not for the name"), (&good.0, &other.1, "do not belong together"), (&good.0, &String::new(), "private key"), (&String::new(), &good.1, "no PEM certificate")] {
        let (status, v) = send(cert, key);
        assert!(status == 400 && v["error"].as_str().unwrap().contains(want), "{want}: {v}");
        assert_eq!(web.print_for(NAME), web.base_print, "{want}");
    }
    for (cert, key) in [&good, &wild] {
        let (status, v) = send(&format!("some text\n{cert}"), key);
        assert_eq!((status, &v["complete"]), (200, &json!(true)), "{v}");
        assert_eq!(v["cert"]["fingerprint"], json!(web.print_for(NAME)));
        assert!(!v.to_string().contains("PRIVATE"), "the key is never sent back");
    }
    assert!(!std::fs::read_to_string(web.dir.join("tls/site.pem")).unwrap().contains("some text"));
    // `mt-web use-cert` wins over the page.
    assert_eq!(site::forget(&web.dir), Ok(true));
    let again = Web::open(web.dir.clone(), "http://127.0.0.1:1", Limits::default());
    assert_eq!(again.print_for(NAME), again.base_print);
}

#[test]
fn the_port_can_change_without_locking_anybody_out() {
    let web = Web::start("port", "http://127.0.0.1:1", Limits::default());
    let plain = |port: u64| web.api("POST", "site", web.form(json!({"mode": "plain", "port": port})));
    assert_eq!((plain(0).0, plain(70000).0), (400, 400));
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let (status, v) = plain(taken.local_addr().unwrap().port().into());
    assert!(status == 400 && v["error"].as_str().unwrap().contains("Nothing was changed"), "{v}");
    let new = free_port();
    let (status, v) = plain(new.into());
    assert_eq!((status, &v["ports"]), (200, &json!([web.port, new])), "{v}");
    for p in [web.port, new] {
        assert_eq!(ask(p, "127.0.0.1", &format!("127.0.0.1:{p}"), &web.cookie, "GET", "/api/site", "").0, 200, "port {p}");
    }
    // The next start uses the new port, until somebody changes the settings file.
    let config = |port| Config { port, data: web.dir.clone(), ..Config::default() };
    assert_eq!(site::start_port(&config(web.port)), new);
    assert_eq!(site::start_port(&config(9999)), 9999);
    // Going back does not open anything twice.
    assert_eq!(plain(web.port.into()).1["ports"], json!([new, web.port]));
    assert_eq!(site::start_port(&config(web.port)), web.port);
}

#[test]
fn wrong_input_and_strangers_are_refused() {
    let (world, base) = start_world();
    let web = Web::start("input", &base, Limits::default());
    for name in ["", "routers", "192.168.1.2", "https://routers.example.com", "routers.example.com:8480", "a..example.com", "-a.example.com", "*.example.com", "a b.example.com"] {
        assert_eq!(web.api("POST", "site", web.form(json!({"domain": name}))).0, 400, "{name}");
    }
    for more in [json!({"terms": false}), json!({"check": "x"}), json!({"mode": "x"}), json!({"http_port": web.port}), json!({"http_port": 0})] {
        assert_eq!(web.api("POST", "site", web.form(more.clone())).0, 400, "{more}");
    }
    assert!(!web.dir.join("site.json").exists(), "nothing was saved");
    for (method, path) in [("GET", "/api/site"), ("POST", "/api/site"), ("POST", "/api/site/order")] {
        assert_eq!(ask(web.port, "127.0.0.1", &format!("127.0.0.1:{}", web.port), "", method, path, "{}").0, 401, "{path}");
    }
    assert_eq!(web.api("POST", "site/order", Value::Null).0, 400);
    // Only one order at a time.
    let http = free_port();
    (world.lock().unwrap().http_port, world.lock().unwrap().hold) = (http, true);
    assert_eq!(web.api("POST", "site", web.form(json!({"http_port": http}))).0, 200);
    assert_eq!((web.api("POST", "site/order", Value::Null).0, web.api("POST", "site", web.form(json!({"mode": "plain"}))).0), (409, 409));
    world.lock().unwrap().hold = false;
    assert_eq!(web.finished()["error"], "");
    let _ = &web.app;
}
