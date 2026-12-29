//! The saved clients and devices. Router passwords are encrypted with the key in `secret.key`.
use crate::files::{private_dir, private_write, random};
use base64::{prelude::BASE64_STANDARD, Engine};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Proto {
    Https,
    Http,
    ApiSsl,
    Api,
}

impl Proto {
    pub const ALL: [Proto; 4] = [Proto::Https, Proto::Http, Proto::ApiSsl, Proto::Api];

    pub fn name(self) -> &'static str {
        ["https", "http", "api-ssl", "api"][self as usize]
    }
    pub fn port(self) -> u16 {
        [443, 80, 8729, 8728][self as usize]
    }
    pub fn parse(s: &str) -> Option<Proto> {
        Proto::ALL.into_iter().find(|p| p.name() == s)
    }
    pub fn encrypted(self) -> bool {
        matches!(self, Proto::Https | Proto::ApiSsl)
    }
}

#[derive(Clone)]
pub struct Customer {
    pub id: String,
    pub name: String,
}

#[derive(Clone)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// Id of the client (customer) it belongs to.
    pub client: String,
    pub location: String,
    /// What it is: `router`, `ap` or `switch`. Only for the page; every kind is asked the same way.
    pub kind: String,
    /// How it is reached, such as WireGuard or Public IP or Cloud address. Free text.
    pub label: String,
    pub host: String,
    pub port: u16,
    pub proto: Proto,
    pub user: String,
    pub password: String,
    pub fingerprint: Option<String>,
}

/// The device types of the page. Lists saved before 0.9.0 have none: those are routers.
pub const KINDS: [&str; 3] = ["router", "ap", "switch"];

/// A known device type, or `router`.
pub fn kind_or_router(s: &str) -> &'static str {
    KINDS.into_iter().find(|k| *k == s).unwrap_or("router")
}

impl Device {
    /// What the page may see: everything except the password.
    pub fn public(&self) -> Value {
        json!({"id": self.id, "name": self.name, "client": self.client, "location": self.location, "type": kind_or_router(&self.kind), "label": self.label,
               "host": self.host, "port": self.port, "proto": self.proto.name(), "encrypted": self.proto.encrypted(),
               "user": self.user, "fingerprint": self.fingerprint})
    }
}

#[derive(Clone)]
pub struct Data {
    pub clients: Vec<Customer>,
    pub devices: Vec<Device>,
    /// The form of Basic settings.
    pub basic: Value,
    /// The router that the WireGuard tunnels end on: its ID, `none` for one that is not in this list, or empty.
    pub hub: String,
    /// Names that the user gave to addresses on the internet: address to name.
    pub names: Map<String, Value>,
}

impl Data {
    /// Removes the clients that have no device any more.
    pub fn drop_empty_clients(&mut self) {
        self.clients.retain(|c| self.devices.iter().any(|d| d.client == c.id));
    }
}

impl Default for Data {
    fn default() -> Data {
        Data { clients: Vec::new(), devices: Vec::new(), basic: crate::basic::default_form(), hub: String::new(), names: Map::new() }
    }
}

/// The connection label that version 0.5.2 renamed, and its new text.
pub const OLD_LABEL: &str = "Public IP";
pub const NEW_LABEL: &str = "Public IP or Cloud address";
/// Written by every save. Without it, saved labels "Public IP" are renamed once when the file is read.
const RENAMED: &str = "public-ip-renamed";

pub struct Store {
    file: PathBuf,
    key: Key,
    pub data: Data,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store, String> {
        private_dir(dir)?;
        let file = dir.join("devices.json");
        let broken = |e: String| format!("Cannot read {}: {e}", file.display());
        let saved: Value = if file.exists() {
            let raw = std::fs::read(&file).map_err(|e| broken(e.to_string()))?;
            serde_json::from_slice(&raw).map_err(|e| broken(e.to_string()))?
        } else {
            json!({"version": 2, "clients": [], "devices": []})
        };
        if saved.is_array() {
            return Err(broken("it was made by the older Windows version, and its passwords cannot be read here. \
                Move the file away and add the devices again. It was not changed".into()));
        }
        let (Some(clients), Some(devices), Some(2)) = (saved["clients"].as_array(), saved["devices"].as_array(), saved["version"].as_u64())
        else {
            return Err(broken("it does not look like a device list of this program".into()));
        };
        let key = Key::open(dir, !devices.is_empty())?;
        let mut data = Data::default();
        for c in clients {
            let s = |k: &str| c[k].as_str().map(String::from).ok_or_else(|| broken(format!("a client has no {k}")));
            data.clients.push(Customer { id: s("id")?, name: s("name")? });
        }
        for d in devices {
            let s = |k: &str| d[k].as_str().unwrap_or("").to_string();
            let proto = Proto::parse(&s("proto")).ok_or_else(|| broken(format!("device \"{}\" has an unknown protocol", s("name"))))?;
            let password = key.decrypt(&s("id"), &s("password")).ok_or_else(|| {
                format!("The password of \"{}\" in {} cannot be decrypted. Either {} does not belong to this device list, \
                    or the list was edited. Restore both files from the same backup", s("name"), file.display(), dir.join("secret.key").display())
            })?;
            let port = d["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0);
            data.devices.push(Device {
                id: s("id"),
                name: s("name"),
                client: s("client"),
                location: s("location"),
                kind: kind_or_router(&s("type")).into(),
                label: s("label"),
                host: s("host"),
                port: port.unwrap_or(proto.port()),
                proto,
                user: s("user"),
                password,
                fingerprint: d["fingerprint"].as_str().map(String::from),
            });
        }
        data.hub = saved["hub"].as_str().unwrap_or("").into();
        data.names = saved["names"].as_object().cloned().unwrap_or_default();
        if saved["basic"].is_object() {
            data.basic = saved["basic"].clone();
        }
        // Until 0.12.1, Basic settings had a user with a password. Both are deleted here, because nothing uses them any more.
        let old_user = data.basic.as_object_mut().is_some_and(|b| b.shift_remove("user").is_some()) || saved.get("basic-password").is_some();
        // A client exists only with a device. Older versions kept it after its last device was removed.
        let before = data.clients.len();
        data.drop_empty_clients();
        let tidy = old_user || data.clients.len() != before;
        let mut store = Store { file, key, data };
        if tidy {
            store.replace(store.data.clone())?;
        }
        if saved[RENAMED] != json!(true) {
            let mut data = store.data.clone();
            let mut count = 0;
            for d in data.devices.iter_mut().filter(|d| d.label.trim().eq_ignore_ascii_case(OLD_LABEL)) {
                d.label = NEW_LABEL.into();
                count += 1;
            }
            if count > 0 {
                store.replace(data)?;
                println!("Connection label \"{OLD_LABEL}\" is now \"{NEW_LABEL}\" on {count} router{}", if count == 1 { "" } else { "s" });
            }
        }
        Ok(store)
    }

    /// Saves `data`, and keeps it in memory only when the file was written.
    /// Encrypts a text that belongs to `place`, for saving it elsewhere in the data folder.
    pub fn seal(&self, place: &str, text: &str) -> String {
        self.key.encrypt(place, text)
    }

    pub fn unseal(&self, place: &str, text: &str) -> Option<String> {
        self.key.decrypt(place, text)
    }

    pub fn replace(&mut self, data: Data) -> Result<(), String> {
        let clients: Vec<Value> = data.clients.iter().map(|c| json!({"id": c.id, "name": c.name})).collect();
        let devices: Vec<Value> = data
            .devices
            .iter()
            .map(|d| {
                let mut v = d.public();
                v.as_object_mut().unwrap().shift_remove("encrypted");
                v["password"] = self.key.encrypt(&d.id, &d.password).into();
                v
            })
            .collect();
        let all = json!({"version": 2, RENAMED: true, "clients": clients, "devices": devices, "hub": data.hub, "basic": data.basic, "names": data.names});
        private_write(&self.file, serde_json::to_string_pretty(&all).unwrap().as_bytes())?;
        self.data = data;
        Ok(())
    }
}

/// Encrypts short texts. Each one is bound to an owner, so that entries cannot be swapped.
struct Key(LessSafeKey);

impl Key {
    fn open(dir: &Path, needed: bool) -> Result<Key, String> {
        let file = dir.join("secret.key");
        if !file.exists() {
            if needed {
                return Err(format!("{} is missing, but devices.json has encrypted passwords. Restore the key from your backup. \
                    Without it, move devices.json away and add the devices again", file.display()));
            }
            private_write(&file, BASE64_STANDARD.encode(random::<32>()).as_bytes())?;
        }
        let text = std::fs::read_to_string(&file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
        let raw = BASE64_STANDARD.decode(text.trim()).ok().filter(|r| r.len() == 32);
        let raw = raw.ok_or_else(|| format!("{} is damaged. Restore it from your backup", file.display()))?;
        Ok(Key(LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &raw).expect("32 bytes"))))
    }

    fn encrypt(&self, owner: &str, text: &str) -> String {
        let nonce = random::<NONCE_LEN>();
        let mut data = text.as_bytes().to_vec();
        self.0
            .seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(owner.as_bytes()), &mut data)
            .expect("encryption");
        BASE64_STANDARD.encode([&nonce[..], &data].concat())
    }

    fn decrypt(&self, owner: &str, text: &str) -> Option<String> {
        let mut raw = BASE64_STANDARD.decode(text).ok()?;
        let (nonce, data) = raw.split_at_mut_checked(NONCE_LEN)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
        let plain = self.0.open_in_place(nonce, Aad::from(owner.as_bytes()), data).ok()?;
        String::from_utf8(plain.to_vec()).ok()
    }
}
