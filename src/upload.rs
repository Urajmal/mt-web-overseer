//! Puts a file from the browser onto a router. RouterOS takes no file through REST or the API, except a short text.
//! Everything else the router fetches from this server itself, from an address that nobody can guess and that ends with the upload.
use crate::api::{describe, download_named, fail, list, router, text, written, App, Fail, Res};
use crate::client::{Client, Error};
use crate::files::random;
use crate::http::Response;
use crate::update::hands_over_files;
use serde_json::{json, Value};
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

/// The largest file that is taken from the browser.
pub const MAX_UPLOAD: usize = 64 * 1024 * 1024;
/// RouterOS makes files of up to 61439 bytes from a text.
const MAX_TEXT: usize = 60_000;
/// The binary API waits as long as a slow line needs. RouterOS itself ends REST commands after 60 seconds.
const FETCH_API: Duration = Duration::from_secs(600);
const FETCH_REST: Duration = Duration::from_secs(65);

/// Where the router finds the file, for as long as the upload runs.
pub const PATH: &str = "/upload/";

/// A file name on the router, with its folder: nothing that could leave the folder or confuse RouterOS.
fn clean_name(name: &str) -> Res<&str> {
    let bad = |c: char| c.is_control() || "\\\"*?<>|:;$[]{}".contains(c);
    let parts = |n: &str| n.split('/').all(|p| !p.is_empty() && p != "." && p != ".." && p.trim() == p);
    if name.is_empty() || name.len() > 200 || name.chars().any(bad) || !parts(name) {
        return fail(400, "input", "The file name is empty, too long, or has characters that RouterOS does not take");
    }
    Ok(name)
}

/// A text that arrives unchanged as a value.
fn plain_text(data: &[u8]) -> Option<&str> {
    let t = std::str::from_utf8(data).ok().filter(|t| !t.is_empty() && t.len() <= MAX_TEXT)?;
    t.chars().all(|c| !c.is_control() || "\r\n\t".contains(c)).then_some(t)
}

/// What the list of files says about one name.
fn listed(c: &Client, name: &str) -> Res<Option<Value>> {
    let files = router(c.get("file?.proplist=.id,name,type,size"))?;
    let found = list(&files).find(|f| f["name"] == name).cloned();
    Ok(found)
}

/// Whether the file is on the router as it was sent. Says how that was checked.
fn arrived(c: &Client, name: &str, data: &[u8], reads: bool) -> Res<&'static str> {
    for i in 0..10 {
        let seen = listed(c, name)?.map(|f| text(&f, "size").to_string());
        if seen.as_deref() == Some(&data.len().to_string()) {
            break;
        }
        if i == 9 {
            let what = seen.map_or("is not there".into(), |s| format!("has {s} instead of {} bytes", data.len()));
            return fail(502, "router", format!("{name} did not arrive whole: it {what}"));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    if !reads {
        return Ok("The size is right");
    }
    if download_named(c, name)? != data {
        return fail(502, "router", format!("{name} arrived with other contents"));
    }
    Ok("Read back and compared: identical")
}

/// Takes away what a failed upload left behind. The name was free before, so this is never somebody else's file.
fn clean_up(c: &Client, name: &str) {
    if let Ok(Some(f)) = listed(c, name) {
        if c.call("POST", "file/remove", Some(&json!({".id": f[".id"]})), false).is_err() {
            let _ = c.call("POST", "file/remove", Some(&json!({"numbers": name})), false);
        }
    }
}

/// Ends the address of an upload, also when something fails.
struct Offer<'a>(&'a App, String);

impl Drop for Offer<'_> {
    fn drop(&mut self) {
        self.0.uploads.lock().unwrap().remove(&self.1);
    }
}

impl App {
    /// The file that a router asks for. Everything but the exact address of a running upload is "not found".
    pub(crate) fn offered(&self, method: &str, path: &str) -> Response {
        let file = path.strip_prefix(PATH).and_then(|t| self.uploads.lock().unwrap().get(t).cloned());
        match file {
            Some(data) if method == "GET" => Response::new(200, "application/octet-stream", data.to_vec()),
            _ => Response::new(404, "text/plain", "Not found"),
        }
    }

    pub(crate) fn upload(&self, id: &str, name: &str, data: Vec<u8>) -> Res<Value> {
        let name = clean_name(name)?;
        if data.is_empty() {
            return fail(400, "input", "This file is empty");
        }
        let (device, c) = self.device(id)?;
        let _hold = self.hold(&device.id, "An upload")?;
        let size = data.len();
        let result = self.put_file(&c, name, data);
        let checked = result.as_ref().map(|s| format!("{name}, {size} bytes. {s}"));
        self.log.add(json!({"action": "file uploaded", "client": self.client_name(&device.client), "device": device.name, "host": device.host,
            "notes": [checked.unwrap_or_else(|_| name.to_string())],
            "result": match &result { Ok(_) => json!("ok"), Err((_, e)) => e["error"].clone() }}));
        result.map(|s| json!({"name": name, "size": size, "text": s}))
    }

    fn put_file(&self, c: &Client, name: &str, data: Vec<u8>) -> Res<&'static str> {
        let resource = router(c.get("system/resource"))?;
        let reads = hands_over_files(text(&resource, "version"));
        let files = router(c.get("file?.proplist=.id,name,type,size"))?;
        if list(&files).any(|f| f["name"] == name) {
            return fail(409, "exists", format!("{name} is already on this router. Choose another name, or delete the old file first"));
        }
        // With a folder `flash`, everything outside of it is in memory and not on the disk.
        let flash = list(&files).any(|f| f["name"] == "flash" && ["directory", "disk"].contains(&text(f, "type")));
        let free = text(&resource, if flash && !name.starts_with("flash/") { "free-memory" } else { "free-hdd-space" }).parse::<usize>();
        // Another disk, such as USB, has its own free space, which is not known here.
        let other = list(&files).any(|f| f["type"] == "disk" && f["name"] != "flash" && name.starts_with(&format!("{}/", text(f, "name"))));
        if !other && free.is_ok_and(|f| f < data.len()) {
            return fail(400, "input", "There is not enough free space on this router for the file");
        }
        if let Some(t) = plain_text(&data).filter(|_| !c.is_v6()) {
            match c.call("PUT", "file", Some(&json!({"name": name, "contents": t})), false) {
                Ok(_) => match arrived(c, name, &data, reads) {
                    Ok(how) => return Ok(how),
                    Err(_) => clean_up(c, name),
                },
                // Older versions cannot make files this way.
                Err(Error::Router { status, .. }) if status != 401 => clean_up(c, name),
                Err(e) => return written(Err(e)),
            }
        }
        self.fetched(c, name, data, reads)
    }

    /// Lets the router get the file from this server.
    fn fetched(&self, c: &Client, name: &str, data: Vec<u8>, reads: bool) -> Res<&'static str> {
        let own = c.own_address().map_err(describe)?;
        let port = self.site.port();
        let token: String = random::<24>().iter().map(|b| format!("{b:02x}")).collect();
        let data = Arc::new(data);
        self.uploads.lock().unwrap().insert(token.clone(), data.clone());
        let _offer = Offer(self, token.clone());
        // First the address that this server has towards the router, then the name of the webpage, for routers that come over the internet.
        let host = match own {
            IpAddr::V6(ip) => ip.to_ipv4_mapped().map_or(format!("[{ip}]"), |ip| ip.to_string()),
            ip => ip.to_string(),
        };
        let hosts: Vec<String> = [Some(host), self.site.public_name()].into_iter().flatten().collect();
        let mut problem: Option<Fail> = None;
        for host in &hosts {
            // The certificate is not checked by the router. The address is secret and used once, and the file is compared afterwards.
            let body = json!({"url": format!("https://{host}:{port}{PATH}{token}"), "check-certificate": "no", "dst-path": name});
            let wait = if c.is_api() { FETCH_API } else { FETCH_REST };
            match c.call_wait("POST", "tool/fetch", Some(&body), false, wait) {
                Ok(_) => match arrived(c, name, &data, reads) {
                    Ok(how) => return Ok(how),
                    Err(e) => problem = Some(e),
                },
                Err(Error::Router { status, message }) => {
                    // The address of the file stays out of the page and the log.
                    let e = Error::Router { status, message: message.replace(&token, "...") };
                    problem = Some(describe(e));
                }
                // The router may still be loading, so nothing is deleted.
                Err(e) => return written(Err(e)),
            }
            clean_up(c, name);
        }
        let (status, mut e) = problem.expect("at least one address");
        e["error"] = format!("The router could not get the file from this server: {}", text(&e, "error")).into();
        if e["hint"].is_null() {
            e["hint"] = format!("The router must reach this server at {} (TCP). Check the firewall of the server and the way back from the router. \
                Text files up to 60 KB do not need this on RouterOS 7.", hosts.iter().map(|h| format!("{h}:{port}")).collect::<Vec<_>>().join(" or ")).into();
        }
        Err((status, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_in_their_folder() {
        for ok in ["a.rsc", "flash/routeros-7.27-arm64.npk", "My file (1).txt", "caf\u{e9}.txt"] {
            assert!(clean_name(ok).is_ok(), "{ok}");
        }
        for bad in ["", "/a", "a/", "a//b", "../a", "flash/../a", ".", " a", "a\nb", "a\"b", "a\\b", "$a", &"x".repeat(201)] {
            assert!(clean_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_clean_text_is_sent_as_text() {
        assert!(plain_text(b"/ip address print\r\n\t# ok").is_some() && plain_text("caf\u{e9}".as_bytes()).is_some());
        assert!(plain_text(b"").is_none() && plain_text(b"a\0b").is_none() && plain_text(b"caf\xe9").is_none() && plain_text(&[b'a'; 60_001]).is_none());
    }
}
