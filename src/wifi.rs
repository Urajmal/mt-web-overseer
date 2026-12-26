//! WiFi of both packages, `wifi` (7.13 and newer) and the older `wireless`, and LTE signal values.
//! The rules for inherited values come from mt-overseer. Passphrases never leave here except through `Security::passphrase`.
use crate::api::{describe, list, text, Res};
use crate::client::Client;
use serde_json::{json, Value};

const WIFI: &str = "interface/wifi";
const WIRELESS: &str = "interface/wireless";

pub struct Iface {
    /// What the page sees.
    pub row: Value,
    /// Menu item, such as `interface/wifi/*3`.
    pub item: String,
    pub security: Security,
}

impl Iface {
    pub fn new_package(&self) -> bool {
        self.item.starts_with("interface/wifi/")
    }
}

/// How an interface is protected, and where its passphrase is stored.
#[derive(Clone, Default)]
pub struct Security {
    auth: String,
    pub passphrase: Option<String>,
    /// For the page, such as `security profile "home"`.
    pub source: String,
    /// Menu item that holds the passphrase, and its properties.
    pub item: String,
    pub keys: &'static [&'static str],
}

/// The rows of a menu that exists only with the right package or hardware. None when it is missing.
fn optional(c: &Client, path: &str) -> Res<Option<Vec<Value>>> {
    match c.get(path) {
        Ok(v) => Ok(Some(list(&v).cloned().collect())),
        Err(e) => match describe(e) {
            (_, e) if e["kind"] == "unsupported" || e["status"] == 404 => Ok(None),
            e => Err(e),
        },
    }
}

/// None when the router has neither package.
pub fn interfaces(c: &Client) -> Res<Option<Vec<Iface>>> {
    // Profiles only fill in what an interface inherits, so a problem there is no reason to show nothing.
    let extra = |path: &str| optional(c, path).ok().flatten().unwrap_or_default();
    let (new, old) = (optional(c, WIFI)?, optional(c, WIRELESS)?);
    if new.is_none() && old.is_none() {
        return Ok(None);
    }
    let mut all = Vec::new();
    if let Some(rows) = new.filter(|r| !r.is_empty()) {
        let p = ["channel", "configuration", "radio", "security"].map(|m| extra(&format!("{WIFI}/{m}")));
        all.extend(rows.iter().map(|r| new_wifi(r, &p)));
    }
    if let Some(rows) = old.filter(|r| !r.is_empty()) {
        let profiles = extra(&format!("{WIRELESS}/security-profiles"));
        all.extend(rows.iter().map(|r| wireless(r, &profiles)));
    }
    // A virtual interface uses the radio of its master.
    for i in 0..all.len() {
        let master = text(&all[i].row, "master-interface").to_string();
        let found = all.iter().find(|m| m.row["name"] == master && m.new_package() == all[i].new_package());
        if let Some((band, running)) = found.map(|m| (m.row["band"].clone(), m.row["running"] == "true" && m.row["disabled"] != "true")) {
            let row = &mut all[i].row;
            row["running"] = (running && row["disabled"] != "true").to_string().into();
            row["band"] = band;
        }
    }
    for i in 0..all.len() {
        let same = |x: &&Iface| !x.security.item.is_empty() && x.security.item == all[i].security.item && x.item != all[i].item;
        let names: Vec<&str> = all.iter().filter(same).map(|x| text(&x.row, "name")).collect();
        all[i].row["shared-with"] = names.join(", ").into();
    }
    Ok(Some(all))
}

fn named<'a>(all: &'a [Value], name: &str) -> Option<&'a Value> {
    all.iter().find(|v| !name.is_empty() && v["name"] == name)
}

fn first<'a>(values: impl IntoIterator<Item = &'a str>) -> &'a str {
    values.into_iter().find(|v| !v.is_empty()).unwrap_or("")
}

/// "5 GHz ax" from band names such as `5ghz-ax`, the frequency in MHz, or what the radio can do.
fn band(name: &str, frequency: &str, radio: &str) -> String {
    let from_name = |s: &str| ["2ghz", "5ghz", "6ghz"].iter().position(|b| s.contains(b));
    let mhz: u32 = frequency.split(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let from_mhz = match mhz {
        2400..=2500 => Some(0),
        4900..=5899 => Some(1),
        5925..=7125 => Some(2),
        _ => None,
    };
    let which = from_name(name).or(from_mhz).or_else(|| from_name(radio));
    // The last one in a list is the newest. A radio adds widths: `5ghz-a:20mhz,5ghz-ax:20mhz,20/40mhz`.
    let standard = |s: &str| {
        let part = s.rsplit(',').find_map(|b| b.split_once("ghz-"))?.1;
        Some(part.split(':').next().unwrap_or(part).trim().to_string())
    };
    let standard = standard(name).or_else(|| standard(radio)).unwrap_or_default();
    format!("{} {standard}", which.map_or("", |n| ["2.4 GHz", "5 GHz", "6 GHz"][n])).trim().into()
}

#[allow(clippy::too_many_arguments)]
fn iface(package: &str, it: &Value, band: String, width: &str, mode: &str, ssid: &str, country: &str, security: Security) -> Iface {
    let id = text(it, ".id");
    let package_name = if package == WIFI { "wifi" } else { "wireless" };
    let flag = |k: &str| if it[k] == "true" { "true" } else { "false" };
    Iface {
        row: json!({".id": format!("{package_name}{id}"), "name": it["name"], "running": flag("running"), "disabled": flag("disabled"), "band": band,
            "width": width, "mode": mode, "ssid": ssid, "country": country, "authentication": security.auth,
            "master-interface": text(it, "master-interface"), "package": package_name}),
        item: format!("{package}/{id}"),
        security,
    }
}

fn new_wifi(it: &Value, [channels, configs, radios, securities]: &[Vec<Value>; 4]) -> Iface {
    let config = named(configs, text(it, "configuration")).unwrap_or(&Value::Null);
    // Each value comes from the first place that sets it: the interface, then its profiles.
    let channel = |key: &str| {
        let inline = format!("channel.{key}");
        let profile = |v: &Value| named(channels, text(v, "channel")).map_or(String::new(), |p| text(p, key).into());
        first([text(it, &inline), &profile(it), text(config, &inline), &profile(config)]).to_string()
    };
    let of_config = |key: &str| first([text(it, &format!("configuration.{key}")), text(config, key)]).to_string();
    let mac = text(it, "radio-mac");
    let radio = radios.iter().find(|r| r["interface"] == it["name"] || (!mac.is_empty() && r["radio-mac"] == mac)).unwrap_or(&Value::Null);
    let (width, mode) = (channel("width"), of_config("mode"));
    iface(
        WIFI,
        it,
        band(&channel("band"), &channel("frequency"), text(radio, "bands")),
        first([width.as_str(), "auto"]),
        first([mode.as_str(), "ap"]),
        &of_config("ssid"),
        &of_config("country"),
        new_security(it, config, securities),
    )
}

fn new_security(it: &Value, config: &Value, profiles: &[Value]) -> Security {
    let some = |v: &Value, k: &str| Some(text(v, k).to_string()).filter(|s| !s.is_empty());
    let inline = |v: &Value, item: String, source: String| {
        let (auth, passphrase) = (some(v, "security.authentication-types"), some(v, "security.passphrase"));
        (auth.is_some() || passphrase.is_some()).then(|| Security {
            auth: auth.unwrap_or_default(), passphrase, source, item, keys: &["security.passphrase"],
        })
    };
    let profile = |v: &Value| {
        named(profiles, text(v, "security")).map(|p| Security {
            auth: text(p, "authentication-types").into(),
            passphrase: some(p, "passphrase"),
            source: format!("security profile \"{}\"", text(p, "name")),
            item: format!("{WIFI}/security/{}", text(p, ".id")),
            keys: &["passphrase"],
        })
    };
    let own = format!("{WIFI}/{}", text(it, ".id"));
    let places: Vec<Security> = [
        inline(it, own.clone(), "this interface".into()),
        profile(it),
        inline(config, format!("{WIFI}/configuration/{}", text(config, ".id")), format!("configuration \"{}\"", text(config, "name"))),
        profile(config),
    ].into_iter().flatten().collect();
    let auth = first(places.iter().map(|s| s.auth.as_str())).to_string();
    match places.iter().find(|s| s.passphrase.is_some()).or(places.first()) {
        Some(s) => Security { auth, ..s.clone() },
        // Nothing is set yet: a new passphrase goes on the interface itself.
        None => Security { source: "this interface".into(), item: own, keys: &["security.passphrase"], ..Security::default() },
    }
}

fn wireless(it: &Value, profiles: &[Value]) -> Iface {
    let name = text(it, "security-profile");
    let security = match named(profiles, name) {
        Some(p) => Security {
            auth: if p["mode"] == "none" { "none (open)".into() } else { text(p, "authentication-types").into() },
            passphrase: Some(first([text(p, "wpa2-pre-shared-key"), text(p, "wpa-pre-shared-key")]).to_string()).filter(|s| !s.is_empty()),
            source: format!("security profile \"{name}\""),
            item: format!("{WIRELESS}/security-profiles/{}", text(p, ".id")),
            keys: &["wpa2-pre-shared-key", "wpa-pre-shared-key"],
        },
        None => Security { source: format!("security profile \"{name}\", which was not found"), ..Security::default() },
    };
    let band = band(text(it, "band"), text(it, "frequency"), "");
    iface(WIRELESS, it, band, text(it, "channel-width"), text(it, "mode"), text(it, "ssid"), text(it, "country"), security)
}

/// The devices that are connected over WiFi now, from the registration table of both packages.
/// None when the router has no WiFi interface.
pub fn registrations(c: &Client) -> Res<Option<Vec<Value>>> {
    let table = |package: &str| optional(c, &format!("{package}/registration-table"));
    let (new, old) = (table(WIFI)?.unwrap_or_default(), table(WIRELESS)?.unwrap_or_default());
    // The older table has neither SSID nor band: they come from the interface.
    let own = optional(c, WIRELESS)?.unwrap_or_default();
    if new.is_empty() && own.is_empty() && optional(c, WIFI)?.unwrap_or_default().is_empty() {
        return Ok(None);
    }
    let both = [("wifi", new), ("wireless", old)];
    Ok(Some(both.iter().flat_map(|(package, rows)| rows.iter().map(|r| registration(package, r, &own))).collect()))
}

fn registration(package: &str, r: &Value, own: &[Value]) -> Value {
    let iface = named(own, text(r, "interface")).filter(|_| package == "wireless").unwrap_or(&Value::Null);
    // `-61`, or `-61dBm@6Mbps` in the older package.
    let signal = first([text(r, "signal"), text(r, "signal-strength")]).split('@').next().unwrap_or("").trim_end_matches("dBm").trim();
    let signal = if signal.is_empty() { String::new() } else { format!("{signal} dBm") };
    // Sent and received by the router, in one value.
    let (tx, rx) = text(r, "bytes").split_once(',').unwrap_or_default();
    json!({".id": format!("{package}{}", text(r, ".id")), "interface": text(r, "interface"), "ssid": first([text(r, "ssid"), text(iface, "ssid")]),
        "mac-address": text(r, "mac-address"), "last-ip": text(r, "last-ip"), "signal": signal,
        "band": band(first([text(r, "band"), text(iface, "band")]), text(iface, "frequency"), ""),
        "authentication": first([text(r, "auth-type"), text(r, "authentication-type")]), "vlan-id": text(r, "vlan-id"),
        "uptime": text(r, "uptime"), "last-activity": text(r, "last-activity"),
        "tx-rate": text(r, "tx-rate"), "rx-rate": text(r, "rx-rate"), "tx": tx.trim(), "rx": rx.trim()})
}

/// What WPA allows: 8 to 63 printable ASCII characters, or 64 hex digits.
pub fn valid_passphrase(p: &str) -> bool {
    let n = p.len();
    ((8..=63).contains(&n) && p.bytes().all(|b| (0x20..0x7f).contains(&b))) || (n == 64 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// LTE modems with their signal now. None when the router has no LTE menu.
pub fn lte(c: &Client) -> Res<Option<Vec<Value>>> {
    let Some(rows) = optional(c, "interface/lte")? else { return Ok(None) };
    let unit = |v: &str, unit: &str| if v.parse::<f64>().is_ok() { format!("{v} {unit}") } else { v.to_string() };
    let look = |r: Value| {
        let flag = |k: &str| if r[k] == "true" { "true" } else { "false" };
        let mut out = json!({".id": r[".id"], "name": r["name"], "running": flag("running"), "disabled": flag("disabled")});
        if r["disabled"] != "true" {
            let body = json!({"numbers": r["name"], "once": ""});
            match c.call("POST", "interface/lte/monitor", Some(&body), true) {
                Ok(v) => {
                    let m = if v.is_array() { &v[0] } else { &v };
                    for k in ["current-operator", "access-technology", "primary-band", "session-uptime", "ri"] {
                        out[k] = text(m, k).into();
                    }
                    for (k, u) in [("rssi", "dBm"), ("rsrp", "dBm"), ("rsrq", "dB"), ("sinr", "dB")] {
                        out[k] = unit(text(m, k), u).into();
                    }
                }
                Err(e) => out["problem"] = describe(e).1["error"].clone(),
            }
        }
        out
    };
    Ok(Some(rows.into_iter().map(look).collect()))
}
