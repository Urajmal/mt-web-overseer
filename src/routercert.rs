//! Puts your own certificate on a router's HTTPS service (www-ssl), RouterOS 7 only.
//!
//! Order of work, from the MikroTik manual (`/certificate import`, `/ip service`):
//! 1. read which certificate www-ssl uses now, and on which port;
//! 2. import the certificate, then its key (`no-key-export=yes`), then the chain, as `pem=` text,
//!    or, on versions without `pem=`, as a file that the import deletes;
//! 3. find the imported row by its SHA-256 fingerprint and check that it has its key and is valid;
//! 4. point www-ssl at it;
//! 5. prove the switch with a fresh TLS handshake, as a browser would see it;
//! 6. if anything after step 4 fails, point www-ssl back at the old certificate and prove that too.
//!
//! The old certificate is never removed. Nothing uploaded is stored here. Steps never contain PEM text, keys or passphrases.
use crate::api::{fail, list, router, text, Fail, Res};
use crate::client::{fingerprint, probe, Client, Error};
use crate::secure::service;
use crate::store::Device;
use base64::{prelude::BASE64_STANDARD, Engine};
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// RouterOS keeps file contents only up to just under 60 KiB.
pub const MAX_PEM: usize = 61439;

/// One `-----BEGIN …-----` block.
#[derive(Clone)]
pub struct Pem {
    pub label: String,
    pub text: String,
    pub der: Vec<u8>,
}

/// All PEM blocks in a text, in order. Header lines such as `Proc-Type:` are kept in the text, not in the DER.
pub fn blocks(s: &str) -> Vec<Pem> {
    let mut out = Vec::new();
    let mut open: Option<(String, Vec<&str>, String)> = None;
    for line in s.lines().map(str::trim) {
        match &mut open {
            None => {
                if let Some(label) = line.strip_prefix("-----BEGIN ").and_then(|l| l.strip_suffix("-----")) {
                    open = Some((label.to_string(), vec![line], String::new()));
                }
            }
            Some((label, lines, body)) => {
                lines.push(line);
                if line == format!("-----END {label}-----") {
                    let der = BASE64_STANDARD.decode(body.as_bytes()).unwrap_or_default();
                    out.push(Pem { label: label.clone(), text: lines.join("\n") + "\n", der });
                    open = None;
                } else if !line.contains(':') {
                    body.push_str(line);
                }
            }
        }
    }
    out
}

/// What will be sent, checked as far as possible without the router.
pub struct Upload {
    pub leaf: Pem,
    pub chain: Vec<Pem>,
    pub key: Pem,
    pub encrypted: bool,
    pub passphrase: String,
    /// SHA-256 of the leaf, lower-case hex like RouterOS shows it.
    pub fingerprint: String,
    pub warnings: Vec<String>,
}

impl Upload {
    pub fn summary(&self) -> Value {
        json!({"fingerprint": self.fingerprint, "chain": self.chain.len(), "encrypted": self.encrypted, "warnings": self.warnings})
    }
}

const EC_OID: [u8; 9] = [0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
const ED25519_OID: [u8; 5] = [0x06, 0x03, 0x2b, 0x65, 0x70];

/// Checks the PEM texts: a certificate, a key, a passphrase for an encrypted key, a key that belongs to the
/// certificate (when it is not encrypted), and the size limit. Nothing has been sent anywhere when this fails.
pub fn prepare(cert: &str, key: &str, passphrase: &str) -> Res<Upload> {
    let in_cert = blocks(cert);
    let mut certs = in_cert.iter().filter(|b| b.label == "CERTIFICATE").cloned();
    let Some(leaf) = certs.next() else {
        return fail(400, "input", "The certificate file has no PEM certificate (-----BEGIN CERTIFICATE-----). PKCS#12 (.p12, .pfx) and DER files are not accepted here; convert them to PEM first");
    };
    let chain: Vec<Pem> = certs.collect();
    if std::iter::once(&leaf).chain(&chain).any(|c| c.der.is_empty()) {
        return fail(400, "input", "A certificate in the file cannot be read. Is the file complete?");
    }
    // The key may also sit in the certificate file.
    let keys: Vec<Pem> = blocks(key).into_iter().chain(in_cert).filter(|b| b.label.ends_with("PRIVATE KEY")).collect();
    let Some(key) = keys.into_iter().next() else {
        return fail(400, "input", "No private key was found (-----BEGIN … PRIVATE KEY-----). The router needs the key to serve the certificate");
    };
    let encrypted = key.label == "ENCRYPTED PRIVATE KEY" || key.text.contains("Proc-Type: 4,ENCRYPTED");
    if encrypted && passphrase.is_empty() {
        return fail(400, "input", "The key is encrypted. Enter its passphrase");
    }
    let mut warnings = Vec::new();
    if !encrypted {
        let der = PrivateKeyDer::from_pem_slice(key.text.as_bytes()).or_else(|e| fail(400, "input", format!("The private key cannot be read: {e}")))?;
        let all: Vec<CertificateDer<'static>> = std::iter::once(&leaf).chain(&chain).map(|c| CertificateDer::from(c.der.clone())).collect();
        crate::tls::check_pair(all, der).or_else(|e| fail(400, "input", format!("The certificate and the key do not belong together ({e}). Nothing was sent")))?;
        let ec = key.label == "EC PRIVATE KEY" || (key.label == "PRIVATE KEY" && [&EC_OID[..], &ED25519_OID[..]].iter().any(|oid| key.der.windows(oid.len()).any(|w| w == *oid)));
        if ec {
            warnings.push("This is an ECDSA or EdDSA key. Recent RouterOS 7 versions accept it, but RSA works on every version. If the switch fails, try an RSA key".to_string());
        }
    } else {
        warnings.push("The key is encrypted, so only the router can check that it belongs to the certificate".to_string());
    }
    let size = leaf.text.len() + key.text.len() + chain.iter().map(|c| c.text.len()).sum::<usize>();
    if size > MAX_PEM {
        return fail(400, "input", format!("The files are too large for RouterOS ({size} bytes, at most {MAX_PEM}). Leave out certificates the browsers do not need"));
    }
    let fingerprint = fingerprint(&leaf.der);
    Ok(Upload { leaf, chain, key, encrypted, passphrase: if encrypted { passphrase.to_string() } else { String::new() }, fingerprint, warnings })
}

/// The result of a successful switch.
pub struct Done {
    pub old: String,
    pub new: String,
}

/// RouterOS answers an import with counters, as a list of one entry or as one object.
fn counters(v: &Value) -> Value {
    if v.is_array() { v[0].clone() } else { v.clone() }
}

fn count(v: &Value, k: &str) -> u64 {
    text(v, k).parse().unwrap_or(0)
}

/// Fingerprints are compared without colons and case.
fn same_print(a: &str, b: &str) -> bool {
    let clean = |s: &str| s.replace(':', "").to_lowercase();
    !a.is_empty() && clean(a) == clean(b)
}

pub struct Job<'a> {
    pub device: &'a Device,
    pub wait: Duration,
    /// How long the router may take to serve the new certificate.
    pub probe_wait: Duration,
    /// The port to look at: the one this page uses for HTTPS, otherwise www-ssl's own.
    pub probe_port: Option<u16>,
    pub steps: Vec<String>,
}

impl Job<'_> {
    fn step(&mut self, s: impl Into<String>) {
        self.steps.push(s.into());
    }

    /// A client pinned to `print`, or the device's own pin.
    fn client(&self, print: Option<&str>) -> Client {
        let d = Device { fingerprint: print.map(String::from).or(self.device.fingerprint.clone()), ..self.device.clone() };
        Client::new(&d, self.wait)
    }

    /// Waits until the router serves `want`. Returns what was seen last.
    fn served(&self, host: &str, port: u16, want: &str) -> Result<String, String> {
        let end = Instant::now() + self.probe_wait;
        loop {
            let last;
            match probe(host, port) {
                Ok(seen) if same_print(&seen, want) => return Ok(seen),
                Ok(seen) => last = format!("the router still serves {seen}"),
                Err(Error::Net { message, .. }) | Err(Error::Router { message, .. }) => last = message,
                Err(Error::Cert { fingerprint, .. }) => last = format!("the router serves {fingerprint}"),
            }
            if Instant::now() >= end {
                return Err(last);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// Imports one PEM block as `pem=` text, or as a file when this version has no `pem=`.
    fn import(&mut self, c: &Client, name: &str, pem: &Pem, key: bool, use_file: &mut bool, secret: &str) -> Res<Value> {
        let mut body = json!({"name": name});
        if key {
            body["no-key-export"] = "yes".into();
            if !secret.is_empty() {
                body["passphrase"] = secret.into();
            }
        }
        if !*use_file {
            let mut b = body.clone();
            b["pem"] = pem.text.clone().into();
            match c.call("POST", "certificate/import", Some(&b), false) {
                Ok(v) => return Ok(counters(&v)),
                Err(Error::Router { message, .. }) if { let m = message.to_lowercase(); m.contains("pem") || m.contains("unknown parameter") } => {
                    self.step("this RouterOS has no import from text (pem=), so files are used");
                    *use_file = true;
                }
                Err(e) => return Err(clean(crate::api::describe(e), &[&pem.text, secret])),
            }
        }
        let file = format!("{name}{}.pem", if key { "-key" } else { "" });
        let made = c.call("PUT", "file", Some(&json!({"name": file, "contents": pem.text})), false);
        if let Err(e) = made {
            return Err(clean(crate::api::describe(e), &[&pem.text, secret]));
        }
        body["file-name"] = file.clone().into();
        let r = c.call("POST", "certificate/import", Some(&body), false);
        // The import deletes the file; when it failed, the file is removed here, because it may hold the key.
        if let Ok(files) = c.get("file?.proplist=.id,name") {
            for f in list(&files).filter(|f| f["name"] == file.as_str()) {
                let _ = c.call("DELETE", &format!("file/{}", text(f, ".id")), None, false);
            }
        }
        r.map(|v| counters(&v)).map_err(|e| clean(crate::api::describe(e), &[&pem.text, secret]))
    }

    /// Removes certificate rows that this run imported. The old certificate is never touched.
    fn remove(&mut self, c: &Client, base: &str, keep: &str) {
        let Ok(all) = c.get("certificate") else { return };
        let mine: Vec<(String, String)> = list(&all)
            .filter(|r| { let n = text(r, "name"); (n == base || n.starts_with(&format!("{base}-"))) && n != keep })
            .map(|r| (text(r, ".id").to_string(), text(r, "name").to_string()))
            .collect();
        let gone: Vec<String> = mine.into_iter().filter(|(id, _)| c.call("DELETE", &format!("certificate/{id}"), None, false).is_ok()).map(|x| x.1).collect();
        if !gone.is_empty() {
            self.step(format!("removed what was imported: {}", gone.join(", ")));
        }
    }

    /// Does the work on the router. `confirm` runs after the router serves the new certificate; when it fails,
    /// the old certificate is put back as well.
    pub fn run(&mut self, c: &Client, up: &Upload, name: &str, confirm: &dyn Fn(&str) -> Res<()>) -> Res<Done> {
        let services = router(c.get("ip/service"))?;
        self.step("connected");
        let Some(s) = service(&services, "www-ssl") else { return fail(502, "unsupported", "This router has no www-ssl service") };
        let (sid, old) = (text(s, ".id").to_string(), text(s, "certificate").to_string());
        let port = text(s, "port").parse().unwrap_or(443);
        if s["disabled"] == "true" {
            return fail(400, "input", "HTTPS (www-ssl) is turned off on this router. Turn it on first, with Enable HTTPS on this page or under IP > Services in WinBox. Nothing was changed");
        }
        let shown_old = if old.is_empty() || old == "none" { "no certificate".to_string() } else { old.clone() };
        self.step(format!("www-ssl now uses {shown_old} on port {port}"));
        let certs = router(c.get("certificate"))?;
        let old_print = list(&certs).find(|r| r["name"] == old.as_str()).map(|r| text(r, "fingerprint").to_string()).unwrap_or_default();
        if same_print(&old_print, &up.fingerprint) {
            return fail(400, "input", "The router already serves this certificate. Nothing was changed");
        }
        let probe_port = self.probe_port.unwrap_or(port);
        let host = self.device.host.clone();

        // An earlier run may have imported it already; then it is used again.
        let there = list(&certs).find(|r| same_print(text(r, "fingerprint"), &up.fingerprint) && r["private-key"] == "true").map(|r| text(r, "name").to_string());
        let new = match there {
            Some(n) => {
                self.step(format!("this certificate is already on the router as {n}, so it is used again"));
                n
            }
            None => {
                let mut use_file = false;
                let mut total = (0, 0, 0);
                let parts: Vec<(String, &Pem, bool)> = std::iter::once((name.to_string(), &up.leaf, false))
                    .chain(std::iter::once((name.to_string(), &up.key, true)))
                    .chain(up.chain.iter().enumerate().map(|(i, p)| (format!("{name}-ca{}", i + 1), p, false)))
                    .collect();
                for (n, pem, key) in parts {
                    let r = self.import(c, &n, pem, key, &mut use_file, &up.passphrase);
                    let r = match r {
                        Ok(r) => r,
                        Err(e) => {
                            self.remove(c, name, &old);
                            return Err(e);
                        }
                    };
                    total.0 += count(&r, "certificates-imported");
                    total.1 += count(&r, "private-keys-imported");
                    total.2 += count(&r, "decryption-failures");
                }
                let plural = |n: u64, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
                self.step(format!("imported {name} ({}, {}{})", plural(total.0, "certificate"), plural(total.1, "key"),
                    if total.2 > 0 { format!(", {}", plural(total.2, "decryption failure")) } else { String::new() }));
                // The row is found by its fingerprint, so a renamed or missing import is noticed.
                let rows = router(c.get("certificate"))?;
                let Some(row) = list(&rows).find(|r| same_print(text(r, "fingerprint"), &up.fingerprint)).cloned() else {
                    self.remove(c, name, &old);
                    return fail(502, "router", "The router did not list the imported certificate, so www-ssl was not changed");
                };
                let why = if row["private-key"] != "true" {
                    Some(if total.2 > 0 || up.encrypted { "The router imported the certificate but not its key. Is the passphrase right?" } else { "The router imported the certificate but not its key" })
                } else if row["invalid"] == "true" || row["expired"] == "true" {
                    Some("The router says this certificate is expired or not yet valid")
                } else {
                    None
                };
                if let Some(why) = why {
                    self.remove(c, name, &old);
                    return fail(502, "router", format!("{why}. www-ssl was not changed"));
                }
                let until = [text(&row, "invalid-after"), text(&row, "expires-after")].into_iter().find(|t| !t.is_empty()).map(|t| format!(", valid until {t}")).unwrap_or_default();
                self.step(format!("key present and fingerprint matches{until}"));
                text(&row, "name").to_string()
            }
        };

        // A lost answer here is normal: the router may restart the service with the new certificate.
        match c.call("PATCH", &format!("ip/service/{sid}"), Some(&json!({"certificate": new})), false) {
            Ok(_) | Err(Error::Net { sent: true, .. }) => {}
            Err(e) => {
                self.remove(c, name, &old);
                return Err(crate::api::describe(e));
            }
        }
        self.step("www-ssl set");
        let proof = self.served(&host, probe_port, &up.fingerprint).map_err(|why| format!("the new certificate is not served on port {probe_port}: {why}"));
        let proof = proof.and_then(|_| {
            self.step("the router now serves the new certificate \u{2714}");
            confirm(&up.fingerprint).map_err(|(_, e)| text(&e, "error").to_string())
        });
        if let Err(why) = proof {
            return Err(self.roll_back(&sid, &old, &old_print, &up.fingerprint, name, probe_port, &why));
        }
        Ok(Done { old, new })
    }

    /// Points www-ssl back at the old certificate, over whichever pin works now, and proves it.
    #[allow(clippy::too_many_arguments)]
    fn roll_back(&mut self, sid: &str, old: &str, old_print: &str, new_print: &str, base: &str, port: u16, why: &str) -> Fail {
        self.step(format!("check failed: {why}"));
        let back = if old.is_empty() { "none" } else { old };
        let shown = if old.is_empty() || old == "none" { "no certificate" } else { old };
        let mut set = false;
        let mut used = None;
        for print in [None, Some(new_print)] {
            let c = self.client(print);
            match c.call("PATCH", &format!("ip/service/{sid}"), Some(&json!({"certificate": back})), false) {
                Ok(_) | Err(Error::Net { sent: true, .. }) => {
                    set = true;
                    used = Some(c);
                    break;
                }
                Err(_) => {}
            }
        }
        let host = self.device.host.clone();
        let winbox = format!("/ip service set www-ssl certificate={back}");
        if !set {
            self.step(format!("setting back to {shown} failed"));
            return (502, json!({"kind": "router", "steps": self.steps,
                "error": format!("The new certificate did not work, and the old one could not be put back: {why}"),
                "hint": format!("Open the router in WinBox and run: {winbox}")}));
        }
        let again = if old_print.is_empty() { Ok(String::new()) } else { self.served(&host, port, old_print) };
        match again {
            Ok(_) => {
                self.step(format!("set back to {shown} \u{2192} old certificate served again"));
                if let Some(c) = used {
                    self.remove(&c, base, old);
                }
                (502, json!({"kind": "router", "steps": self.steps,
                    "error": format!("The router did not switch to the new certificate, so the old one was put back: {why}"),
                    "hint": "Nothing else was changed. The log has every step."}))
            }
            Err(e) => {
                self.step(format!("set back to {shown}, but it is not served yet: {e}"));
                (502, json!({"kind": "router", "steps": self.steps,
                    "error": format!("The new certificate did not work. The old one was set again, but the router does not serve it yet: {why}"),
                    "hint": format!("Wait a minute and press Connect. If the router stays unreachable, open it in WinBox and run: {winbox}")}))
            }
        }
    }
}

/// A router's error text may repeat what was sent.
fn clean((status, mut e): Fail, secrets: &[&str]) -> Fail {
    for k in ["error", "hint", "detail"] {
        if let Some(t) = e[k].as_str() {
            let mut t = t.to_string();
            for s in secrets.iter().filter(|s| !s.is_empty()) {
                t = t.replace(*s, "***");
            }
            if t.contains("-----BEGIN") {
                t = "(the router's message contained PEM text and is not shown)".into();
            }
            e[k] = t.into();
        }
    }
    (status, e)
}

/// `custom-YYYYMMDD-HHMMSS`, in UTC.
pub fn new_name() -> String {
    let t: String = crate::log::utc_now().chars().filter(char::is_ascii_digit).collect();
    format!("custom-{}-{}", &t[..8], &t[8..14])
}
