//! New versions of this program from GitHub: looking for one, fetching it, and installing it.
//!
//! The web page runs without special rights, so it cannot install anything. It saves the package and its signature in the
//! data folder and writes `update.ready`. systemd (`mt-web-update.path`) sees that and starts `mt-web install-update` as
//! root. That part trusts nothing from the data folder: it installs a package only when it was signed with the owner's
//! private key, is this program, and is newer than the installed version.
use crate::api::{fail, list, text, App, Res};
use crate::config::Release;
use crate::files::{as_owner, private_write, random_id};
use crate::log::unix_now;
use crate::update::version_key;
use crate::web::{fetch, send};
use base64::{prelude::BASE64_STANDARD, Engine};
use ring::signature::{UnparsedPublicKey, ED25519};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Public half of the release key. The private half is not in this repository; packaging/release.sh signs with it.
pub const KEY: &str = "m6wF4Y6oBDXtLSeESBHLsw1hmX3hDNgwQ3c68/RNNhc=";

const OWNER: &str = "Urajmal";
const OWNER_PAGE: &str = "https://github.com/Urajmal";
const LICENSE: &str = "MIT";
const SOURCE: &str = env!("CARGO_PKG_REPOSITORY");
/// Where the license texts are on a server with the Ubuntu package.
const LICENSE_FILES: &str = "/usr/share/doc/mt-web/copyright";
const CHANGES: &str = include_str!("../packaging/debian/changelog");
const MAX_PACKAGE: usize = 64 * 1024 * 1024;

/// What GitHub said last.
#[derive(Clone)]
struct Found {
    version: String,
    notes: String,
    page: String,
    /// Addresses of the package and its signature.
    files: Option<(String, String)>,
}

#[derive(Default)]
struct State {
    checked: Option<u64>,
    /// When GitHub was asked last, by a user or by the server itself.
    asked: Option<Instant>,
    found: Option<Found>,
    error: String,
    /// The step of the update that is running.
    step: Option<String>,
}

pub struct Updater {
    from: Release,
    state: Mutex<State>,
}

impl Updater {
    pub fn new(from: &Release) -> Updater {
        Updater { from: from.clone(), state: Mutex::default() }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    fn step(&self, text: &str) {
        self.lock().step = Some(text.into());
    }

    /// Whether the server should ask GitHub again by itself. Says so once per `age`.
    pub(crate) fn due(&self, age: Duration) -> bool {
        let mut s = self.lock();
        let due = !self.from.latest.is_empty() && s.step.is_none() && s.asked.is_none_or(|t| t.elapsed() >= age);
        if due {
            s.asked = Some(Instant::now());
        }
        due
    }

    /// The version for the red dot in the menu: newer than this one, and with a signed package.
    pub(crate) fn waiting(&self) -> Option<String> {
        self.lock().found.as_ref().filter(|f| newer(&f.version) && f.files.is_some()).map(|f| f.version.clone())
    }

    fn last_result(&self) -> Value {
        std::fs::read(&self.from.result).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
}

fn newer(version: &str) -> bool {
    version_key(version) > version_key(env!("CARGO_PKG_VERSION"))
}

/// The newest release, or `None` when nothing has been published.
fn newest(url: &str) -> Result<Option<Found>, String> {
    let r = send("GET", url, &[("X-GitHub-Api-Version", "2022-11-28")], b"")?;
    match r.status {
        200 => {}
        404 => return Ok(None),
        403 | 429 => return Err("GitHub refuses more questions from this address for now. Try again in an hour".into()),
        s => return Err(format!("GitHub answered with error {s}")),
    }
    let v = r.json();
    let version = text(&v, "tag_name").trim_start_matches('v').to_string();
    if version.is_empty() || version.len() > 20 || !version.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return Err("GitHub's answer was not understood".into());
    }
    let file = |end: &str| list(&v["assets"]).find(|a| text(a, "name") == format!("mt-web_{version}-1_amd64.deb{end}")).map(|a| text(a, "browser_download_url").to_string());
    let page = Some(text(&v, "html_url")).filter(|p| p.starts_with("https://github.com/")).unwrap_or("").to_string();
    Ok(Some(Found { files: file("").zip(file(".sig")), notes: text(&v, "body").chars().take(5000).collect(), page, version }))
}

/// Whether `package` was signed by the owner of this program.
pub fn signed(key: &str, package: &[u8], signature: &[u8]) -> bool {
    BASE64_STANDARD.decode(key).is_ok_and(|k| UnparsedPublicKey::new(&ED25519, k).verify(package, signature).is_ok())
}

/// The package and the signature, next to the file that asks for the installation.
fn places(request: &Path) -> (PathBuf, PathBuf) {
    (request.with_file_name("update.deb"), request.with_file_name("update.sig"))
}

impl App {
    /// About this program. Only the group full sees what concerns updates.
    pub(crate) fn about(&self, full: bool) -> Value {
        let mut v = json!({
            "name": "MikroTik Web Overseer", "version": env!("CARGO_PKG_VERSION"), "built": option_env!("MT_WEB_BUILT"),
            "system": format!("{} {}", std::env::consts::OS, std::env::consts::ARCH), "owner": OWNER, "owner-page": OWNER_PAGE,
            "license": LICENSE, "license-page": format!("{SOURCE}/blob/main/LICENSE"), "license-files": LICENSE_FILES, "source": SOURCE,
            "manual": format!("{SOURCE}/releases/tag/v{}", env!("CARGO_PKG_VERSION")), "changes": changes(),
        });
        if full {
            let s = self.updater.lock();
            let found = s.found.as_ref().map(|f| json!({"version": f.version, "notes": f.notes, "page": f.page, "newer": newer(&f.version), "complete": f.files.is_some()}));
            v["update"] = json!({"checked": s.checked, "found": found, "error": s.error, "step": s.step,
                "why-not": self.why_not_installable(), "last": self.updater.last_result()});
        }
        v
    }

    /// Why the button cannot install an update here.
    fn why_not_installable(&self) -> Option<&'static str> {
        if self.demo {
            Some("The demo cannot be updated")
        } else if !self.updater.from.helper.exists() {
            Some("Updates from this page need the Ubuntu package. This copy was installed in another way, so update it the same way")
        } else {
            None
        }
    }

    pub(crate) fn look_for_update(&self) -> Res<Value> {
        if self.demo {
            return fail(409, "input", "The demo does not look for updates");
        }
        let answer = newest(&self.updater.from.latest);
        let mut s = self.updater.lock();
        s.checked = Some(unix_now());
        s.asked = Some(Instant::now());
        s.error.clear();
        match answer {
            Ok(f) => s.found = f,
            Err(e) => s.error = e,
        }
        drop(s);
        Ok(self.about(true))
    }

    /// Fetches the version that the user saw, and hands it to the helper. Goes on in the background.
    pub(crate) fn update_program(self: &Arc<App>, version: &str) -> Res<Value> {
        if let Some(why) = self.why_not_installable() {
            return fail(409, "input", why);
        }
        if self.queue.view()["active"] == true {
            return fail(409, "busy", "Routers are being updated right now. Wait until that is finished");
        }
        let mut s = self.updater.lock();
        if s.step.is_some() {
            return fail(409, "busy", "An update is already running");
        }
        let Some(found) = s.found.clone().filter(|f| f.version == version && newer(version)) else {
            return fail(409, "input", "This version is not the newest one any more. Check for updates again");
        };
        let Some(files) = found.files else { return fail(409, "input", "This release has no signed Ubuntu package") };
        s.error.clear();
        s.step = Some("Downloading".into());
        drop(s);
        let notes = format!("from {} to {version}", env!("CARGO_PKG_VERSION"));
        self.log.add(json!({"action": "webpage update started", "notes": [notes], "result": "ok"}));
        let app = self.clone();
        let version = version.to_string();
        let user = crate::log::user();
        std::thread::spawn(move || {
            let _acting = crate::log::acting(user);
            let done = app.hand_over(&files);
            if let Err(e) = &done {
                app.log.add(json!({"action": "webpage update", "notes": [format!("to {version}")], "result": e}));
            }
            let mut s = app.updater.lock();
            s.step = None;
            s.error = done.err().unwrap_or_default();
        });
        Ok(self.about(true))
    }

    /// When everything goes well, the helper restarts this program before this returns.
    fn hand_over(&self, (package, signature): &(String, String)) -> Result<(), String> {
        let from = &self.updater.from;
        let package = fetch(package, MAX_PACKAGE).map_err(|e| format!("The download failed: {e}. Nothing was changed"))?;
        let signature = fetch(signature, 1024).map_err(|e| format!("The download failed: {e}. Nothing was changed"))?;
        if !signed(&from.key, &package, &signature) {
            return Err("The package is not signed with the key of this program's owner, so it was not installed".into());
        }
        let (deb, sig) = places(&from.request);
        private_write(&deb, &package)?;
        private_write(&sig, &signature)?;
        let id = random_id('u');
        private_write(&from.request, id.as_bytes())?;
        self.updater.step("Installing. The page restarts, then log in again");
        let started = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let r = self.updater.last_result();
            let mine = r["id"] == id;
            match text(&r, "state") {
                "ok" if mine => return Ok(()),
                "failed" if mine => return Err(text(&r, "text").into()),
                _ if !mine && started.elapsed() > from.start_wait => {
                    let _ = std::fs::remove_file(&from.request);
                    return Err("The installation did not start. On the server, look at: systemctl status mt-web-update.path".into());
                }
                _ if started.elapsed() > from.wait => return Err("The installation takes too long. On the server, look at: journalctl -u mt-web-update".into()),
                _ => {}
            }
        }
    }
}

/// The newest entries of the changelog, as version and lines.
fn changes() -> Value {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in CHANGES.lines() {
        if let Some((_, rest)) = line.split_once("mt-web (").filter(|(before, _)| before.is_empty()) {
            out.push((rest.split(['-', ')']).next().unwrap_or("").into(), Vec::new()));
        } else if let (Some(text), Some((_, lines))) = (line.strip_prefix("  * "), out.last_mut()) {
            lines.push(text.into());
        } else if let (Some(text), Some(last)) = (line.strip_prefix("    "), out.last_mut().and_then(|(_, l)| l.last_mut())) {
            *last += &format!(" {text}");
        }
    }
    out.into_iter().take(10).map(|(version, lines)| json!({"version": version, "lines": lines})).collect()
}

// ---- the helper, as root ----

/// `mt-web install-update`. Says in `result` how it went, where the page can read it.
pub fn install(from: &Release) -> Result<(), String> {
    let data = from.request.parent().ok_or("No data folder")?;
    let (deb, sig) = places(&from.request);
    // With the rights of the service user, because that user could have put links there.
    let read = as_owner(data, || {
        let read = |file: &Path, max: usize| -> Result<Vec<u8>, String> {
            let wrong = |e: String| format!("Cannot read {}: {e}", file.display());
            let mut out = Vec::new();
            std::fs::File::open(file).and_then(|f| f.take(max as u64 + 1).read_to_end(&mut out)).map_err(|e| wrong(e.to_string()))?;
            if out.len() > max { Err(wrong("it is too large".into())) } else { Ok(out) }
        };
        if !from.request.exists() {
            return Ok(None);
        }
        let all = read(&from.request, 64).and_then(|id| Ok((id, read(&deb, MAX_PACKAGE)?, read(&sig, 1024)?)));
        for f in [&from.request, &deb, &sig] {
            let _ = std::fs::remove_file(f);
        }
        all.map(Some)
    })?;
    // systemd also calls this when the request was taken away.
    let Some((id, package, signature)) = read else {
        println!("No update was requested.");
        return Ok(());
    };
    let id: String = String::from_utf8_lossy(&id).chars().filter(char::is_ascii_alphanumeric).collect();
    let say = |state: &str, text: &str| {
        // This folder belongs to root, so nobody else can put a link there. The page may read the file.
        let tmp = from.result.with_extension("new");
        let v = json!({"id": id, "state": state, "text": text, "time": unix_now()});
        std::fs::write(&tmp, v.to_string()).and_then(|_| std::fs::rename(&tmp, &from.result)).map_err(|e| format!("Cannot write {}: {e}", from.result.display()))
    };
    say("running", "")?;
    let done = put_in_place(from, &package, &signature);
    match &done {
        Ok(version) => say("ok", &format!("Version {version} was installed"))?,
        Err(e) => say("failed", e)?,
    }
    done.map(|v| println!("Version {v} was installed."))
}

/// Starts a program with stdin from /dev/null and its two outputs into `out` and `err`, and waits for it.
/// Returns the wait status. Not with `std::process::Command`: with Rust 1.85 that needs glibc 2.39, and
/// Ubuntu 22.04 has 2.35, so the whole web page would not start there.
#[cfg(unix)]
pub(crate) fn spawn(program: &str, args: &[&str], out: &std::fs::File, err: &std::fs::File, env: &[&str]) -> Result<i32, String> {
    use std::ffi::{c_char, CString};
    use std::io::Error;
    use std::os::fd::AsRawFd;
    let wrong = |e: Error| format!("{program}: {e}");
    let words: Vec<CString> = [program].iter().chain(args).map(|a| CString::new(*a)).collect::<Result<_, _>>().map_err(|_| format!("{program}: bad argument"))?;
    let set: Vec<&str> = ["DEBIAN_FRONTEND=noninteractive", "LC_ALL=C.UTF-8"].into_iter().chain(env.iter().copied()).collect();
    let vars = std::env::vars_os().filter(|(k, _)| !set.iter().any(|s| s.split('=').next() == k.to_str())).filter_map(|(k, v)| {
        use std::os::unix::ffi::OsStrExt;
        CString::new([k.as_bytes(), b"=", v.as_bytes()].concat()).ok()
    });
    let vars: Vec<CString> = vars.chain(set.iter().filter_map(|s| CString::new(*s).ok())).collect();
    let pointers = |l: &[CString]| -> Vec<*mut c_char> { l.iter().map(|s| s.as_ptr().cast_mut()).chain([std::ptr::null_mut()]).collect() };
    let (argv, envp) = (pointers(&words), pointers(&vars));
    let mut status = 0;
    // SAFETY: `words`, `vars`, `out` and `err` live until the child has ended, and both lists end with a null pointer.
    unsafe {
        let mut files = std::mem::zeroed();
        libc::posix_spawn_file_actions_init(&mut files);
        libc::posix_spawn_file_actions_addopen(&mut files, 0, c"/dev/null".as_ptr(), libc::O_RDONLY, 0);
        libc::posix_spawn_file_actions_adddup2(&mut files, out.as_raw_fd(), 1);
        libc::posix_spawn_file_actions_adddup2(&mut files, err.as_raw_fd(), 2);
        let mut pid = 0;
        let failed = libc::posix_spawnp(&mut pid, words[0].as_ptr(), &files, std::ptr::null(), argv.as_ptr(), envp.as_ptr());
        libc::posix_spawn_file_actions_destroy(&mut files);
        if failed != 0 {
            return Err(wrong(Error::from_raw_os_error(failed)));
        }
        while libc::waitpid(pid, &mut status, 0) == -1 {
            let e = Error::last_os_error();
            if e.kind() != std::io::ErrorKind::Interrupted {
                return Err(wrong(e));
            }
        }
    }
    Ok(status)
}

/// Runs a program and returns what it printed.
#[cfg(unix)]
fn run(program: &str, args: &[&str]) -> Result<String, String> {
    use std::io::{Error, Seek};
    use std::os::fd::FromRawFd;
    let wrong = |e: Error| format!("{program}: {e}");
    // Both outputs go to files in memory, so a program that stays in the background cannot hold this one up.
    let memory = || -> Result<std::fs::File, String> {
        // SAFETY: a new descriptor that nothing else owns.
        unsafe {
            match libc::memfd_create(c"output".as_ptr(), libc::MFD_CLOEXEC) {
                -1 => Err(wrong(Error::last_os_error())),
                fd => Ok(std::fs::File::from_raw_fd(fd)),
            }
        }
    };
    let (mut out, mut err) = (memory()?, memory()?);
    let status = spawn(program, args, &out, &err, &[])?;
    let read = |f: &mut std::fs::File| {
        let mut raw = Vec::new();
        let _ = f.rewind().and_then(|_| f.read_to_end(&mut raw));
        String::from_utf8_lossy(&raw).trim().to_string()
    };
    let (said, complaint) = (read(&mut out), read(&mut err));
    if libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0 {
        return Ok(said);
    }
    // The whole text goes to the journal, the end of it to the page.
    println!("{said}\n{complaint}");
    let lines: Vec<&str> = complaint.lines().filter(|l| !l.trim().is_empty()).collect();
    Err(lines[lines.len().saturating_sub(4)..].join(" "))
}

#[cfg(not(unix))]
fn run(program: &str, _: &[&str]) -> Result<String, String> {
    Err(format!("{program} exists only on Ubuntu"))
}

fn put_in_place(from: &Release, package: &[u8], signature: &[u8]) -> Result<String, String> {
    if !signed(&from.key, package, signature) {
        return Err("The package is not signed with the key of this program's owner, so it was not installed".into());
    }
    let file = from.result.with_file_name("mt-web.deb");
    std::fs::write(&file, package).map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
    let path = file.to_str().ok_or("Bad path")?;
    let work = || {
        let field = |name: &str| run("dpkg-deb", &["--field", path, name]);
        if field("Package")? != "mt-web" {
            return Err("This is a package of another program, so it was not installed".to_string());
        }
        let version = field("Version")?;
        let now = run("dpkg-query", &["-W", "-f=${Version}", "mt-web"])?;
        // An old package also has a good signature. Going back to a version with a known mistake must not be possible from the page.
        if run("dpkg", &["--compare-versions", &version, "gt", &now]).is_err() {
            return Err(format!("Version {version} is not newer than the installed {now}, so it was not installed"));
        }
        println!("{}", run("apt-get", &["install", "-y", "-o", "DPkg::Lock::Timeout=120", path]).map_err(|e| format!("The installation failed: {e}"))?);
        if run("systemctl", &["is-active", "--quiet", "mt-web.service"]).is_err() {
            return Err(format!("Version {version} was installed, but it does not start. On the server, look at: journalctl -u mt-web"));
        }
        Ok(version)
    };
    let done = work();
    let _ = std::fs::remove_file(&file);
    done
}
