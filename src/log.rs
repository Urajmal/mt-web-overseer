//! The log: one JSON object per line, newest last. Callers never pass passwords.
//! How many lines it keeps is chosen in the page and saved in `settings.json`.
use crate::files::{private_options, private_write};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The sizes the page offers. The first one is the default.
pub const SIZES: [usize; 5] = [1000, 2000, 3000, 5000, 10000];
/// How many lines a search hands out.
const SHOWN: usize = 300;

/// A session that ended without the button Log out.
pub const LOGGED_OUT: &str = "logged out automatically";
pub const MAIN_LOGIN: &str = "main login set on the server";

thread_local! {
    /// The user whose request this thread is answering.
    static USER: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Until this is dropped, entries written by this thread name the user.
pub struct Acting(());

pub fn acting(user: Option<String>) -> Acting {
    USER.set(user);
    Acting(())
}

/// The user of this thread, to hand on to a thread that goes on with the work.
pub fn user() -> Option<String> {
    USER.with_borrow(Clone::clone)
}

impl Drop for Acting {
    fn drop(&mut self) {
        USER.set(None);
    }
}

struct State {
    /// Lines in the file now.
    lines: usize,
    /// Lines to keep.
    keep: usize,
}

pub struct Log {
    file: PathBuf,
    settings: PathBuf,
    state: Mutex<State>,
}

impl Log {
    pub fn open(dir: &Path) -> Log {
        let file = dir.join("log.jsonl");
        let settings = dir.join("settings.json");
        let lines = std::fs::read(&file).map_or(0, |b| b.iter().filter(|c| **c == b'\n').count());
        let saved: Value = std::fs::read(&settings).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let keep = saved["log_lines"].as_u64().map(|n| n as usize).filter(|n| SIZES.contains(n)).unwrap_or(SIZES[0]);
        let log = Log { file, settings, state: Mutex::new(State { lines, keep }) };
        // A log from before, or from a larger size, is cut to the chosen size at the start.
        let mut s = log.state.lock().unwrap();
        if s.lines > s.keep {
            if let Err(e) = log.trim(&mut s) {
                eprintln!("Cannot shorten {}: {e}", log.file.display());
            }
        }
        drop(s);
        log
    }

    /// The chosen size and the lines in the file.
    pub fn size(&self) -> (usize, usize) {
        let s = self.state.lock().unwrap();
        (s.keep, s.lines.min(s.keep))
    }

    /// Saves a new size. A smaller one cuts the oldest lines at once. Returns how many lines were deleted.
    pub fn set_size(&self, keep: usize) -> Result<usize, String> {
        if !SIZES.contains(&keep) {
            return Err(format!("The log size must be one of {SIZES:?}"));
        }
        let mut s = self.state.lock().unwrap();
        let mut saved: Value = std::fs::read(&self.settings).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({}));
        if !saved.is_object() {
            saved = json!({});
        }
        saved["log_lines"] = keep.into();
        private_write(&self.settings, serde_json::to_string_pretty(&saved).unwrap().as_bytes())?;
        s.keep = keep;
        let before = s.lines;
        if s.lines > keep {
            self.trim(&mut s)?;
        }
        Ok(before - s.lines)
    }

    /// Adds the time to `entry` and writes it. A log that cannot be written never stops the work itself.
    pub fn add(&self, entry: Value) {
        let mut line = json!({"time": utc_now()});
        if let Some(user) = user() {
            line["user"] = user.into();
        }
        line.as_object_mut().unwrap().extend(entry.as_object().cloned().unwrap_or_default());
        let mut s = self.state.lock().unwrap();
        let file = private_options().create(true).append(true).open(&self.file);
        let done = file.and_then(|mut f| f.write_all(format!("{line}\n").as_bytes()));
        s.lines += 1;
        // The file may grow a little beyond the size, so that it is not rewritten for every line.
        let done = done.map_err(|e| e.to_string()).and_then(|_| if s.lines > s.keep + s.keep / 5 { self.trim(&mut s) } else { Ok(()) });
        if let Err(e) = done {
            eprintln!("Cannot write {}: {e}", self.file.display());
        }
    }

    /// The newest lines that contain every word of `words`. Only the newest `keep` lines are searched.
    pub fn find(&self, words: &str, problems: bool, keep: &dyn Fn(&Value) -> bool) -> Value {
        let s = self.state.lock().unwrap();
        let text = std::fs::read_to_string(&self.file).unwrap_or_default();
        let words: Vec<String> = words.to_lowercase().split_whitespace().map(String::from).collect();
        let mut found = Vec::new();
        let mut count = 0;
        for line in kept(&text, s.keep).into_iter().rev() {
            let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
            // Names of fields and JSON signs are not what somebody searches for.
            let mut all = String::new();
            values(&v, &mut all);
            let all = all.to_lowercase();
            if (problems && v["result"] == "ok") || !words.iter().all(|w| all.contains(w)) || !keep(&v) {
                continue;
            }
            count += 1;
            if found.len() < SHOWN {
                found.push(v);
            }
        }
        json!({"lines": found, "count": count, "keep": s.keep, "stored": s.lines.min(s.keep), "sizes": SIZES})
    }

    /// What the users of this page did, newest first, and the names of all users in the log.
    pub fn history(&self, want: &Wanted) -> Value {
        let s = self.state.lock().unwrap();
        let text = std::fs::read_to_string(&self.file).unwrap_or_default();
        let (mut found, mut count, mut names) = (Vec::new(), 0, BTreeSet::new());
        for line in kept(&text, s.keep).into_iter().rev() {
            let Ok(mut v) = serde_json::from_str::<Value>(line) else { continue };
            let Some(kind) = user_kind(&v) else { continue };
            names.extend(["user", "about"].iter().filter_map(|k| v[*k].as_str()).map(String::from));
            let time = v["time"].as_str().unwrap_or("");
            // Times are all UTC in the same format, so they compare as text.
            if (!want.user.is_empty() && v["user"] != want.user && v["about"] != want.user)
                || (!want.kind.is_empty() && kind != want.kind)
                || time < want.from
                || (!want.to.is_empty() && time >= want.to)
            {
                continue;
            }
            count += 1;
            if found.len() < SHOWN {
                v["kind"] = kind.into();
                found.push(v);
            }
        }
        json!({"lines": found, "count": count, "keep": s.keep, "names": names})
    }

    /// The newest `max` lines, oldest first, for the download.
    pub fn last(&self, max: usize, keep: &dyn Fn(&Value) -> bool) -> Value {
        let s = self.state.lock().unwrap();
        let text = std::fs::read_to_string(&self.file).unwrap_or_default();
        let lines = kept(&text, s.keep).into_iter().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok());
        let mut found: Vec<Value> = lines.filter(|v| keep(v)).take(max).collect();
        found.reverse();
        json!({"lines": found})
    }

    fn trim(&self, s: &mut State) -> Result<(), String> {
        let text = std::fs::read_to_string(&self.file).map_err(|e| e.to_string())?;
        let rest = kept(&text, s.keep);
        let out = if rest.is_empty() { String::new() } else { rest.join("\n") + "\n" };
        private_write(&self.file, out.as_bytes())?;
        s.lines = rest.len();
        Ok(())
    }
}

/// Which lines of the user log are asked for. An empty text asks for all.
pub struct Wanted<'a> {
    /// Who did it, or whom it was done to.
    pub user: &'a str,
    pub kind: &'a str,
    /// UTC times as in the log. `to` itself is no longer included.
    pub from: &'a str,
    pub to: &'a str,
}

/// The kind of a line in the user log: `login`, `users`, `routers` or `webpage`. `None`: no user did this.
fn user_kind(v: &Value) -> Option<&'static str> {
    let action = v["action"].as_str().unwrap_or("");
    if ["login", "logout", LOGGED_OUT].contains(&action) {
        return Some("login");
    }
    if action.starts_with("webpage user ") || action == MAIN_LOGIN {
        return Some("users");
    }
    // A reload by a user can be what notices this, but the user did not cause it.
    if !v["user"].is_string() || action == "router answers again" || action == "router does not answer" {
        return None;
    }
    let of_routers = ["RouterOS update", "Firmware upgrade", "update queue", "client ", "routers ", "WireGuard hub"];
    let routers = ["device", "client", "table"].iter().any(|k| v[*k].is_string()) || of_routers.iter().any(|a| action.starts_with(a));
    Some(if routers { "routers" } else { "webpage" })
}

/// The lines to keep. Strangers can cause failed logins, so when there are too many lines, the oldest failed logins go
/// first, until they fill only a tenth of the log. Otherwise anybody could push out the real entries without a login.
fn kept(text: &str, keep: usize) -> Vec<&str> {
    let mut lines: Vec<&str> = text.lines().collect();
    let extra = lines.len().saturating_sub(keep);
    if extra > 0 {
        let failed = lines.iter().filter(|l| failed_login(l)).count();
        let mut drop = extra.min(failed.saturating_sub(keep / 10));
        lines.retain(|l| {
            let gone = drop > 0 && failed_login(l);
            drop -= usize::from(gone);
            !gone
        });
    }
    lines.split_off(lines.len().saturating_sub(keep))
}

fn failed_login(line: &str) -> bool {
    line.contains("\"login\"") && serde_json::from_str::<Value>(line).is_ok_and(|v| v["action"] == "login" && v["result"] != "ok")
}

fn values(v: &Value, out: &mut String) {
    match v {
        Value::String(s) => {
            out.push_str(s);
            out.push('\n');
        }
        Value::Object(o) => o.values().for_each(|v| values(v, out)),
        Value::Array(a) => a.iter().for_each(|v| values(v, out)),
        _ => {}
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

pub fn utc_now() -> String {
    let secs = unix_now();
    let (days, s) = ((secs / 86400) as i64, secs % 86400);
    // Days to calendar date (Howard Hinnant's civil_from_days).
    let z = days + 719468;
    let era = z / 146097;
    let doe = z % 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}
