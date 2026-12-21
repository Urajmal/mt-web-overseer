//! RouterOS and firmware updates: what is available, the single steps on one router, and the order of several.
use crate::api::{describe, fail, router, text, written, Res};
use crate::client::{Client, Error};
use crate::config::Limits;
use crate::log::unix_now;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// Commands that make the router talk to MikroTik, or write its flash.
const SLOW: Duration = Duration::from_secs(60);

/// Sorts versions like `7.15.3`, `7.16beta3` and `7.16rc1 (testing)`: the numbers, then alpha, beta, rc, final.
pub fn version_key(s: &str) -> (Vec<u32>, u8, u32) {
    let s = first_word(s);
    let end = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
    let mut nums: Vec<u32> = s[..end].split('.').filter_map(|n| n.parse().ok()).collect();
    while nums.len() > 2 && nums.last() == Some(&0) {
        nums.pop();
    }
    let word: String = s[end..].chars().take_while(char::is_ascii_alphabetic).collect();
    let n = s[end + word.len()..].parse().unwrap_or(0);
    let rank = match word.as_str() {
        "" => 3,
        "rc" => 2,
        "beta" => 1,
        _ => 0,
    };
    (nums, rank, n)
}

fn first_word(s: &str) -> &str {
    s.split_whitespace().next().unwrap_or("")
}

fn major(s: &str) -> &str {
    s.split('.').next().unwrap_or("")
}

/// The only row of a menu. The API may answer with a list, REST with an object.
fn one(v: Value) -> Value {
    match v {
        Value::Array(mut a) if !a.is_empty() => a.swap_remove(0),
        v => v,
    }
}

pub fn installed(c: &Client) -> Result<String, Error> {
    Ok(first_word(text(&one(c.get("system/resource")?), "version")).to_string())
}

/// Current and available RouterBOARD firmware. None for virtual routers and PCs.
pub fn firmware(c: &Client) -> Result<Option<(String, String)>, Error> {
    let b = match c.get("system/routerboard") {
        Ok(b) => one(b),
        Err(Error::Router { .. }) => return Ok(None),
        Err(e) => return Err(e),
    };
    let (now, new) = (text(&b, "current-firmware"), text(&b, "upgrade-firmware"));
    let board = ["true", "yes"].contains(&text(&b, "routerboard")) && !now.is_empty() && !new.is_empty();
    Ok(board.then(|| (now.into(), new.into())))
}

/// Asks the router for a newer version. `newest` is where MikroTik publishes versions, for routers that cannot
/// check themselves; empty means not to ask there.
pub fn check(c: &Client, newest: &str, limits: &Limits) -> Res<Value> {
    let now = router(installed(c))?;
    let asked = c.call_wait("POST", "system/package/update/check-for-updates", Some(&json!({})), false, SLOW.max(limits.answer));
    let refused = match asked {
        Ok(_) => None,
        Err(Error::Router { message, .. }) => Some(message),
        Err(e) => return Err(describe(e)),
    };
    let p = one(router(c.get("system/package/update"))?);
    let (channel, status, mut latest) = (text(&p, "channel"), text(&p, "status"), text(&p, "latest-version").to_string());
    let failed = refused.or_else(|| {
        let bad = latest.is_empty() || status.to_lowercase().starts_with("error");
        bad.then(|| if status.is_empty() { "no answer".into() } else { status.into() })
    });
    let mut note = String::new();
    if let Some(why) = &failed {
        latest.clear();
        note = format!("The router could not check: {why}");
        if !newest.is_empty() {
            match published(newest, &now, channel) {
                Ok(v) => {
                    latest = v;
                    note += ". The version comes from MikroTik's website";
                }
                Err(e) => note += &format!(". MikroTik's website: {e}"),
            }
        }
    }
    let firmware = router(firmware(c))?;
    let state = match why_not(&now, &latest) {
        None => "available",
        Some(_) if latest.is_empty() => "unknown",
        Some(_) if major(&latest) != major(&now) => "major",
        Some(_) => "current",
    };
    Ok(json!({"time": unix_now(), "installed": now, "latest": latest, "channel": channel, "state": state, "note": note, "self": failed.is_none(),
        "firmware": firmware.as_ref().map(|(a, b)| json!([a, b])),
        "firmware-available": firmware.is_some_and(|(a, b)| version_key(&b) > version_key(&a))}))
}

/// Why `latest` cannot be installed over `now` from here.
pub fn why_not(now: &str, latest: &str) -> Option<String> {
    if latest.is_empty() || now.is_empty() {
        Some("the newest version is not known".into())
    } else if major(latest) != major(now) {
        Some(format!("going from {now} to {latest} is a major upgrade and is never done from this page"))
    } else if version_key(latest) <= version_key(now) {
        Some(format!("it is already up to date ({now})"))
    } else {
        None
    }
}

/// Reads the newest version of the same major version and channel, for example from `NEWESTa7.stable`.
fn published(base: &str, now: &str, channel: &str) -> Result<String, String> {
    let channel = if channel.is_empty() { "stable" } else { channel };
    if !channel.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
        return Err("unknown channel".into());
    }
    let file = match major(now) {
        "6" => format!("NEWEST6.{channel}"),
        "7" => format!("NEWESTa7.{channel}"),
        _ => return Err(format!("unknown version {now}")),
    };
    let answer = fetch(base, &file)?;
    let (head, body) = answer.split_once("\r\n\r\n").ok_or("unexpected reply")?;
    if head.split_whitespace().nth(1) != Some("200") {
        return Err(format!("no file {file}"));
    }
    // The file holds the version and its build time.
    let v = first_word(body);
    let good = major(v) == major(now) && v.len() < 20 && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.');
    if good { Ok(v.into()) } else { Err("unexpected reply".into()) }
}

/// One small GET. Nothing but the file name is sent.
fn fetch(base: &str, file: &str) -> Result<String, String> {
    fn talk(mut s: impl Read + Write, msg: &str) -> Result<String, String> {
        s.write_all(msg.as_bytes()).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        s.take(16384).read_to_end(&mut out).map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
    let (tls, rest) = match base.split_once("://") {
        Some(("https", r)) => (true, r),
        Some(("http", r)) => (false, r),
        _ => return Err("bad address".into()),
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (name, port) = host.split_once(':').map_or((host, if tls { 443 } else { 80 }), |(h, p)| (h, p.parse().unwrap_or(0)));
    let wait = Duration::from_secs(10);
    let addr = (name, port).to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("no address")?;
    let s = TcpStream::connect_timeout(&addr, wait).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(wait)).and_then(|_| s.set_write_timeout(Some(wait))).map_err(|e| e.to_string())?;
    let msg = format!("GET /{path}/{file} HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    if tls {
        let t = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
        talk(t.connect(name, s).map_err(|e| e.to_string())?, &msg)
    } else {
        talk(s, &msg)
    }
}

/// Downloads exactly version `to`. Nothing is installed before the router restarts.
pub fn download(c: &Client, to: &str, limits: &Limits) -> Res<()> {
    let lost = match c.call_wait("POST", "system/package/update/download", Some(&json!({})), false, SLOW.max(limits.answer)) {
        Ok(_) => None,
        // The router goes on alone, so its status decides.
        Err(Error::Net { message, .. }) => Some(message),
        Err(Error::Router { message, .. }) => return fail(502, "router", format!("The download did not start: {message}")),
        Err(e) => return Err(describe(e)),
    };
    let end = Instant::now() + limits.download_wait;
    loop {
        let p = c.get("system/package/update").map(one);
        let status = p.as_ref().map_or("no answer".to_string(), |p| text(p, "status").to_string());
        let s = status.to_lowercase();
        if s.contains("downloaded") {
            let got = p.as_ref().map_or("", |p| text(p, "latest-version"));
            if got != to {
                return fail(502, "router", format!("The router downloaded {got} instead of {to}. It was not restarted, but installs {got} at its next restart"));
            }
            return Ok(());
        }
        if s.starts_with("error") || (p.is_ok() && lost.is_some() && !s.contains("download")) {
            return fail(502, "router", format!("The download failed: {}", lost.unwrap_or(status)));
        }
        if Instant::now() > end {
            let minutes = limits.download_wait.as_secs() / 60;
            return fail(502, "router", format!("The download did not finish in {minutes} minutes ({status}). The router was not restarted"));
        }
        std::thread::sleep(limits.download_poll);
    }
}

pub fn upgrade_firmware(c: &Client, limits: &Limits) -> Res<()> {
    written(c.call_wait("POST", "system/routerboard/upgrade", Some(&json!({})), false, SLOW.max(limits.answer))).map(drop)
}

/// The connection drops while the router restarts, so only a refusal is an error.
pub fn restart(c: &Client) -> Res<()> {
    match c.call("POST", "system/reboot", Some(&json!({})), false) {
        Err(Error::Router { message, .. }) => {
            fail(502, "router", format!("Everything is prepared, but the router refused to restart: {message}. The update is installed at its next restart"))
        }
        _ => Ok(()),
    }
}

/// Asks again and again until `version` gives `to`. The old one means that the router has not restarted yet.
pub fn wait_for(version: impl Fn() -> Result<String, Error>, from: &str, to: &str, limits: &Limits) -> Res<()> {
    let end = Instant::now() + limits.restart_wait;
    loop {
        std::thread::sleep(limits.restart_poll);
        let now = version();
        match &now {
            Ok(v) if v == to => return Ok(()),
            Ok(v) if v != from && !v.is_empty() => return fail(502, "router", format!("The router came back on {v} instead of {to}")),
            _ => {}
        }
        if Instant::now() > end {
            let minutes = limits.restart_wait.as_secs() / 60;
            return fail(502, "router", match now {
                Ok(v) => format!("The router answers, but is still on {v} after {minutes} minutes"),
                Err(e) => format!("The router did not come back within {minutes} minutes: {}", text(&describe(e).1, "error")),
            });
        }
    }
}

// ---- the order of several updates ----

/// Before 7.13 whole files cannot be copied to this server.
pub fn hands_over_files(version: &str) -> bool {
    version_key(version).0 >= vec![7, 13]
}

/// What the plan needs to know about one router.
pub struct Candidate {
    pub id: String,
    pub client: String,
    pub name: String,
    pub wireguard: bool,
    pub ticked: bool,
    /// The last check, or Null.
    pub info: Value,
}

fn updatable(info: &Value) -> Result<(&str, &str), String> {
    if info.is_null() {
        return Err("updates were not checked yet".into());
    }
    if let Some(e) = info["error"].as_str() {
        return Err(format!("the last check failed: {e}"));
    }
    let (now, latest) = (text(info, "installed"), text(info, "latest"));
    // It would not reach the download either, and in a queue that stops the others.
    if info["self"] == false {
        return Err(text(info, "note").into());
    }
    why_not(now, latest).map_or(Ok((now, latest)), Err)
}

/// The order: test router, the others as listed, hub last. `hub` is a device, `none`, or empty when nobody chose yet.
/// `problem` names what is missing; nothing may start before it is gone.
pub fn plan(all: &[Candidate], test: &str, hub: &str) -> Value {
    let (mut steps, mut excluded, mut warnings) = (Vec::new(), Vec::new(), Vec::new());
    for c in all.iter().filter(|c| c.ticked) {
        match updatable(&c.info) {
            Ok((from, to)) => {
                let role = if c.id == hub { "hub" } else if c.id == test { "test" } else { "normal" };
                steps.push(json!({"device": c.id, "client": c.client, "name": c.name, "from": from, "to": to, "role": role, "copied": hands_over_files(from)}));
            }
            Err(why) => excluded.push(json!({"name": c.name, "client": c.client, "why": why})),
        }
    }
    steps.sort_by_key(|s| match text(s, "role") {
        "test" => 0,
        "normal" => 1,
        _ => 2,
    });
    let has_test = steps.iter().any(|s| s["role"] == "test");
    let problem = match steps.len() {
        0 => Some("None of the chosen routers can be updated"),
        // A single router is its own test.
        1 => None,
        _ if hub.is_empty() => Some("Choose the WireGuard hub, or say that it is not in this list, so that it is updated last"),
        _ if test == hub => Some("The hub is updated last, so it cannot be the test router"),
        _ if !has_test => Some("Choose the test router. It is updated first"),
        _ => None,
    };
    if has_test {
        let target = steps[0]["to"].clone();
        let other: Vec<String> = steps.iter().filter(|s| s["to"] != target).map(|s| format!("{} ({})", text(s, "name"), text(s, "to"))).collect();
        if !other.is_empty() {
            let target = target.as_str().unwrap_or("");
            warnings.push(format!("The test router tries {target}. These get another version, which it does not test: {}", other.join(", ")));
        }
    }
    if steps.iter().any(|s| s["role"] == "hub") {
        let left = all.iter().filter(|c| !c.ticked && c.wireguard && c.id != hub && updatable(&c.info).is_ok());
        let left: Vec<&str> = left.map(|c| c.name.as_str()).collect();
        if !left.is_empty() {
            warnings.push(format!("The hub is updated, but these WireGuard routers also need an update and are not chosen: {}", left.join(", ")));
        }
    }
    json!({"steps": steps, "excluded": excluded, "warnings": warnings, "problem": problem})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_sort() {
        let k = version_key;
        let order = ["6.49.18 (long-term)", "7.9", "7.12.1", "7.13", "7.16beta3 (testing)", "7.16beta10", "7.16rc1", "7.16 (stable)", "7.16.1"];
        assert!(order.windows(2).all(|w| k(w[0]) < k(w[1])));
        assert!(k("7.9").0 < vec![7, 13] && k("7.13beta1").0 >= vec![7, 13]);
    }

    fn router(id: &str, ticked: bool, from: &str, to: &str) -> Candidate {
        let info = if from.is_empty() { Value::Null } else { json!({"installed": from, "latest": to}) };
        Candidate { id: id.into(), client: "c".into(), name: id.into(), wireguard: true, ticked, info }
    }

    #[test]
    fn the_order_is_safe() {
        let all = [router("hub", true, "7.1", "7.2"), router("b", true, "7.1", "7.2"), router("t", true, "7.1", "7.3"), router("left", false, "7.1", "7.2"),
            router("new", true, "7.2", "7.2"), router("old", true, "6.49", "7.2"), router("never", true, "", "")];
        let p = plan(&all, "t", "hub");
        let order: Vec<&str> = p["steps"].as_array().unwrap().iter().map(|s| text(s, "device")).collect();
        assert_eq!((order, &p["problem"]), (vec!["t", "b", "hub"], &Value::Null));
        assert_eq!(p["excluded"].as_array().unwrap().len(), 3, "{p}");
        assert!(p["excluded"].to_string().contains("major upgrade"));
        assert_eq!(p["warnings"].as_array().unwrap().len(), 2, "{p}");
        let problem = |test: &str, hub: &str| plan(&all, test, hub)["problem"].to_string();
        assert!(problem("t", "").contains("Choose the WireGuard hub"));
        assert!(problem("", "none").contains("Choose the test router"));
        assert!(problem("hub", "hub").contains("cannot be the test"));
        assert!(plan(&all[4..], "", "")["problem"].to_string().contains("None of"));
        assert!(plan(&all[..1], "", "")["problem"].is_null(), "one router is its own test");
    }
}
