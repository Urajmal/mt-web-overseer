//! OS Update: apt, a new Ubuntu release, restart and shutdown of the server, from the page.
//!
//! The webpage runs without special rights. It writes the name of one command into `os_request`. systemd sees that
//! (mt-web-os.path) and starts `mt-web os-command` as root. That reads the name, and runs only the fixed command
//! of this list for it. What the command prints goes into `os_dir`, where the page reads it.
use crate::api::{fail, text, App, Res};
use crate::config::Release;
use crate::files::{as_owner, private_write};
use crate::log::unix_now;
use serde_json::{json, Value};
use std::io::Read;
use std::path::Path;
use std::sync::Mutex;

pub struct Command {
    pub key: &'static str,
    pub title: &'static str,
    /// Shown on the page, as it would be typed.
    pub shown: &'static str,
    pub program: &'static str,
    pub args: &'static [&'static str],
    /// Asks for the name of the server first.
    pub confirm: bool,
    /// Installs or removes something, or stops the server: not while routers are updated.
    pub heavy: bool,
}

const KEEP_CONFIG: [&str; 4] = ["-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold"];

pub const COMMANDS: [Command; 10] = [
    Command { key: "update", title: "Look for new packages", shown: "sudo apt update", program: "apt-get", args: &["update"], confirm: false, heavy: false },
    Command { key: "upgradable", title: "List packages that can be updated", shown: "apt list --upgradable", program: "apt", args: &["list", "--upgradable"], confirm: false, heavy: false },
    Command { key: "upgrade", title: "Install updates", shown: "sudo apt upgrade", program: "apt-get",
        args: &[KEEP_CONFIG[0], KEEP_CONFIG[1], KEEP_CONFIG[2], KEEP_CONFIG[3], "-y", "upgrade"], confirm: false, heavy: true },
    Command { key: "full-upgrade", title: "Install all updates, also ones that add or remove packages", shown: "sudo apt full-upgrade", program: "apt-get",
        args: &[KEEP_CONFIG[0], KEEP_CONFIG[1], KEEP_CONFIG[2], KEEP_CONFIG[3], "-y", "dist-upgrade"], confirm: false, heavy: true },
    Command { key: "autoremove", title: "Remove packages that are no longer needed", shown: "sudo apt autoremove", program: "apt-get", args: &["-y", "autoremove"], confirm: false, heavy: true },
    Command { key: "clean", title: "Delete downloaded package files", shown: "sudo apt clean", program: "apt-get", args: &["clean"], confirm: false, heavy: false },
    Command { key: "release-check", title: "Look for a new Ubuntu release", shown: "do-release-upgrade -c", program: "do-release-upgrade", args: &["-c"], confirm: false, heavy: false },
    Command { key: "release-upgrade", title: "Upgrade to the new Ubuntu release", shown: "sudo do-release-upgrade", program: "do-release-upgrade",
        args: &["-f", "DistUpgradeViewNonInteractive"], confirm: true, heavy: true },
    Command { key: "reboot", title: "Restart the server", shown: "sudo reboot", program: "systemctl", args: &["reboot"], confirm: true, heavy: true },
    Command { key: "shutdown", title: "Shut down the server", shown: "sudo shutdown now", program: "systemctl", args: &["poweroff"], confirm: true, heavy: true },
];

fn command(key: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.key == key)
}

/// The page shows at most this much of the end of the output.
const SHOWN: u64 = 96 * 1024;
/// A command that says "running" for longer than this has ended without saying so (the server was switched off, say).
const LONGEST: u64 = 12 * 3600;

pub struct Os {
    from: Release,
    /// Only in the demo: the command, when it started, and the made-up output.
    demo: Mutex<Option<(String, u64, String)>>,
}

impl Os {
    pub fn new(from: &Release) -> Os {
        Os { from: from.clone(), demo: Mutex::default() }
    }
}

fn read_text(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_default().trim().to_string()
}

/// The end of the output, starting at a whole line.
fn tail(file: &Path) -> String {
    let Ok(mut f) = std::fs::File::open(file) else { return String::new() };
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut raw = Vec::new();
    if size > SHOWN {
        use std::io::Seek;
        let _ = f.seek(std::io::SeekFrom::Start(size - SHOWN));
    }
    let _ = f.take(SHOWN).read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw).to_string();
    match (size > SHOWN, text.find('\n')) {
        (true, Some(at)) => format!("[… the beginning is left out …]\n{}", &text[at + 1..]),
        _ => text,
    }
}

/// Facts about the server, as far as the service user may read them.
fn facts() -> Value {
    let release = read_text(Path::new("/etc/os-release"));
    let pretty = release.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim_matches('"').to_string());
    let uptime = read_text(Path::new("/proc/uptime")).split_whitespace().next().and_then(|s| s.parse::<f64>().ok()).map(|s| s as u64);
    let reboot = Path::new("/run/reboot-required").exists();
    let packages: Vec<String> = read_text(Path::new("/run/reboot-required.pkgs")).lines().map(String::from).collect();
    json!({"name": pretty, "kernel": Some(read_text(Path::new("/proc/sys/kernel/osrelease"))).filter(|k| !k.is_empty()),
        "host": crate::config::computer_name(), "uptime": uptime, "reboot": reboot, "reboot-packages": packages, "disk": disk()})
}

/// Free and total bytes of the disk with /.
#[cfg(unix)]
fn disk() -> Value {
    // SAFETY: statvfs only writes into `s`.
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c"/".as_ptr(), &mut s) } != 0 {
        return Value::Null;
    }
    json!([s.f_bavail as u64 * s.f_frsize as u64, s.f_blocks as u64 * s.f_frsize as u64])
}

#[cfg(not(unix))]
fn disk() -> Value {
    Value::Null
}

const DEMO_OUTPUT: &str = "This is the demo: nothing was run on this computer. On a real server, the output of the command is shown here as it comes.\n";

impl App {
    pub(crate) fn os_view(&self) -> Value {
        let commands: Vec<Value> = COMMANDS.iter().map(|c| json!({"key": c.key, "title": c.title, "shown": c.shown, "confirm": c.confirm})).collect();
        if self.demo {
            let mut now = self.os.demo.lock().unwrap();
            let last = now.as_mut().map(|(key, started, output)| {
                let done = unix_now() >= *started + 3;
                if done && !output.ends_with("Done.\n") {
                    output.push_str("Done.\n");
                }
                json!({"command": key, "shown": command(key).map(|c| c.shown), "state": if done { "ok" } else { "running" }, "started": started,
                    "ended": if done { json!(*started + 3) } else { Value::Null }, "exit": if done { json!(0) } else { Value::Null }, "output": output})
            });
            return json!({"available": true, "demo": true, "facts": {"name": "Ubuntu 26.10 (demo)", "kernel": "6.17.0-demo", "host": "demo-server",
                "uptime": 345_600, "reboot": true, "reboot-packages": ["linux-image-6.17.0-demo"], "disk": [21_474_836_480u64, 64_424_509_440u64]},
                "commands": commands, "pending": false, "last": last});
        }
        let f = &self.os.from;
        let mut last: Value = std::fs::read(f.os_dir.join("state.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if last.is_object() {
            if last["state"] == "running" && last["started"].as_u64().is_some_and(|s| unix_now() > s + LONGEST) {
                last["state"] = "unknown".into();
            }
            last["output"] = tail(&f.os_dir.join("output.txt")).into();
        }
        json!({"available": f.os_helper.exists(), "demo": false, "facts": facts(), "commands": commands, "pending": f.os_request.exists(), "last": last})
    }

    pub(crate) fn os_run(&self, b: &Value) -> Res<Value> {
        let Some(c) = command(text(b, "command")) else { return fail(400, "input", "Unknown command") };
        let now = self.os_view();
        if now["available"] != true {
            return fail(400, "unsupported", "OS Update works only on Ubuntu with the mt-web package, which has its helper mt-web-os.path");
        }
        if now["pending"] == true || now["last"]["state"] == "running" {
            return fail(409, "busy", "Another command is running on the server. Wait until it is finished");
        }
        if c.confirm {
            let host = now["facts"]["host"].as_str().unwrap_or("");
            if host.is_empty() || !text(b, "confirm").trim().eq_ignore_ascii_case(host) {
                return fail(400, "input", format!("Type the name of the server, {host}, to confirm"));
            }
        }
        if c.heavy && self.queue.view()["active"] == true {
            return fail(409, "busy", "Routers are being updated. Wait until that is finished, or press Stop on the page Updates and backups");
        }
        self.log.add(json!({"action": "OS command started", "notes": [c.shown], "result": "ok"}));
        if self.demo {
            *self.os.demo.lock().unwrap() = Some((c.key.into(), unix_now(), format!("$ {}\n{DEMO_OUTPUT}", c.shown)));
        } else {
            let id = crate::files::random_id('o');
            private_write(&self.os.from.os_request, json!({"id": id, "command": c.key}).to_string().as_bytes()).or_else(|e| fail(500, "local", e))?;
        }
        Ok(self.os_view())
    }
}

/// `mt-web os-command`, as root, started by mt-web-os.path.
pub fn helper(from: &Release) -> Result<(), String> {
    let data = from.os_request.parent().ok_or("No data folder")?;
    // With the rights of the service user, because that user could have put a link there.
    let asked = as_owner(data, || {
        if !from.os_request.exists() {
            return Ok(None);
        }
        let mut raw = Vec::new();
        let read = std::fs::File::open(&from.os_request).and_then(|f| f.take(512).read_to_end(&mut raw));
        let _ = std::fs::remove_file(&from.os_request);
        read.map_err(|e| format!("Cannot read {}: {e}", from.os_request.display()))?;
        Ok(Some(raw))
    })?;
    // systemd also calls this when the request was taken away.
    let Some(raw) = asked else {
        println!("No command was requested.");
        return Ok(());
    };
    let asked: Value = serde_json::from_slice(&raw).unwrap_or_default();
    let id: String = text(&asked, "id").chars().filter(char::is_ascii_alphanumeric).take(40).collect();
    let Some(c) = command(text(&asked, "command")) else { return Err("Unknown command".into()) };
    std::fs::create_dir_all(&from.os_dir).map_err(|e| format!("Cannot make {}: {e}", from.os_dir.display()))?;
    // This folder belongs to root, so nobody else can put a link there. The page may read both files.
    let state = |s: Value| {
        let file = from.os_dir.join("state.json");
        let tmp = file.with_extension("new");
        std::fs::write(&tmp, s.to_string()).and_then(|_| std::fs::rename(&tmp, &file)).map_err(|e| format!("Cannot write {}: {e}", file.display()))
    };
    let started = unix_now();
    let mut v = json!({"id": id, "command": c.key, "shown": c.shown, "state": "running", "started": started, "ended": null, "exit": null});
    state(v.clone())?;
    let out_file = from.os_dir.join("output.txt");
    let ran = run_into(c, &out_file);
    let (code, said) = match ran {
        Ok(code) => (code, if code == 0 { "ok" } else { "failed" }),
        Err(e) => {
            use std::io::Write;
            let _ = std::fs::OpenOptions::new().append(true).open(&out_file).and_then(|mut f| writeln!(f, "\n{e}"));
            (-1, "failed")
        }
    };
    v["state"] = said.into();
    v["ended"] = unix_now().into();
    v["exit"] = code.into();
    state(v)?;
    println!("{} ended with {code}", c.shown);
    Ok(())
}

#[cfg(unix)]
fn run_into(c: &Command, file: &Path) -> Result<i32, String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut out = std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o644).open(file).map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
    let _ = writeln!(out, "$ {}", c.shown);
    // needrestart only lists what should be restarted; the page shows when a restart of the server is needed.
    let status = crate::release::spawn(c.program, c.args, &out, &out, &["NEEDRESTART_MODE=l", "NEEDRESTART_SUSPEND=1"])?;
    let code = if libc::WIFEXITED(status) { libc::WEXITSTATUS(status) } else { 128 + libc::WTERMSIG(status) };
    let _ = writeln!(out, "\n[ended with exit code {code}]");
    Ok(code)
}

#[cfg(not(unix))]
fn run_into(c: &Command, _: &Path) -> Result<i32, String> {
    Err(format!("{} works only on Ubuntu", c.shown))
}
