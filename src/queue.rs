//! Updates run here, one router at a time, in the confirmed order. A failure cancels everything still waiting.
//! Install and Firmware on one router are a queue with one entry.
use crate::api::{describe, fail, text, App, Res};
use crate::backup::Kind;
use crate::client::Client;
use crate::files::{private_write, random_id};
use crate::log::{unix_now, Log};
use crate::update;
use serde_json::{json, Map, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The queue that runs, or the last one that ran. Kept on disk, so that after a restart of this program it is known
/// what happened. The `state` of an entry is waiting, running, updated, failed, unknown or cancelled.
pub struct Queue {
    file: PathBuf,
    now: Mutex<Value>,
}

/// Not `q["steps"]`: indexing a mutable null makes it the object `{"steps": null}`, and with no queue at all
/// the page then got that instead of null and failed with "Cannot read properties of null (reading 'filter')".
fn steps(q: &mut Value) -> impl Iterator<Item = &mut Value> {
    q.get_mut("steps").and_then(Value::as_array_mut).into_iter().flatten()
}

/// Only an object with a list of steps is a queue. Anything else in `queue.json` (empty, damaged, of another shape) is none.
fn usable(q: Value) -> Value {
    if q.is_object() && q["steps"].is_array() { q } else { Value::Null }
}

fn active(q: &Value) -> bool {
    q["steps"].as_array().into_iter().flatten().any(|s| s["state"] == "waiting" || s["state"] == "running")
}

fn title(kind: &str) -> &'static str {
    if kind == "firmware" { "Firmware upgrade" } else { "RouterOS update" }
}

impl Queue {
    /// A queue that was cut off is not continued. What is known about it is kept and logged.
    pub fn open(dir: &Path, log: &Log) -> Queue {
        let file = dir.join("queue.json");
        let now: Value = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).map(usable).unwrap_or_default();
        let cut = active(&now);
        let q = Queue { file, now: Mutex::new(now) };
        if cut {
            q.change(|q| {
                // The page shows this until somebody presses Dismiss.
                q["cut"] = unix_now().into();
                for s in steps(q) {
                    let (state, why) = match text(s, "state") {
                        "running" => ("unknown", format!("This program stopped during the update ({}). Check the version of this router", text(s, "text"))),
                        "waiting" => ("cancelled", "Not started, because this program stopped".to_string()),
                        _ => continue,
                    };
                    log.add(json!({"action": "update queue cut off", "client": s["client"], "device": s["name"], "result": why}));
                    s["state"] = state.into();
                    s["text"] = why.into();
                }
            });
        }
        q
    }

    /// Remembers that the notice about a cut-off queue was read.
    pub fn dismiss(&self) {
        self.change(|q| {
            if q.is_object() {
                q["seen"] = unix_now().into();
            }
        })
    }

    pub fn view(&self) -> Value {
        self.now.lock().unwrap().clone()
    }

    fn change<T>(&self, f: impl FnOnce(&mut Value) -> T) -> T {
        let mut now = self.now.lock().unwrap();
        let out = f(&mut now);
        if now.is_object() {
            // install.sh looks for this before it replaces the program.
            now["active"] = active(&now).into();
            if now["active"] == false && now["ended"].is_null() {
                now["ended"] = unix_now().into();
            }
            if let Err(e) = private_write(&self.file, serde_json::to_string_pretty(&*now).unwrap().as_bytes()) {
                eprintln!("{e}");
            }
        }
        out
    }

    fn set(&self, device: &str, state: &str, what: &str) {
        self.change(|q| {
            for s in steps(q).filter(|s| s["device"] == device) {
                s["state"] = state.into();
                s["text"] = what.into();
                s["since"] = unix_now().into();
            }
        })
    }
}

impl App {
    /// The last update check of every router, the hub and the queue.
    pub(crate) fn updates(&self) -> Value {
        let (ids, hub) = {
            let s = self.store();
            (s.data.devices.iter().map(|d| d.id.clone()).collect::<Vec<_>>(), s.data.hub.clone())
        };
        let checks: Map<String, Value> = ids
            .into_iter()
            .map(|id| {
                let info = self.status.update_of(&id);
                (id, info)
            })
            .collect();
        let mut queue = self.queue.view();
        // Where an update failed or its result is unknown, the page shows the version of the last background check.
        // Nothing extra is asked, and nothing is continued.
        for s in steps(&mut queue).filter(|s| s["state"] == "failed" || s["state"] == "unknown") {
            let (version, seen) = self.status.version_of(text(s, "device"));
            s["now"] = version;
            s["checked"] = seen;
        }
        json!({"checks": checks, "hub": hub, "queue": queue})
    }

    pub(crate) fn check_update(&self, id: &str) -> Res<Value> {
        let (_, client) = self.device(id)?;
        // A check in the middle of a download would disturb it.
        let _hold = self.hold(id, "An update check")?;
        let result = update::check(&client, &self.newest, &self.limits);
        let keep = result.clone().unwrap_or_else(|(_, e)| json!({"time": unix_now(), "error": e["error"]}));
        self.status.set_update(id, keep);
        result
    }

    pub(crate) fn set_hub(&self, hub: &str) -> Res<Value> {
        let name = if hub == "none" { "none".to_string() } else { self.device(hub)?.0.name };
        let was = self.update(|data| std::mem::replace(&mut data.hub, hub.into()))?;
        if was != hub {
            self.log.add(json!({"action": "WireGuard hub chosen", "notes": [name], "result": "ok"}));
        }
        Ok(json!({}))
    }

    /// What would happen. Nothing is sent to a router.
    pub(crate) fn plan(&self, b: &Value) -> Res<Value> {
        let ids: Vec<&str> = b["devices"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if text(b, "kind") == "firmware" {
            let [id] = ids[..] else { return fail(400, "input", "Firmware is upgraded on one router at a time") };
            let (d, _) = self.device(id)?;
            let info = self.status.update_of(id);
            if info["firmware-available"] != true {
                return Ok(json!({"steps": [], "excluded": [], "warnings": [], "problem": "No newer firmware is known. Check for updates first"}));
            }
            let step = json!({"device": id, "client": self.client_name(&d.client), "name": d.name, "from": info["firmware"][0], "to": info["firmware"][1], "role": "normal",
                "copied": update::hands_over_files(text(&info, "installed"))});
            return Ok(json!({"steps": [step], "excluded": [], "warnings": [], "problem": null}));
        }
        let data = self.store().data.clone();
        let client = |id: &str| data.clients.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default();
        let all: Vec<_> = data
            .devices
            .iter()
            .map(|d| update::Candidate {
                id: d.id.clone(),
                client: client(&d.client),
                name: d.name.clone(),
                wireguard: d.label.to_lowercase().replace(' ', "").contains("wireguard"),
                ticked: ids.contains(&d.id.as_str()),
                info: self.status.update_of(&d.id),
            })
            .collect();
        Ok(update::plan(&all, text(b, "test"), &data.hub))
    }

    /// Starts exactly what was confirmed, or nothing.
    pub(crate) fn start_queue(self: &Arc<App>, b: &Value) -> Res<Value> {
        let plan = self.plan(b)?;
        if let Some(p) = plan["problem"].as_str() {
            return fail(400, "input", p);
        }
        let mut todo = plan["steps"].as_array().cloned().unwrap_or_default();
        let short = |s: &Value| (s["device"].clone(), s["from"].clone(), s["to"].clone());
        let confirmed: Vec<_> = b["steps"].as_array().into_iter().flatten().map(short).collect();
        if todo.iter().map(short).collect::<Vec<_>>() != confirmed {
            return fail(409, "conflict", "The plan is no longer the one you confirmed. Nothing was started. Look at it again");
        }
        for s in &mut todo {
            s["state"] = "waiting".into();
            s["text"] = "".into();
        }
        let kind = if text(b, "kind") == "firmware" { "firmware" } else { "routeros" };
        let run = random_id('q');
        self.queue.change(|q| {
            if active(q) {
                return fail(409, "busy", "Another update is running. Nothing was started");
            }
            let mut jobs = self.jobs.lock().unwrap();
            if let Some((s, what)) = todo.iter().find_map(|s| Some((s, jobs.get(text(s, "device"))?))) {
                return fail(409, "busy", format!("{what} is running on {}. Nothing was started", text(s, "name")));
            }
            jobs.extend(todo.iter().map(|s| (text(s, "device").to_string(), "An update".to_string())));
            *q = json!({"run": run, "kind": kind, "started": unix_now(), "ended": null, "stopped": false, "steps": todo});
            Ok(())
        })?;
        let order: Vec<String> = todo.iter().map(|s| format!("{} / {} {} → {}", text(s, "client"), text(s, "name"), text(s, "from"), text(s, "to"))).collect();
        self.log.add(json!({"action": format!("{} started", title(kind)), "notes": order, "result": "ok"}));
        let app = self.clone();
        let user = crate::log::user();
        std::thread::spawn(move || app.run_queue(&run, kind, user));
        Ok(self.queue.view())
    }

    /// The router being updated finishes, the others are cancelled.
    pub(crate) fn stop_queue(&self) -> Res<Value> {
        self.queue.change(|q| {
            if !active(q) {
                return fail(409, "conflict", "No update is running any more");
            }
            q["stopped"] = true.into();
            Ok(())
        })?;
        let left = self.cancel("Cancelled with Stop");
        self.log.add(json!({"action": "update queue stopped by the user", "notes": left, "result": "ok"}));
        Ok(self.queue.view())
    }

    /// Cancels what is waiting and returns the names.
    fn cancel(&self, why: &str) -> Vec<String> {
        let left: Vec<(String, String)> = self.queue.change(|q| {
            let waiting = steps(q).filter(|s| s["state"] == "waiting");
            waiting
                .map(|s| {
                    s["state"] = "cancelled".into();
                    s["text"] = why.into();
                    (text(s, "device").to_string(), text(s, "name").to_string())
                })
                .collect()
        });
        let mut jobs = self.jobs.lock().unwrap();
        left.into_iter()
            .map(|(id, name)| {
                jobs.remove(&id);
                name
            })
            .collect()
    }

    /// `run` is the queue this thread belongs to. While it looks at the last router again, a new one may have started.
    fn run_queue(&self, run: &str, kind: &str, user: Option<String>) {
        loop {
            let next = self.queue.change(|q| {
                if q["run"] != run {
                    return None;
                }
                let s = steps(q).find(|s| s["state"] == "waiting")?;
                s["state"] = "running".into();
                s["text"] = "Checking".into();
                s["since"] = unix_now().into();
                Some(s.clone())
            });
            let Some(step) = next else { break };
            let id = text(&step, "device");
            // The log names who started the update, but not for the checks at the end.
            let acting = crate::log::acting(user.clone());
            let result = catch_unwind(AssertUnwindSafe(|| self.update_one(&step, kind))).unwrap_or_else(|_| fail(500, "local", "Internal error"));
            // Without an answer nobody knows whether the router did it.
            let bad = if result.as_ref().is_err_and(|(_, e)| e["kind"] == "unknown") { "unknown" } else { "failed" };
            let result = result.map_err(|(_, e)| {
                let parts = [text(&e, "error"), text(&e, "hint")];
                parts.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(". ")
            });
            self.log.add(json!({"action": title(kind), "client": step["client"], "device": step["name"],
                "notes": result.as_ref().map(|t| json!([t])).unwrap_or_default(), "result": result.as_ref().map_or_else(|e| e.as_str(), |_| "ok")}));
            // Cancelled first, so that the next one cannot start.
            if result.is_err() {
                let left = self.cancel(&format!("Not started, because {} failed", text(&step, "name")));
                if !left.is_empty() {
                    self.log.add(json!({"action": "update queue stopped after a failure", "notes": left, "result": "The others were not started"}));
                }
            }
            match &result {
                Ok(t) => self.queue.set(id, "updated", t),
                Err(e) => self.queue.set(id, bad, e),
            }
            self.jobs.lock().unwrap().remove(id);
            drop(acting);
            // The cards show the new version soon.
            let _ = self.check(id);
            let _ = self.check_update(id);
        }
    }

    fn update_one(&self, step: &Value, kind: &str) -> Res<String> {
        let (id, from, to) = (text(step, "device"), text(step, "from"), text(step, "to"));
        let stage = |what: &str| self.queue.set(id, "running", what);
        let (d, _) = self.device(id)?;
        let c = Client::new(&d, self.limits.answer);
        let other = |new: &str| fail(409, "conflict", format!("Not updated: the router now offers {new}, but {to} was confirmed"));
        if kind == "firmware" {
            match update::firmware(&c).map_err(describe)? {
                Some((now, _)) if now == to => return Ok(format!("The firmware is already {to}")),
                Some((_, new)) if new == to => {}
                Some((_, new)) => return other(&new),
                None => return fail(400, "input", "Not updated: this router has no firmware to upgrade"),
            }
        } else {
            let now = update::check(&c, "", &self.limits)?;
            if now["installed"] == to {
                return Ok(format!("It is already on {to}"));
            }
            if now["self"] != true {
                return fail(502, "router", format!("Not updated. {}", text(&now, "note")));
            }
            if let Some(why) = update::why_not(text(&now, "installed"), text(&now, "latest")) {
                return fail(400, "input", format!("Not updated: {why}"));
            }
            if now["latest"] != to {
                return other(text(&now, "latest"));
            }
        }
        // Without both backups nothing is updated. There is no way around this.
        for b in [Kind::Backup, Kind::Rsc] {
            stage(&format!("Saving {}", b.title()));
            self.back_up(&d, &c, b).map_err(|(status, mut e)| {
                e["error"] = format!("Not updated, because the {} failed: {}", b.title(), text(&e, "error")).into();
                (status, e)
            })?;
        }
        if kind == "firmware" {
            stage("Writing the firmware");
            update::upgrade_firmware(&c, &self.limits)?;
        } else {
            stage("Downloading RouterOS");
            update::download(&c, to, &self.limits)?;
        }
        stage("Waiting for the restart");
        update::restart(&c)?;
        // Each time a new connection, because the old ones end with the restart.
        let version = || {
            let c = Client::new(&d, self.limits.answer.min(Duration::from_secs(10)));
            if kind == "firmware" { Ok(update::firmware(&c)?.map(|f| f.0).unwrap_or_default()) } else { update::installed(&c) }
        };
        update::wait_for(version, from, to, &self.limits)?;
        Ok(format!("{from} → {to}"))
    }
}
