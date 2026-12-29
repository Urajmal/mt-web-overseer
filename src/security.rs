//! Security check: reads the settings of one router and says what is weak. It changes nothing.
//! The firewall is not only searched for rules: a packet from the internet is followed through the rules, in their order.
use crate::api::{fail, list, router, text, Res};
use crate::basic;
use crate::client::{Client, Error};
use crate::secure;
use crate::store::Device;
use crate::winbox;
use serde_json::{json, Value};

/// The usual port of each service, and whether it sends passwords without encryption.
const SERVICES: [(&str, &str, bool); 9] = [("telnet", "23", true), ("ftp", "21", true), ("www", "80", true), ("api", "8728", true), ("ssh", "22", false),
    ("winbox", "8291", false), ("api-ssl", "8729", false), ("www-ssl", "443", false), ("reverse-proxy", "443", false)];

fn on(v: &Value, k: &str) -> Option<bool> {
    v[k].as_str().map(|s| ["yes", "true"].contains(&s))
}

// ---- the firewall ----

/// What is not a condition of a rule.
const NO_CONDITION: [&str; 15] = [".id", "chain", "action", "disabled", "dynamic", "invalid", "bytes", "packets", "comment", "log", "log-prefix", "jump-target",
    "reject-with", "address-list", "address-list-timeout"];
const ENDS: [&str; 4] = ["accept", "drop", "reject", "tarpit"];
/// Conditions that let only a part of the same packets through.
pub(crate) const PARTLY: [&str; 8] = ["limit", "dst-limit", "connection-limit", "nth", "random", "psd", "time", "connection-rate"];

pub(crate) fn conditions(r: &Value) -> impl Iterator<Item = (&String, &str)> {
    r.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k, v.as_str()?))).filter(|(k, v)| !NO_CONDITION.contains(&k.as_str()) && !v.is_empty())
}

/// A packet that arrives from the internet.
pub(crate) struct Packet {
    pub protocol: &'static str,
    pub port: u32,
    pub state: &'static str,
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub(crate) enum Match {
    No,
    /// Depends on something that is not known, such as the address of the sender.
    Maybe,
    Yes,
}

pub(crate) struct Firewall<'a> {
    /// The enabled rules with their number on the page.
    rules: Vec<(usize, &'a Value)>,
    /// The interfaces of the list WAN.
    pub wan: Vec<&'a str>,
    /// Every interface list with its interfaces.
    lists: Vec<(&'a str, &'a str)>,
}

/// What happens to a packet, and the number of the rule that decided it. The end of a chain accepts.
#[derive(PartialEq, Clone, Copy, Debug)]
enum Fate {
    Blocked(usize),
    Open(Option<usize>),
}

impl Fate {
    fn open(self) -> bool {
        matches!(self, Fate::Open(_))
    }
}

/// Whether `want` such as `53,8000-8100` has this port.
pub(crate) fn has_port(want: &str, port: u32) -> bool {
    want.split(',').any(|p| {
        let (a, b) = p.split_once('-').unwrap_or((p, p));
        matches!((a.trim().parse::<u32>(), b.trim().parse::<u32>()), (Ok(a), Ok(b)) if (a..=b).contains(&port))
    })
}

impl<'a> Firewall<'a> {
    pub fn new(rules: &'a Value, members: &'a Value) -> Firewall<'a> {
        let rules = list(rules).enumerate().map(|(i, r)| (i + 1, r));
        Firewall {
            rules: rules.filter(|(_, r)| ["disabled", "dynamic", "invalid"].iter().all(|k| r[*k] != "true")).collect(),
            wan: list(members).filter(|m| m["list"] == "WAN" && m["disabled"] != "true").map(|m| text(m, "interface")).collect(),
            lists: list(members).filter(|m| m["disabled"] != "true").map(|m| (text(m, "list"), text(m, "interface"))).collect(),
        }
    }

    /// The interfaces of an interface list.
    pub fn members<'s>(&'s self, name: &'s str) -> impl Iterator<Item = &'a str> + 's {
        self.lists.iter().filter(move |(l, _)| *l == name).map(|(_, i)| *i)
    }

    pub fn chain(&self, name: &'a str) -> impl Iterator<Item = (usize, &'a Value)> + '_ {
        self.rules.iter().filter(move |(_, r)| r["chain"] == name).copied()
    }

    pub fn one(&self, key: &str, value: &str, p: &Packet) -> Match {
        let (not, v) = value.strip_prefix('!').map_or((false, value), |v| (true, v));
        let yes = |b: bool| if b != not { Match::Yes } else { Match::No };
        match key {
            "protocol" => yes(v == p.protocol),
            "dst-port" => yes(has_port(v, p.port)),
            "connection-state" => yes(v.split(',').any(|s| s == p.state)),
            // The packets that are followed belong to no port forward, and their sender is a stranger.
            "connection-nat-state" | "src-address-list" => yes(false),
            "src-address" => yes(v == "0.0.0.0/0"),
            "in-interface-list" => match v {
                "WAN" => yes(!self.wan.is_empty()),
                "LAN" => yes(false),
                "all" => yes(true),
                "none" => yes(false),
                _ => Match::Maybe,
            },
            "in-interface" if self.wan.is_empty() => Match::Maybe,
            "in-interface" => yes(self.wan.contains(&v)),
            _ => Match::Maybe,
        }
    }

    fn matches(&self, r: &Value, p: &Packet) -> Match {
        let mut out = Match::Yes;
        for (k, v) in conditions(r) {
            match self.one(k, v, p) {
                Match::No => return Match::No,
                Match::Maybe => out = Match::Maybe,
                Match::Yes => {}
            }
        }
        out
    }

    /// Follows a packet. Rules that match only some senders do not decide: what remains is what a stranger can do.
    fn follow(&self, chain: &str, p: &Packet, depth: u8) -> Option<Fate> {
        for (n, r) in self.rules.iter().filter(|(_, r)| r["chain"] == chain) {
            if self.matches(r, p) != Match::Yes {
                continue;
            }
            match text(r, "action") {
                "accept" | "fasttrack-connection" => return Some(Fate::Open(Some(*n))),
                "drop" | "reject" | "tarpit" => return Some(Fate::Blocked(*n)),
                "return" => return None,
                "jump" if depth < 8 => {
                    if let Some(f) = self.follow(text(r, "jump-target"), p, depth + 1) {
                        return Some(f);
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn fate(&self, chain: &str, protocol: &'static str, port: u32, state: &'static str) -> Fate {
        self.follow(chain, &Packet { protocol, port, state }, 0).unwrap_or(Fate::Open(None))
    }

    /// Rules that never see a packet, because a rule before them already takes all of theirs: (rule, the one before it).
    fn never_reached(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (i, (n, r)) in self.rules.iter().enumerate() {
            let takes_all = |(_, a): &&(usize, &Value)| {
                a["chain"] == r["chain"] && ENDS.contains(&text(a, "action")) && conditions(a).all(|(k, v)| !PARTLY.contains(&k.as_str()) && text(r, k) == v)
            };
            if let Some((m, _)) = self.rules[..i].iter().find(takes_all) {
                out.push((*n, *m));
            }
        }
        out
    }
}

// ---- the findings ----

struct Report(Vec<Value>);

impl Report {
    /// `level`: bad, warn, note, good or skip. `go`: the section of the page where it is changed.
    fn add(&mut self, level: &str, area: &str, title: impl Into<String>, why: impl Into<String>, fix: impl Into<String>, go: &str) {
        self.0.push(json!({"level": level, "area": area, "title": title.into(), "why": why.into(), "fix": fix.into(), "go": go}));
    }
    fn good(&mut self, area: &str, title: impl Into<String>) {
        self.add("good", area, title, "", "", "");
    }
    fn skip(&mut self, area: &str, what: &str) {
        self.add("skip", area, format!("{what} could not be read"), "The router does not have this setting, or its user may not see it.", "", "");
    }
}

/// `update` is the last update check of this router.
pub fn check(c: &Client, d: &Device, update: &Value) -> Res<Value> {
    // The first question shows whether the router can be reached. A refused menu later is only skipped.
    let resource = router(c.get("system/resource"))?;
    let part = |path: &str| match c.get(path) {
        Ok(v) => Ok(v),
        Err(Error::Router { status, .. }) if status != 401 => Ok(Value::Null),
        Err(e) => router(Err(e)),
    };
    let mut out = Report(Vec::new());
    let (filter, members) = (part("ip/firewall/filter")?, part("interface/list/member")?);
    let wall = Firewall::new(&filter, &members);
    users(&mut out, d, &part("user")?);
    connection(&mut out, d);
    let ports = part("ip/service")?;
    // Long address lists can take too long. That must not cost the whole check.
    let winbox = winbox::look(c, &ports, &filter, &part("ip/firewall/raw")?, &members).unwrap_or_else(|(_, e)| {
        out.skip("IP services", &format!("Who reaches WinBox ({})", text(&e, "error")));
        Value::Null
    });
    services(&mut out, d, &ports, filter.is_array().then_some(&wall), &winbox);
    if filter.is_array() {
        dns(&mut out, &wall, &part("ip/dns")?);
        firewall(&mut out, &filter, &wall);
    } else {
        out.skip("Firewall", "The firewall rules");
    }
    ipv6(&mut out, &part("ipv6/address")?, &part("ipv6/settings")?, &part("ipv6/firewall/filter")?);
    match on(&part("ip/settings")?, "tcp-syncookies") {
        Some(true) => out.good("System", "TCP SynCookies are on"),
        Some(false) => out.add("warn", "System", "TCP SynCookies are off", "A flood of half-open connections can use up the memory of the router.", "Turn on TCP SynCookies under Basic settings.", "basic"),
        None => out.skip("System", "TCP SynCookies"),
    }
    version(&mut out, &resource, update);
    neighbours(&mut out, &part)?;
    others(&mut out, &part, filter.is_array().then_some(&wall))?;
    if out.0.is_empty() {
        return fail(502, "router", "The router gave no settings to check");
    }
    Ok(json!({"time": crate::log::unix_now(), "findings": out.0}))
}

fn users(out: &mut Report, d: &Device, all: &Value) {
    const AREA: &str = "Users";
    if !all.is_array() {
        return out.skip(AREA, "The users");
    }
    let active = |u: &&Value| u["disabled"] != "true";
    if list(all).filter(active).any(|u| u["name"] == "admin") {
        let fix = if d.user == "admin" { "This page logs in with it. Use Users > Replace admin user, then disable admin." } else { "Disable the user admin under Users, after you made sure that another administrator can log in." };
        out.add("bad", AREA, "The user admin is active", "Every attack on a MikroTik router tries this name first.", fix, "router-users");
    } else {
        out.good(AREA, "The user admin is disabled or does not exist");
    }
    let open: Vec<&str> = list(all).filter(active).filter(|u| u["group"] == "full" && ["", "0.0.0.0/0"].contains(&text(u, "address"))).map(|u| text(u, "name")).collect();
    if open.is_empty() {
        out.good(AREA, "Every administrator may log in only from certain addresses");
    } else {
        out.add("note", AREA, format!("Administrators that may log in from everywhere: {}", open.join(", ")), "A stolen password works from any address that reaches the router.",
            "Set Allowed addresses of these users. Include the address of this server, or the page loses its way in.", "router-users");
    }
}

fn connection(out: &mut Report, d: &Device) {
    let tunnel = ["wireguard", "wire guard", "vpn", "tunnel"].iter().any(|w| d.label.to_lowercase().contains(w));
    if d.proto.encrypted() {
        out.good("Connection of this page", "This page reaches the router over an encrypted connection");
    } else if tunnel {
        out.good("Connection of this page", "This page reaches the router through a tunnel");
    } else {
        out.add("bad", "Connection of this page", "This page sends the router password as plain text", "The connection has no encryption and does not go through a tunnel.",
            "Use Turn on encryption on the page of this router, or choose HTTPS or API-SSL in its device settings.", "overview");
    }
}

/// WinBox is what most people open to the internet, so the page also says for whom.
fn winbox_open(out: &mut Report, open: &Value, usual: bool) {
    const FIX: &str = "Best is to reach WinBox only through a tunnel such as WireGuard. Otherwise allow only your own addresses, in the firewall rule or under IP > Services. See the addresses under Basic settings, Winbox port.";
    let port = text(open, "port");
    let title = if usual { format!("winbox is on, on its default port {port}") } else { format!("winbox is on, on port {port}") };
    let by = open["by"].as_u64().map_or("No input rule drops these connections.".to_string(), |n| format!("Input rule {n} lets them in."));
    let (level, more, why) = match text(open, "state") {
        "all" if open["except"] == true => ("bad", ", open to almost the whole internet", format!("Only some addresses are left out. {by} Everybody else can try to log in.")),
        "all" => ("bad", ", open to the whole internet", format!("{by} Everybody can try to log in, from every IP address.")),
        "some" => ("warn", ", open to certain addresses on the internet", "Only these addresses reach it. A hacked computer behind one of them can try to log in.".to_string()),
        "unsure" => {
            let rules = list(&open["unclear"]).filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
            ("warn", ", perhaps open to the internet", format!("These input rules have conditions that this page cannot judge: {rules}."))
        }
        _ => ("note", ", not open to the internet", match open["limit"].as_str() {
            Some(l) => format!("Nobody on the internet reaches it. The service accepts only {l}."),
            None => "Nobody on the internet reaches it. It accepts every address that the firewall lets through.".to_string(),
        }),
    };
    out.add(level, "IP services", format!("{title}{more}"), why, if level == "note" { "" } else { FIX }, "basic");
    if let Some(f) = out.0.last_mut() {
        f["open"] = open["open"].clone();
    }
}

fn services(out: &mut Report, d: &Device, all: &Value, wall: Option<&Firewall>, winbox: &Value) {
    const AREA: &str = "IP services";
    if !all.is_array() {
        return out.skip(AREA, "The IP services");
    }
    let mut quiet = Vec::new();
    for (name, usual, plain) in SERVICES {
        let Some(s) = secure::service(all, name) else { continue };
        if s["disabled"] == "true" {
            quiet.push(name);
            continue;
        }
        let port = text(s, "port");
        if name == "winbox" && winbox.is_object() {
            winbox_open(out, winbox, port == usual);
            continue;
        }
        let limit = secure::limit(s);
        let reached = limit.is_none() && port.parse().is_ok_and(|p| wall.is_some_and(|w| w.fate("input", "tcp", p, "new").open()));
        let mut why = Vec::new();
        if reached {
            why.push("The firewall lets connections from the internet through to it, and it accepts every address.".to_string());
        }
        if plain {
            why.push("It sends names and passwords without encryption.".into());
        }
        if port == usual {
            why.push("Attackers look for it on its usual port first.".into());
        }
        why.push(match limit {
            Some(l) => format!("It accepts only {l}."),
            None if !reached => "It accepts every address that the firewall lets through.".into(),
            None => String::new(),
        });
        let own = name == basic::in_use(d.proto);
        let fix = if own { "This page uses it, so it has to stay on. Allow only the address of this server under IP > Services." } else { "Turn it off under Basic settings if nobody uses it. Otherwise limit its addresses or change its port under IP > Services." };
        let title = if port == usual { format!("{name} is on, on its default port {port}") } else { format!("{name} is on, on port {port}") };
        let level = match (reached, plain, port == usual) {
            (true, ..) => "bad",
            // Behind a tunnel or limited to this server, the way of this page is as it should be.
            _ if own && limit.is_some() => "note",
            (_, true, _) | (_, _, true) if limit.is_none() => "warn",
            (_, true, _) => "warn",
            _ => "note",
        };
        out.add(level, AREA, title, why.join(" ").trim().to_string(), fix, "basic");
    }
    if !quiet.is_empty() {
        out.good(AREA, format!("Turned off: {}", quiet.join(", ")));
    }
}

fn dns(out: &mut Report, wall: &Firewall, dns: &Value) {
    let open: Vec<&str> = [("udp", "UDP"), ("tcp", "TCP")].into_iter().filter(|(p, _)| wall.fate("input", p, 53, "new").open()).map(|(_, n)| n).collect();
    if open.is_empty() {
        return out.good("DNS", "DNS from the internet (UDP and TCP) is blocked");
    }
    let which = open.join(" and ");
    let fix = "Push Block DNS from the internet under Basic settings.";
    if on(dns, "allow-remote-requests") == Some(true) {
        out.add("bad", "DNS", format!("DNS over {which} is open to the internet"), "The router answers DNS questions, and no firewall rule drops those from WAN. Attackers use such routers to flood others.", fix, "basic");
    } else {
        out.add("warn", "DNS", format!("No firewall rule blocks DNS over {which} from WAN"), "The router does not answer DNS questions now, but nothing protects it once that is turned on.", fix, "basic");
    }
}

fn firewall(out: &mut Report, all: &Value, wall: &Firewall) {
    const AREA: &str = "Firewall";
    let go = "firewall";
    if wall.wan.is_empty() {
        out.add("warn", AREA, "The interface list WAN is missing or empty", "Rules for WAN match nothing, so they protect nothing.", "Put the internet interface into the list WAN: Interfaces > Interface List in WinBox.", go);
    }
    if wall.chain("input").next().is_none() {
        out.add("bad", AREA, "There are no rules for the router itself", "The chain input is empty, so everything that reaches the router is accepted.", "Accept known connections and your own networks, and drop the rest.", go);
    } else {
        // A port that nothing uses: what happens to it happens to everything without a rule of its own.
        let stray: Vec<Fate> = ["tcp", "udp"].iter().map(|p| wall.fate("input", p, 64999, "new")).collect();
        match stray.iter().find(|f| f.open()) {
            Some(Fate::Open(Some(n))) => out.add("bad", AREA, format!("Input rule {n} accepts everything from the internet"), "All ports of the router are open to strangers.", "Limit this rule to your own networks, or move the drop rule above it.", go),
            Some(_) => out.add("bad", AREA, "The input rules do not drop the rest from the internet", "What no rule takes is accepted by RouterOS.", "Add a rule at the end of the chain input that drops everything from WAN, or everything that does not come from LAN. Accept known connections before it.", go),
            None => {
                out.good(AREA, "Unknown connections from the internet to the router are dropped");
                if !wall.fate("input", "tcp", 64999, "established").open() {
                    out.add("warn", AREA, "The input rules also drop answers to the router", "No rule accepts established connections before the drop rule, so updates, DNS and time of the router can fail.",
                        "Put a rule that accepts established, related and untracked at the top of the chain input.", go);
                }
            }
        }
    }
    match wall.fate("forward", "tcp", 64999, "new") {
        Fate::Blocked(_) => out.good(AREA, "New connections from the internet into the network are dropped"),
        Fate::Open(n) => out.add("warn", AREA, n.map_or("The forward rules do not drop connections from the internet".to_string(), |n| format!("Forward rule {n} accepts connections from the internet")),
            "Address translation hides the network, but it is not a protection: a neighbour in the network of the provider may get in.", "Add a forward rule that drops new connections from WAN that are not dstnat.", go),
    }
    let broken: Vec<&str> = ["input", "forward"].into_iter().filter(|c| wall.chain(c).next().is_some() && wall.fate(c, "tcp", 64999, "invalid").open()).collect();
    if broken.is_empty() {
        out.good(AREA, "Invalid packets are dropped");
    } else {
        out.add("note", AREA, format!("Invalid packets are not dropped in: {}", broken.join(", ")), "They belong to no connection and are never useful.", "Drop the connection state invalid, right after the rule for known connections.", go);
    }
    let useless = wall.never_reached();
    if useless.is_empty() {
        out.good(AREA, "No filter rule is hidden behind another one");
    } else {
        let said = |(n, m): &(usize, usize)| format!("{n} (hidden behind {m})");
        out.add("warn", AREA, format!("Rules in the wrong order: {}", useless.iter().map(said).collect::<Vec<_>>().join(", ")),
            "The rule before them already takes all their packets, so they never do anything.", "Move them above that rule, or remove them. The numbers are those of Firewall > Filter rules.", go);
    }
    let bad: Vec<String> = list(all).enumerate().filter(|(_, r)| r["invalid"] == "true" && r["disabled"] != "true").map(|(i, _)| (i + 1).to_string()).collect();
    if !bad.is_empty() {
        out.add("warn", AREA, format!("Rules that RouterOS marks as invalid: {}", bad.join(", ")), "They name something that no longer exists, such as an interface, and do nothing.", "Correct or remove them.", go);
    }
}

fn ipv6(out: &mut Report, addresses: &Value, settings: &Value, filter: &Value) {
    // Without the ipv6 package, or with IPv6 off, there is nothing to check.
    let global = list(addresses).any(|a| a["disabled"] != "true" && text(a, "address").starts_with(['2', '3']));
    if !global || on(settings, "disable-ipv6") == Some(true) || !filter.is_array() {
        return;
    }
    let drops = |chain: &str| list(filter).any(|r| r["chain"] == chain && r["disabled"] != "true" && ["drop", "reject"].contains(&text(r, "action")));
    let open: Vec<&str> = ["input", "forward"].into_iter().filter(|c| !drops(c)).collect();
    if open.is_empty() {
        out.good("Firewall", "IPv6 has a firewall of its own");
    } else {
        out.add("bad", "Firewall", format!("IPv6 has public addresses, but no drop rule in: {}", open.join(", ")), "The rules for IPv4 do not protect IPv6. Every device with a public IPv6 address can be reached.",
            "Add rules under IPv6 > Firewall in WinBox, or turn IPv6 off.", "");
    }
}

fn version(out: &mut Report, resource: &Value, update: &Value) {
    const AREA: &str = "RouterOS";
    let now = text(resource, "version");
    if update["state"] == "available" {
        out.add("warn", AREA, format!("RouterOS {now} is old: {} is available", text(update, "latest")), "Newer versions close security holes.", "Install it under Updates and backups.", "updates");
    } else if ["current", "major"].contains(&text(update, "state")) {
        out.good(AREA, format!("RouterOS {now} is up to date in its major version"));
    } else {
        out.add("note", AREA, format!("It is not known whether RouterOS {now} is up to date"), "The last update check gave no answer.", "Press Check under Updates and backups.", "updates");
    }
    if now.starts_with("6.") {
        out.add("note", AREA, "This router runs RouterOS 6", "New functions and most work of MikroTik go into version 7.", "Plan the upgrade to version 7, if the device has enough memory. It is not done from this page.", "");
    }
    if update["firmware-available"] == true {
        out.add("note", AREA, "The firmware of the board is older than RouterOS", "", "Install the firmware under Updates and backups.", "updates");
    }
}

/// Settings through which devices in the same network find the router or log in without an IP address.
fn neighbours(out: &mut Report, part: &dyn Fn(&str) -> Res<Value>) -> Res<()> {
    const AREA: &str = "Neighbours";
    let wide = |s: &str| ["all", "static", "!dynamic", "WAN"].contains(&s);
    for (path, key, name) in [("ip/neighbor/discovery-settings", "discover-interface-list", "Neighbor discovery"), ("tool/mac-server", "allowed-interface-list", "MAC Telnet"),
        ("tool/mac-server/mac-winbox", "allowed-interface-list", "MAC WinBox")] {
        let v = part(path)?;
        match text(&v, key) {
            "" => out.skip(AREA, name),
            s if wide(s) => out.add("warn", AREA, format!("{name} also works on the internet side ({s})"),
                if path.starts_with("ip/") { "The router tells its name, model and version to the network of the provider." } else { "Others in the network of the provider can try to log in, past the IP firewall." },
                format!("Set it to the interface list LAN: {} in WinBox.", if path.starts_with("ip/") { "IP > Neighbors > Discovery Settings" } else { "Tools > MAC Server" }), ""),
            s => out.good(AREA, format!("{name} is limited to {s}")),
        }
    }
    Ok(())
}

/// Functions that are rarely needed and often misused.
fn others(out: &mut Report, part: &dyn Fn(&str) -> Res<Value>, wall: Option<&Firewall>) -> Res<()> {
    const AREA: &str = "Other functions";
    let mut quiet = Vec::new();
    for (path, name, level, why) in [
        ("ip/socks", "SOCKS proxy", "bad", "Attackers turn it on to send their traffic through a router. Few people need it."),
        ("ip/proxy", "Web proxy", "warn", "Without rules of its own, others can use the router for their traffic."),
        ("ip/upnp", "UPnP", "warn", "Every device in the network can open ports to the internet by itself."),
        ("tool/bandwidth-server", "Bandwidth test server", "note", "It is another login of the router, and a test can fill the line."),
        ("tool/romon", "RoMON", "note", "Routers can be managed through their neighbours. Use it only with a secret."),
    ] {
        match on(&part(path)?, "enabled") {
            None => {}
            Some(false) => quiet.push(name),
            Some(true) => {
                let outside = path == "tool/bandwidth-server" && wall.is_some_and(|w| w.fate("input", "tcp", 2000, "new").open());
                let go = if name == "RoMON" { "basic" } else { "" };
                out.add(if outside { "warn" } else { level }, AREA, format!("{name} is on"), why, format!("Turn it off if nobody uses it: {}.", if go.is_empty() { format!("/{} set enabled=no in a terminal of the router", path.replace('/', " ")) } else { "Basic settings".into() }), go);
            }
        }
    }
    let snmp = part("snmp")?;
    if on(&snmp, "enabled") == Some(true) {
        let all = part("snmp/community")?;
        if list(&all).any(|c| c["name"] == "public" && c["disabled"] != "true") {
            out.add("warn", AREA, "SNMP is on with the community public", "Everybody who reaches the router can read its state with this well-known name.", "Rename the community, and allow only your monitoring server under IP > SNMP in WinBox.", "");
        } else {
            out.good(AREA, "SNMP does not use the community public");
        }
    } else if snmp.is_object() {
        quiet.push("SNMP");
    }
    if !quiet.is_empty() {
        out.good(AREA, format!("Turned off: {}", quiet.join(", ")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wan() -> Value {
        json!([{"list": "WAN", "interface": "ether1"}, {"list": "LAN", "interface": "bridge"}])
    }

    fn rule(rest: Value) -> Value {
        let mut r = json!({"chain": "input", "disabled": "false", "dynamic": "false"});
        r.as_object_mut().unwrap().extend(rest.as_object().unwrap().clone());
        r
    }

    fn fate(rules: &Value, protocol: &'static str, port: u32) -> Fate {
        Firewall::new(rules, &wan()).fate("input", protocol, port, "new")
    }

    #[test]
    fn packets_follow_the_rules_in_their_order() {
        let known = rule(json!({"action": "accept", "connection-state": "established,related,untracked"}));
        let not_lan = rule(json!({"action": "drop", "in-interface-list": "!LAN"}));
        assert_eq!(fate(&json!([]), "udp", 53), Fate::Open(None));
        assert_eq!(fate(&json!([known, not_lan]), "udp", 53), Fate::Blocked(2));
        let dns = rule(json!({"action": "drop", "protocol": "udp", "dst-port": "53", "in-interface-list": "WAN"}));
        let all = rule(json!({"action": "accept"}));
        assert_eq!((fate(&json!([dns]), "udp", 53), fate(&json!([dns]), "tcp", 53), fate(&json!([dns]), "udp", 54)), (Fate::Blocked(1), Fate::Open(None), Fate::Open(None)));
        assert_eq!(fate(&json!([all, dns]), "udp", 53), Fate::Open(Some(1)), "an accept rule before it wins");
        // Only for some senders: a stranger still gets to the next rule.
        let office = rule(json!({"action": "accept", "src-address-list": "admins"}));
        assert_eq!(fate(&json!([office, not_lan]), "tcp", 8291), Fate::Blocked(2));
        let strangers = rule(json!({"action": "drop", "src-address-list": "!admins"}));
        assert_eq!(fate(&json!([strangers]), "tcp", 8291), Fate::Blocked(1));
        let ports = rule(json!({"action": "accept", "protocol": "tcp", "dst-port": "22,8000-8300"}));
        assert_eq!((fate(&json!([ports, not_lan]), "tcp", 8291), fate(&json!([ports, not_lan]), "tcp", 23)), (Fate::Open(Some(1)), Fate::Blocked(2)));
        let off = rule(json!({"action": "drop", "disabled": "true"}));
        assert_eq!(fate(&json!([off]), "tcp", 23), Fate::Open(None));
        for (r, blocked) in [(json!({"action": "drop", "in-interface": "ether1"}), true), (json!({"action": "drop", "in-interface": "ether2"}), false), (json!({"action": "drop", "in-interface": "!bridge"}), true)] {
            assert_eq!(!fate(&json!([rule(r.clone())]), "tcp", 23).open(), blocked, "{r}");
        }
        // Jumps into another chain, and back.
        let jump = rule(json!({"action": "jump", "jump-target": "outside", "in-interface-list": "WAN"}));
        let there = json!({"chain": "outside", "action": "drop", "protocol": "tcp"});
        assert_eq!((fate(&json!([jump, there]), "tcp", 23), fate(&json!([jump, there]), "udp", 53)), (Fate::Blocked(2), Fate::Open(None)));
        let circle = rule(json!({"action": "jump", "jump-target": "input"}));
        assert_eq!(fate(&json!([circle]), "tcp", 23), Fate::Open(None));
    }

    #[test]
    fn without_a_wan_list_its_rules_protect_nothing() {
        let rules = json!([rule(json!({"action": "drop", "in-interface-list": "WAN"}))]);
        assert!(Firewall::new(&rules, &json!([])).fate("input", "tcp", 23, "new").open());
    }

    #[test]
    fn hidden_rules_are_found() {
        let drop_all = rule(json!({"action": "drop"}));
        let ssh = rule(json!({"action": "accept", "protocol": "tcp", "dst-port": "22"}));
        let tcp = rule(json!({"action": "accept", "protocol": "tcp"}));
        let hidden = |rules: Value| Firewall::new(&rules, &wan()).never_reached();
        assert_eq!(hidden(json!([drop_all, ssh])), [(2, 1)]);
        assert_eq!(hidden(json!([ssh, tcp, ssh, drop_all])), [(3, 1)]);
        assert_eq!(hidden(json!([ssh, drop_all])), []);
        let some = rule(json!({"action": "accept", "limit": "10,5:packet"}));
        assert_eq!(hidden(json!([some, some])), [], "a limit takes only a part");
        let log = rule(json!({"action": "log"}));
        assert_eq!(hidden(json!([log, ssh])), [], "a log rule stops nothing");
    }
}
