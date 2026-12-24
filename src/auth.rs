//! Login, sessions and the lockout after wrong passwords.
use crate::config::Limits;
use crate::log::{LOGGED_OUT, MAIN_LOGIN};
use crate::files::{private_dir, private_write, random};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{prelude::BASE64_URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

pub const COOKIE: &str = "__Host-mt-web";
/// Wrong passwords of one address within `Limits::lock` before it is locked for as long.
pub const TRIES: usize = 8;
/// Wrong passwords of all addresses together before every further try is slowed down.
const TRIES_ALL: usize = 30;
const MAX_SESSIONS: usize = 100;
/// Each check needs 19 MiB, so only two run at once and only a few may wait.
const CHECKS: usize = 2;
const WAITING: usize = 10;

fn argon() -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::new(19 * 1024, 2, 1, None).expect("Argon2 settings"))
}

fn file(dir: &Path) -> PathBuf {
    dir.join("auth.json")
}

/// What a user of the page may do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    Full,
    /// Looks at everything and reloads it, and changes nothing.
    Read,
}

impl Group {
    pub fn name(self) -> &'static str {
        ["full", "read"][self as usize]
    }
    pub fn parse(s: &str) -> Option<Group> {
        [Group::Full, Group::Read].into_iter().find(|g| g.name() == s)
    }
}

/// How many users the page may have.
const MAX_USERS: usize = 50;

fn hashed(password: &str) -> Result<String, String> {
    if password.chars().count() < 12 {
        return Err("The password must have at least 12 characters".into());
    }
    if password.len() > 1024 {
        return Err("The password is too long".into());
    }
    let salt = SaltString::encode_b64(&random::<16>()).expect("salt");
    Ok(argon().hash_password(password.as_bytes(), &salt).map_err(|e| e.to_string())?.to_string())
}

fn good_name(user: &str) -> Result<(), String> {
    if user.is_empty() || user.len() > 64 || user.chars().any(char::is_control) || user.trim() != user {
        return Err("The username must have 1 to 64 characters, without spaces around it".into());
    }
    Ok(())
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Checks and stores the main login. Only the hash is written. Users added in the page stay, and their names are returned.
pub fn set_login(dir: &Path, user: &str, password: &str) -> Result<Vec<String>, String> {
    good_name(user)?;
    let hash = hashed(password)?;
    private_dir(dir)?;
    let mut all = vec![Account { user: user.into(), hash, group: Group::Full, admin: true, routers: None }];
    all.extend(read(dir).unwrap_or_default().into_iter().skip(1).filter(|a| !same(&a.user, user)));
    write(dir, &all)?;
    Ok(all[1..].iter().map(|a| format!("{} ({})", a.user, a.group.name())).collect())
}

/// Whether a usable login exists. A damaged file is an error, not "no login".
pub fn has_login(dir: &Path) -> Result<bool, String> {
    if !file(dir).exists() {
        return Ok(false);
    }
    read(dir).map(|_| true).ok_or_else(|| format!("Cannot read the login in {}. Set it again with: mt-web set-login", file(dir).display()))
}

/// All accounts. The first is the main login from the terminal: always there and always full, so nobody is locked out.
fn read(dir: &Path) -> Option<Vec<Account>> {
    let v: Value = serde_json::from_slice(&std::fs::read(file(dir)).ok()?).ok()?;
    let one = |v: &Value, group: Group, main: bool| {
        // Users from before 0.7.0 have no list of routers: they keep all routers, and the group full keeps the webpage settings.
        let routers = if main { None } else { v.get("routers").map(|r| r.as_array().map(|l| l.iter().filter_map(|x| Some(x.as_str()?.to_string())).collect())).unwrap_or(None) };
        let old = !main && v.get("routers").is_none();
        let admin = main || (group == Group::Full && v["admin"].as_bool().unwrap_or(old));
        let a = Account { user: v["user"].as_str()?.into(), hash: v["hash"].as_str()?.into(), group, admin, routers: if admin { None } else { routers } };
        PasswordHash::new(&a.hash).ok()?;
        Some(a)
    };
    let mut all = vec![one(&v, Group::Full, true)?];
    for u in v["users"].as_array().into_iter().flatten() {
        all.push(one(u, Group::parse(u["group"].as_str()?)?, false)?);
    }
    Some(all)
}

fn write(dir: &Path, all: &[Account]) -> Result<(), String> {
    let users: Vec<Value> = all[1..].iter().map(|a| json!({"user": a.user, "hash": a.hash, "group": a.group.name(), "admin": a.admin, "routers": a.routers})).collect();
    let mut v = json!({"user": all[0].user, "hash": all[0].hash});
    if !users.is_empty() {
        v["users"] = users.into();
    }
    private_write(&file(dir), serde_json::to_string_pretty(&v).unwrap().as_bytes())
}

#[derive(Clone, PartialEq)]
struct Account {
    user: String,
    hash: String,
    group: Group,
    /// May change the settings of this webpage (users, certificate, export, OS update, program updates) and sees all routers.
    admin: bool,
    /// The routers (device ids) this user may see, and with the group full change. `None`: all, also ones added later.
    routers: Option<Vec<String>>,
}

impl Account {
    fn who(&self) -> Who {
        Who { user: self.user.clone(), group: self.group, admin: self.admin, routers: self.routers.clone() }
    }
}

/// Who sent a request.
#[derive(Clone)]
pub struct Who {
    pub user: String,
    pub group: Group,
    pub admin: bool,
    pub routers: Option<Vec<String>>,
}

impl Who {
    /// Whether this user may see the router `id`.
    pub fn may(&self, id: &str) -> bool {
        self.routers.as_ref().is_none_or(|l| l.iter().any(|r| r == id))
    }
}

struct Session {
    /// As it was at the login. The session ends when anything about it changes.
    account: Account,
    started: Instant,
    seen: Instant,
}

#[derive(Default)]
struct State {
    /// Change time and size of auth.json when it was read.
    stamp: Option<(SystemTime, u64)>,
    accounts: Vec<Account>,
    /// By SHA-256 of the cookie value.
    sessions: HashMap<[u8; 32], Session>,
    wrong: HashMap<IpAddr, Vec<Instant>>,
    /// Tries refused during the current lock of an address.
    refused: HashMap<IpAddr, u64>,
    /// Lines for the log: sessions that ended by themselves, and a new main login from the terminal.
    events: Vec<Value>,
}

fn logged_out(user: &str, why: &str) -> Value {
    json!({"action": LOGGED_OUT, "user": user, "notes": [why], "result": "ok"})
}

pub struct Auth {
    dir: PathBuf,
    limits: Limits,
    state: Mutex<State>,
    /// Running and waiting password checks.
    gate: Mutex<(usize, usize)>,
    free: Condvar,
}

#[derive(Debug, PartialEq)]
pub enum Refused {
    Wrong,
    /// Seconds until the next try, and how many tries were refused during this lock.
    Locked(u64, u64),
    Busy,
    NoLogin,
}

impl Auth {
    pub fn new(dir: &Path, limits: Limits) -> Auth {
        Auth { dir: dir.into(), limits, state: Mutex::default(), gate: Mutex::new((0, 0)), free: Condvar::new() }
    }

    /// `set-login` runs as another process, so the file is looked at each time.
    /// Sessions of users that were changed or removed end.
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        let mut s = self.state.lock().unwrap();
        let stamp = std::fs::metadata(file(&self.dir)).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        if stamp.is_none() || stamp != s.stamp {
            let by_page = s.stamp.is_none();
            let State { accounts, sessions, events, .. } = &mut *s;
            let before = std::mem::replace(accounts, read(&self.dir).unwrap_or_default());
            if let (false, Some(old), Some(new)) = (by_page, before.first(), accounts.first()) {
                if old != new {
                    // Nobody of the page did this, even when a request of a user notices it.
                    events.push(json!({"action": MAIN_LOGIN, "user": null, "notes": [format!("{}, with mt-web set-login", new.user)], "about": new.user, "result": "ok"}));
                }
            }
            sessions.retain(|_, x| {
                let stays = accounts.contains(&x.account);
                if !stays {
                    let known = accounts.iter().any(|a| a.user == x.account.user);
                    events.push(logged_out(&x.account.user, if known { "the password or the rights were changed" } else { "the user was removed" }));
                }
                stays
            });
            s.stamp = stamp;
        }
        s
    }

    pub fn has_login(&self) -> bool {
        !self.state().accounts.is_empty()
    }

    pub fn login(&self, peer: IpAddr, user: &str, password: &str) -> Result<String, Refused> {
        let peer = network(peer);
        let now = Instant::now();
        let (found, hash, slow) = {
            let mut guard = self.state();
            let s = &mut *guard;
            let main = s.accounts.first().ok_or(Refused::NoLogin)?;
            let found = s.accounts.iter().find(|a| a.user == user).cloned();
            // An unknown name costs the same time as a known one, so the answer does not tell which one was wrong.
            let hash = found.as_ref().unwrap_or(main).hash.clone();
            s.wrong.retain(|_, w| {
                // A locked address stays locked until the whole time has passed since its last try.
                let locked = w.len() >= TRIES && now - w[w.len() - 1] < self.limits.lock;
                w.retain(|t| locked || now - *t < self.limits.lock);
                !w.is_empty()
            });
            s.refused.retain(|a, _| s.wrong.get(a).is_some_and(|w| w.len() >= TRIES));
            let slow = s.wrong.values().map(Vec::len).sum::<usize>() >= TRIES_ALL;
            let mine = s.wrong.entry(peer).or_default();
            if mine.len() >= TRIES {
                let left = self.limits.lock.saturating_sub(now - mine[mine.len() - 1]);
                let refused = s.refused.entry(peer).or_default();
                *refused += 1;
                return Err(Refused::Locked(left.as_secs() + 1, *refused));
            }
            // Counted before the check, so that many tries at the same moment cannot slip through.
            mine.push(now);
            (found, hash, slow)
        };
        let take_back = |s: &mut State| {
            if let Some(w) = s.wrong.get_mut(&peer) {
                w.retain(|t| *t != now);
            }
        };
        if slow {
            std::thread::sleep(Duration::from_secs(2));
        }
        let Some(right) = self.limited(|| {
            let hash = PasswordHash::new(&hash).expect("checked when read");
            password.len() <= 1024 && argon().verify_password(password.as_bytes(), &hash).is_ok()
        }) else {
            take_back(&mut self.state());
            return Err(Refused::Busy);
        };
        let Some(account) = found.filter(|_| right) else { return Err(Refused::Wrong) };
        let id = BASE64_URL_SAFE_NO_PAD.encode(random::<32>());
        let mut s = self.state();
        // The login may have been changed while this one was checked.
        if !s.accounts.contains(&account) {
            return Err(Refused::Wrong);
        }
        s.wrong.remove(&peer);
        self.expire(&mut s);
        if s.sessions.len() >= MAX_SESSIONS {
            let oldest = s.sessions.iter().min_by_key(|(_, x)| x.seen).map(|(k, _)| *k);
            if let Some(x) = oldest.and_then(|k| s.sessions.remove(&k)) {
                s.events.push(logged_out(&x.account.user, "too many logins at the same time"));
            }
        }
        let now = Instant::now();
        s.sessions.insert(key(&id), Session { account, started: now, seen: now });
        Ok(id)
    }

    fn limited<T>(&self, work: impl FnOnce() -> T) -> Option<T> {
        let mut g = self.gate.lock().unwrap();
        if g.0 >= CHECKS && g.1 >= WAITING {
            return None;
        }
        g.1 += 1;
        let mut g = self.free.wait_while(g, |g| g.0 >= CHECKS).unwrap();
        *g = (g.0 + 1, g.1 - 1);
        drop(g);
        let out = work();
        self.gate.lock().unwrap().0 -= 1;
        self.free.notify_one();
        Some(out)
    }

    fn expire(&self, s: &mut State) {
        let State { sessions, events, .. } = s;
        sessions.retain(|_, x| {
            let why = if x.started.elapsed() >= self.limits.longest {
                "the longest time of a login was over"
            } else if x.seen.elapsed() >= self.limits.idle {
                "not used for too long, or the browser was closed"
            } else {
                return true;
            };
            events.push(logged_out(&x.account.user, why));
            false
        });
    }

    /// What happened since the last call and nobody has logged yet.
    pub fn events(&self) -> Vec<Value> {
        let mut s = self.state();
        self.expire(&mut s);
        std::mem::take(&mut s.events)
    }

    /// Whose session it is, when it is valid. Only a request caused by the user keeps it alive.
    pub fn check(&self, cookies: Option<&str>, by_user: bool) -> Option<Who> {
        let id = cookies.and_then(cookie)?;
        let mut s = self.state();
        self.expire(&mut s);
        let x = s.sessions.get_mut(&key(id))?;
        if by_user {
            x.seen = Instant::now();
        }
        Some(x.account.who())
    }

    // ---- users ----

    /// Names and groups. The first one is the main login.
    pub fn users(&self) -> Vec<Who> {
        self.state().accounts.iter().map(Account::who).collect()
    }

    /// Changes the list and saves it, while nobody else can. Nothing changes when it cannot be saved.
    fn edit(&self, f: impl FnOnce(&mut Vec<Account>) -> Result<(), String>) -> Result<(), String> {
        let mut s = self.state();
        let mut all = s.accounts.clone();
        if all.is_empty() {
            return Err("No login has been set yet".into());
        }
        f(&mut all)?;
        write(&self.dir, &all)?;
        // Read again by the next request, which also ends the sessions that no longer fit.
        s.stamp = None;
        Ok(())
    }

    pub fn add_user(&self, user: &str, password: &str, group: Group, admin: bool, routers: Vec<String>) -> Result<(), String> {
        good_name(user)?;
        let hash = hashed(password)?;
        self.edit(|all| {
            if all.iter().any(|a| same(&a.user, user)) {
                return Err(format!("There is already a user {user}"));
            }
            if all.len() >= MAX_USERS {
                return Err(format!("The page can have at most {MAX_USERS} users"));
            }
            let admin = admin && group == Group::Full;
            all.push(Account { user: user.into(), hash, group, admin, routers: (!admin).then_some(routers) });
            Ok(())
        })
    }

    /// What is `None` stays. The main login keeps its group, all routers and the webpage settings.
    pub fn change_user(&self, user: &str, group: Option<Group>, password: Option<&str>, admin: Option<bool>, routers: Option<Vec<String>>) -> Result<(), String> {
        let hash = password.map(hashed).transpose()?;
        self.edit(|all| {
            let at = all.iter().position(|a| a.user == user).ok_or("This user no longer exists")?;
            if at == 0 && (group.is_some_and(|g| g != Group::Full) || admin == Some(false) || routers.is_some()) {
                return Err("The main login always has the group full, all routers and the webpage settings".into());
            }
            let a = &mut all[at];
            a.group = group.unwrap_or(a.group);
            let was = a.admin;
            a.admin = admin.unwrap_or(a.admin) && a.group == Group::Full;
            if let Some(r) = routers {
                a.routers = Some(r);
            } else if was && !a.admin {
                // Was allowed everything: now only what is ticked, and nothing was.
                a.routers = Some(Vec::new());
            }
            if a.admin {
                a.routers = None;
            }
            if let Some(h) = hash {
                all[at].hash = h;
            }
            Ok(())
        })
    }

    /// Gives `user` the router `id`, which this user has just added.
    /// The sessions of this user go on.
    pub fn grant(&self, user: &str, id: &str) -> Result<(), String> {
        let mut s = self.state();
        let mut all = s.accounts.clone();
        let Some(a) = all.iter_mut().find(|a| a.user == user) else { return Ok(()) };
        let old = a.clone();
        let Some(l) = a.routers.as_mut() else { return Ok(()) };
        l.push(id.into());
        let new = a.clone();
        write(&self.dir, &all)?;
        s.stamp = std::fs::metadata(file(&self.dir)).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        s.accounts = all;
        s.sessions.values_mut().filter(|x| x.account == old).for_each(|x| x.account = new.clone());
        Ok(())
    }

    pub fn remove_user(&self, user: &str) -> Result<(), String> {
        self.edit(|all| match all.iter().position(|a| a.user == user) {
            None => Err("This user no longer exists".into()),
            Some(0) => Err("The main login cannot be removed. Change it on the server with: mt-web set-login".into()),
            Some(at) => {
                all.remove(at);
                Ok(())
            }
        })
    }

    pub fn logout(&self, cookies: Option<&str>) {
        if let Some(id) = cookies.and_then(cookie) {
            self.state().sessions.remove(&key(id));
        }
    }
}

fn cookie(header: &str) -> Option<&str> {
    header.split(';').find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

fn key(id: &str) -> [u8; 32] {
    Sha256::digest(id).into()
}

/// One IPv6 customer has a whole /64, so that counts as one address.
fn network(a: IpAddr) -> IpAddr {
    match a.to_canonical() {
        IpAddr::V6(a) => Ipv6Addr::from(u128::from(a) >> 64 << 64).into(),
        a => a,
    }
}
