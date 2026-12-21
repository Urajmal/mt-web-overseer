//! Basic settings: a few settings that are the same on every router. The router side comes from mt-overseer.
use crate::api::{fail, list, router, text, written, Fail, Res};
use crate::client::{Client, Error};
use crate::secure::service;
use crate::store::{Device, Proto};
use serde_json::{json, Value};
use std::net::ToSocketAddrs;
use std::time::Duration;

/// Everything that Push all does, in this order. Services come last, because turning one off may cut connections.
pub const ALL: [&str; 7] = ["ntp", "cloud", "logging", "script", "user", "romon", "services"];
/// Services that can be turned off here. WinBox is left out on purpose.
pub const SERVICES: [&str; 7] = ["api", "api-ssl", "www", "telnet", "ftp", "ssh", "www-ssl"];

pub const SCRIPT_NAME: &str = "si_ipv4_update";
/// Fills the firewall address list `si_ipv4`.
pub const SCRIPT: &str = "/ip firewall address-list remove [/ip firewall address-list find list=si_ipv4]
/delay 10s;
/tool fetch url=\"https://plitw.github.io/ros-country-ips/routeros_lists/si_ipv4.rsc\"
/delay 10s;
/import file-name=si_ipv4.rsc
/delay 10s;
/file remove si_ipv4.rsc";
const POLICY: &str = "ftp,read,write,policy,test";

pub fn default_form() -> Value {
    json!({"ntp": ["ntp1.arnes.si", "ntp2.arnes.si"], "cloud": true, "interval": "5m",
        "services": ["api", "api-ssl", "www", "telnet", "ftp"], "lines": 1000, "user": ""})
}

pub fn title(what: &str) -> &'static str {
    match what {
        "ntp" => "NTP client",
        "drift" => "NTP drift",
        "cloud" => "Cloud",
        "cloud-name" => "Cloud DNS name",
        "services" => "IP services",
        "logging" => "Logging",
        "script" => "SI address list",
        "user" => "User",
        "romon" => "RoMON",
        _ => "",
    }
}

/// The form with nothing in it that the page should not send.
pub fn clean_form(b: &Value) -> Res<Value> {
    let words = |k: &str| list(&b[k]).filter_map(Value::as_str).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
    let ntp = words("ntp");
    if ntp.len() > 4 || ntp.iter().any(|s| s.len() > 253 || !s.bytes().all(|c| c.is_ascii_alphanumeric() || b".-:".contains(&c))) {
        return fail(400, "input", "NTP servers must be names or IP addresses");
    }
    let interval = text(b, "interval").trim();
    if interval.len() > 20 || !interval.bytes().all(|c| c.is_ascii_alphanumeric() || c == b':') {
        return fail(400, "input", "The Cloud interval must look like 5m or 1h");
    }
    let services = words("services");
    if services.iter().any(|s| !SERVICES.contains(&s.as_str())) {
        return fail(400, "input", "Unknown service");
    }
    let Some(lines) = b["lines"].as_u64().filter(|n| (1..=65535).contains(n)) else {
        return fail(400, "input", "Memory lines must be between 1 and 65535");
    };
    let user = text(b, "user").trim();
    if user.len() > 64 || user.chars().any(char::is_control) {
        return fail(400, "input", "The username is too long or has unusual characters");
    }
    Ok(json!({"ntp": ntp, "cloud": b["cloud"] == true, "interval": interval, "services": services, "lines": lines, "user": user}))
}

/// Why a setting cannot be pushed with this form, before any router is asked.
pub fn problem(what: &str, form: &Value, password: &str) -> Option<&'static str> {
    match what {
        "ntp" if list(&form["ntp"]).next().is_none() => Some("Enter at least one NTP server"),
        "cloud" if form["cloud"] == true && text(form, "interval").is_empty() => Some("Enter a Cloud update interval, such as 5m"),
        "services" if list(&form["services"]).next().is_none() => Some("No service is ticked"),
        "user" if text(form, "user").is_empty() || password.is_empty() => Some("Enter a username and a password"),
        w if title(w).is_empty() => Some("Unknown setting"),
        _ => None,
    }
}

/// True when the connection broke, so the other settings cannot be pushed either.
pub fn lost(e: &Fail) -> bool {
    ["offline", "unknown", "certificate"].contains(&text(&e.1, "kind"))
}

/// Pushes one setting and says what was done.
pub fn push(c: &Client, d: &Device, what: &str, form: &Value, password: &str) -> Res<String> {
    let set = |path: &str, body: Value| c.call("POST", path, Some(&body), false);
    match what {
        "ntp" => ntp(c, &list(&form["ntp"]).filter_map(Value::as_str).collect::<Vec<_>>()),
        "drift" => {
            if c.is_v6() {
                return fail(400, "unsupported", "Not available on RouterOS 6");
            }
            written(set("system/ntp/client/reset-freq-drift", json!({})))?;
            std::thread::sleep(Duration::from_secs(2));
            Ok(format!("Drift reset. State now: {}", text(&router(c.get("system/ntp/client"))?, "status")))
        }
        "cloud" => cloud(c, form["cloud"] == true, text(form, "interval")),
        "cloud-name" => {
            let v = router(c.get("ip/cloud"))?;
            Ok(if text(&v, "dns-name").is_empty() { "No DNS name. Is DDNS on?".into() } else { text(&v, "dns-name").into() })
        }
        "services" => services(c, d.proto, &list(&form["services"]).filter_map(Value::as_str).collect::<Vec<_>>()),
        "logging" => logging(c, form["lines"].as_u64().unwrap_or(1000)),
        "script" => {
            let script = upsert(c, "system/script", SCRIPT_NAME, json!({"source": SCRIPT, "policy": POLICY}))?;
            let job = upsert(c, "system/scheduler", SCRIPT_NAME, json!({"start-time": "03:00:00", "interval": "7d",
                "on-event": format!("/system script run {SCRIPT_NAME}"), "policy": POLICY, "disabled": "false"}))?;
            Ok(format!("Script {SCRIPT_NAME} {script}, weekly job at 03:00 {job}"))
        }
        "user" => {
            let name = text(form, "user");
            if name == d.user {
                return fail(400, "input", format!("Skipped: this page itself logs in as {name}"));
            }
            let done = upsert(c, "user", name, json!({"group": "full", "password": password}))?;
            Ok(format!("User {name} {done}, group full"))
        }
        "romon" => written(set("tool/romon/set", json!({"enabled": "yes"}))).map(|_| "RoMON is on".into()),
        _ => fail(400, "input", "Unknown setting"),
    }
}

/// Adds a row, or changes the one with this name.
fn upsert(c: &Client, menu: &str, name: &str, mut fields: Value) -> Res<&'static str> {
    let rows = router(c.get(menu))?;
    if let Some(row) = list(&rows).find(|r| r["name"] == name) {
        return written(c.call("PATCH", &format!("{menu}/{}", text(row, ".id")), Some(&fields), false)).map(|_| "updated");
    }
    fields["name"] = name.into();
    written(c.call("PUT", menu, Some(&fields), false)).map(|_| "added")
}

fn ntp(c: &Client, servers: &[&str]) -> Res<String> {
    let names = servers.join(",");
    let set = |body: Value| c.call("POST", "system/ntp/client/set", Some(&body), false);
    if !c.is_v6() {
        return written(set(json!({"enabled": "yes", "servers": names}))).map(|_| format!("NTP client is on: {names}"));
    }
    match set(json!({"enabled": "yes", "server-dns-names": names})) {
        // With the separate ntp package, version 6 takes two IP addresses and no names. This server looks them up.
        Err(Error::Router { message, .. }) => {
            let mut ips = Vec::new();
            for s in servers.iter().take(2) {
                let found: Vec<_> = (*s, 123).to_socket_addrs().map(|a| a.map(|a| a.ip()).collect()).unwrap_or_default();
                match found.iter().find(|ip| ip.is_ipv4()) {
                    Some(ip) => ips.push(ip.to_string()),
                    None => return fail(502, "router", format!("{message}. This router takes only IP addresses, and {s} was not found")),
                }
            }
            let second = ips.get(1).map_or("0.0.0.0", String::as_str);
            written(set(json!({"enabled": "yes", "primary-ntp": ips[0], "secondary-ntp": second})))?;
            Ok(format!("NTP client is on: {}. This router takes only IP addresses, so they were looked up now and will not follow changes", ips.join(", ")))
        }
        r => written(r).map(|_| format!("NTP client is on: {names}")),
    }
}

fn cloud(c: &Client, on: bool, interval: &str) -> Res<String> {
    let set = |body: Value| c.call("POST", "ip/cloud/set", Some(&body), false);
    if !on {
        return match set(json!({"ddns-enabled": "no"})) {
            // 7.17 replaced `no` with `auto`.
            Err(Error::Router { .. }) => {
                written(set(json!({"ddns-enabled": "auto"}))).map(|_| "DDNS is set to auto: off, except while Back To Home is used".into())
            }
            r => written(r).map(|_| "DDNS is off".into()),
        };
    }
    let mut note = String::new();
    if let Err(e) = set(json!({"ddns-enabled": "yes", "ddns-update-interval": interval})) {
        let Error::Router { message, .. } = e else { return written(Err(e)) };
        written(set(json!({"ddns-enabled": "yes"})))?;
        // The interval exists from 6.44 on.
        note = format!(". The interval {interval} was not accepted: {message}");
    }
    let _ = c.call("POST", "ip/cloud/force-update", Some(&json!({})), false);
    for _ in 0..8 {
        let v = router(c.get("ip/cloud"))?;
        if !text(&v, "dns-name").is_empty() {
            return Ok(format!("DDNS is on: {}{note}", text(&v, "dns-name")));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Ok(format!("DDNS is on. The router has no DNS name yet{note}"))
}

/// The service that this page itself uses on the router.
pub fn in_use(p: Proto) -> &'static str {
    match p {
        Proto::Https => "www-ssl",
        Proto::Http => "www",
        Proto::ApiSsl => "api-ssl",
        Proto::Api => "api",
    }
}

fn services(c: &Client, proto: Proto, names: &[&str]) -> Res<String> {
    let now = router(c.get("ip/service"))?;
    let (mut off, mut failed, mut notes) = (Vec::new(), Vec::new(), String::new());
    for (i, n) in names.iter().enumerate() {
        if *n == in_use(proto) {
            notes += &format!(". {n} stays on, because this page uses it");
            continue;
        }
        let Some(s) = service(&now, n) else {
            notes += &format!(". {n} does not exist on this router");
            continue;
        };
        if s["disabled"] == "true" {
            off.push(*n);
            continue;
        }
        match written(c.call("PATCH", &format!("ip/service/{}", text(s, ".id")), Some(&json!({"disabled": "true"})), false)) {
            Ok(_) => off.push(*n),
            Err((status, mut e)) if lost(&(status, e.clone())) => {
                e["error"] = format!("{}. Off before that: {}. Unknown or not tried: {}", text(&e, "error"), some(&off), names[i..].join(", ")).into();
                return Err((status, e));
            }
            Err((_, e)) => failed.push(format!("{n} ({})", text(&e, "error"))),
        }
    }
    let done = format!("Off: {}{notes}", some(&off));
    if failed.is_empty() { Ok(done) } else { fail(502, "router", format!("{done}. Not turned off: {}", failed.join(", "))) }
}

fn some(names: &[&str]) -> String {
    if names.is_empty() { "none".into() } else { names.join(", ") }
}

/// The memory log keeps `lines` lines and gets the four usual topics.
fn logging(c: &Client, lines: u64) -> Res<String> {
    let actions = router(c.get("system/logging/action"))?;
    let Some(memory) = list(&actions).find(|a| a["name"] == "memory") else { return fail(502, "router", "The logging action \"memory\" is missing") };
    let item = format!("system/logging/action/{}", text(memory, ".id"));
    written(c.call("PATCH", &item, Some(&json!({"memory-lines": lines.to_string()})), false))?;
    let rules = router(c.get("system/logging"))?;
    let mut changed = Vec::new();
    for topic in ["critical", "info", "error", "warning"] {
        match list(&rules).find(|r| r["action"] == "memory" && r["topics"] == topic) {
            Some(r) if r["disabled"] == "true" => {
                written(c.call("PATCH", &format!("system/logging/{}", text(r, ".id")), Some(&json!({"disabled": "false"})), false))?;
                changed.push(format!("{topic} turned on"));
            }
            Some(_) => {}
            None => {
                written(c.call("PUT", "system/logging", Some(&json!({"topics": topic, "action": "memory"})), false))?;
                changed.push(format!("{topic} added"));
            }
        }
    }
    Ok(format!("Memory keeps {lines} lines. Rules: {}", if changed.is_empty() { "all were there".into() } else { changed.join(", ") }))
}
