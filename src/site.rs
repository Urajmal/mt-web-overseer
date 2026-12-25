//! The certificate and port that were chosen in the web page itself: none, an uploaded certificate, or Let's Encrypt.
//! It is used for one DNS name. The IP address and every other name keep the certificate from before, so a mistake here
//! never locks anybody out. Everything is saved in `site.json` and `tls/site.pem` in the data folder.
use crate::acme::{issue, Check, Order};
use crate::api::{fail, text, App, Res};
use crate::config::Config;
use crate::files::{private_dir, private_write};
use crate::log::unix_now;
use crate::routercert::blocks;
use crate::tls::{about, check_pair, covers, About};
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
use rustls::ServerConfig;
use serde_json::{json, Value};
use std::net::{IpAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

/// Binds the encrypted token to its place.
const TOKEN: &str = "cloudflare-token";

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// The self-signed certificate, or the one in the settings file.
    Plain,
    Upload,
    Acme,
}

impl Mode {
    fn name(self) -> &'static str {
        ["plain", "upload", "letsencrypt"][self as usize]
    }
    fn parse(s: &str) -> Option<Mode> {
        [Mode::Plain, Mode::Upload, Mode::Acme].into_iter().find(|m| m.name() == s)
    }
}

/// What is saved in `site.json`.
#[derive(Clone)]
struct Saved {
    mode: Mode,
    domain: String,
    /// Port of the page, and the port that the settings file had then. A later change in the file wins.
    port: Option<(u16, u16)>,
    /// Port on this server for the HTTP check.
    http_port: u16,
    dns: bool,
    staging: bool,
    /// Cloudflare API token, encrypted.
    token: String,
    /// What `tls/site.pem` is: mode, name, and whether it came from the test system.
    have: Option<(Mode, String, bool)>,
    /// When a certificate was last ordered, and what went wrong.
    tried: u64,
    error: String,
}

impl Saved {
    fn read(dir: &Path) -> Saved {
        let v: Value = std::fs::read(dir.join("site.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let port = |key: &str| v[key].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0);
        let have = &v["have"];
        Saved {
            mode: Mode::parse(text(&v, "mode")).unwrap_or(Mode::Plain),
            domain: text(&v, "domain").into(),
            port: port("port").zip(port("settings-port")),
            http_port: port("http-port").unwrap_or(80),
            dns: v["dns"] == true,
            staging: v["staging"] == true,
            token: text(&v, "token").into(),
            have: Mode::parse(text(have, "mode")).map(|m| (m, text(have, "domain").into(), have["staging"] == true)),
            tried: v["tried"].as_u64().unwrap_or(0),
            error: text(&v, "error").into(),
        }
    }

    fn write(&self, dir: &Path) -> Result<(), String> {
        let have = self.have.as_ref().map(|(m, d, s)| json!({"mode": m.name(), "domain": d, "staging": s}));
        let v = json!({"mode": self.mode.name(), "domain": self.domain, "port": self.port.map(|p| p.0), "settings-port": self.port.map(|p| p.1),
            "http-port": self.http_port, "dns": self.dns, "staging": self.staging, "token": self.token, "have": have, "tried": self.tried, "error": self.error});
        private_write(&dir.join("site.json"), serde_json::to_string_pretty(&v).unwrap().as_bytes())
    }

    /// The certificate in use is the one that was asked for.
    fn complete(&self) -> bool {
        self.mode == Mode::Plain
            || self.have.as_ref().is_some_and(|(m, d, s)| *m == self.mode && *d == self.domain && (*m == Mode::Upload || *s == self.staging))
    }
}

struct Served {
    domain: String,
    tls: Arc<ServerConfig>,
    about: About,
}

struct Inner {
    saved: Saved,
    served: Option<Served>,
    /// Ports on which the page answers now. The last one is the chosen one.
    ports: Vec<u16>,
    /// The step of the order that is running.
    step: Option<String>,
}

pub struct Site {
    dir: PathBuf,
    listen: IpAddr,
    settings_port: u16,
    inner: Mutex<Inner>,
    /// The other certificate, for the IP address and all other names.
    base: OnceLock<Arc<ServerConfig>>,
}

/// The port to start with: the one chosen in the page, unless the settings file was changed after that.
pub fn start_port(config: &Config) -> u16 {
    Saved::read(&config.data).port.filter(|(_, then)| *then == config.port).map_or(config.port, |(p, _)| p)
}

/// `mt-web use-cert` means the certificate from the terminal, also for the name that was set in the page.
pub fn forget(data: &Path) -> Result<bool, String> {
    let mut s = Saved::read(data);
    if s.mode == Mode::Plain {
        return Ok(false);
    }
    s.mode = Mode::Plain;
    s.token.clear();
    s.write(data).map(|_| true)
}

fn pem_file(dir: &Path) -> PathBuf {
    dir.join("tls").join("site.pem")
}

/// Reads a certificate chain and its key, and checks that they belong together and cover the name.
fn load(pem: &str, domain: &str) -> Result<(Arc<ServerConfig>, About), String> {
    let chain: Vec<CertificateDer> =
        CertificateDer::pem_slice_iter(pem.as_bytes()).collect::<Result<_, _>>().map_err(|e| format!("The certificate cannot be read: {e}"))?;
    let first = chain.first().ok_or("There is no PEM certificate (-----BEGIN CERTIFICATE-----)")?;
    let about = about(first).ok_or("The certificate cannot be read")?;
    if !covers(first, domain) {
        return Err(format!("The certificate is not for the name {domain}"));
    }
    let key = PrivateKeyDer::from_pem_slice(pem.as_bytes())
        .map_err(|_| "There is no readable private key. An encrypted key must be decrypted first".to_string())?;
    let tls = check_pair(chain, key).map_err(|e| format!("The certificate and the key do not belong together ({e})"))?;
    Ok((tls, about))
}

fn in_time(a: &About) -> Result<(), String> {
    let now = unix_now();
    if now > a.until {
        return Err("The certificate has expired".into());
    }
    // An hour of tolerance for clocks.
    if now + 3600 < a.from {
        return Err("The certificate is not valid yet. Is the clock of this server right?".into());
    }
    Ok(())
}

/// A full DNS name such as routers.example.com, in lower case.
fn domain_name(s: &str) -> Res<String> {
    let s = s.trim().trim_end_matches('.').to_lowercase();
    let part = |p: &str| {
        !p.is_empty() && p.len() <= 63 && !p.starts_with('-') && !p.ends_with('-') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    let number = s.rsplit('.').next().is_some_and(|t| t.bytes().all(|b| b.is_ascii_digit()));
    if s.len() > 253 || !s.contains('.') || !s.split('.').all(part) || number {
        return fail(400, "input", "Enter a full DNS name such as routers.example.com, without https:// and without a port");
    }
    Ok(s)
}

/// After two thirds of its time, as Let's Encrypt recommends. This also fits certificates with a shorter life.
fn renew_at(a: &About) -> u64 {
    a.until - a.until.saturating_sub(a.from) / 3
}

impl Site {
    /// `config.port` is the port that the page really uses, `settings_port` the one of the settings file.
    pub fn open(config: &Config) -> Site {
        let mut saved = Saved::read(&config.data);
        let mut served = None;
        if let Some((_, domain, _)) = saved.have.clone().filter(|_| saved.mode != Mode::Plain) {
            match std::fs::read_to_string(pem_file(&config.data)).map_err(|e| e.to_string()).and_then(|p| load(&p, &domain)) {
                Ok((tls, about)) => served = Some(Served { domain, tls, about }),
                Err(e) => {
                    eprintln!("The certificate chosen in the web page cannot be used: {e}");
                    saved.have = None;
                }
            }
        }
        Site {
            dir: config.data.clone(),
            listen: config.listen,
            settings_port: config.settings_port.unwrap_or(config.port),
            inner: Mutex::new(Inner { saved, served, ports: vec![config.port], step: None }),
            base: OnceLock::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap()
    }

    /// The certificate for the name that a browser asks for.
    pub fn tls_for(&self, name: Option<&str>, other: Arc<ServerConfig>) -> Arc<ServerConfig> {
        match (&self.lock().served, name) {
            (Some(c), Some(n)) if n.eq_ignore_ascii_case(&c.domain) => c.tls.clone(),
            _ => other,
        }
    }

    pub fn remember(&self, base: &Arc<ServerConfig>) {
        let _ = self.base.set(base.clone());
    }

    pub fn has_port(&self, port: u16) -> bool {
        self.lock().ports.contains(&port)
    }

    /// The port on which the page answers now.
    pub fn port(&self) -> u16 {
        *self.lock().ports.last().expect("one port")
    }

    /// The name of the page that has a certificate of its own.
    pub fn public_name(&self) -> Option<String> {
        self.lock().served.as_ref().map(|c| c.domain.clone()).filter(|d| !d.is_empty())
    }

    /// The chosen name is fine with any port, because a router may forward another port to this one.
    pub fn has_name(&self, name: &str) -> bool {
        let s = self.lock();
        (s.saved.mode != Mode::Plain && s.saved.domain.eq_ignore_ascii_case(name)) || s.served.as_ref().is_some_and(|c| c.domain.eq_ignore_ascii_case(name))
    }

    /// Something to tell on every page, or nothing.
    pub fn warning(&self) -> Option<String> {
        let s = self.lock();
        let c = s.served.as_ref()?;
        let (left, life) = (c.about.until.saturating_sub(unix_now()), c.about.until.saturating_sub(c.about.from));
        // Let's Encrypt is renewed when a third is left, so this comes only after failed tries.
        let early = if s.saved.mode == Mode::Acme { life / 4 } else { (life / 4).min(14 * 86400) };
        if left == 0 {
            Some(format!("The certificate of {} has expired", c.domain))
        } else if left < early {
            Some(format!("The certificate of {} expires in {} days", c.domain, left / 86400))
        } else {
            None
        }
    }

    fn view(&self) -> Value {
        let s = self.lock();
        let v = &s.saved;
        let cert = s.served.as_ref().map(|c| {
            json!({"domain": c.domain, "issuer": c.about.issuer, "until": c.about.until, "fingerprint": c.about.fingerprint,
                "staging": v.have.as_ref().is_some_and(|h| h.2), "renew": (v.mode == Mode::Acme).then(|| renew_at(&c.about))})
        });
        json!({"mode": v.mode.name(), "domain": v.domain, "port": s.ports.last(), "ports": s.ports, "http_port": v.http_port,
            "check": if v.dns { "dns" } else { "http" }, "staging": v.staging, "token": !v.token.is_empty(), "cert": cert,
            "step": s.step, "error": v.error, "complete": v.complete()})
    }
}

impl App {
    pub(crate) fn site_view(&self) -> Value {
        self.site.view()
    }

    /// Saves the form. With Let's Encrypt, the certificate is then ordered in the background.
    pub(crate) fn save_site(self: &Arc<App>, b: &Value) -> Res<Value> {
        if self.demo {
            return fail(409, "input", "The demo cannot change its certificate or port");
        }
        let Some(mode) = Mode::parse(text(b, "mode")) else { return fail(400, "input", "Choose a certificate") };
        let port = |key: &str, what: &str| match b[key].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0) {
            Some(p) => Ok(p),
            None => fail(400, "input", format!("{what} must be a number from 1 to 65535")),
        };
        let web_port = port("port", "The HTTPS port")?;
        let dir = &self.site.dir;

        // Held until everything is saved, so that two people cannot save at the same moment.
        let mut s = self.site.lock();
        if s.step.is_some() {
            return fail(409, "busy", "A certificate is being ordered right now. Wait until it has finished");
        }
        let mut new = s.saved.clone();
        new.mode = mode;
        if mode != Mode::Plain {
            new.domain = domain_name(text(b, "domain"))?;
        }
        let (cert, key) = (text(b, "cert"), text(b, "key"));
        let mut upload = None;
        // Without new files, an uploaded certificate stays, for example when only the port changes.
        if mode == Mode::Upload && !(cert.is_empty() && key.is_empty() && new.complete()) {
            // Only the PEM blocks are kept, so nothing else from the files is saved.
            let pem: String = blocks(cert).iter().chain(&blocks(key)).map(|p| p.text.as_str()).collect();
            let checked = load(&pem, &new.domain).and_then(|x| in_time(&x.1).map(|_| x));
            let (tls, about) = checked.or_else(|e| fail(400, "input", format!("{e}. Nothing was changed")))?;
            upload = Some((pem, tls, about));
        }
        if mode == Mode::Acme {
            new.dns = match text(b, "check") {
                "http" => false,
                "dns" => true,
                _ => return fail(400, "input", "Choose the HTTP check or the DNS check"),
            };
            new.staging = b["staging"] == true;
            if new.dns {
                let token = text(b, "token").trim();
                if token.len() > 200 || !token.bytes().all(|c| c.is_ascii_graphic()) {
                    return fail(400, "input", "The API token has characters that do not belong in it");
                }
                if !token.is_empty() {
                    new.token = self.store().seal(TOKEN, token);
                }
                if new.token.is_empty() {
                    return fail(400, "input", "Enter the Cloudflare API token");
                }
            } else {
                new.http_port = port("http_port", "The port for the check")?;
                if new.http_port == web_port || s.ports.contains(&new.http_port) {
                    return fail(400, "input", "The check needs another port than the page");
                }
            }
            if b["terms"] != true {
                return fail(400, "input", "Let's Encrypt needs your consent to its terms. Tick the box");
            }
        }
        if mode != Mode::Acme || !new.dns {
            // Not needed any more, so it is not kept.
            new.token.clear();
        }
        new.error.clear();

        let mut notes = vec![match mode {
            Mode::Plain => "certificate: the server's own".to_string(),
            Mode::Upload => format!("certificate: uploaded, for {}", new.domain),
            Mode::Acme => {
                let check = if new.dns { "DNS" } else { "HTTP" };
                format!("certificate: Let's Encrypt, for {}, {check} check{}", new.domain, if new.staging { ", test system" } else { "" })
            }
        }];
        // The new port is opened before anything is saved. The old one stays open until the next restart.
        let mut listener = None;
        if s.ports.last() != Some(&web_port) {
            if !s.ports.contains(&web_port) {
                let open = TcpListener::bind((self.site.listen, web_port));
                listener = Some(open.or_else(|e| fail(400, "input", format!("Port {web_port} cannot be used: {e}. Nothing was changed")))?);
            }
            notes.push(format!("HTTPS port: {web_port}"));
            new.port = Some((web_port, self.site.settings_port));
        }

        let local = |e: String| (500, json!({"kind": "local", "error": e}));
        if let Some((pem, ..)) = &upload {
            private_dir(&dir.join("tls")).and_then(|_| private_write(&pem_file(dir), pem.as_bytes())).map_err(local)?;
            new.have = Some((Mode::Upload, new.domain.clone(), false));
        }
        if mode == Mode::Plain {
            new.have = None;
        }
        new.write(dir).map_err(local)?;
        if mode == Mode::Plain {
            s.served = None;
            let _ = std::fs::remove_file(pem_file(dir));
        }
        if let Some((_, tls, about)) = upload {
            s.served = Some(Served { domain: new.domain.clone(), tls, about });
        }
        s.ports.retain(|p| *p != web_port);
        s.ports.push(web_port);
        let order = !new.complete();
        s.saved = new;
        drop(s);
        if let (Some(l), Some(base)) = (listener, self.site.base.get().cloned()) {
            let app = self.clone();
            std::thread::spawn(move || crate::server::run(app, l, base));
        }
        self.log.add(json!({"action": "webpage certificate or port changed", "notes": notes, "result": "ok"}));
        if order {
            self.order_cert()?;
        }
        Ok(self.site.view())
    }

    /// Orders a certificate again now, for example after the router or the DNS was corrected.
    pub(crate) fn order_again(self: &Arc<App>) -> Res<Value> {
        if self.site.lock().saved.mode != Mode::Acme {
            return fail(400, "input", "Let's Encrypt is not switched on");
        }
        self.order_cert()?;
        Ok(self.site.view())
    }

    fn order_cert(self: &Arc<App>) -> Res<()> {
        let mut s = self.site.lock();
        if s.step.is_some() {
            return fail(409, "busy", "A certificate is being ordered right now. Wait until it has finished");
        }
        s.saved.tried = unix_now();
        s.saved.error.clear();
        // Saved first, so that a program that keeps restarting does not order again and again.
        s.saved.write(&self.site.dir).or_else(|e| fail(500, "local", e))?;
        s.step = Some("Starting".into());
        let want = s.saved.clone();
        drop(s);
        let app = self.clone();
        // Nobody, when the program renews the certificate by itself.
        let user = crate::log::user();
        std::thread::spawn(move || {
            let _acting = crate::log::acting(user);
            let work = std::panic::AssertUnwindSafe(|| app.fetch_cert(&want));
            let done = std::panic::catch_unwind(work).unwrap_or_else(|_| Err("The program made a mistake. journalctl -u mt-web shows more".into()));
            let note = format!("for {}{}", want.domain, if want.staging { ", test system" } else { "" });
            let result = done.as_ref().err().cloned().unwrap_or_else(|| "ok".into());
            app.log.add(json!({"action": "Let's Encrypt certificate", "notes": [note], "result": result}));
            let mut s = app.site.lock();
            s.step = None;
            if let Err(e) = done {
                s.saved.error = e;
                let _ = s.saved.write(&app.site.dir);
            }
        });
        Ok(())
    }

    fn fetch_cert(&self, want: &Saved) -> Result<(), String> {
        let site = &self.site;
        let check = if want.dns {
            let token = self.store().unseal(TOKEN, &want.token).ok_or("The saved Cloudflare token cannot be read. Enter it again")?;
            Check::Cloudflare { base: self.acme.cloudflare.clone(), token, wait: self.limits.dns_wait }
        } else {
            Check::Http { listen: site.listen, port: want.http_port }
        };
        let (directory, account) = if want.staging { (&self.acme.staging, "acme-test.key") } else { (&self.acme.live, "acme.key") };
        let folder = site.dir.join("tls");
        private_dir(&folder)?;
        let order = Order { directory, account: &folder.join(account), domain: &want.domain, check, poll: self.limits.acme_poll };
        let (chain, key) = issue(&order, &|step| site.lock().step = Some(step.into()))?;
        // The new certificate is checked like an uploaded one. The old one stays in use when anything is wrong.
        let pem = format!("{}\n{key}", chain.trim_end());
        let (tls, about) = load(&pem, &want.domain)?;
        in_time(&about)?;
        let mut s = site.lock();
        private_write(&pem_file(&site.dir), pem.as_bytes())?;
        s.saved.have = Some((Mode::Acme, want.domain.clone(), want.staging));
        s.served = Some(Served { domain: want.domain.clone(), tls, about });
        s.saved.write(&site.dir)
    }

    /// Called again and again. Renews when it is time, and after a failure not before `renew_retry`.
    pub(crate) fn renew_cert(self: &Arc<App>) {
        let due = {
            let s = self.site.lock();
            let now = unix_now();
            s.saved.mode == Mode::Acme
                && s.step.is_none()
                && s.served.as_ref().is_some_and(|c| now >= renew_at(&c.about))
                && now.saturating_sub(s.saved.tried) >= self.limits.renew_retry.as_secs()
        };
        if due {
            let _ = self.order_cert();
        }
    }
}
