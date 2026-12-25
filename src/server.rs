//! Accepts browsers: HTTPS only, with limits so that nobody can use up the server.
use crate::api::App;
use crate::http::{serve, Headers, Request, Response, Service, MAX_BODY};
use rustls::server::Acceptor;
use rustls::{ServerConfig, StreamOwned};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CONNECTIONS: usize = 128;
const PER_ADDRESS: usize = 40;
/// Handshake and first request together.
const FIRST: Duration = Duration::from_secs(15);
const NEXT: Duration = Duration::from_secs(60);
/// The time for the body of an upload.
const UPLOAD: Duration = Duration::from_secs(600);

pub(crate) type Deadline = Arc<Mutex<Instant>>;

/// A connection whose reads all end at one moment, so that sending single bytes does not keep it open.
pub(crate) struct Timed(pub TcpStream, pub Deadline);

impl Read for Timed {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.1.lock().unwrap().saturating_duration_since(Instant::now());
        if left < Duration::from_millis(1) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.0.set_read_timeout(Some(left))?;
        self.0.read(buf)
    }
}

impl Write for Timed {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

struct Visitor {
    app: Arc<App>,
    peer: IpAddr,
    deadline: Deadline,
}

impl Service for Visitor {
    fn max_body(&self, method: &str, target: &str, headers: &Headers) -> usize {
        let max = self.app.max_body(method, target, headers);
        if max > MAX_BODY {
            // A large file may take a while on a slow line. Only users who may upload get here.
            *self.deadline.lock().unwrap() = Instant::now() + UPLOAD;
        }
        max
    }
    fn answer(&self, req: Request) -> Response {
        self.app.handle(req, self.peer)
    }
    fn waiting(&self) {
        *self.deadline.lock().unwrap() = Instant::now() + NEXT;
    }
}

/// One open connection in the count per address. Dropping it gives the place back.
struct Place(Arc<Mutex<HashMap<IpAddr, usize>>>, IpAddr);

impl Place {
    fn take(open: &Arc<Mutex<HashMap<IpAddr, usize>>>, peer: IpAddr) -> Option<Place> {
        let mut n = open.lock().unwrap();
        if n.values().sum::<usize>() >= CONNECTIONS || n.get(&peer).is_some_and(|n| *n >= PER_ADDRESS) {
            return None;
        }
        *n.entry(peer).or_default() += 1;
        Some(Place(open.clone(), peer))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut n = self.0.lock().unwrap();
        if let Some(x) = n.get_mut(&self.1) {
            *x -= 1;
            if *x == 0 {
                n.remove(&self.1);
            }
        }
    }
}

pub fn run(app: Arc<App>, listener: TcpListener, tls: Arc<ServerConfig>) {
    app.site.remember(&tls);
    let open = Arc::default();
    for tcp in listener.incoming() {
        let Ok(tcp) = tcp else {
            // For example too many open files: wait instead of spinning.
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let Ok(peer) = tcp.peer_addr() else { continue };
        let Some(place) = Place::take(&open, peer.ip()) else { continue };
        let (app, tls) = (app.clone(), tls.clone());
        // Without a thread the connection is simply closed.
        let _ = std::thread::Builder::new().spawn(move || {
            let _place = place;
            let _ = visit(app, tcp, peer.ip(), tls);
        });
    }
}

fn visit(app: Arc<App>, mut tcp: TcpStream, peer: IpAddr, tls: Arc<ServerConfig>) -> io::Result<()> {
    tcp.set_nodelay(true)?;
    tcp.set_read_timeout(Some(FIRST))?;
    tcp.set_write_timeout(Some(Duration::from_secs(30)))?;
    let deadline: Deadline = Arc::new(Mutex::new(Instant::now() + FIRST));
    let mut first = [0];
    if tcp.peek(&mut first)? == 1 && first[0].is_ascii_uppercase() {
        // Somebody typed http://. Nothing is read or answered here except this hint.
        let text = "This page is only available over https://\nPut https:// in front of the address.\n";
        write!(tcp, "HTTP/1.1 400 Error\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len())?;
        // Closing with unread data would cancel the answer.
        tcp.shutdown(std::net::Shutdown::Write)?;
        return io::copy(&mut Read::by_ref(&mut Timed(tcp, deadline)).take(65536), &mut io::sink()).map(|_| ());
    }
    let mut tcp = Timed(tcp, deadline.clone());
    let mut hello = Acceptor::default();
    let accepted = loop {
        if hello.read_tls(&mut tcp)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        match hello.accept() {
            Ok(Some(a)) => break a,
            Ok(None) => {}
            Err((e, mut alert)) => {
                alert.write_all(&mut tcp)?;
                return Err(io::Error::other(e));
            }
        }
    };
    // The name that the browser asked for decides which certificate it gets.
    let tls = app.site.tls_for(accepted.client_hello().server_name(), tls);
    let conn = match accepted.into_connection(tls) {
        Ok(c) => c,
        Err((e, mut alert)) => {
            alert.write_all(&mut tcp)?;
            return Err(io::Error::other(e));
        }
    };
    let mut stream = StreamOwned::new(conn, tcp);
    let result = serve(&mut stream, &Visitor { app, peer, deadline });
    stream.conn.send_close_notify();
    let _ = stream.flush();
    result
}
