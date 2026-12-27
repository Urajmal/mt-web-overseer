//! Settings file: lines like `MT_WEB_PORT=8480`. Everything has a default.
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Read when no `--config` is given and it exists.
pub const SYSTEM_FILE: &str = "/etc/mt-web.conf";

#[derive(Clone)]
pub struct Config {
    pub port: u16,
    pub listen: IpAddr,
    /// Extra names the page may be opened with.
    pub hosts: Vec<String>,
    pub cert: Option<(PathBuf, PathBuf)>,
    pub data: PathBuf,
    pub limits: Limits,
    /// Where MikroTik publishes the newest versions. Empty: never ask there.
    pub newest: String,
    /// The port of the settings file, when `port` is another one that was chosen in the page.
    pub settings_port: Option<u16>,
    pub acme: Acme,
    pub release: Release,
}

/// Where new versions of this program come from, and how they are installed. Only the automatic tests change it.
#[derive(Clone)]
pub struct Release {
    /// What GitHub says about the newest release.
    pub latest: String,
    /// Public key (Ed25519, base64) of the owner. Only packages signed with the private one are installed.
    pub key: String,
    /// Part of the Ubuntu package: systemd watches `request` and then starts `mt-web install-update` as root.
    pub helper: PathBuf,
    pub request: PathBuf,
    /// How the last installation went, written by the helper.
    pub result: PathBuf,
    /// How long the helper may take to start, and to finish.
    pub start_wait: Duration,
    pub wait: Duration,
    /// OS Update: systemd watches `os_request` and then starts `mt-web os-command` as root, which writes into `os_dir`.
    pub os_helper: PathBuf,
    pub os_request: PathBuf,
    pub os_dir: PathBuf,
}

impl Default for Release {
    fn default() -> Self {
        Release {
            latest: "https://api.github.com/repos/Urajmal/mt-web-overseer/releases/latest".into(),
            key: crate::release::KEY.into(),
            helper: "/usr/lib/systemd/system/mt-web-update.path".into(),
            request: "/var/lib/mt-web/update.ready".into(),
            result: "/var/lib/mt-web-update/result.json".into(),
            start_wait: Duration::from_secs(60),
            wait: Duration::from_secs(15 * 60),
            os_helper: "/usr/lib/systemd/system/mt-web-os.path".into(),
            os_request: "/var/lib/mt-web/os.request".into(),
            os_dir: "/var/lib/mt-web-os".into(),
        }
    }
}

/// Addresses of the services that give certificates. Only the automatic tests change them.
#[derive(Clone)]
pub struct Acme {
    pub live: String,
    pub staging: String,
    pub cloudflare: String,
}

impl Default for Acme {
    fn default() -> Self {
        Acme {
            live: "https://acme-v02.api.letsencrypt.org/directory".into(),
            staging: "https://acme-staging-v02.api.letsencrypt.org/directory".into(),
            cloudflare: "https://api.cloudflare.com/client/v4".into(),
        }
    }
}

#[derive(Clone)]
pub struct Limits {
    /// Logged out after this time without a user action.
    pub idle: Duration,
    /// Logged out after this time in any case.
    pub longest: Duration,
    /// Eight wrong passwords within this time lock an address for as long.
    pub lock: Duration,
    /// How long a router may take for a normal answer.
    pub answer: Duration,
    /// How often routers are checked while somebody looks at the page, and otherwise.
    /// A router that refused the login (password, certificate, rights) also waits `check_seldom`.
    pub check_often: Duration,
    pub check_seldom: Duration,
    /// How often a router that does not answer at all is asked again, page open or not.
    pub check_offline: Duration,
    /// How long an idle API connection is kept, so that background checks do not log in each time.
    pub api_keep: Duration,
    /// How long a backup file may take to appear on the router, and how often to look.
    pub file_wait: Duration,
    pub file_poll: Duration,
    /// The same for the download of an update, and for the restart after it.
    pub download_wait: Duration,
    pub download_poll: Duration,
    pub restart_wait: Duration,
    pub restart_poll: Duration,
    /// How old the last update check may be before the router is asked again by itself.
    pub update_check: Duration,
    /// How often the server asks GitHub for a newer version of this program.
    pub release_check: Duration,
    /// How long an automatic backup waits before it asks the routers that failed a second time.
    pub timer_retry: Duration,
    /// How long a router may take to serve a certificate after www-ssl was pointed at it.
    pub cert_probe: Duration,
    /// How long a new DNS record gets until Let's Encrypt looks for it.
    pub dns_wait: Duration,
    /// How often Let's Encrypt is asked whether it has finished.
    pub acme_poll: Duration,
    /// How long a renewal that failed waits for the next try.
    pub renew_retry: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            idle: Duration::from_secs(30 * 60),
            longest: Duration::from_secs(2 * 3600),
            lock: Duration::from_secs(5 * 60),
            answer: Duration::from_secs(20),
            check_often: Duration::from_secs(10),
            check_seldom: Duration::from_secs(5 * 60),
            check_offline: Duration::from_secs(60),
            // Longer than `check_seldom`, so one login lasts while nobody looks at the page.
            api_keep: Duration::from_secs(6 * 60),
            file_wait: Duration::from_secs(60),
            file_poll: Duration::from_secs(2),
            download_wait: Duration::from_secs(900),
            download_poll: Duration::from_secs(5),
            restart_wait: Duration::from_secs(600),
            restart_poll: Duration::from_secs(10),
            update_check: Duration::from_secs(24 * 3600),
            release_check: Duration::from_secs(3600),
            timer_retry: Duration::from_secs(10 * 60),
            cert_probe: Duration::from_secs(15),
            dns_wait: Duration::from_secs(25),
            acme_poll: Duration::from_secs(3),
            renew_retry: Duration::from_secs(12 * 3600),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            port: 8480,
            listen: IpAddr::from([0, 0, 0, 0]),
            hosts: Vec::new(),
            cert: None,
            data: "data".into(),
            limits: Limits::default(),
            newest: "https://upgrade.mikrotik.com/routeros".into(),
            settings_port: None,
            acme: Acme::default(),
            release: Release::default(),
        }
    }
}

impl Config {
    pub fn read(file: &Path) -> Result<Config, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
        Config::parse(&text).map_err(|e| format!("{}: {e}", file.display()))
    }

    pub fn parse(text: &str) -> Result<Config, String> {
        let mut c = Config::default();
        let (mut cert, mut key) = (None, None);
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (name, v) = line.split_once('=').ok_or_else(|| format!("\"{line}\" is not NAME=VALUE"))?;
            let (name, v) = (name.trim(), v.trim().trim_matches('"'));
            let wrong = |want: &str| format!("{name} must be {want}");
            let number = |top: u64| v.parse::<u64>().ok().filter(|n| (1..=top).contains(n));
            match name {
                "MT_WEB_PORT" => c.port = number(65535).ok_or_else(|| wrong("a port from 1 to 65535"))? as u16,
                "MT_WEB_LISTEN" => c.listen = v.parse().map_err(|_| wrong("an IP address of this computer, or 0.0.0.0 for all"))?,
                "MT_WEB_HOSTS" => c.hosts = v.split([',', ' ']).filter(|s| !s.is_empty()).map(str::to_lowercase).collect(),
                "MT_WEB_CERT" => cert = Some(v).filter(|v| !v.is_empty()).map(PathBuf::from),
                "MT_WEB_KEY" => key = Some(v).filter(|v| !v.is_empty()).map(PathBuf::from),
                "MT_WEB_DATA" if !v.is_empty() => c.data = v.into(),
                "MT_WEB_IDLE_MINUTES" => {
                    c.limits.idle = Duration::from_secs(60 * number(1440).ok_or_else(|| wrong("1 to 1440 minutes"))?)
                }
                "MT_WEB_MAX_HOURS" => {
                    c.limits.longest = Duration::from_secs(3600 * number(168).ok_or_else(|| wrong("1 to 168 hours"))?)
                }
                _ => return Err(format!("unknown setting {name}")),
            }
        }
        c.cert = match (cert, key) {
            (None, None) => None,
            (Some(c), Some(k)) => Some((c, k)),
            _ => return Err("MT_WEB_CERT and MT_WEB_KEY must be set together".into()),
        };
        Ok(c)
    }
}

/// This computer's name in lower case.
pub fn computer_name() -> Option<String> {
    let name = std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/proc/sys/kernel/hostname").ok())?;
    Some(name.trim().to_lowercase()).filter(|n| !n.is_empty())
}

/// The address this computer uses towards other networks. Choosing a UDP target sends nothing.
pub fn own_address() -> Option<IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip()).filter(|a| !a.is_unspecified())
}

/// The settings file with these values set. Every other line stays as it is, comments too.
pub fn with_values(file: &Path, values: &[(&str, String)]) -> Result<String, String> {
    let old = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => return Err(format!("Cannot read {}: {e}", file.display())),
    };
    let set = |line: &str| line.split_once('=').is_some_and(|(n, _)| values.iter().any(|(k, _)| *k == n.trim()));
    let mut lines: Vec<String> = old.lines().filter(|l| !set(l)).map(String::from).collect();
    lines.extend(values.iter().map(|(k, v)| format!("{k}={v}")));
    let text = lines.join("\n") + "\n";
    Config::parse(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(text)
}

/// Replaces a file through a new file next to it, keeping its owner and permissions.
/// The new file never follows a link, because it must not exist yet.
pub fn replace_file(file: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    let fail = |e: std::io::Error| format!("Cannot save {}: {e}", file.display());
    let meta = std::fs::metadata(file).map_err(fail)?;
    let tmp = PathBuf::from(format!("{}.new-{}", file.display(), crate::files::random_id('t')));
    let write = || -> std::io::Result<()> {
        let mut f = crate::files::private_options().write(true).create_new(true).open(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            std::os::unix::fs::chown(&tmp, Some(meta.uid()), Some(meta.gid()))?;
        }
        std::fs::set_permissions(&tmp, meta.permissions())?;
        std::fs::rename(&tmp, file)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        fail(e)
    })
}
