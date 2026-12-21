//! Gets a certificate from Let's Encrypt (ACME, RFC 8555) with the HTTP check on port 80 or a DNS record at Cloudflare.
use crate::files::private_write;
use crate::http::read_head;
use crate::server::Timed;
use crate::web::{send, Reply};
use base64::{prelude::BASE64_URL_SAFE_NO_PAD as B64, Engine};
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long Let's Encrypt may take for one step.
const PATIENCE: Duration = Duration::from_secs(180);

pub enum Check {
    /// Answers on this address and port, only while the check runs.
    Http { listen: IpAddr, port: u16 },
    /// Makes a TXT record, and waits this long until everybody can see it.
    Cloudflare { base: String, token: String, wait: Duration },
}

pub struct Order<'a> {
    pub directory: &'a str,
    /// File with the key of the account at Let's Encrypt. Made when missing.
    pub account: &'a Path,
    pub domain: &'a str,
    pub check: Check,
    pub poll: Duration,
}

struct Session {
    key: EcdsaKeyPair,
    jwk: Value,
    kid: Option<String>,
    new_nonce: String,
    nonce: Mutex<Option<String>>,
}

fn account_key(file: &Path) -> Result<EcdsaKeyPair, String> {
    let rng = SystemRandom::new();
    if !file.exists() {
        let new = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).map_err(|_| "Cannot make an account key")?;
        private_write(file, new.as_ref())?;
    }
    let raw = std::fs::read(file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
    EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &raw, &rng).map_err(|_| format!("{} is damaged. Delete it and try again", file.display()))
}

/// The error in an answer of Let's Encrypt, in words that help.
fn problem(v: &Value, domain: &str) -> String {
    let detail = v["detail"].as_str().unwrap_or("no reason given");
    let kind = v["type"].as_str().unwrap_or("").rsplit(':').next().unwrap_or("");
    let hint = match kind {
        "connection" => format!(" Port 80 of {domain} cannot be reached from the internet. Does the router forward port 80 to this server, and does a firewall allow it?"),
        "dns" => format!(" Does the name {domain} exist in the public DNS, with your public IP address?"),
        "unauthorized" => format!(" Something else answered for {domain}. Is port 80 forwarded to another server or program, or does the name have another address?"),
        "caa" => " A CAA record of the domain does not allow Let's Encrypt.".to_string(),
        "rateLimited" => " Wait until that time before you try again. The test system has its own, higher limits.".to_string(),
        _ => String::new(),
    };
    format!("Let's Encrypt said: {}.{hint}", detail.trim_end_matches('.'))
}

impl Session {
    fn nonce(&self) -> Result<String, String> {
        if let Some(n) = self.nonce.lock().unwrap().take() {
            return Ok(n);
        }
        let r = send("HEAD", &self.new_nonce, &[], b"")?;
        r.header("replay-nonce").map(String::from).ok_or_else(|| "Let's Encrypt gave an unexpected answer (no nonce)".into())
    }

    /// A signed request. `None` only reads.
    fn post(&self, url: &str, payload: Option<&Value>, domain: &str) -> Result<Reply, String> {
        for _ in 0..4 {
            let mut head = json!({"alg": "ES256", "nonce": self.nonce()?, "url": url});
            match &self.kid {
                Some(k) => head["kid"] = k.as_str().into(),
                None => head["jwk"] = self.jwk.clone(),
            }
            let head = B64.encode(head.to_string());
            let payload = payload.map_or(String::new(), |p| B64.encode(p.to_string()));
            let sign = self.key.sign(&SystemRandom::new(), format!("{head}.{payload}").as_bytes()).map_err(|_| "Cannot sign the request")?;
            let body = json!({"protected": head, "payload": payload, "signature": B64.encode(sign.as_ref())}).to_string();
            let r = send("POST", url, &[("Content-Type", "application/jose+json")], body.as_bytes())?;
            *self.nonce.lock().unwrap() = r.header("replay-nonce").map(String::from);
            if r.status < 300 {
                return Ok(r);
            }
            let v = r.json();
            // Nonces expire. The answer brings a new one.
            if !v["type"].as_str().unwrap_or("").ends_with(":badNonce") {
                return Err(problem(&v, domain));
            }
        }
        Err("Let's Encrypt refused the request several times (badNonce)".into())
    }

    /// Reads `url` until its status is not one of `busy`.
    fn wait(&self, url: &str, busy: &[&str], poll: Duration, domain: &str) -> Result<Value, String> {
        let end = Instant::now() + PATIENCE;
        loop {
            let v = self.post(url, None, domain)?.json();
            if !busy.contains(&v["status"].as_str().unwrap_or("")) {
                return Ok(v);
            }
            if Instant::now() > end {
                return Err("Let's Encrypt did not finish in time. Try again later".into());
            }
            std::thread::sleep(poll);
        }
    }
}

fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key].as_str().ok_or_else(|| format!("Let's Encrypt gave an unexpected answer (no {key})"))
}

/// Orders a certificate. `say` hears each step. Returns the certificate chain and its new key, both as PEM.
pub fn issue(o: &Order, say: &dyn Fn(&str)) -> Result<(String, String), String> {
    say("Contacting Let's Encrypt");
    let dir = send("GET", o.directory, &[], b"")?;
    if dir.status != 200 {
        return Err(format!("Let's Encrypt answered with error {}. Try again later", dir.status));
    }
    let dir = dir.json();
    let key = account_key(o.account)?;
    let point = key.public_key().as_ref();
    let jwk = json!({"crv": "P-256", "kty": "EC", "x": B64.encode(&point[1..33]), "y": B64.encode(&point[33..65])});
    // The fields are in alphabetical order without spaces, as RFC 7638 wants it.
    let thumb = B64.encode(Sha256::digest(jwk.to_string()));
    let mut s = Session { key, jwk, kid: None, new_nonce: field(&dir, "newNonce")?.into(), nonce: Mutex::default() };
    let account = s.post(field(&dir, "newAccount")?, Some(&json!({"termsOfServiceAgreed": true})), o.domain)?;
    s.kid = Some(account.header("location").ok_or("Let's Encrypt gave an unexpected answer (no account)")?.into());

    let new = json!({"identifiers": [{"type": "dns", "value": o.domain}]});
    let order = s.post(field(&dir, "newOrder")?, Some(&new), o.domain)?;
    let order_url = order.header("location").ok_or("Let's Encrypt gave an unexpected answer (no order)")?.to_string();
    let order = order.json();
    for url in order["authorizations"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let auth = s.post(url, None, o.domain)?.json();
        if auth["status"] == "valid" {
            continue;
        }
        let kind = if matches!(o.check, Check::Http { .. }) { "http-01" } else { "dns-01" };
        let challenge = auth["challenges"].as_array().into_iter().flatten().find(|c| c["type"] == kind);
        let challenge = challenge.ok_or_else(|| format!("Let's Encrypt does not offer the check {kind} for this name"))?;
        let token = field(challenge, "token")?;
        if token.is_empty() || !token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err("Let's Encrypt gave an unexpected answer (token)".into());
        }
        let proof = format!("{token}.{thumb}");
        // Both are undone when they go out of scope, also after an error.
        let (_http, _dns);
        match &o.check {
            Check::Http { listen, port } => {
                _http = Answering::start(*listen, *port, format!("/.well-known/acme-challenge/{token}"), proof)?;
                say(&format!("Port {port} is open. Let's Encrypt is checking {}", o.domain));
            }
            Check::Cloudflare { base, token, wait } => {
                say("Making a temporary DNS record at Cloudflare");
                _dns = Record::make(base, token, o.domain, &B64.encode(Sha256::digest(proof)))?;
                std::thread::sleep(*wait);
                say(&format!("Let's Encrypt is checking the DNS record of {}", o.domain));
            }
        }
        s.post(field(challenge, "url")?, Some(&json!({})), o.domain)?;
        let done = s.wait(url, &["pending", "processing"], o.poll, o.domain)?;
        if done["status"] != "valid" {
            let why = done["challenges"].as_array().into_iter().flatten().find(|c| c["error"].is_object()).map(|c| c["error"].clone());
            return Err(problem(&why.unwrap_or_default(), o.domain));
        }
    }

    say("The check passed. Getting the certificate");
    let fail = |e: rcgen::Error| format!("Cannot make a certificate request: {e}");
    let key = rcgen::KeyPair::generate().map_err(fail)?;
    let mut p = rcgen::CertificateParams::new(vec![o.domain.to_string()]).map_err(fail)?;
    p.distinguished_name = rcgen::DistinguishedName::new();
    let csr = p.serialize_request(&key).map_err(fail)?;
    s.wait(&order_url, &["pending"], o.poll, o.domain)?;
    s.post(field(&order, "finalize")?, Some(&json!({"csr": B64.encode(csr.der())})), o.domain)?;
    let done = s.wait(&order_url, &["processing", "ready"], o.poll, o.domain)?;
    if done["status"] != "valid" {
        return Err(problem(&done["error"], o.domain));
    }
    let chain = s.post(field(&done, "certificate")?, None, o.domain)?;
    let chain = String::from_utf8(chain.body).map_err(|_| "Let's Encrypt gave an unexpected certificate")?;
    Ok((chain, key.serialize_pem()))
}

/// Answers exactly one path over plain HTTP until it is dropped. Everything else gets 404.
struct Answering(Arc<AtomicBool>, Option<JoinHandle<()>>);

impl Answering {
    fn start(listen: IpAddr, port: u16, path: String, proof: String) -> Result<Answering, String> {
        // On Linux `::` takes IPv6 and IPv4. Let's Encrypt prefers IPv6 when the name has such an address.
        let listener = if cfg!(unix) && listen.is_unspecified() {
            TcpListener::bind((Ipv6Addr::UNSPECIFIED, port)).or_else(|_| TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)))
        } else {
            TcpListener::bind((listen, port))
        };
        let listener = listener.and_then(|l| l.set_nonblocking(true).map(|_| l)).map_err(|e| {
            let why = match e.kind() {
                std::io::ErrorKind::AddrInUse => "Another program on this server uses it. Stop that program for a moment, choose another port here, or use the DNS check",
                std::io::ErrorKind::PermissionDenied => "The service has no right to use ports below 1024. Is the service file from version 0.4.0 or newer installed?",
                _ => "",
            };
            format!("Cannot open port {port} for the check: {e}. {why}")
        })?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let answer = Arc::new((path, proof));
        let open = Arc::new(AtomicUsize::new(0));
        let job = std::thread::spawn(move || {
            while !stopped.load(Ordering::SeqCst) {
                let Ok((tcp, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                };
                if open.load(Ordering::SeqCst) >= 64 {
                    continue;
                }
                open.fetch_add(1, Ordering::SeqCst);
                let (answer, mine) = (answer.clone(), open.clone());
                let started = std::thread::Builder::new().spawn(move || {
                    let _ = reply(tcp, &answer.0, &answer.1);
                    mine.fetch_sub(1, Ordering::SeqCst);
                });
                if started.is_err() {
                    open.fetch_sub(1, Ordering::SeqCst);
                }
            }
        });
        Ok(Answering(stop, Some(job)))
    }
}

impl Drop for Answering {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
        // Waiting for the thread means that the port is closed again after this line.
        if let Some(j) = self.1.take() {
            let _ = j.join();
        }
    }
}

fn reply(tcp: std::net::TcpStream, path: &str, proof: &str) -> std::io::Result<()> {
    let wait = Duration::from_secs(10);
    tcp.set_nonblocking(false)?;
    tcp.set_write_timeout(Some(wait))?;
    let mut r = BufReader::new(Timed(tcp, Arc::new(Mutex::new(Instant::now() + wait))));
    let Some((start, _)) = read_head(&mut r)? else { return Ok(()) };
    let mut parts = start.split(' ');
    let right = parts.next() == Some("GET") && parts.next() == Some(path);
    let (status, body) = if right { ("200 OK", proof) } else { ("404 Not Found", "") };
    let w = r.get_mut();
    write!(w, "HTTP/1.1 {status}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())?;
    w.flush()
}

/// A TXT record at Cloudflare that is deleted when this is dropped.
struct Record {
    url: String,
    token: String,
}

fn cloudflare(method: &str, url: &str, token: &str, body: &str) -> Result<Value, String> {
    let bearer = format!("Bearer {token}");
    let r = send(method, url, &[("Authorization", &bearer), ("Content-Type", "application/json")], body.as_bytes())?;
    let v = r.json();
    if r.status < 300 && v["success"] == true {
        return Ok(v["result"].clone());
    }
    let why = v["errors"][0]["message"].as_str().unwrap_or("no reason given");
    Err(format!("Cloudflare refused the request ({}): {why}. The API token needs the permission Zone > DNS > Edit for this domain", r.status))
}

impl Record {
    fn make(base: &str, token: &str, domain: &str, value: &str) -> Result<Record, String> {
        // The zone is the domain itself or one of the names above it.
        let mut name = domain;
        let zone = loop {
            let found = cloudflare("GET", &format!("{base}/zones?name={name}"), token, "")?;
            if let Some(id) = found[0]["id"].as_str().filter(|i| i.bytes().all(|b| b.is_ascii_alphanumeric())) {
                break id.to_string();
            }
            name = match name.split_once('.') {
                Some((_, up)) if up.contains('.') => up,
                _ => return Err(format!("The Cloudflare token does not give access to {domain}. Is the domain at Cloudflare, and does the token include it?")),
            };
        };
        let records = format!("{base}/zones/{zone}/dns_records");
        let new = json!({"type": "TXT", "name": format!("_acme-challenge.{domain}"), "content": value, "ttl": 60});
        let made = cloudflare("POST", &records, token, &new.to_string())?;
        let id = made["id"].as_str().filter(|i| i.bytes().all(|b| b.is_ascii_alphanumeric())).ok_or("Cloudflare gave an unexpected answer")?;
        Ok(Record { url: format!("{records}/{id}"), token: token.into() })
    }
}

impl Drop for Record {
    fn drop(&mut self) {
        if let Err(e) = cloudflare("DELETE", &self.url, &self.token, "") {
            eprintln!("The temporary DNS record could not be deleted: {e}");
        }
    }
}
