//! Turns on HTTPS (www-ssl) or API-SSL on a router that is reached without encryption.
//! The steps and names come from mt-overseer, so both programs share one certificate on a router.
use crate::api::{fail, list, router, text, written, Res};
use crate::client::{Client, Error};
use serde_json::{json, Map, Value};
use std::time::Duration;

const CA: &str = "mt-overseer-ca";
const CERT: &str = "mt-overseer-https";

pub struct Secure {
    pub port: u16,
    /// SHA-256 of the new certificate, read over the connection that already works.
    pub fingerprint: String,
    pub notes: Vec<String>,
}

/// Since 7.19 a service's open connections are listed under its name too, as dynamic rows that cannot be changed.
pub fn service<'a>(all: &'a Value, name: &str) -> Option<&'a Value> {
    list(all).find(|s| s["name"] == name && s["dynamic"] != "true")
}

/// Newer versions call the address limit `available-from`.
fn limit_key(s: &Value) -> &'static str {
    if s.get("available-from").is_some() { "available-from" } else { "address" }
}

pub fn limit(s: &Value) -> Option<&str> {
    Some(text(s, limit_key(s))).filter(|a| !a.is_empty() && *a != "0.0.0.0/0")
}

fn cert(c: &Client, name: &str) -> Res<Option<Value>> {
    let all = router(c.get("certificate"))?;
    let found = list(&all).find(|r| r["name"] == name).cloned();
    Ok(found)
}

fn signed(cert: &Value) -> bool {
    !text(cert, "fingerprint").is_empty()
}

/// Adds and signs a certificate, unless it is there already.
fn ensure(c: &Client, name: &str, common_name: &str, usage: &str, ca: Option<&str>) -> Res<Value> {
    let now = cert(c, name)?;
    if let Some(done) = now.as_ref().filter(|x| signed(x)) {
        return Ok(done.clone());
    }
    if now.is_none() {
        let new = json!({"name": name, "common-name": common_name, "days-valid": "3650", "key-usage": usage});
        written(c.call("PUT", "certificate", Some(&new), false))?;
    }
    let sign = |argument: &str| {
        let mut body = json!({argument: name});
        if let Some(ca) = ca {
            body["ca"] = ca.into();
        }
        c.call_wait("POST", "certificate/sign", Some(&body), false, Duration::from_secs(65))
    };
    // The argument has another name on some versions.
    let result = match sign("number") {
        Err(Error::Router { .. }) => sign("numbers"),
        r => r,
    };
    match result {
        // Small routers need longer than the answer may take. They go on signing.
        Err(Error::Net { sent: true, .. }) | Ok(_) => {}
        Err(e) => return router(Err(e)),
    }
    for _ in 0..15 {
        if let Some(done) = cert(c, name)?.filter(signed) {
            return Ok(done);
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    fail(502, "router", "The router is still signing the certificate. Nothing else was changed. Wait a minute and press the button again")
}

/// The certificate for the encrypted services, made and signed when it is missing.
/// RouterOS signs a server certificate only with a certificate authority.
pub fn server_cert(c: &Client, host: &str) -> Res<Value> {
    ensure(c, CA, CA, "key-cert-sign,crl-sign", None)?;
    ensure(c, CERT, host, "digital-signature,key-encipherment,tls-server", Some(CA))
}

/// Does everything on the router except connecting the new way. `api` picks API-SSL instead of HTTPS.
pub fn enable(c: &Client, api: bool, host: &str) -> Res<Secure> {
    let (target, plain, port) = if api { ("api-ssl", "api", 8729) } else { ("www-ssl", "www", 443) };
    let mut notes = Vec::new();
    let own = server_cert(c, host)?;

    let services = router(c.get("ip/service"))?;
    let Some(s) = service(&services, target) else {
        return fail(502, "unsupported", format!("This router has no service {target}"));
    };
    let mut new = Map::new();
    new.insert("certificate".into(), CERT.into());
    new.insert("disabled".into(), "false".into());
    match limit(s) {
        Some(a) => notes.push(format!("{target} is on and limited to {a}")),
        None => match [plain, "winbox"].iter().find_map(|n| service(&services, n).and_then(limit)) {
            Some(a) => {
                new.insert(limit_key(s).into(), a.into());
                notes.push(format!("{target} is on and limited to {a}, like {plain} or WinBox"));
            }
            None => notes.push(format!("{target} is on and accepts every address. Limit it in WinBox under IP > Services, or in the firewall")),
        },
    }
    written(c.call("PATCH", &format!("ip/service/{}", text(s, ".id")), Some(&Value::Object(new)), false))?;
    Ok(Secure { port: text(s, "port").parse().unwrap_or(port), fingerprint: text(&own, "fingerprint").to_lowercase(), notes })
}

/// Turns the service without encryption off, `www` or `api`. Only called over the new connection.
pub fn disable_plain(c: &Client, name: &str) -> Res<bool> {
    let services = router(c.get("ip/service"))?;
    match service(&services, name).filter(|s| s["disabled"] != "true") {
        Some(s) => written(c.call("PATCH", &format!("ip/service/{}", text(s, ".id")), Some(&json!({"disabled": "true"})), false)).map(|_| true),
        None => Ok(false),
    }
}
