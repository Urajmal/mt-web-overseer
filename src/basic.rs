//! Basic settings: a few settings that are the same on every router. The router side comes from mt-overseer.
use crate::api::{describe, fail, list, router, text, written, Fail, Res};
use crate::client::{Client, Error};
use crate::secure::{self, service};
use crate::security::has_port;
use crate::store::{Device, Proto};
use crate::winbox;
use serde_json::{json, Value};
use std::cell::Cell;
use std::net::ToSocketAddrs;
use std::time::Duration;

/// Everything that Push all does, in this order.
pub const ALL: [&str; 3] = ["ntp", "logging", "script"];
/// What has the buttons Enable and Disable, each run alone and at once.
pub const SWITCHES: [&str; 5] = ["service", "cloud", "romon", "syncookies", "leds"];
/// Services that can be turned on and off here. WinBox is left out on purpose.
pub const SERVICES: [&str; 8] = ["api", "api-ssl", "www", "telnet", "ftp", "ssh", "www-ssl", "reverse-proxy"];

pub const SCRIPT_NAME: &str = "si_ipv4_update";
/// Fills the firewall address list `si_ipv4`.
pub const SCRIPT: &str = "/ip firewall address-list remove [/ip firewall address-list find list=si_ipv4]
/delay 10s;
/tool fetch url=\"https://plitw.github.io/ros-country-ips/routeros_lists/si_ipv4.rsc\"
/delay 10s;
/import file-name=si_ipv4.rsc
/delay 10s;
/file remove si_ipv4.rsc";
/// The longest script that is taken from the page.
const SCRIPT_MAX: usize = 30_000;
const POLICY: &str = "ftp,read,write,policy,test";

pub fn default_form() -> Value {
    json!({"ntp": ["ntp1.arnes.si", "ntp2.arnes.si"], "interval": "5m",
        "lines": 1000, "script": ""})
}

pub fn title(what: &str) -> &'static str {
    match what {
        "ntp" => "NTP client",
        "drift" => "NTP drift",
        "cloud" => "Cloud",
        "service" => "IP services",
        "logging" => "Logging",
        "script" => "SI address list",
        "leds" => "LEDs",
        "romon" => "RoMON",
        "syncookies" => "TCP SynCookies",
        "dns" => "Block DNS from the internet",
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
    let interval = clean_interval(b)?;
    let Some(lines) = b["lines"].as_u64().filter(|n| (1..=65535).contains(n)) else {
        return fail(400, "input", "Memory lines must be between 1 and 65535");
    };
    let script = text(b, "script").replace("\r\n", "\n");
    if script.len() > SCRIPT_MAX || script.chars().any(|c| c.is_control() && !"\n\t".contains(c)) {
        return fail(400, "input", "The script is too long or has unusual characters");
    }
    // Kept empty while it is the original one, so that a later version can improve it.
    let script = if script.trim().is_empty() || script.trim() == SCRIPT { "" } else { &script };
    Ok(json!({"ntp": ntp, "interval": interval, "lines": lines, "script": script}))
}

/// The update interval of Cloud, or an empty text.
pub fn clean_interval(b: &Value) -> Res<String> {
    let interval = text(b, "interval").trim();
    if interval.len() > 20 || !interval.bytes().all(|c| c.is_ascii_alphanumeric() || c == b':') {
        return fail(400, "input", "The Cloud interval must look like 5m or 1h");
    }
    Ok(interval.into())
}

/// Why a setting cannot be pushed with this form, before any router is asked.
pub fn problem(what: &str, form: &Value) -> Option<&'static str> {
    match what {
        "ntp" if list(&form["ntp"]).next().is_none() => Some("Enter at least one NTP server"),
        w if title(w).is_empty() => Some("Unknown setting"),
        _ => None,
    }
}

/// True when the connection broke, so the other settings cannot be pushed either.
pub fn lost(e: &Fail) -> bool {
    ["offline", "unknown", "certificate"].contains(&text(&e.1, "kind"))
}

/// Pushes one setting and says what was done.
pub fn push(c: &Client, what: &str, form: &Value) -> Res<String> {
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
        "dns" => block_dns(c),
        "logging" => logging(c, form["lines"].as_u64().unwrap_or(1000)),
        "script" => {
            let source = Some(text(form, "script")).filter(|s| !s.is_empty()).unwrap_or(SCRIPT);
            let script = upsert(c, "system/script", SCRIPT_NAME, json!({"source": source, "policy": POLICY}))?;
            let job = upsert(c, "system/scheduler", SCRIPT_NAME, json!({"start-time": "03:00:00", "interval": "7d",
                "on-event": format!("/system script run {SCRIPT_NAME}"), "policy": POLICY, "disabled": "false"}))?;
            Ok(format!("Script {SCRIPT_NAME} {script}, weekly job at 03:00 {job}"))
        }
        _ => fail(400, "input", "Unknown setting"),
    }
}

/// Whether a firewall rule drops all DNS of this protocol from the WAN, and does nothing else. A rule with one more
/// condition, such as a source address, blocks less, so it does not count.
fn blocks_dns(r: &Value, protocol: &str) -> bool {
    const SAME: [(&str, &str); 4] = [("chain", "input"), ("action", "drop"), ("dst-port", "53"), ("in-interface-list", "WAN")];
    const OTHER: [&str; 10] = [".id", "protocol", "disabled", "dynamic", "invalid", "bytes", "packets", "comment", "log", "log-prefix"];
    text(r, "protocol") == protocol
        && SAME.iter().all(|(k, v)| text(r, k) == *v)
        && r.as_object().is_some_and(|m| m.iter().all(|(k, v)| SAME.iter().any(|(s, _)| s == k) || OTHER.contains(&k.as_str()) || v == ""))
}

/// Whether an enabled rule for the router itself drops UDP port 53. Where it drops it does not count: the internet can be
/// the list WAN, ether1 or a PPPoe connection. A rule that accepts port 53, or one for forwarded packets, protects nothing here.
fn drops_dns(rules: &Value) -> bool {
    list(rules).any(|r| {
        r["disabled"] != "true"
            && r["invalid"] != "true"
            && !["forward", "output", "postrouting"].contains(&text(r, "chain"))
            && ["drop", "reject", "tarpit"].contains(&text(r, "action"))
            && text(r, "protocol") == "udp"
            && has_port(text(r, "dst-port"), 53)
    })
}

/// An address without the `/32` that means only itself.
pub fn plain_address(s: &str) -> &str {
    let s = s.trim();
    s.strip_suffix("/32").unwrap_or(s)
}

/// Drops DNS questions from the interface list WAN, over UDP and TCP. The rules go above all other input rules: at the
/// end, an accept rule before them would win.
fn block_dns(c: &Client) -> Res<String> {
    let members = router(c.get("interface/list/member"))?;
    if !list(&members).any(|m| m["list"] == "WAN" && m["disabled"] != "true") {
        return fail(400, "input", "The interface list WAN is missing or empty on this router, so the rules would block nothing. Nothing was changed. \
            Put the internet interface into it under Interfaces > Interface List");
    }
    let rules = router(c.get("ip/firewall/filter"))?;
    let input: Vec<&Value> = list(&rules).filter(|r| r["chain"] == "input" && r["dynamic"] != "true").collect();
    let mut notes = Vec::new();
    for protocol in ["udp", "tcp"] {
        let name = protocol.to_uppercase();
        let same = |r: &&&Value| blocks_dns(r, protocol);
        let there = input.iter().filter(same).find(|r| r["disabled"] != "true").or_else(|| input.iter().find(same));
        let Some(r) = there else {
            let mut new = json!({"chain": "input", "action": "drop", "protocol": protocol, "in-interface-list": "WAN", "dst-port": "53",
                "comment": format!("Block DNS from the internet ({name})")});
            if let Some(first) = input.first() {
                new["place-before"] = first[".id"].clone();
            }
            written(c.call("PUT", "ip/firewall/filter", Some(&new), false))?;
            notes.push(format!("{name} rule added at the top"));
            continue;
        };
        if r["disabled"] == "true" {
            written(c.call("PATCH", &format!("ip/firewall/filter/{}", text(r, ".id")), Some(&json!({"disabled": "false"})), false))?;
            notes.push(format!("{name} rule turned on"));
        } else {
            notes.push(format!("{name} rule was there already"));
        }
        // The order of the owner stays. An accept rule above may let DNS through.
        if input.iter().take_while(|x| x[".id"] != r[".id"]).any(|x| x["action"] == "accept" && x["disabled"] != "true") {
            notes.push(format!("the {name} rule is below an accept rule, so check the order under Firewall"));
        }
    }
    Ok(format!("DNS from WAN is dropped: {}", notes.join(", ")))
}

/// Turns one thing on or off and says what was done. `name` is only for services, `interval` only for Cloud.
pub fn switch(c: &Client, d: &Device, what: &str, on: bool, name: &str, interval: &str) -> Res<String> {
    let word = if on { "yes" } else { "no" };
    let state = if on { "on" } else { "off" };
    let set = |path: &str, body: Value| written(c.call("POST", path, Some(&body), false));
    match what {
        "service" => service_switch(c, d, name, on),
        "cloud" if on => cloud_on(c, interval),
        "cloud" => cloud_off(c, d),
        "romon" => set("tool/romon/set", json!({"enabled": word})).map(|_| format!("RoMON is {state}")),
        "leds" => set("system/leds/settings/set", json!({"all-leds-off": if on { "never" } else { "immediate" }})).map(|_| format!("The LEDs are {state}")),
        "syncookies" => set("ip/settings/set", json!({"tcp-syncookies": word})).map(|_| format!("TCP SynCookies are {state}")),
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

/// Turns DDNS on with an update interval and the clock from the cloud, and updates at once.
fn cloud_on(c: &Client, interval: &str) -> Res<String> {
    let set = |body: Value| c.call("POST", "ip/cloud/set", Some(&body), false);
    let mut note = format!(", every {interval}");
    if let Err(e) = set(json!({"ddns-enabled": "yes", "ddns-update-interval": interval, "update-time": "yes"})) {
        let Error::Router { message, .. } = e else { return written(Err(e)) };
        written(set(json!({"ddns-enabled": "yes", "update-time": "yes"})))?;
        // The interval exists from 6.44 on.
        note = format!(". The interval {interval} was not accepted: {message}");
    }
    written(c.call("POST", "ip/cloud/force-update", Some(&json!({})), false)).map_err(|(status, mut e)| {
        e["error"] = format!("DDNS is on{note}, but Force Update failed: {}", text(&e, "error")).into();
        (status, e)
    })?;
    for _ in 0..8 {
        let v = router(c.get("ip/cloud"))?;
        if !text(&v, "dns-name").is_empty() {
            return Ok(format!("DDNS is on: {}{note}. Update time is on", text(&v, "dns-name")));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Ok(format!("DDNS is on{note}. Update time is on. The router has no DNS name yet"))
}

/// Turns DDNS off and removes the update interval.
fn cloud_off(c: &Client, d: &Device) -> Res<String> {
    if d.host.trim_end_matches('.').to_lowercase().ends_with(".mynetname.net") {
        return fail(400, "input", "Cloud stays on, because this page reaches the router by its Cloud address");
    }
    let set = |body: Value| c.call("POST", "ip/cloud/set", Some(&body), false);
    // `no` until 7.16, `auto` from 7.17 on: off, except while Back To Home is used.
    let state = match if c.is_v6() { set(json!({"ddns-enabled": "no"})) } else { set(json!({"ddns-enabled": "auto"})) } {
        Err(Error::Router { .. }) if !c.is_v6() => written(set(json!({"ddns-enabled": "no"}))).map(|_| "off")?,
        r => written(r).map(|_| if c.is_v6() { "off" } else { "set to auto: off, except while Back To Home is used" })?,
    };
    if let Err(e) = set(json!({"ddns-update-interval": "none"})) {
        let Error::Router { .. } = e else { return written(Err(e)) };
        // Versions before 6.44 have no interval, so there is nothing to remove.
        let now = router(c.get("ip/cloud"))?;
        if !["", "none"].contains(&text(&now, "ddns-update-interval")) {
            let (status, mut e) = describe(e);
            e["error"] = format!("DDNS is {state}, but the update interval could not be removed: {}", text(&e, "error")).into();
            return Err((status, e));
        }
    }
    Ok(format!("DDNS is {state}. The update interval is removed"))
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

/// Whether each service of [`SERVICES`] is on. One that the router does not have is left out. `now` is ip/service.
fn services(now: &Value) -> Value {
    Value::Object(SERVICES.iter().filter_map(|n| Some((n.to_string(), (service(now, n)?["disabled"] != "true").into()))).collect())
}

/// What the router has now, for the tables of the page. A setting that it does not have, or that its user may not see, is null.
/// One that was asked for but not answered in time, or not readably, is `{"error": …}`, so that it does not take the others with it.
pub fn now(c: &Client) -> Res<Value> {
    let failures = Cell::new(0);
    let part = |path: &str| -> Res<Result<Value, String>> {
        match c.get(path) {
            Ok(v) => Ok(Ok(v)),
            Err(Error::Router { status, .. }) if status != 401 => Ok(Ok(Value::Null)),
            // The third time it is the router, not the setting: each of them can take the whole waiting time.
            Err(Error::Net { message, sent: true }) if failures.get() < 2 => {
                failures.set(failures.get() + 1);
                Ok(Err(message))
            }
            Err(e) => router(Err(e)),
        }
    };
    let show = |v: &Result<Value, String>, f: &dyn Fn(&Value) -> Value| v.as_ref().map_or_else(|e| json!({"error": e}), f);
    let on = |v: &Value, k: &str| v[k].as_str().map(|s| ["yes", "true"].contains(&s));
    let ports = router(c.get("ip/service"))?;
    let identity = part("system/identity")?;
    let ntp = part("system/ntp/client")?;
    let servers = |ntp: &Value| match ["servers", "server-dns-names"].into_iter().map(|k| text(ntp, k)).find(|s| !s.is_empty()) {
        Some(s) => s.to_string(),
        // The ntp package of version 6.
        None => ["primary-ntp", "secondary-ntp"].into_iter().map(|k| text(ntp, k)).filter(|s| !["", "0.0.0.0"].contains(s)).collect::<Vec<_>>().join(","),
    };
    let actions = part("system/logging/action")?;
    let (cloud, leds) = (part("ip/cloud")?, part("system/leds/settings")?);
    let (romon, ip) = (part("tool/romon")?, part("ip/settings")?);
    let filter = part("ip/firewall/filter")?;
    // The raw rules count only when no filter rule drops it.
    let dns = match &filter {
        Ok(f) if f.is_array() && !drops_dns(f) => show(&part("ip/firewall/raw")?, &|raw| drops_dns(raw).into()),
        f => show(f, &|f| if f.is_array() { true.into() } else { Value::Null }),
    };
    Ok(json!({
        "services": services(&ports),
        "identity": show(&identity, &|v| v["name"].clone()),
        "ntp": show(&ntp, &|v| on(v, "enabled").map(|on| json!({"on": on, "servers": servers(v)})).into()),
        "lines": show(&actions, &|v| list(v).find(|a| a["name"] == "memory").map(|a| a["memory-lines"].clone()).into()),
        "cloud": show(&cloud, &|v| v.is_object().then(|| json!({"on": on(v, "ddns-enabled") == Some(true), "name": text(v, "dns-name")})).into()),
        // Any other value turns them off, at once or after a while.
        "leds": show(&leds, &|v| v["all-leds-off"].as_str().map(|v| v == "never").into()),
        "romon": show(&romon, &|v| on(v, "enabled").into()),
        "syncookies": show(&ip, &|v| on(v, "tcp-syncookies").into()),
        "dns": dns,
    }))
}

/// Who reaches WinBox, for its card. Asked by itself, because it can need long address lists.
pub fn reach(c: &Client) -> Res<Value> {
    let part = |path: &str| match c.get(path) {
        Err(Error::Router { status, .. }) if status != 401 => Ok(Value::Null),
        r => router(r),
    };
    let (ports, filter) = (router(c.get("ip/service"))?, part("ip/firewall/filter")?);
    let (raw, members) = (part("ip/firewall/raw")?, part("interface/list/member")?);
    Ok(json!({"winbox": winbox::look(c, &ports, &filter, &raw, &members)?}))
}

/// Turns one service on or off.
fn service_switch(c: &Client, d: &Device, name: &str, on: bool) -> Res<String> {
    if !on && name == in_use(d.proto) {
        return fail(400, "input", format!("{name} stays on, because this page uses it on this router"));
    }
    let now = router(c.get("ip/service"))?;
    let Some(s) = service(&now, name) else { return fail(502, "unsupported", format!("{name} does not exist on this router")) };
    let already = (s["disabled"] != "true") == on;
    // Of two services on one port, only the one that starts first answers. After a restart that could be the other one,
    // and www-ssl may be the way of this page into the router.
    let same_port = |x: &&Value| x["name"] != name && x["dynamic"] != "true" && x["disabled"] != "true" && !text(x, "port").is_empty() && x["port"] == s["port"];
    if let Some(other) = list(&now).find(same_port).filter(|_| on && !already) {
        return fail(409, "input", format!("{name} stays off: it uses port {}, the same as {}, which is on. Only one of them could answer. \
            Give one of them another port under IP > Services first", text(s, "port"), text(other, "name")));
    }
    let mut new = json!({"disabled": (!on).to_string()});
    let mut notes = String::new();
    // Without a certificate the encrypted services are on, but nothing can connect.
    let bare = on && name.ends_with("-ssl") && ["", "none"].contains(&text(s, "certificate"));
    if bare {
        new["certificate"] = secure::server_cert(c, &d.host)?["name"].clone();
        notes += &format!(", with the certificate {}", text(&new, "certificate"));
    }
    if !already || bare {
        written(c.call("PATCH", &format!("ip/service/{}", text(s, ".id")), Some(&new), false))?;
    }
    if !on {
        return Ok(format!("{name} {} off", if already { "was already" } else { "is" }));
    }
    let port = Some(text(s, "port")).filter(|p| !p.is_empty()).map(|p| format!(" on port {p}")).unwrap_or_default();
    notes += &match secure::limit(s) {
        Some(a) => format!(". Only from {a}"),
        None => ". It accepts every address: limit it in the firewall or under IP > Services".to_string(),
    };
    Ok(format!("{name} {} on{port}{notes}", if already { "was already" } else { "is" }))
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
