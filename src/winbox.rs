//! Who on the internet can reach the WinBox service of a router. It only reads.
//! Not one packet but all senders at once are followed through the rules, so address lists count with every address in them.
use crate::api::{list, router, text, Res};
use crate::client::{Client, Error};
use crate::secure;
use crate::security::{conditions, Firewall, Match, Packet, PARTLY};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

/// Sorted ranges of IPv4 addresses that do not touch each other, first and last included.
type Set = Vec<(u32, u32)>;

/// Never the sender of a packet that comes over the internet: private, shared by providers, own, link-local, multicast and reserved.
const LOCAL: [&str; 9] = ["0.0.0.0/8", "10.0.0.0/8", "100.64.0.0/10", "127.0.0.0/8", "169.254.0.0/16", "172.16.0.0/12", "192.168.0.0/16", "224.0.0.0/4", "240.0.0.0/4"];
/// So many addresses of one list or rule go to the page. A list of a whole country can have thousands.
const SHOWN: usize = 1000;
/// What ends the way of a packet through a chain, or leads it to another one.
const DECIDING: [&str; 7] = ["accept", "fasttrack-connection", "drop", "reject", "tarpit", "return", "jump"];
/// How long the router may take for one address list. RouterOS itself ends a REST request after 60 seconds.
const LIST_WAIT: Duration = Duration::from_secs(60);

fn tidy(mut all: Set) -> Set {
    all.sort_unstable();
    let mut out: Set = Vec::with_capacity(all.len());
    for (a, b) in all {
        match out.last_mut() {
            Some(last) if a <= last.1.saturating_add(1) => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

fn both(x: &Set, y: &Set) -> Set {
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < x.len() && j < y.len() {
        let (a, b) = (x[i].0.max(y[j].0), x[i].1.min(y[j].1));
        if a <= b {
            out.push((a, b));
        }
        if x[i].1 < y[j].1 { i += 1 } else { j += 1 }
    }
    out
}

fn except(x: &Set) -> Set {
    let (mut next, mut out) = (Some(0u32), Vec::new());
    for (a, b) in x {
        if let Some(n) = next.filter(|n| n < a) {
            out.push((n, a - 1));
        }
        next = b.checked_add(1);
    }
    out.extend(next.map(|n| (n, u32::MAX)));
    out
}

fn without(x: &Set, y: &Set) -> Set {
    both(x, &except(y))
}

fn size(x: &Set) -> u64 {
    x.iter().map(|(a, b)| u64::from(b - a) + 1).sum()
}

fn everything() -> Set {
    vec![(0, u32::MAX)]
}

fn internet() -> Set {
    except(&tidy(LOCAL.iter().filter_map(|x| range(x)).collect()))
}

/// `192.0.2.1`, `192.0.2.0/24` or `192.0.2.1-192.0.2.9`. None for a DNS name or IPv6.
fn range(s: &str) -> Option<(u32, u32)> {
    let ip = |s: &str| s.trim().parse::<std::net::Ipv4Addr>().ok().map(u32::from);
    if let Some((a, b)) = s.split_once('-') {
        return Some((ip(a)?, ip(b)?)).filter(|(a, b)| a <= b);
    }
    let (a, bits) = s.split_once('/').unwrap_or((s, "32"));
    let (a, bits) = (ip(a)?, bits.trim().parse::<u32>().ok().filter(|b| *b <= 32)?);
    let host = u32::MAX.checked_shr(bits).unwrap_or(0);
    Some((a & !host, a | host))
}

/// The ranges as an administrator writes them: `192.0.2.0/24`, or from-to where one network does not fit.
fn words(x: &Set) -> Vec<String> {
    let ip = |n: u32| std::net::Ipv4Addr::from(n).to_string();
    x.iter()
        .map(|(a, b)| {
            let host = a ^ b;
            match host {
                0 => ip(*a),
                _ if host & host.wrapping_add(1) == 0 && a & host == 0 => format!("{}/{}", ip(*a), host.leading_zeros()),
                _ => format!("{}-{}", ip(*a), ip(*b)),
            }
        })
        .collect()
}

/// The senders that have not met a deciding rule yet: those for whom that is certain, and those for whom it is possible.
#[derive(Clone)]
struct Left {
    sure: Set,
    maybe: Set,
}

/// Senders that a rule lets in. Without a rule: the end of the chain, which accepts.
struct Way<'a> {
    rule: Option<(usize, &'a Value)>,
    from: Set,
}

struct Walk<'a> {
    wall: &'a Firewall<'a>,
    lists: &'a Value,
    packet: Packet,
    known: HashMap<&'a str, Set>,
    ways: Vec<Way<'a>>,
    /// Let in only if a condition holds that is not known here.
    perhaps: Set,
    /// The rules with such a condition.
    unclear: BTreeSet<usize>,
}

enum Kind {
    /// All packets, or none, of the senders.
    All,
    No,
    /// Some packets always get through, such as the first ones below a limit.
    Some,
    Unknown,
}

impl<'a> Walk<'a> {
    fn new(wall: &'a Firewall<'a>, lists: &'a Value, port: u32) -> Self {
        Walk { wall, lists, packet: Packet { protocol: "tcp", port, state: "new" }, known: HashMap::new(), ways: Vec::new(), perhaps: Vec::new(), unclear: BTreeSet::new() }
    }

    fn members(&mut self, name: &'a str) -> &Set {
        let lists = self.lists;
        self.known.entry(name).or_insert_with(|| tidy(entries(lists, name).filter_map(|e| range(text(e, "address"))).collect()))
    }

    /// The senders that a rule is about.
    fn senders(&mut self, r: &'a Value) -> Set {
        let mut out = everything();
        for key in ["src-address", "src-address-list"] {
            let v = text(r, key);
            if v.is_empty() {
                continue;
            }
            let (not, v) = v.strip_prefix('!').map_or((false, v), |v| (true, v));
            let set = if key == "src-address" { range(v).into_iter().collect() } else { self.members(v).clone() };
            out = both(&out, &if not { except(&set) } else { set });
        }
        out
    }

    /// The conditions that are not about the sender.
    fn kind(&self, r: &Value) -> Kind {
        let mut out = Kind::All;
        for (k, v) in conditions(r).filter(|(k, _)| !["src-address", "src-address-list"].contains(&k.as_str())) {
            if PARTLY.contains(&k.as_str()) {
                if !matches!(out, Kind::Unknown) {
                    out = Kind::Some;
                }
                continue;
            }
            match self.one(k, v) {
                Match::No => return Kind::No,
                Match::Maybe => out = Kind::Unknown,
                Match::Yes => {}
            }
        }
        out
    }

    fn one(&self, k: &str, v: &str) -> Match {
        let yes = |b: bool| if b { Match::Yes } else { Match::No };
        let (not, plain) = v.strip_prefix('!').map_or((false, v), |v| (true, v));
        match k {
            // The first packet of a connection has only the flag syn.
            "tcp-flags" => yes(v.split(',').all(|f| f.strip_prefix('!').map_or(f == "syn", |f| f != "syn"))),
            "dst-address-type" => yes((plain == "local") != not),
            // The loopback rule of MikroTik's own configuration.
            "dst-address" if plain.starts_with("127.") => yes(not),
            "ipsec-policy" if v == "in,ipsec" => Match::No,
            "ipsec-policy" if v == "in,none" => Match::Yes,
            "port" => yes(crate::security::has_port(plain, self.packet.port) != not),
            "in-interface-list" if !["WAN", "LAN", "all", "none", "dynamic", "static"].contains(&plain) && !self.wall.wan.is_empty() => {
                let own: Vec<&str> = self.wall.members(plain).collect();
                if own.is_empty() { Match::Maybe } else { yes(own.iter().any(|i| self.wall.wan.contains(i)) != not) }
            }
            _ => self.wall.one(k, v, &self.packet),
        }
    }

    /// Follows the senders through a chain and gives those that reach its end.
    fn chain(&mut self, name: &'a str, mut left: Left, above: &mut Vec<&'a str>) -> Left {
        let mut returned = Left { sure: Vec::new(), maybe: Vec::new() };
        above.push(name);
        let wall = self.wall;
        for (n, r) in wall.chain(name) {
            if left.sure.is_empty() && left.maybe.is_empty() {
                break;
            }
            let action = text(r, "action");
            let kind = if DECIDING.contains(&action) { self.kind(r) } else { Kind::No };
            if matches!(kind, Kind::No) {
                continue;
            }
            let who = self.senders(r);
            let hit = Left { sure: both(&left.sure, &who), maybe: both(&left.maybe, &who) };
            if hit.sure.is_empty() && hit.maybe.is_empty() {
                continue;
            }
            if matches!(kind, Kind::Unknown) {
                self.unclear.insert(n);
            }
            match (action, &kind) {
                ("accept" | "fasttrack-connection", Kind::Unknown) => self.perhaps.extend(hit.maybe),
                ("accept" | "fasttrack-connection", _) => {
                    self.perhaps.extend(hit.maybe);
                    self.ways.push(Way { rule: Some((n, r)), from: hit.sure });
                    if matches!(kind, Kind::All) {
                        left = Left { sure: without(&left.sure, &who), maybe: without(&left.maybe, &who) };
                    }
                }
                ("drop" | "reject" | "tarpit", Kind::All) => left = Left { sure: without(&left.sure, &who), maybe: without(&left.maybe, &who) },
                // Whether they are stopped here is not known.
                ("drop" | "reject" | "tarpit", Kind::Unknown) => left.sure = without(&left.sure, &who),
                ("return", Kind::All) => {
                    left = Left { sure: without(&left.sure, &who), maybe: without(&left.maybe, &who) };
                    returned.sure.extend(hit.sure);
                    returned.maybe.extend(hit.maybe);
                }
                ("return", Kind::Unknown) => {
                    left.sure = without(&left.sure, &who);
                    returned.maybe.extend(hit.maybe);
                }
                ("jump", _) if above.contains(&text(r, "jump-target")) => {}
                ("jump", Kind::All) => {
                    let back = self.chain(text(r, "jump-target"), hit, above);
                    left.sure = tidy([without(&left.sure, &who), back.sure].concat());
                    left.maybe = tidy([without(&left.maybe, &who), back.maybe].concat());
                }
                ("jump", Kind::Unknown) => {
                    self.chain(text(r, "jump-target"), Left { sure: Vec::new(), maybe: hit.maybe }, above);
                    left.sure = without(&left.sure, &who);
                }
                _ => {}
            }
        }
        above.pop();
        Left { sure: tidy([left.sure, returned.sure].concat()), maybe: tidy([left.maybe, returned.maybe].concat()) }
    }
}

fn entries<'a>(lists: &'a Value, name: &'a str) -> impl Iterator<Item = &'a Value> {
    list(lists).filter(move |e| e["list"] == name && e["disabled"] != "true")
}

/// The addresses of one way, for the page. An address list shows its own entries with their comments.
fn group(way: &Way, lists: &Value, only: &Set) -> Option<Value> {
    let from = both(&way.from, only);
    if from.is_empty() {
        return None;
    }
    let name = way.rule.map_or("", |(_, r)| text(r, "src-address-list"));
    let mut items: Vec<Value> = Vec::new();
    if name.is_empty() || name.starts_with('!') {
        items.extend(words(&from).into_iter().map(|a| json!({"address": a})));
    } else {
        for e in entries(lists, name) {
            let Some(own) = range(text(e, "address")).map(|r| vec![r]) else { continue };
            let open = both(&own, &from);
            // An entry that is only partly open is shown with that part.
            let shown = if open == own { vec![text(e, "address").to_string()] } else { words(&open) };
            items.extend(shown.into_iter().map(|a| json!({"address": a, "comment": text(e, "comment")})));
        }
    }
    let total = items.len();
    items.truncate(SHOWN);
    Some(json!({"rule": way.rule.map(|(n, _)| n), "list": if name.starts_with('!') { "" } else { name }, "items": items, "total": total}))
}

/// `state`: off, all, some, none or unsure. `open`: the addresses on the internet that get in, by rule. `local`: private addresses that get in.
/// `services` is ip/service. None without the service WinBox.
pub(crate) fn exposure(services: &Value, wall: &Firewall, raw: &Firewall, lists: &Value) -> Option<Value> {
    let service = secure::service(services, "winbox")?;
    let port = text(service, "port");
    let limit = secure::limit(service);
    let mut out = json!({"state": "off", "port": port, "limit": limit, "open": [], "local": [], "unclear": []});
    if service["disabled"] == "true" {
        return Some(out);
    }
    let number: u32 = port.parse().ok()?;
    // The service itself refuses everybody else, whatever the firewall says.
    let start = limit.map_or_else(everything, |l| tidy(l.split(',').filter_map(range).collect()));
    // Raw rules come first. What they accept still goes through the filter.
    let mut first = Walk::new(raw, lists, number);
    let end = first.chain("prerouting", Left { sure: start.clone(), maybe: start }, &mut Vec::new());
    let mut sure = end.sure;
    first.ways.into_iter().for_each(|w| sure.extend(w.from));
    let left = Left { sure: tidy(sure), maybe: tidy([end.maybe, first.perhaps].concat()) };

    let mut walk = Walk::new(wall, lists, number);
    let end = walk.chain("input", left, &mut Vec::new());
    walk.ways.push(Way { rule: None, from: end.sure });
    let public = internet();
    let open = both(&tidy(walk.ways.iter().flat_map(|w| w.from.clone()).collect()), &public);
    let perhaps = without(&both(&tidy([walk.perhaps, end.maybe].concat()), &public), &open);
    // Whoever leaves out only some, such as a list of blocked addresses, is still open to strangers.
    let wide = |x: &Set| size(x) > size(&public) / 4;
    let state = match () {
        _ if wide(&open) => "all",
        _ if wide(&perhaps) => "unsure",
        _ if !open.is_empty() => "some",
        _ if !perhaps.is_empty() => "unsure",
        _ => "none",
    };
    out["state"] = state.into();
    if state == "all" {
        // Which rule lets the strangers in, and whether some are left out.
        let door = walk.ways.iter().max_by_key(|w| size(&both(&w.from, &public)));
        out["by"] = door.and_then(|w| w.rule).map(|(n, _)| n).into();
        out["except"] = (open != public).into();
    }
    let narrow = walk.ways.iter().filter(|w| !wide(&w.from));
    out["open"] = narrow.clone().filter_map(|w| group(w, lists, &public)).collect();
    // Private addresses that a rule names. The end of the chain names nobody.
    let private = except(&public);
    let named = narrow.filter(|w| w.rule.is_some_and(|(_, r)| !text(r, "src-address").is_empty() || !text(r, "src-address-list").is_empty()) || limit.is_some());
    out["local"] = named.filter_map(|w| group(w, lists, &private)).collect();
    if state == "unsure" {
        out["unclear"] = first.unclear.iter().map(|n| format!("raw {n}")).chain(walk.unclear.iter().map(|n| n.to_string())).collect();
    }
    Some(out)
}

/// Reads what [`exposure`] needs in addition to the services and the filter rules. Null when the router does not show it.
pub fn look(c: &Client, services: &Value, filter: &Value, raw: &Value, members: &Value) -> Res<Value> {
    if !filter.is_array() || !services.is_array() {
        return Ok(Value::Null);
    }
    let part = |path: &str| match c.call_wait("GET", path, None, true, LIST_WAIT) {
        Ok(v) => Ok(v),
        Err(Error::Router { status, .. }) if status != 401 => Ok(Value::Null),
        Err(e) => router(Err(e)),
    };
    let (wall, first) = (Firewall::new(filter, members), Firewall::new(raw, members));
    // Lists can have thousands of entries, which takes a small router longer than a normal answer.
    // So only those are read that a rule about WinBox names, and only what is used of them.
    let mut lists = Vec::new();
    for name in needed(services, &wall, &first) {
        let name: String = name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect();
        match part(&format!("ip/firewall/address-list?list={name}&.proplist=list,address,disabled,comment"))? {
            Value::Array(rows) => lists.extend(rows),
            _ => return Ok(Value::Null),
        }
    }
    Ok(exposure(services, &wall, &first, &lists.into()).unwrap_or(Value::Null))
}

/// The address lists in the rules that can decide about a connection to WinBox.
fn needed<'a>(services: &Value, wall: &'a Firewall<'a>, raw: &'a Firewall<'a>) -> BTreeSet<&'a str> {
    let service = secure::service(services, "winbox").filter(|s| s["disabled"] != "true");
    let Some(port) = service.and_then(|s| text(s, "port").parse().ok()) else { return BTreeSet::new() };
    let mut out = BTreeSet::new();
    for (wall, start) in [(raw, "prerouting"), (wall, "input")] {
        let walk = Walk::new(wall, &Value::Null, port);
        let (mut chains, mut seen) = (vec![start], BTreeSet::new());
        while let Some(chain) = chains.pop() {
            if !seen.insert(chain) {
                continue;
            }
            for (_, r) in wall.chain(chain).filter(|(_, r)| DECIDING.contains(&text(r, "action")) && !matches!(walk.kind(r), Kind::No)) {
                if text(r, "action") == "jump" {
                    chains.push(text(r, "jump-target"));
                }
                let name = text(r, "src-address-list");
                out.extend(Some(name.strip_prefix('!').unwrap_or(name)).filter(|n| !n.is_empty()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn see(rules: Value, raw: Value, limit: &str) -> Value {
        let full = |rules: Value, chain: &str| -> Value {
            list(&rules).map(|r| {
                let mut all = json!({"chain": chain, "action": "accept", "disabled": "false", "dynamic": "false"});
                all.as_object_mut().unwrap().extend(r.as_object().unwrap().clone());
                all
            }).collect()
        };
        let (rules, raw) = (full(rules, "input"), full(raw, "prerouting"));
        let members = json!([{"list": "WAN", "interface": "ether1"}, {"list": "LAN", "interface": "bridge"}, {"list": "OFFICE", "interface": "bridge"}]);
        let lists = json!([{"list": "admins", "address": "198.51.100.0/24", "comment": "Office"}, {"list": "admins", "address": "192.168.1.5"}, {"list": "admins", "address": "vpn.example.com"},
            {"list": "admins", "address": "203.0.113.9", "disabled": "true"}, {"list": "blocked", "address": "198.51.100.0/25"}]);
        let services = json!([{"name": "winbox", "port": "8291", "disabled": "false", "address": limit}]);
        exposure(&services, &Firewall::new(&rules, &members), &Firewall::new(&raw, &members), &lists).unwrap()
    }

    fn filter(rules: Value) -> Value {
        see(rules, json!([]), "")
    }

    fn open(v: &Value) -> Vec<String> {
        list(&v["open"]).flat_map(|g| list(&g["items"])).map(|i| text(i, "address").to_string()).collect()
    }

    fn drop_rest() -> Value {
        json!({"action": "drop", "in-interface-list": "!LAN"})
    }

    #[test]
    fn sets_of_addresses() {
        assert_eq!(words(&vec![range("192.0.2.77/24").unwrap()]), ["192.0.2.0/24"]);
        assert_eq!(words(&vec![range("192.0.2.1-192.0.2.9").unwrap(), range("9.9.9.9").unwrap()]), ["192.0.2.1-192.0.2.9", "9.9.9.9"]);
        assert_eq!((range("0.0.0.0/0"), range("vpn.example.com"), range("2001:db8::/32"), range("1.2.3.4/33")), (Some((0, u32::MAX)), None, None, None));
        assert_eq!(except(&everything()), []);
        assert_eq!(except(&Vec::new()), everything());
        let x = tidy(vec![(10, 20), (5, 9), (30, 40)]);
        assert_eq!(x, [(5, 20), (30, 40)]);
        assert_eq!(except(&except(&x)), x);
        assert_eq!((without(&x, &vec![(15, 35)]), both(&x, &vec![(15, 35)])), (vec![(5, 14), (36, 40)], vec![(15, 20), (30, 35)]));
    }

    #[test]
    fn open_to_all_to_some_or_to_nobody() {
        let v = filter(json!([]));
        assert_eq!((&v["state"], &v["by"], &v["except"]), (&json!("all"), &Value::Null, &json!(false)), "{v}");
        let port = json!({"protocol": "tcp", "dst-port": "8291"});
        let v = filter(json!([port, drop_rest()]));
        assert_eq!((&v["state"], &v["by"]), (&json!("all"), &json!(1)), "{v}");
        assert_eq!(filter(json!([drop_rest()]))["state"], "none");
        assert_eq!(filter(json!([{"protocol": "tcp", "dst-port": "22"}, drop_rest()]))["state"], "none", "another port");

        let list = json!({"protocol": "tcp", "dst-port": "8291", "src-address-list": "admins"});
        let v = filter(json!([list, drop_rest()]));
        assert_eq!((&v["state"], open(&v)), (&json!("some"), vec!["198.51.100.0/24".to_string()]), "{v}");
        assert_eq!((&v["open"][0]["list"], &v["open"][0]["rule"], &v["open"][0]["items"][0]["comment"]), (&json!("admins"), &json!(1), &json!("Office")));
        assert_eq!(v["local"][0]["items"][0]["address"], "192.168.1.5", "a private address is not on the internet");
        let v = filter(json!([{"src-address": "203.0.113.7"}, {"src-address": "10.0.0.0/8"}, drop_rest()]));
        assert_eq!((&v["state"], open(&v)), (&json!("some"), vec!["203.0.113.7".to_string()]), "{v}");
        assert_eq!(filter(json!([{"src-address": "10.0.0.0/8"}, drop_rest()]))["state"], "none", "private addresses do not come from the internet");
        // Everybody but the list is dropped, so the list is what gets in.
        let v = filter(json!([{"action": "drop", "src-address-list": "!admins"}]));
        assert_eq!((&v["state"], open(&v)), (&json!("some"), vec!["198.51.100.0/24".to_string()]), "{v}");
    }

    #[test]
    fn the_order_of_the_rules_counts() {
        let block = json!({"action": "drop", "src-address-list": "blocked"});
        let list = json!({"src-address-list": "admins"});
        let v = filter(json!([block, list, drop_rest()]));
        assert_eq!(open(&v), ["198.51.100.128/25"], "only the part that is not blocked: {v}");
        assert_eq!(open(&filter(json!([list, block, drop_rest()]))), ["198.51.100.0/24"]);
        assert_eq!(filter(json!([drop_rest(), list]))["state"], "none");
        let v = filter(json!([block]));
        assert_eq!((&v["state"], &v["except"]), (&json!("all"), &json!(true)), "blocking a few leaves it open: {v}");
        // Chains of their own, and back.
        let jump = json!({"action": "jump", "jump-target": "outside", "in-interface": "ether1"});
        let own = |r: Value| { let mut r = r; r["chain"] = "outside".into(); r };
        let v = filter(json!([jump, own(json!({"src-address-list": "admins"})), own(json!({"action": "return", "src-address": "203.0.113.0/24"})), own(json!({"action": "drop"})), {"src-address": "203.0.113.7"}, drop_rest()]));
        assert_eq!(open(&v), ["198.51.100.0/24", "203.0.113.7"], "{v}");
        assert_eq!(filter(json!([{"action": "jump", "jump-target": "input"}, drop_rest()]))["state"], "none", "a circle ends");
    }

    #[test]
    fn the_service_and_the_raw_rules_limit_it_too() {
        let v = see(json!([]), json!([]), "198.51.100.4/32,192.168.88.0/24,2001:db8::/32");
        assert_eq!((&v["state"], open(&v)), (&json!("some"), vec!["198.51.100.4".to_string()]), "{v}");
        assert_eq!(v["local"][0]["items"][0]["address"], "192.168.88.0/24");
        assert_eq!(see(json!([]), json!([]), "192.168.88.0/24")["state"], "none");
        assert_eq!(see(json!([]), json!([]), "0.0.0.0/0")["state"], "all");
        assert_eq!(see(json!([]), json!([{"action": "drop", "in-interface-list": "WAN", "protocol": "tcp", "dst-port": "8291"}]), "")["state"], "none");
        let v = see(json!([]), json!([{"src-address-list": "admins"}, {"action": "drop", "in-interface-list": "WAN"}]), "");
        assert_eq!((&v["state"], open(&v)), (&json!("some"), vec!["198.51.100.0/24".to_string()]), "{v}");
    }

    #[test]
    fn conditions_that_are_not_known_are_said() {
        // A drop rule for scanners stops only a part of the packets.
        assert_eq!(filter(json!([{"action": "drop", "protocol": "tcp", "psd": "21,3s,3,1"}]))["state"], "all");
        assert_eq!(filter(json!([{"action": "drop", "protocol": "tcp", "tcp-flags": "fin,syn"}]))["state"], "all");
        assert_eq!(filter(json!([{"limit": "10,5:packet"}, drop_rest()]))["state"], "all");
        let v = filter(json!([{"action": "drop", "connection-mark": "bad"}]));
        assert_eq!((&v["state"], &v["unclear"]), (&json!("unsure"), &json!(["1"])), "{v}");
        let v = filter(json!([{"connection-mark": "good"}, drop_rest()]));
        assert_eq!((&v["state"], &v["unclear"]), (&json!("unsure"), &json!(["1"])), "{v}");
        // MikroTik's own rule for the loopback address, and a list of inner interfaces.
        assert_eq!(filter(json!([{"dst-address": "127.0.0.1"}, {"in-interface-list": "OFFICE"}, {"in-interface": "bridge"}, drop_rest()]))["state"], "none");
    }

    #[test]
    fn a_service_that_is_off_is_not_open() {
        let services = json!([{"name": "winbox", "port": "8291", "disabled": "true", "address": ""}]);
        let none = json!([]);
        let wall = Firewall::new(&none, &none);
        assert_eq!(exposure(&services, &wall, &wall, &none).unwrap()["state"], "off");
        assert!(exposure(&json!([]), &wall, &wall, &none).is_none());
    }
}
