//! Automatic backups: up to ten timers, each with its own routers, times and number of copies to keep.
//! A timer deletes only copies that it made itself, never one that somebody made by hand or that belongs to an update.
use crate::api::{fail, list, text, App, Res};
use crate::backup::Kind;
use crate::files::{private_write, random_id};
use crate::log::unix_now;
use crate::store::Device;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const MAX_TIMERS: usize = 10;
/// The most copies of one kind that a timer keeps for one router.
pub const MAX_KEEP: u64 = 50;
/// The lines that the log of the page Automatic backups keeps.
pub const MAX_LINES: usize = 300;
const DAY: i64 = 86400;

// ---- the calendar ----

/// Days since 1970-01-01 (Howard Hinnant's days_from_civil).
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

/// Year, month and day of a number of days since 1970-01-01.
fn date(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

fn month_length(y: i64, m: i64) -> i64 {
    let next = if m == 12 { days(y + 1, 1, 1) } else { days(y, m + 1, 1) };
    next - days(y, m, 1)
}

/// `2027-01-31`, only when that day exists.
fn parse_date(s: &str) -> Option<i64> {
    let p: Vec<i64> = s.split('-').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [y, m, d] = p[..] else { return None };
    ((2000..=2200).contains(&y) && (1..=12).contains(&m) && d >= 1 && d <= month_length(y, m)).then(|| days(y, m, d))
}

/// `03:30` in minutes.
fn parse_time(s: &str) -> Option<i64> {
    let (h, m) = s.split_once(':')?;
    let two = |x: &str| (x.len() == 2 && x.bytes().all(|b| b.is_ascii_digit())).then(|| x.parse::<i64>().ok()).flatten();
    let (h, m) = (two(h)?, two(m)?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// The time zone of this server: seconds east of UTC at a moment, and its short name.
#[cfg(unix)]
pub fn zone(at: i64) -> (i64, String) {
    // SAFETY: localtime_r writes into `t`, which lives until its name was copied.
    unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&(at as libc::time_t), &mut t).is_null() {
            return (0, "UTC".into());
        }
        let name = if t.tm_zone.is_null() { String::new() } else { std::ffi::CStr::from_ptr(t.tm_zone).to_string_lossy().into_owned() };
        (t.tm_gmtoff as i64, name)
    }
}

/// Windows is only for the demo and the tests.
#[cfg(not(unix))]
pub fn zone(at: i64) -> (i64, String) {
    extern "C" {
        fn _localtime64_s(out: *mut [i32; 9], at: *const i64) -> i32;
    }
    let mut t = [0i32; 9];
    // SAFETY: `t` has the nine numbers of the C type `struct tm`.
    if unsafe { _localtime64_s(&mut t, &at) } != 0 {
        return (0, "UTC".into());
    }
    let [s, min, h, d, m, y, ..] = t.map(i64::from);
    let off = days(y + 1900, m + 1, d) * DAY + h * 3600 + min * 60 + s - at;
    (off, format!("UTC{}{}", if off < 0 { "-" } else { "+" }, off.abs() / 3600))
}

/// The moment of a local day and minute. When the clock jumps over it, it is an hour beside it.
fn moment(day: i64, minutes: i64, zone: &dyn Fn(i64) -> i64) -> i64 {
    let local = day * DAY + minutes * 60;
    let guess = local - zone(local);
    local - zone(guess)
}

/// Whether the plan of a timer has this day. `plain` leaves out the step, such as every second week.
fn fits(t: &Value, day: i64, plain: bool) -> bool {
    let start = t["start"].as_i64().unwrap_or(day);
    let step = if plain { 1 } else { t["step"].as_i64().unwrap_or(1).max(1) };
    let (y, m, d) = date(day);
    let (sy, sm, _) = date(start);
    // 1970-01-01 was a Thursday. Monday is 1.
    let weekday = |x: i64| (x + 3).rem_euclid(7) + 1;
    match text(t, "every") {
        "once" => parse_date(text(t, "date")) == Some(day),
        "day" => (day - start).rem_euclid(step) == 0,
        "week" => {
            let monday = |x: i64| x - weekday(x) + 1;
            list(&t["days"]).any(|x| x.as_i64() == Some(weekday(day))) && ((monday(day) - monday(start)) / 7).rem_euclid(step) == 0
        }
        // A day that a month does not have is its last day.
        "month" => d == t["monthday"].as_i64().unwrap_or(1).min(month_length(y, m)) && ((y - sy) * 12 + m - sm).rem_euclid(step) == 0,
        _ => false,
    }
}

/// The next time after `now`, in seconds since 1970. None: never again.
fn next(t: &Value, now: i64, zone: &dyn Fn(i64) -> i64, plain: bool) -> Option<(i64, i64)> {
    let minutes = parse_time(text(t, "time"))?;
    let today = (now + zone(now)).div_euclid(DAY);
    let one = if text(t, "every") == "once" { parse_date(text(t, "date")) } else { None };
    let mut some = one.map_or(today..today + 800, |d| d..d + 1);
    some.find_map(|d| Some((d, moment(d, minutes, zone))).filter(|(_, at)| *at > now && fits(t, d, plain)))
}

fn local(at: i64) -> i64 {
    zone(at).0
}

/// A moment as the clock of this server shows it: `Mon 2026-12-28 03:00`.
fn said(at: i64) -> String {
    let s = at + local(at);
    let day = s.div_euclid(DAY);
    let (y, m, d) = date(day);
    let name = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][(day + 3).rem_euclid(7) as usize];
    format!("{name} {y:04}-{m:02}-{d:02} {:02}:{:02}", s.rem_euclid(DAY) / 3600, s.rem_euclid(3600) / 60)
}

/// The plan in words, for the page and the log.
fn words(t: &Value) -> String {
    const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    let step = t["step"].as_u64().unwrap_or(1);
    let every = |one: &str| if step == 1 { format!("Every {one}") } else { format!("Every {step} {one}s") };
    let time = text(t, "time");
    match text(t, "every") {
        "once" => format!("Once, on {} at {time}", text(t, "date")),
        "day" => format!("{} at {time}", every("day")),
        "week" => {
            let on: Vec<&str> = list(&t["days"]).filter_map(|d| DAYS.get(d.as_u64()? as usize - 1).copied()).collect();
            format!("{} on {} at {time}", every("week"), on.join(", "))
        }
        _ => format!("{} on day {} at {time}", every("month"), t["monthday"]),
    }
}

// ---- the list ----

pub struct Timers {
    file: PathBuf,
    all: Mutex<Vec<Value>>,
    /// What was saved and what was not, a line for each router, the newest last.
    log_file: PathBuf,
    lines: Mutex<Vec<Value>>,
    /// Only one timer works at a time, so that two of them never want the same router.
    turn: Mutex<()>,
}

impl Timers {
    pub fn open(dir: &Path) -> Result<Timers, String> {
        let file = dir.join("timers.json");
        let mut all: Vec<Value> = match std::fs::read(&file) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{} is damaged: {e}. Move it away to start without automatic backups", file.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("Cannot read {}: {e}", file.display())),
        };
        all.retain(|t| t.is_object() && t["id"].is_string());
        let mut cut = Vec::new();
        for t in all.iter_mut().filter(|t| t["running"].is_string()) {
            cut.push(t["name"].clone());
            t["running"] = Value::Null;
            t["last"] = json!({"time": t["last"]["time"], "ok": 0, "failed": [], "error": INTERRUPTED});
        }
        // Only a help for the eye, so a damaged one is no reason not to start.
        let log_file = dir.join("timer-log.json");
        let lines: Vec<Value> = std::fs::read(&log_file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let timers = Timers { file, all: Mutex::new(all), log_file, lines: Mutex::new(lines), turn: Mutex::default() };
        for name in cut {
            timers.write_down(json!({"name": name, "ok": false, "text": INTERRUPTED}));
        }
        Ok(timers)
    }

    /// One more line in the log of the page. It counts in memory also when the disk is full.
    fn write_down(&self, mut line: Value) {
        line["time"] = unix_now().into();
        let mut lines = self.lines.lock().unwrap();
        lines.push(line);
        let old = lines.len().saturating_sub(MAX_LINES);
        lines.drain(..old);
        if let Err(e) = private_write(&self.log_file, serde_json::to_string(&*lines).unwrap().as_bytes()) {
            eprintln!("{e}");
        }
    }

    /// Empties the log and the last results. One that is running keeps its own.
    fn forget(&self) -> Res<()> {
        {
            let mut lines = self.lines.lock().unwrap();
            private_write(&self.log_file, b"[]").or_else(|e| fail(500, "local", e))?;
            lines.clear();
        }
        self.change(|all| {
            for t in all.iter_mut().filter(|t| !t["running"].is_string()) {
                t["last"] = Value::Null;
            }
            Ok(())
        })
    }

    pub fn all(&self) -> Vec<Value> {
        self.all.lock().unwrap().clone()
    }

    pub fn get(&self, id: &str) -> Option<Value> {
        self.all.lock().unwrap().iter().find(|t| t["id"] == id).cloned()
    }

    /// Changes the list. Nothing changes in memory when it cannot be saved.
    fn change<T>(&self, f: impl FnOnce(&mut Vec<Value>) -> Res<T>) -> Res<T> {
        let mut all = self.all.lock().unwrap();
        let mut new = all.clone();
        let out = f(&mut new)?;
        private_write(&self.file, serde_json::to_string_pretty(&new).unwrap().as_bytes()).or_else(|e| fail(500, "local", e))?;
        *all = new;
        Ok(out)
    }

    /// Notes from the running work. They count in memory also when the disk is full.
    fn note(&self, id: &str, f: impl FnOnce(&mut Value)) {
        let mut all = self.all.lock().unwrap();
        if let Some(t) = all.iter_mut().find(|t| t["id"] == id) {
            f(t);
        }
        if let Err(e) = private_write(&self.file, serde_json::to_string_pretty(&*all).unwrap().as_bytes()) {
            eprintln!("{e}");
        }
    }

    /// Takes the timers whose time has come. One that this server missed while it was off runs once, now.
    fn due(&self, now: i64) -> Vec<String> {
        let ready = |t: &Value| t["on"] == true && !t["running"].is_string() && t["next"].as_i64().is_some_and(|n| n <= now);
        let ids: Vec<String> = self.all.lock().unwrap().iter().filter(|t| ready(t)).map(|t| text(t, "id").to_string()).collect();
        for id in &ids {
            self.note(id, |t| begin(t, now));
        }
        ids
    }
}

/// Marks a timer as running, and plans the time after this one.
fn begin(t: &mut Value, now: i64) {
    t["running"] = "Starting".into();
    t["last"] = json!({"time": now, "ok": 0, "failed": []});
    if t["next"].as_i64().is_some_and(|n| n <= now) {
        let once = text(t, "every") == "once";
        t["next"] = if once { Value::Null } else { next(t, now, &local, false).map(|(_, at)| at).into() };
        t["on"] = (!once).into();
    }
}

/// Reads the form of one timer.
fn read(b: &Value, now: i64) -> Res<Value> {
    let wrong = |m: &str| fail(400, "input", m);
    let name = text(b, "name").trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return wrong("Enter a name with at most 60 characters");
    }
    let every = text(b, "every");
    if !["once", "day", "week", "month"].contains(&every) {
        return wrong("Choose how often the backup is repeated");
    }
    let time = text(b, "time");
    if parse_time(time).is_none() {
        return wrong("Enter the time of the day, such as 03:00");
    }
    let mut t = json!({"name": name, "on": b["on"].as_bool().unwrap_or(true), "every": every, "time": time});
    if every == "once" {
        if parse_date(text(b, "date")).is_none() {
            return wrong("Enter the date of the backup");
        }
        t["date"] = b["date"].clone();
    } else {
        let Some(step) = b["step"].as_u64().filter(|n| (1..=30).contains(n) && (every == "day" || *n <= 12)) else {
            return wrong("Repeat every 1 to 30 days, or every 1 to 12 weeks or months");
        };
        t["step"] = step.into();
    }
    if every == "week" {
        let on: std::collections::BTreeSet<u64> = list(&b["days"]).filter_map(Value::as_u64).filter(|d| (1..=7).contains(d)).collect();
        if on.is_empty() {
            return wrong("Choose at least one day of the week");
        }
        t["days"] = json!(on);
    }
    if every == "month" {
        let Some(d) = b["monthday"].as_u64().filter(|d| (1..=31).contains(d)) else { return wrong("The day of the month is a number from 1 to 31") };
        t["monthday"] = d.into();
    }
    for k in ["rsc", "backup"] {
        let Some(n) = b[k].as_u64().filter(|n| *n <= MAX_KEEP) else { return wrong("Keep 1 to 50 copies of each kind") };
        t[k] = n.into();
    }
    if t["rsc"] == 0 && t["backup"] == 0 {
        return wrong("Choose .rsc, .backup or both");
    }
    // No list means all routers, also those that are added later.
    if b["routers"].is_array() {
        let ids: Vec<&str> = list(&b["routers"]).filter_map(Value::as_str).collect();
        if ids.is_empty() {
            return wrong("Choose at least one router");
        }
        t["routers"] = json!(ids);
    }
    // Every second week, for example, counts from the first time.
    let Some((day, at)) = next(&t, now, &local, true) else { return wrong("This time is already over. Choose a later one") };
    t["start"] = day.into();
    t["next"] = at.into();
    Ok(t)
}

const INTERRUPTED: &str = "Interrupted, because this program stopped";
const PLAN: [&str; 6] = ["every", "time", "date", "step", "days", "monthday"];

impl App {
    /// Everything the page shows.
    pub(crate) fn timers_view(&self) -> Value {
        let now = unix_now() as i64;
        let timers: Vec<Value> = self.timers.all().into_iter().map(|mut t| {
            t["plan"] = words(&t).into();
            t["next-text"] = t["next"].as_i64().map(said).into();
            t["copies"] = self.shelf.count_of(text(&t, "id")).into();
            t
        }).collect();
        let lines: Vec<Value> = self.timers.lines.lock().unwrap().iter().rev().cloned().collect();
        json!({"timers": timers, "log": lines, "max": MAX_TIMERS, "now-text": &said(now)[4..], "zone": zone(now).1})
    }

    /// Adds a timer, or changes the one with this id.
    pub(crate) fn save_timer(&self, id: Option<&str>, b: &Value) -> Res<Value> {
        let mut new = read(b, unix_now() as i64)?;
        if let Some(l) = new["routers"].as_array() {
            let data = self.store().data.clone();
            if l.iter().any(|x| !data.devices.iter().any(|d| x == d.id.as_str())) {
                return fail(400, "input", "A chosen router is no longer in this page. Open the form again");
            }
        }
        let what = self.timers.change(|all| {
            let same = |t: &Value| text(t, "name").to_lowercase() == text(&new, "name").to_lowercase();
            if all.iter().any(|t| Some(text(t, "id")) != id && same(t)) {
                return fail(400, "input", "Another automatic backup already has this name");
            }
            let Some(id) = id else {
                if all.len() >= MAX_TIMERS {
                    return fail(400, "input", format!("There are already {MAX_TIMERS} automatic backups, which is the most"));
                }
                new["id"] = random_id('t').into();
                all.push(new.clone());
                return Ok("automatic backup added");
            };
            let Some(old) = all.iter_mut().find(|t| t["id"] == id) else { return fail(404, "input", "This automatic backup no longer exists") };
            // With the same plan, the rhythm goes on.
            if PLAN.iter().all(|k| old[*k] == new[*k]) && old["next"].is_i64() {
                new["start"] = old["start"].clone();
                new["next"] = next(&new, unix_now() as i64, &local, false).map(|(_, at)| at).into();
            }
            for k in ["id", "last", "running"] {
                new[k] = old[k].clone();
            }
            *old = new.clone();
            Ok("automatic backup changed")
        })?;
        self.log_timer(what, &new, "ok");
        Ok(self.timers_view())
    }

    pub(crate) fn switch_timer(&self, id: &str, on: bool) -> Res<Value> {
        let t = self.timers.change(|all| {
            let Some(t) = all.iter_mut().find(|t| t["id"] == id) else { return fail(404, "input", "This automatic backup no longer exists") };
            if on {
                let Some((_, at)) = next(t, unix_now() as i64, &local, false) else {
                    return fail(400, "input", "Its date is already over. Change the date first");
                };
                t["next"] = at.into();
            }
            t["on"] = on.into();
            Ok(t.clone())
        })?;
        self.log_timer(if on { "automatic backup turned on" } else { "automatic backup turned off" }, &t, "ok");
        Ok(self.timers_view())
    }

    /// The copies stay. They then belong to nobody, so nothing deletes them by itself.
    pub(crate) fn remove_timer(&self, id: &str) -> Res<Value> {
        let t = self.timers.change(|all| {
            let Some(at) = all.iter().position(|t| t["id"] == id) else { return fail(404, "input", "This automatic backup no longer exists") };
            Ok(all.remove(at))
        })?;
        self.log_timer("automatic backup removed", &t, "ok");
        Ok(self.timers_view())
    }

    /// The button Run now. The plan stays as it is.
    pub(crate) fn run_timer(self: &Arc<App>, id: &str) -> Res<Value> {
        self.timers.change(|all| {
            let Some(t) = all.iter_mut().find(|t| t["id"] == id) else { return fail(404, "input", "This automatic backup no longer exists") };
            if t["running"].is_string() {
                return fail(409, "busy", "This automatic backup is already running");
            }
            let (on, next) = (t["on"].clone(), t["next"].clone());
            begin(t, unix_now() as i64);
            (t["on"], t["next"]) = (on, next);
            t["by-hand"] = true.into();
            Ok(())
        })?;
        self.start_timer(id.into());
        Ok(self.timers_view())
    }

    pub(crate) fn start_due_timers(self: &Arc<App>) {
        for id in self.timers.due(unix_now() as i64) {
            self.start_timer(id);
        }
    }

    fn start_timer(self: &Arc<App>, id: String) {
        let app = self.clone();
        std::thread::spawn(move || {
            let work = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.timer_work(&id)));
            if work.is_err() {
                app.timers.note(&id, |t| {
                    t["running"] = Value::Null;
                    t["last"]["error"] = "Stopped by an error in this program".into();
                });
            }
        });
    }

    /// The routers of a timer that still exist.
    fn timer_routers(&self, t: &Value) -> Vec<Device> {
        let chosen = t["routers"].as_array();
        self.store().data.devices.iter().filter(|d| chosen.is_none_or(|l| l.iter().any(|x| x == d.id.as_str()))).cloned().collect()
    }

    /// One router after another, each once. One that fails is written down, and the next time is the next one of the plan.
    fn timer_work(&self, id: &str) {
        let Some(t) = self.timers.get(id) else { return };
        // Turned off or removed in the meantime: stop after the current router. By hand, it also runs while it is off.
        let was_on = t["on"] == true && t["by-hand"] != true;
        let goes_on = || self.timers.get(id).is_some_and(|now| !was_on || now["on"] == true || text(&now, "every") == "once");
        let todo = self.timer_routers(&t);
        let total = todo.len();
        let mut failed: Vec<Value> = Vec::new();
        let mut ok = 0;
        let mut stopped = false;
        let turn = self.timers.turn.lock().unwrap_or_else(|e| e.into_inner());
        for (n, d) in todo.iter().enumerate() {
            stopped = !goes_on();
            if stopped {
                break;
            }
            self.timers.note(id, |t| t["running"] = format!("{} ({} of {total})", d.name, n + 1).into());
            let made = self.timer_router(&t, d);
            let client = self.client_name(&d.client);
            let said = match &made {
                Ok(()) => [("backup", "BACKUP"), ("rsc", "RSC")].iter().filter(|(k, _)| t[*k] != 0).map(|(_, name)| *name).collect::<Vec<_>>().join(" and ") + " saved",
                Err(e) => e.clone(),
            };
            self.timers.write_down(json!({"name": t["name"], "device": d.id, "device-name": d.name, "client": client, "ok": made.is_ok(), "text": said}));
            match made {
                Ok(()) => ok += 1,
                Err(e) => {
                    failed.push(json!({"device": d.id, "name": d.name, "error": e}));
                    self.log.add(json!({"action": "automatic backup failed", "client": client, "device": d.name, "host": d.host, "notes": [t["name"]], "result": e}));
                }
            }
            self.timers.note(id, |t| {
                t["last"]["ok"] = ok.into();
                t["last"]["failed"] = failed.clone().into();
            });
        }
        drop(turn);
        let error = match total {
            0 => Some("There is no router to back up"),
            _ if stopped => Some("Stopped, because it was turned off or removed"),
            _ => None,
        };
        if let Some(e) = error {
            self.timers.write_down(json!({"name": t["name"], "ok": false, "text": e}));
        }
        let result = match error {
            Some(e) => e.to_string(),
            None if failed.is_empty() => "ok".into(),
            None => format!("{} of {total} routers failed", failed.len()),
        };
        self.timers.note(id, |t| {
            t["running"] = Value::Null;
            t["by-hand"] = Value::Null;
            t["last"]["end"] = unix_now().into();
            if let Some(e) = error {
                t["last"]["error"] = e.into();
            }
        });
        self.log.add(json!({"action": "automatic backup finished", "notes": [format!("{}: {ok} of {total} routers saved", text(&t, "name"))], "result": result}));
    }

    /// The button Forget: empties the log of this page and the last results. The backups, the plans and the Log of the webpage stay.
    pub(crate) fn forget_timer_log(&self) -> Res<Value> {
        self.timers.forget()?;
        self.log.add(json!({"action": "log of the automatic backups emptied", "result": "ok"}));
        Ok(self.timers_view())
    }

    /// The files of one router. An old copy is deleted only after its new one is safely here.
    fn timer_router(&self, t: &Value, d: &Device) -> Result<(), String> {
        let id = text(t, "id");
        let why = |e: Value| [text(&e, "error"), text(&e, "hint")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(". ");
        let (d, c) = self.device(&d.id).map_err(|_| "This router was removed from the page".to_string())?;
        let _hold = self.hold(&d.id, "An automatic backup").map_err(|(_, e)| why(e))?;
        let mut errors = Vec::new();
        for (kind, key) in [(Kind::Backup, "backup"), (Kind::Rsc, "rsc")] {
            let keep = t[key].as_u64().unwrap_or(0) as usize;
            if keep == 0 {
                continue;
            }
            match self.back_up_for_timer(&d, &c, kind, id) {
                Ok(()) => self.shelf.keep_newest(id, &d.id, kind, keep),
                Err((_, e)) => {
                    let lost = ["offline", "certificate"].contains(&text(&e, "kind"));
                    errors.push(format!("{}: {}", kind.title(), why(e)));
                    if lost {
                        break;
                    }
                }
            }
        }
        if errors.is_empty() { Ok(()) } else { Err(errors.join(". ")) }
    }

    fn log_timer(&self, what: &str, t: &Value, result: &str) {
        let routers = t["routers"].as_array().map_or("all routers".to_string(), |l| format!("{} router{}", l.len(), if l.len() == 1 { "" } else { "s" }));
        let keep = ["rsc", "backup"].iter().filter(|k| t[**k] != 0).map(|k| format!("{} .{k}", t[*k])).collect::<Vec<_>>().join(" and ");
        self.log.add(json!({"action": what, "notes": [format!("{}: {}, {routers}, keeps {keep}", text(t, "name"), words(t))], "result": result}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Slovenia in 2026 and 2027: summer time from the last Sunday of March to the last one of October.
    fn slovenia(at: i64) -> i64 {
        let summer = [(days(2026, 3, 29), days(2026, 10, 25)), (days(2027, 3, 28), days(2027, 10, 31))];
        if summer.iter().any(|(a, b)| (a * DAY + 3600..b * DAY + 3600).contains(&at)) { 7200 } else { 3600 }
    }

    fn at(y: i64, m: i64, d: i64, h: i64, min: i64) -> i64 {
        moment(days(y, m, d), h * 60 + min, &slovenia)
    }

    fn plan(rest: Value) -> Value {
        let mut t = json!({"every": "day", "time": "03:00", "step": 1, "start": days(2026, 12, 27)});
        t.as_object_mut().unwrap().extend(rest.as_object().unwrap().clone());
        t
    }

    fn after(t: &Value, now: i64) -> i64 {
        next(t, now, &slovenia, false).unwrap().1
    }

    #[test]
    fn the_calendar() {
        for d in [0, 59, 60, 11016, 20819, 47541] {
            let (y, m, x) = date(d);
            assert_eq!(days(y, m, x), d);
        }
        assert_eq!(date(days(2028, 2, 29)), (2028, 2, 29));
        assert_eq!((month_length(2027, 2), month_length(2028, 2), month_length(2027, 12)), (28, 29, 31));
        assert!(parse_date("2027-02-29").is_none() && parse_date("2028-02-29").is_some() && parse_date("x").is_none() && parse_date("2027-1").is_none());
        assert!(parse_time("24:00").is_none() && parse_time("3:00").is_none() && parse_time("+3:00").is_none() && parse_time("23:59") == Some(1439));
    }

    #[test]
    fn days_weeks_and_months() {
        let day = plan(json!({}));
        assert_eq!(after(&day, at(2026, 12, 27, 2, 59)), at(2026, 12, 27, 3, 0));
        assert_eq!(after(&day, at(2026, 12, 27, 3, 0)), at(2026, 12, 28, 3, 0), "never twice at the same time");
        assert_eq!(after(&plan(json!({"step": 3})), at(2026, 12, 27, 4, 0)), at(2026, 12, 30, 3, 0));
        // 2026-12-27 is a Sunday.
        let week = plan(json!({"every": "week", "days": [1, 5]}));
        assert_eq!(after(&week, at(2026, 12, 27, 4, 0)), at(2026, 12, 28, 3, 0));
        assert_eq!(after(&week, at(2026, 12, 28, 4, 0)), at(2027, 1, 1, 3, 0));
        let second = plan(json!({"every": "week", "days": [1], "step": 2, "start": days(2026, 12, 28)}));
        assert_eq!(after(&second, at(2026, 12, 28, 4, 0)), at(2027, 1, 11, 3, 0));
        let month = plan(json!({"every": "month", "monthday": 31}));
        assert_eq!(after(&month, at(2027, 1, 31, 4, 0)), at(2027, 2, 28, 3, 0), "the last day of a short month");
        assert_eq!(after(&month, at(2027, 2, 28, 4, 0)), at(2027, 3, 31, 3, 0));
        let quarter = plan(json!({"every": "month", "monthday": 1, "step": 3, "start": days(2027, 1, 1)}));
        assert_eq!(after(&quarter, at(2027, 1, 1, 4, 0)), at(2027, 4, 1, 3, 0));
        assert_eq!(after(&plan(json!({"every": "month", "monthday": 1, "step": 12, "start": days(2027, 1, 1)})), at(2027, 1, 1, 4, 0)), at(2028, 1, 1, 3, 0));
        let once = plan(json!({"every": "once", "date": "2030-05-01"}));
        assert_eq!(after(&once, at(2026, 12, 27, 4, 0)), at(2030, 5, 1, 3, 0));
        assert!(next(&once, at(2030, 5, 1, 3, 0), &slovenia, false).is_none());
    }

    #[test]
    fn summer_time_keeps_the_hour() {
        let day = plan(json!({}));
        assert_eq!(after(&day, at(2027, 3, 27, 4, 0)) - at(2027, 3, 27, 3, 0), 23 * 3600);
        assert_eq!(after(&day, at(2027, 10, 30, 4, 0)) - at(2027, 10, 30, 3, 0), 25 * 3600);
        // 02:30 does not exist on this day. It still runs once, and only once.
        let night = plan(json!({"time": "02:30"}));
        let odd = after(&night, at(2027, 3, 27, 4, 0));
        assert_eq!((odd + slovenia(odd)).div_euclid(DAY), days(2027, 3, 28));
        assert_eq!(after(&night, odd), at(2027, 3, 29, 2, 30));
        // 02:30 comes twice on this day.
        let twice = after(&night, at(2027, 10, 30, 4, 0));
        assert_eq!(after(&night, twice), at(2027, 11, 1, 2, 30));
    }
}
