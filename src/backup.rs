//! RSC and BACKUP files: made on the router, waited for, and copied to this server where the version allows it.
//! The bin on the page deletes one copy on this server at a time. Automatic backups delete only their own oldest copies.
use crate::api::{describe, download_named, fail, list, router, text, written, Res};
use crate::client::{Client, Error};
use crate::config::Limits;
use crate::files::{private_dir, private_options, private_write, random_id};
use crate::log::{unix_now, utc_now};
use crate::store::Device;
use crate::update::hands_over_files;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Writing the file can take long on small routers.
const SLOW: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Backup,
    Rsc,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "backup" => Some(Kind::Backup),
            "rsc" => Some(Kind::Rsc),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Backup => "BACKUP",
            Kind::Rsc => "RSC",
        }
    }

    pub fn ending(self) -> &'static str {
        match self {
            Kind::Backup => "backup",
            Kind::Rsc => "rsc",
        }
    }
}

/// A finished file on the router, with its bytes when the router could hand them over.
pub struct Made {
    pub file: String,
    pub data: Option<Vec<u8>>,
}

/// Saves one file on the router and reads it back. From RouterOS 7.13 on, a file that does not arrive whole is an error.
/// Older versions cannot hand over larger files, so there the file may stay on the router.
/// With `leave` false, the file is deleted on the router in every case. Otherwise automatic backups would fill its memory.
pub fn make(c: &Client, kind: Kind, limits: &Limits, leave: bool) -> Res<Made> {
    let version = router(c.get("system/resource"))?;
    let reads_files = hands_over_files(text(&version, "version"));
    let identity = router(c.get("system/identity"))?;
    let name = clean(text(&identity, "name"), "router");
    let files = router(c.get("file?.proplist=.id,name,type,size"))?;
    // Routers with a `flash` folder keep everything outside it in memory, where a restart deletes it.
    let flash = list(&files).any(|f| f["name"] == "flash" && text(f, "type") == "directory");
    // Short: the router name and the date as ddmmyy (UTC). A second file on the same day gets -2, -3 and so on.
    let first = format!("{}{name}-{}", if flash { "flash/" } else { "" }, short_date(&utc_now()));
    let taken = |n: &str| list(&files).any(|f| f["name"] == format!("{n}.{}", kind.ending()));
    let base = (1..).map(|n| if n == 1 { first.clone() } else { format!("{first}-{n}") }).find(|n| !taken(n)).unwrap();
    let (path, key) = match kind {
        Kind::Backup => ("system/backup/save", "name"),
        Kind::Rsc => ("export", "file"),
    };
    written(c.call_wait("POST", path, Some(&json!({key: base})), false, SLOW.max(limits.answer)))?;
    let file = format!("{base}.{}", kind.ending());
    let got = wait_for(c, &file, limits).map(|_| download_named(c, &file));
    if !leave {
        remove_named(c, &file);
    }
    match got? {
        Ok(data) if data.is_empty() => fail(502, "router", format!("{file} arrived empty")),
        Ok(data) => Ok(Made { file, data: Some(data) }),
        Err(_) if !reads_files => Ok(Made { file, data: None }),
        Err((status, mut e)) => {
            e["error"] = format!("{file} was saved on the router, but could not be copied here: {}", text(&e, "error")).into();
            Err((status, e))
        }
    }
}

/// Deletes a file that this program just made. A failure is left alone: the backup itself is what counts.
fn remove_named(c: &Client, name: &str) {
    let gone = |body: Value| c.call("POST", "file/remove", Some(&body), false).is_ok();
    let Ok(files) = c.get("file?.proplist=.id,name") else { return };
    let Some(f) = list(&files).find(|f| f["name"] == name) else { return };
    // Where the id is not accepted, the full name is.
    if !gone(json!({".id": f[".id"]})) && !gone(json!({"numbers": name})) {
        eprintln!("{name} could not be deleted on the router after its backup");
    }
}

/// The router writes in the background. The file is finished when it is not empty and has the same size twice.
fn wait_for(c: &Client, file: &str, limits: &Limits) -> Res<()> {
    let end = Instant::now() + limits.file_wait;
    let mut last = String::new();
    loop {
        let files = c.get("file?.proplist=.id,name,type,size").map_err(|e| match e {
            Error::Net { message, .. } => describe(Error::Net { message: format!("The connection was lost while {file} was written: {message}"), sent: false }),
            e => describe(e),
        })?;
        let found = list(&files).find(|f| f["name"] == file);
        let size = found.map_or("", |f| text(f, "size"));
        if size == last && size.contains(|c: char| ('1'..='9').contains(&c)) {
            return Ok(());
        }
        if Instant::now() > end {
            let secs = limits.file_wait.as_secs();
            return fail(502, "router", match found {
                Some(_) => format!("{file} is still empty or being written after {secs} seconds"),
                None => format!("{file} did not appear in Files within {secs} seconds"),
            });
        }
        last = size.into();
        std::thread::sleep(limits.file_poll);
    }
}

/// `2026-12-21T01:28:30Z` becomes `211226`.
pub fn short_date(utc: &str) -> String {
    let d = |r: std::ops::Range<usize>| utc.get(r).unwrap_or("00");
    format!("{}{}{}", d(8..10), d(5..7), d(2..4))
}

/// Letters that every system accepts in a file name.
fn clean(s: &str, empty: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(40).collect();
    if s.is_empty() { empty.into() } else { s }
}

/// The copies on this server: one folder per client, and `index.json`, which says which file belongs to which router.
pub struct Shelf {
    dir: PathBuf,
    index: Mutex<Vec<Value>>,
}

impl Shelf {
    pub fn open(data: &Path) -> Result<Shelf, String> {
        let dir = data.join("backups");
        private_dir(&dir)?;
        let file = dir.join("index.json");
        let index = match std::fs::read(&file) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{} is damaged: {e}. Move it away to start with an empty list; the backups themselves stay", file.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("Cannot read {}: {e}", file.display())),
        };
        Ok(Shelf { dir, index: Mutex::new(index) })
    }

    /// Writes a new file, never over an old one. `timer`: the automatic backup that made it, which may later delete it.
    pub fn keep(&self, d: &Device, client_name: &str, kind: Kind, file: &str, data: &[u8], timer: Option<&str>) -> Res<Value> {
        let mut index = self.index.lock().unwrap();
        self.write(&mut index, d, client_name, kind, file, data, timer)
            .or_else(|e| fail(500, "local", format!("{file} was made on the router, but not saved on this server: {e}")))
    }

    #[allow(clippy::too_many_arguments)]
    fn write(&self, index: &mut Vec<Value>, d: &Device, client_name: &str, kind: Kind, file: &str, data: &[u8], timer: Option<&str>) -> Result<Value, String> {
        // The folder is found by the client's ID, so a new name does not start a second one.
        let start = format!("{}-", d.client);
        let there = std::fs::read_dir(&self.dir).map_err(|e| e.to_string())?.flatten().filter_map(|f| f.file_name().into_string().ok()).find(|n| n.starts_with(&start));
        let folder = there.unwrap_or_else(|| start + &clean(client_name, "client"));
        private_dir(&self.dir.join(&folder))?;
        let name = file.rsplit('/').next().unwrap_or(file);
        let (stem, end) = name.rsplit_once('.').unwrap_or((name, ""));
        let mut n = 1;
        let (local, mut f) = loop {
            let local = if n == 1 { name.to_string() } else { format!("{stem}-{n}.{end}") };
            match private_options().write(true).create_new(true).open(self.dir.join(&folder).join(&local)) {
                Ok(f) => break (local, f),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
                Err(e) => return Err(e.to_string()),
            }
        };
        let path = self.dir.join(&folder).join(&local);
        let done = f.write_all(data).and_then(|_| f.sync_all());
        drop(f);
        let mut entry = json!({"id": random_id('b'), "time": unix_now(), "kind": kind.ending(), "name": local, "folder": folder, "size": data.len(),
            "client": d.client, "device": d.id, "client-name": client_name, "device-name": d.name});
        if let Some(t) = timer {
            entry["timer"] = t.into();
        }
        index.push(entry.clone());
        let saved = done.map_err(|e| e.to_string())
            .and_then(|_| private_write(&self.dir.join("index.json"), serde_json::to_string_pretty(&*index).unwrap().as_bytes()));
        if let Err(e) = saved {
            // No half backup, and none that the list does not know.
            index.pop();
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        Ok(entry)
    }

    fn path(&self, e: &Value) -> PathBuf {
        self.dir.join(text(e, "folder")).join(text(e, "name"))
    }

    /// Newest first. Files that somebody removed from the disk are left out.
    /// Only copies of routers for which `mine` says yes.
    pub fn list(&self, mine: impl Fn(&str) -> bool) -> Value {
        let index = self.index.lock().unwrap();
        let files: Vec<&Value> = index.iter().rev().filter(|e| self.path(e).is_file() && mine(e["device"].as_str().unwrap_or(""))).collect();
        json!({"files": files, "bytes": files.iter().filter_map(|e| e["size"].as_u64()).sum::<u64>(), "folder": self.dir.display().to_string()})
    }

    /// The router a copy belongs to.
    pub fn device_of(&self, id: &str) -> Option<String> {
        self.index.lock().unwrap().iter().find(|e| e["id"] == id)?["device"].as_str().map(String::from)
    }

    /// Time of the newest copy of this router.
    pub fn newest(&self, device: &str) -> Option<u64> {
        let index = self.index.lock().unwrap();
        index.iter().rev().find(|e| e["device"] == device && self.path(e).is_file())?["time"].as_u64()
    }

    /// Deletes one copy on this server, never the file on the router. Returns what the list said about it.
    pub fn remove(&self, id: &str) -> Res<Value> {
        let mut index = self.index.lock().unwrap();
        let Some(at) = index.iter().position(|e| e["id"] == id) else { return fail(404, "input", "This backup is no longer on this server") };
        match std::fs::remove_file(self.path(&index[at])) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return fail(500, "local", format!("This backup cannot be deleted: {e}")),
            _ => {}
        }
        let gone = index.remove(at);
        // When only the list cannot be saved, the next start still leaves the missing file out.
        if let Err(e) = private_write(&self.dir.join("index.json"), serde_json::to_string_pretty(&*index).unwrap().as_bytes()) {
            eprintln!("{e}");
        }
        Ok(gone)
    }

    /// How many copies of this automatic backup are here.
    pub fn count_of(&self, timer: &str) -> usize {
        self.index.lock().unwrap().iter().filter(|e| e["timer"] == timer && self.path(e).is_file()).count()
    }

    /// Deletes the oldest copies that this automatic backup made of one router, until `keep` of this kind are left.
    pub fn keep_newest(&self, timer: &str, device: &str, kind: Kind, keep: usize) {
        let own: Vec<String> = {
            let index = self.index.lock().unwrap();
            let mine = |e: &&Value| e["timer"] == timer && e["device"] == device && e["kind"] == kind.ending() && self.path(e).is_file();
            index.iter().filter(mine).map(|e| text(e, "id").to_string()).collect()
        };
        for id in own.iter().take(own.len().saturating_sub(keep)) {
            if let Err((_, e)) = self.remove(id) {
                eprintln!("{}", text(&e, "error"));
            }
        }
    }

    pub fn read(&self, id: &str) -> Res<Vec<u8>> {
        let index = self.index.lock().unwrap();
        let Some(e) = index.iter().find(|e| e["id"] == id) else { return fail(404, "input", "Unknown backup") };
        let data = std::fs::read(self.path(e)).or_else(|e| fail(500, "local", format!("This backup cannot be read: {e}")))?;
        if Some(data.len() as u64) != e["size"].as_u64() {
            return fail(500, "local", "This backup no longer has its original size, so it is not handed out");
        }
        Ok(data)
    }
}

#[cfg(test)]
mod short_name {
    #[test]
    fn date_is_ddmmyy() {
        assert_eq!(super::short_date("2026-12-21T01:28:30Z"), "211226");
        assert_eq!(super::short_date("2027-01-05T23:59:59Z"), "050127");
    }
}
