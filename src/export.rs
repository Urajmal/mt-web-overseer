//! Export and import of all routers with their usernames and passwords, as one encrypted file.
//!
//! The file is JSON. Its content is encrypted with ChaCha20-Poly1305. The key for that is made with Argon2id
//! from the export key, which the page makes at the export and shows once. Without the export key, the file is useless.
use crate::api::{fail, list, text, App, Res};
use crate::files::{random, random_id};
use crate::store::{Customer, Data, Device, Proto};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{prelude::BASE64_STANDARD, Engine};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN};
use serde_json::{json, Value};

pub const FORMAT: &str = "mt-web-overseer-routers";
/// Letters and digits that cannot be mistaken for each other: no 0, O, 1, I, L.
const LETTERS: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const GROUPS: usize = 5;
const MEMORY: u32 = 19 * 1024;
const PASSES: u32 = 2;

/// A new export key: five groups of five, about 124 bits.
pub fn new_key() -> String {
    let mut out = String::new();
    while out.len() < GROUPS * 6 - 1 {
        // Bytes above the last whole multiple are skipped, so every letter is equally likely.
        for b in random::<32>() {
            if (b as usize) < 256 - 256 % LETTERS.len() && out.len() < GROUPS * 6 - 1 {
                if out.len() % 6 == 5 {
                    out.push('-');
                }
                out.push(LETTERS[b as usize % LETTERS.len()] as char);
            }
        }
    }
    out
}

/// As typed: spaces, dashes and small letters do not matter.
fn clean(key: &str) -> String {
    key.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect()
}

fn cipher(key: &str, salt: &[u8], memory: u32, passes: u32) -> Result<LessSafeKey, String> {
    let params = Params::new(memory, passes, 1, Some(32)).map_err(|e| e.to_string())?;
    let mut raw = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params).hash_password_into(clean(key).as_bytes(), salt, &mut raw).map_err(|e| e.to_string())?;
    Ok(LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &raw).expect("32 bytes")))
}

/// The file for `plain`.
pub fn seal(plain: &Value, key: &str) -> Result<Value, String> {
    let salt = random::<16>();
    let nonce = random::<NONCE_LEN>();
    let mut data = plain.to_string().into_bytes();
    cipher(key, &salt, MEMORY, PASSES)?
        .seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(FORMAT.as_bytes()), &mut data)
        .map_err(|_| "Encryption failed".to_string())?;
    Ok(json!({"format": FORMAT, "version": 1, "program": format!("MikroTik Web Overseer {}", env!("CARGO_PKG_VERSION")), "made": crate::log::utc_now(),
        "kdf": {"name": "argon2id", "memory-kib": MEMORY, "passes": PASSES, "lanes": 1, "salt": BASE64_STANDARD.encode(salt)},
        "cipher": "chacha20-poly1305", "nonce": BASE64_STANDARD.encode(nonce), "data": BASE64_STANDARD.encode(data)}))
}

/// The content of a file, with the export key it was made with.
pub fn open(file: &Value, key: &str) -> Result<Value, String> {
    if file["format"] != FORMAT {
        return Err("This is not an export file of MikroTik Web Overseer".into());
    }
    if file["version"] != 1 || file["cipher"] != "chacha20-poly1305" || file["kdf"]["name"] != "argon2id" {
        return Err("This export file was made by a newer version. Update this webpage first".into());
    }
    if clean(key).len() != GROUPS * 5 {
        return Err(format!("The export key has {} letters and digits, like ABCDE-FGHJK-MNPQR-STUVW-XYZ23", GROUPS * 5));
    }
    let b64 = |v: &Value| BASE64_STANDARD.decode(v.as_str().unwrap_or("")).map_err(|_| "The export file is damaged".to_string());
    let (salt, nonce, mut data) = (b64(&file["kdf"]["salt"])?, b64(&file["nonce"])?, b64(&file["data"])?);
    // Not more than this server would use itself, so that a file cannot make it work for minutes.
    let number = |k: &str, max: u64| file["kdf"][k].as_u64().filter(|n| (1..=max).contains(n)).map(|n| n as u32).ok_or("The export file is damaged");
    let key = cipher(key, &salt, number("memory-kib", 64 * 1024)?, number("passes", 8)?)?;
    let nonce = Nonce::try_assume_unique_for_key(&nonce).map_err(|_| "The export file is damaged")?;
    let plain = key
        .open_in_place(nonce, Aad::from(FORMAT.as_bytes()), &mut data)
        .map_err(|_| "Wrong export key, or the file was changed. Use the key that was shown when this file was made")?;
    serde_json::from_slice(plain).map_err(|_| "The export file is damaged".into())
}

/// Everything about the routers, with passwords.
pub fn content(data: &Data) -> Value {
    let devices: Vec<Value> = data
        .devices
        .iter()
        .map(|d| {
            let mut v = d.public();
            v.as_object_mut().unwrap().shift_remove("encrypted");
            v["password"] = d.password.clone().into();
            v
        })
        .collect();
    json!({"clients": data.clients.iter().map(|c| json!({"id": c.id, "name": c.name})).collect::<Vec<_>>(), "devices": devices,
        "hub": data.hub, "basic": data.basic})
}

/// A short text from the file: at most 100 characters, without control characters.
fn short(v: &Value, key: &str) -> Result<String, String> {
    let s = text(v, key).trim();
    if s.chars().count() > 100 || s.chars().any(char::is_control) {
        return Err(format!("The {key} \"{}\" in the export file is too long or has unusual characters", s.chars().take(30).collect::<String>()));
    }
    Ok(s.to_string())
}

fn good_id(id: &str, prefix: char) -> bool {
    id.len() > 1 && id.len() <= 40 && id.starts_with(prefix) && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Reads the routers of an export, checking every field like the device form does.
fn read(v: &Value) -> Result<Data, String> {
    let mut data = Data::default();
    for c in list(&v["clients"]) {
        let name = short(c, "name")?;
        if name.is_empty() {
            return Err("A client in the export file has no name".into());
        }
        let id = Some(text(c, "id").to_string()).filter(|i| good_id(i, 'c')).unwrap_or_else(|| random_id('c'));
        data.clients.push(Customer { id, name });
    }
    for d in list(&v["devices"]) {
        let name = short(d, "name")?;
        let proto = Proto::parse(text(d, "proto")).ok_or_else(|| format!("Router \"{name}\" has an unknown protocol"))?;
        let host = short(d, "host")?;
        if host.is_empty() || !host.bytes().all(|c| c.is_ascii_alphanumeric() || b".-:_".contains(&c)) {
            return Err(format!("Router \"{name}\" has no usable address"));
        }
        let port = d["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0).unwrap_or(proto.port());
        let client = text(d, "client");
        if !data.clients.iter().any(|c| c.id == client) {
            return Err(format!("Router \"{name}\" belongs to no client of the export file"));
        }
        let password = text(d, "password");
        if password.len() > 1024 {
            return Err(format!("The password of router \"{name}\" is too long"));
        }
        data.devices.push(Device {
            id: Some(text(d, "id").to_string()).filter(|i| good_id(i, 'd')).unwrap_or_else(|| random_id('d')),
            name: if name.is_empty() { host.clone() } else { name },
            client: client.into(),
            location: short(d, "location")?,
            // Empty in files from before 0.9.0. A router that is here already then keeps its type.
            kind: text(d, "type").into(),
            label: short(d, "label")?,
            host,
            port,
            proto,
            user: short(d, "user")?,
            password: password.into(),
            fingerprint: d["fingerprint"].as_str().filter(|f| proto.encrypted() && f.len() == 64 && f.bytes().all(|b| b.is_ascii_hexdigit())).map(String::from),
        });
    }
    let ids: std::collections::HashSet<&str> = data.devices.iter().map(|d| d.id.as_str()).collect();
    if ids.len() != data.devices.len() {
        return Err("The export file has two routers with the same id".into());
    }
    data.hub = text(v, "hub").into();
    if v["basic"].is_object() {
        data.basic = v["basic"].clone();
    }
    // Files of 0.12.1 and older also have the user of the Basic settings, which is gone.
    if let Some(b) = data.basic.as_object_mut() {
        b.shift_remove("user");
    }
    Ok(data)
}

/// What happens with each router of the file: `new`, or the name of the router here that it replaces.
fn merged(now: &Data, from: &Data) -> (Data, Vec<Value>) {
    let mut out = now.clone();
    let mut said = Vec::new();
    for d in &from.devices {
        let client_name = from.clients.iter().find(|c| c.id == d.client).map(|c| c.name.clone()).unwrap_or_default();
        // The client with the same name is used, else a new one.
        let client = match out.clients.iter().find(|c| c.name.to_lowercase() == client_name.to_lowercase()) {
            Some(c) => c.id.clone(),
            None => {
                let id = if out.clients.iter().any(|c| c.id == d.client) { random_id('c') } else { d.client.clone() };
                out.clients.push(Customer { id: id.clone(), name: client_name.clone() });
                id
            }
        };
        let mut new = d.clone();
        new.client = client;
        // The same router: the same id, or the same address and port.
        let at = out.devices.iter().position(|x| x.id == d.id).or_else(|| out.devices.iter().position(|x| x.host.eq_ignore_ascii_case(&d.host) && x.port == d.port));
        let what = match at {
            Some(i) => {
                let old = out.devices[i].name.clone();
                new.id = out.devices[i].id.clone();
                if new.kind.is_empty() {
                    new.kind = out.devices[i].kind.clone();
                }
                out.devices[i] = new.clone();
                json!(old)
            }
            None => {
                if out.devices.iter().any(|x| x.id == new.id) {
                    new.id = random_id('d');
                }
                out.devices.push(new.clone());
                json!("new")
            }
        };
        said.push(json!({"name": new.name, "client": client_name, "location": new.location, "host": new.host, "port": new.port, "replaces": what}));
    }
    if out.hub.is_empty() && out.devices.iter().any(|d| d.id == from.hub) {
        out.hub = from.hub.clone();
    }
    if out.basic.as_object().is_none_or(|b| b.is_empty()) {
        out.basic = from.basic.clone();
    }
    (out, said)
}

impl App {
    /// Without `key`: only a new export key, which the page shows and asks to be typed again. With it: the file.
    pub(crate) fn export(&self, b: &Value) -> Res<Value> {
        let key = text(b, "key");
        if key.is_empty() {
            return Ok(json!({"key": new_key()}));
        }
        let key = clean(key);
        if key.len() != GROUPS * 5 || !key.bytes().all(|c| LETTERS.contains(&c)) {
            return fail(400, "input", "This is not an export key made by this page");
        }
        let data = self.store().data.clone();
        let file = seal(&content(&data), &key).or_else(|e| fail(500, "local", e))?;
        let date = &crate::log::utc_now()[..10];
        self.log.add(json!({"action": "routers exported", "notes": [format!("{} routers of {} clients, with passwords", data.devices.len(), data.clients.len())], "result": "ok"}));
        Ok(json!({"file": serde_json::to_string_pretty(&file).unwrap(), "name": format!("mt-web-overseer-routers-{date}.mtwo"),
            "routers": data.devices.len(), "clients": data.clients.len()}))
    }

    /// `check`: only says what would happen. `replace`: all routers here are replaced by the ones in the file.
    pub(crate) fn import(&self, b: &Value) -> Res<Value> {
        let file: Value = serde_json::from_str(text(b, "file")).or_else(|_| fail(400, "input", "This is not an export file of MikroTik Web Overseer"))?;
        let plain = open(&file, text(b, "key")).or_else(|e| fail(400, "input", e))?;
        let from = read(&plain).or_else(|e| fail(400, "input", e))?;
        let replace = text(b, "mode") == "replace";
        let now = self.store().data.clone();
        let (data, said) = if replace {
            let said = from.devices.iter().map(|d| {
                let client = from.clients.iter().find(|c| c.id == d.client).map(|c| c.name.clone()).unwrap_or_default();
                json!({"name": d.name, "client": client, "location": d.location, "host": d.host, "port": d.port, "replaces": "new"})
            });
            (from.clone(), said.collect())
        } else {
            merged(&now, &from)
        };
        let gone: Vec<&Device> = if replace { now.devices.iter().filter(|d| !data.devices.iter().any(|x| x.id == d.id)).collect() } else { Vec::new() };
        let answer = json!({"routers": said, "removed": gone.iter().map(|d| &d.name).collect::<Vec<_>>(), "made": file["made"], "program": file["program"]});
        if b["check"] == true {
            return Ok(answer);
        }
        if self.queue.view()["active"] == true {
            return fail(409, "busy", "Routers are being updated. Import when that is finished");
        }
        now.devices.iter().filter(|d| data.devices.iter().any(|x| x.id == d.id) || replace).try_for_each(|d| self.idle(&d.id))?;
        self.update(|d| *d = data.clone())?;
        // Every router is asked again with what was imported.
        self.clients.lock().unwrap().clear();
        now.devices.iter().for_each(|d| self.status.forget(&d.id));
        let changed = said.iter().filter(|s| s["replaces"] != "new").count();
        self.log.add(json!({"action": "routers imported", "notes": [format!("{} new, {} replaced, {} removed{}", said.len() - changed, changed, gone.len(),
            if replace { ", all routers replaced" } else { "" })], "result": "ok"}));
        Ok(answer)
    }
}
