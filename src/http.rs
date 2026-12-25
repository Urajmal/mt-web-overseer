//! A small HTTP/1.1 server loop, shared by the web page and the simulated routers.
use std::io::{self, BufRead, BufReader, Read, Write};

const MAX_HEAD: u64 = 64 * 1024;
pub const MAX_BODY: usize = 4 * 1024 * 1024;

pub type Headers = [(String, String)];

/// What answers the requests of one connection.
pub trait Service {
    /// The largest body accepted from this sender.
    fn max_body(&self, _method: &str, _target: &str, _: &Headers) -> usize {
        MAX_BODY
    }
    fn answer(&self, req: Request) -> Response;
    /// Called after each answer, while the connection waits for the next request.
    fn waiting(&self) {}
}

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        find(&self.headers, name)
    }
    pub fn param(&self, name: &str) -> Option<&str> {
        find(&self.query, name)
    }
}

pub fn find<'a>(list: &'a [(String, String)], name: &str) -> Option<&'a str> {
    list.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn new(status: u16, kind: &str, body: impl Into<Vec<u8>>) -> Self {
        Response { status, headers: vec![("Content-Type".into(), kind.into())], body: body.into() }
    }
    pub fn json(status: u16, value: &serde_json::Value) -> Self {
        Self::new(status, "application/json", value.to_string())
    }
}

pub fn bad(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

/// Reads the first line and the headers (names in lower case). `None` when the other side closed.
pub fn read_head<R: BufRead>(r: &mut R) -> io::Result<Option<(String, Vec<(String, String)>)>> {
    let mut r = r.take(MAX_HEAD);
    let mut line = |first: bool| -> io::Result<Option<String>> {
        let mut raw = Vec::new();
        if r.read_until(b'\n', &mut raw)? == 0 && first {
            return Ok(None);
        }
        if raw.pop() != Some(b'\n') {
            return Err(bad("incomplete or oversized HTTP header"));
        }
        if raw.last() == Some(&b'\r') {
            raw.pop();
        }
        Ok(Some(String::from_utf8_lossy(&raw).into_owned()))
    };
    let Some(start) = line(true)? else { return Ok(None) };
    let mut headers = Vec::new();
    while let Some(l) = line(false)? {
        if l.is_empty() {
            break;
        }
        let (k, v) = l.split_once(':').ok_or_else(|| bad("malformed HTTP header"))?;
        headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
    }
    Ok(Some((start, headers)))
}

pub fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let hex = if b[i] == b'%' { s.get(i + 1..i + 3) } else { None };
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(c) => {
                out.push(c);
                i += 3;
            }
            None => {
                out.push(if b[i] == b'+' { b' ' } else { b[i] });
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Answers requests on one connection until it closes.
pub fn serve<S: Read + Write>(stream: S, service: &dyn Service) -> io::Result<()> {
    let mut r = BufReader::new(stream);
    while let Some((start, headers)) = read_head(&mut r)? {
        let mut parts = start.split(' ');
        let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
        let len: usize = match find(&headers, "content-length") {
            Some(v) => v.parse().map_err(|_| bad("bad Content-Length"))?,
            None => 0,
        };
        let refused = if find(&headers, "transfer-encoding").is_some() {
            Some(411)
        } else if len > service.max_body(&method, &target, &headers) {
            Some(413)
        } else {
            None
        };
        let mut close = find(&headers, "connection").is_some_and(|v| v.eq_ignore_ascii_case("close"));
        let res = if let Some(status) = refused {
            close = true;
            Response::json(status, &serde_json::json!({"error": "request body not accepted"}))
        } else {
            let mut body = vec![0; len];
            r.read_exact(&mut body)?;
            let (path, query) = target.split_once('?').unwrap_or((&target, ""));
            let query = query
                .split('&')
                .filter(|p| !p.is_empty())
                .map(|p| p.split_once('=').unwrap_or((p, "")))
                .map(|(k, v)| (decode(k), decode(v)))
                .collect();
            service.answer(Request { method, path: path.to_string(), query, headers, body })
        };
        let mut head = format!("HTTP/1.1 {} {}\r\n", res.status, if res.status < 400 { "OK" } else { "Error" });
        for (k, v) in &res.headers {
            head += &format!("{k}: {v}\r\n");
        }
        if res.status != 204 {
            head += &format!("Content-Length: {}\r\n", res.body.len());
        }
        head += if close { "Connection: close\r\n\r\n" } else { "\r\n" };
        let w = r.get_mut();
        w.write_all(head.as_bytes())?;
        w.write_all(&res.body)?;
        w.flush()?;
        if close {
            break;
        }
        service.waiting();
    }
    Ok(())
}
