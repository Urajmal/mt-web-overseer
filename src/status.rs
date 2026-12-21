//! What is known about every router: the last answer, when it was last seen and what is wrong now.
//! Routers are checked in the background, so the page never waits for one that does not answer.
use crate::config::Limits;
use crate::files::private_write;
use crate::log::unix_now;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// How many routers are asked at the same moment.
const AT_ONCE: usize = 16;
/// The page asks every few seconds. After this time without a question nobody is looking.
const LOOKING: Duration = Duration::from_secs(60);
/// `state.json` is written this often at most, unless a router came or went.
const SAVE: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Known {
    /// The last good answer.
    last: Value,
    seen: Option<u64>,
    /// When the last check ended. None since the program started means nobody knows yet.
    checked: Option<u64>,
    error: Value,
    fails: u32,
    started: Option<Instant>,
    busy: bool,
    /// The last update check, and when the server last tried one by itself.
    update: Value,
    tried: Option<Instant>,
}

pub struct Status {
    file: PathBuf,
    often: Duration,
    seldom: Duration,
    offline: Duration,
    known: Mutex<HashMap<String, Known>>,
    viewed: Mutex<Option<Instant>>,
    saved: Mutex<Option<Instant>>,
    running: Mutex<usize>,
    free: Condvar,
}

impl Status {
    pub fn open(dir: &Path, limits: &Limits) -> Status {
        let file = dir.join("state.json");
        let saved: Value = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let known = saved["devices"].as_object().into_iter().flatten();
        let known = known.map(|(id, v)| (id.clone(), Known { last: v["last"].clone(), seen: v["seen"].as_u64(), update: v["update"].clone(), ..Known::default() }));
        Status {
            file,
            often: limits.check_often,
            seldom: limits.check_seldom,
            offline: limits.check_offline,
            known: Mutex::new(known.collect()),
            viewed: Mutex::default(),
            saved: Mutex::default(),
            running: Mutex::default(),
            free: Condvar::new(),
        }
    }

    /// What the page shows for these routers, at once.
    pub fn cards(&self, ids: &[String]) -> Value {
        *self.viewed.lock().unwrap() = Some(Instant::now());
        let known = self.known.lock().unwrap();
        let empty = Known::default();
        let card = |id: &String| {
            let k = known.get(id).unwrap_or(&empty);
            json!({"device": id, "last": k.last, "seen": k.seen, "checked": k.checked, "error": k.error, "busy": k.busy, "update": k.update})
        };
        json!({"now": unix_now(), "cards": ids.iter().map(card).collect::<Vec<_>>()})
    }

    /// The routers to check now. One that does not answer at all is asked every `check_offline`,
    /// one that refused (password, certificate, rights) every `check_seldom`, so its log is not filled with failed logins.
    pub fn due(&self, ids: &[String]) -> Vec<String> {
        let looking = self.viewed.lock().unwrap().is_some_and(|t| t.elapsed() < LOOKING);
        let known = self.known.lock().unwrap();
        let room = AT_ONCE.saturating_sub(known.values().filter(|k| k.busy).count());
        let due = |id: &&String| {
            let Some(k) = known.get(*id) else { return true };
            let Some(started) = k.started else { return true };
            let pause = match (k.fails, k.error["kind"].as_str()) {
                (0, _) if looking => self.often,
                (0, _) => self.seldom,
                (_, Some("offline")) => self.offline,
                _ => self.seldom,
            };
            !k.busy && started.elapsed() >= pause
        };
        ids.iter().filter(due).take(room).cloned().collect()
    }

    pub fn begin(&self, id: &str) {
        let mut known = self.known.lock().unwrap();
        let k = known.entry(id.into()).or_default();
        k.busy = true;
        k.started = Some(Instant::now());
    }

    /// Runs one check as soon as there is room.
    pub fn limited<T>(&self, work: impl FnOnce() -> T) -> T {
        let mut n = self.free.wait_while(self.running.lock().unwrap(), |n| *n >= AT_ONCE).unwrap();
        *n += 1;
        drop(n);
        let out = work();
        *self.running.lock().unwrap() -= 1;
        self.free.notify_one();
        out
    }

    /// Remembers the result. Returns true when the router came or went since the last check.
    pub fn done(&self, id: &str, result: &Result<Value, Value>) -> bool {
        let changed = {
            let mut known = self.known.lock().unwrap();
            let k = known.entry(id.into()).or_default();
            let was = k.checked.map(|_| k.error.is_null());
            k.busy = false;
            k.checked = Some(unix_now());
            match result {
                Ok(v) => (k.last, k.seen, k.error, k.fails) = (v.clone(), k.checked, Value::Null, 0),
                Err(e) => (k.error, k.fails) = (e.clone(), k.fails + 1),
            }
            was.is_some_and(|w| w != result.is_ok())
        };
        if changed || self.saved.lock().unwrap().is_none_or(|t| t.elapsed() > SAVE) {
            self.save();
        }
        changed
    }

    /// The RouterOS version of the last good answer, and when that was.
    pub fn version_of(&self, id: &str) -> (Value, Value) {
        let known = self.known.lock().unwrap();
        known.get(id).map(|k| (k.last["version"].clone(), k.seen.into())).unwrap_or_default()
    }

    pub fn update_of(&self, id: &str) -> Value {
        self.known.lock().unwrap().get(id).map(|k| k.update.clone()).unwrap_or_default()
    }

    pub fn set_update(&self, id: &str, info: Value) {
        self.known.lock().unwrap().entry(id.into()).or_default().update = info;
        self.save();
    }

    /// Routers that answer and were not checked for updates within `age`. They count as tried from now on.
    pub fn updates_due(&self, ids: &[String], age: Duration, room: usize) -> Vec<String> {
        let mut known = self.known.lock().unwrap();
        let mut due = Vec::new();
        for id in ids {
            let Some(k) = known.get_mut(id).filter(|k| k.checked.is_some() && k.error.is_null()) else { continue };
            let old = k.update["time"].as_u64().is_none_or(|t| unix_now().saturating_sub(t) >= age.as_secs());
            if due.len() < room && old && k.tried.is_none_or(|t| t.elapsed() >= age) {
                k.tried = Some(Instant::now());
                due.push(id.clone());
            }
        }
        due
    }

    /// After new settings the old answers may belong to another router.
    pub fn forget(&self, id: &str) {
        self.known.lock().unwrap().remove(id);
        self.save();
    }

    fn save(&self) {
        // Held while writing, so that two checks never write at once.
        let mut saved = self.saved.lock().unwrap();
        let devices: Map<String, Value> = {
            let known = self.known.lock().unwrap();
            known.iter().filter(|(_, k)| k.seen.is_some()).map(|(id, k)| (id.clone(), json!({"seen": k.seen, "last": k.last, "update": k.update}))).collect()
        };
        if let Err(e) = private_write(&self.file, serde_json::to_string_pretty(&json!({"devices": devices})).unwrap().as_bytes()) {
            eprintln!("{e}");
        }
        *saved = Some(Instant::now());
    }
}

