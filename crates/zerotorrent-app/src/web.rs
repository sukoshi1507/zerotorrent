// SPDX-License-Identifier: MIT
//! The phone page (M8): a small HTTP server on the local network to see the list and add torrents from a browser.
//!
//! - `GET /`: the page (it asks for the code once and keeps it in the browser).
//! - `GET /api/torrents`: the list as JSON.
//! - `POST /api/magnet` (the link as the body), `POST /api/torrent` (the file as the body, written into the watched
//!   folder like a dropped file), `POST /api/pause?id=N`, `POST /api/remove?id=N&files=1`.
//!
//! Off by default. Every `/api/` request carries the 6-digit code shown in the settings (header `X-Code`), drawn
//! again at each start; after [`MAX_FAILURES`] wrong codes the API refuses everything for [`LOCKOUT`]. Plain HTTP:
//! the code keeps out the neighbours' phones, not someone who can read the Wi-Fi traffic.

use std::io::{self, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zerotorrent_core::engine::{Command, Remote};
use zerotorrent_core::{Snapshot, State};
use zerotorrent_send::http::{read_request, Body, Request};

use crate::share::MAX_TORRENT;

pub const MAX_FAILURES: u32 = 10;
pub const LOCKOUT: Duration = Duration::from_secs(60);
const MAX_CLIENTS: usize = 4;
const MAX_LINK: u64 = 8192;

/// What the page acts on: the engine, or a fake one in the tests.
pub trait Backend: Send + Sync {
    fn send(&self, c: Command);
    fn snapshot(&self) -> Snapshot;
}

impl Backend for Remote {
    fn send(&self, c: Command) {
        Remote::send(self, c);
    }
    fn snapshot(&self) -> Snapshot {
        Remote::snapshot(self)
    }
}

/// Everything a request needs.
pub struct Ctx {
    pub code: String,
    pub watch: PathBuf,
    pub backend: Box<dyn Backend>,
    failures: AtomicU32,
    locked_until: Mutex<Option<Instant>>,
    uploads: AtomicUsize,
}

impl Ctx {
    pub fn new(code: String, watch: PathBuf, backend: Box<dyn Backend>) -> Self {
        Ctx { code, watch, backend, failures: AtomicU32::new(0), locked_until: Mutex::new(None), uploads: AtomicUsize::new(0) }
    }

    /// The code is right and the API is not locked; counts the wrong ones.
    fn allowed(&self, req: &Request, now: Instant) -> bool {
        let mut locked = self.locked_until.lock().unwrap_or_else(|e| e.into_inner());
        if locked.is_some_and(|until| now < until) {
            return false;
        }
        if req.header("x-code") == Some(self.code.as_str()) {
            self.failures.store(0, Ordering::Relaxed);
            return true;
        }
        if self.failures.fetch_add(1, Ordering::Relaxed) + 1 >= MAX_FAILURES {
            *locked = Some(now + LOCKOUT);
            self.failures.store(0, Ordering::Relaxed);
        }
        false
    }
}

/// A 6-digit code from the system's random source.
pub fn new_code() -> String {
    let mut b = [0u8; 4];
    if getrandom::getrandom(&mut b).is_err() {
        // no random source: the clock is still better than a fixed code
        b = (SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().subsec_nanos()).to_le_bytes();
    }
    format!("{:06}", u32::from_le_bytes(b) % 1_000_000)
}

#[derive(Debug, PartialEq)]
pub struct Reply {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
}

impl Reply {
    fn status(status: u16) -> Self {
        Reply { status, kind: "text/plain; charset=utf-8", body: Vec::new() }
    }
    fn json(v: &serde_json::Value) -> Self {
        Reply { status: 200, kind: "application/json", body: v.to_string().into_bytes() }
    }
}

fn state_word(s: State) -> &'static str {
    match s {
        State::Metadata => "metadata",
        State::Checking => "checking",
        State::Downloading => "downloading",
        State::Seeding => "seeding",
        State::Paused => "paused",
        State::Error => "error",
    }
}

pub fn list_json(s: &Snapshot) -> serde_json::Value {
    let torrents: Vec<_> = s
        .torrents
        .iter()
        .map(|t| {
            serde_json::json!({
                "id": t.id, "name": t.name, "size": t.size, "done": t.done, "percent": t.percent(),
                "down": t.down, "up": t.up, "peers": t.peers, "eta": t.eta, "state": state_word(t.state), "error": t.error,
            })
        })
        .collect();
    serde_json::json!({ "torrents": torrents, "down": s.down, "up": s.up, "free": s.free })
}

/// Writes a `.torrent` into the watched folder under a new name, through a hidden file renamed at the end (the
/// engine never sees half a file).
fn drop_torrent(watch: &Path, data: &[u8], n: usize) -> io::Result<PathBuf> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let tmp = watch.join(format!(".web-{stamp}-{n}.part"));
    let path = watch.join(format!("web-{stamp}-{n}.torrent"));
    std::fs::create_dir_all(watch)?;
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, &path)?;
    Ok(path)
}

fn id_of(req: &Request) -> Option<usize> {
    req.query.get("id")?.parse().ok()
}

/// The answer to one request whose body was read into `body`.
pub fn respond(ctx: &Ctx, req: &Request, body: &[u8], now: Instant) -> Reply {
    let path = req.path.as_str();
    if req.method == "GET" && (path == "/" || path == "/index.html") {
        return Reply { status: 200, kind: "text/html; charset=utf-8", body: PAGE.as_bytes().to_vec() };
    }
    if !path.starts_with("/api/") {
        return Reply::status(404);
    }
    if !ctx.allowed(req, now) {
        return Reply::status(403);
    }
    match (req.method.as_str(), path) {
        ("GET", "/api/torrents") => Reply::json(&list_json(&ctx.backend.snapshot())),
        ("POST", "/api/magnet") => match std::str::from_utf8(body).map(str::trim) {
            Ok(link) if link.starts_with("magnet:?") => {
                ctx.backend.send(Command::AddMagnet(link.to_owned()));
                Reply::status(204)
            }
            _ => Reply::status(422),
        },
        // a .torrent is a bencoded dictionary: it starts with 'd'
        ("POST", "/api/torrent") if body.first() == Some(&b'd') => {
            match drop_torrent(&ctx.watch, body, ctx.uploads.fetch_add(1, Ordering::Relaxed)) {
                Ok(_) => Reply::status(204),
                Err(_) => Reply::status(500),
            }
        }
        ("POST", "/api/torrent") => Reply::status(422),
        ("POST", "/api/pause") => match id_of(req) {
            Some(id) => {
                ctx.backend.send(Command::TogglePause(id));
                Reply::status(204)
            }
            None => Reply::status(400),
        },
        ("POST", "/api/remove") => match id_of(req) {
            Some(id) => {
                ctx.backend.send(Command::Remove { id, erase_files: req.query.get("files").is_some_and(|v| v == "1") });
                Reply::status(204)
            }
            None => Reply::status(400),
        },
        _ => Reply::status(404),
    }
}

fn write_reply(w: &mut impl Write, r: &Reply) -> io::Result<()> {
    let reason = match r.status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        422 => "Unprocessable Entity",
        _ => "Error",
    };
    write!(
        w,
        "HTTP/1.1 {} {reason}\r\nServer: ZeroTorrent\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        r.status,
        r.kind,
        r.body.len()
    )?;
    w.write_all(&r.body)?;
    w.flush()
}

/// One connection: one request, then closed.
fn serve(ctx: &Ctx, stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    stream.set_write_timeout(Some(Duration::from_secs(15)))?;
    let mut writer = stream.try_clone()?;
    let mut r = BufReader::new(stream);
    let Some(req) = read_request(&mut r)? else { return Ok(()) };
    let limit = if req.path == "/api/torrent" { MAX_TORRENT } else { MAX_LINK };
    let mut body = Vec::new();
    Body::new(&mut r, &req)?.take(limit + 1).read_to_end(&mut body)?;
    let reply = if body.len() as u64 > limit { Reply::status(413) } else { respond(ctx, &req, &body, Instant::now()) };
    write_reply(&mut writer, &reply)
}

/// The app leaves the server to end with the process (see `main`); `stop` is for the tests.
#[cfg_attr(not(test), allow(dead_code))]
pub struct Web {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pub port: u16,
}

impl Web {
    pub fn start(ctx: Ctx, bind: SocketAddr) -> io::Result<Web> {
        let listener = TcpListener::bind(bind)?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, ctx) = (stop.clone(), Arc::new(ctx));
        let clients = Arc::new(AtomicUsize::new(0));
        let thread = std::thread::Builder::new().name("web".into()).spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        if clients.load(Ordering::Relaxed) >= MAX_CLIENTS || stream.set_nonblocking(false).is_err() {
                            continue; // dropped: the browser tries again
                        }
                        clients.fetch_add(1, Ordering::Relaxed);
                        let (ctx, worker) = (ctx.clone(), clients.clone());
                        let spawned = std::thread::Builder::new().name("web-client".into()).spawn(move || {
                            let _ = serve(&ctx, stream);
                            worker.fetch_sub(1, Ordering::Relaxed);
                        });
                        if spawned.is_err() {
                            clients.fetch_sub(1, Ordering::Relaxed);
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(150)),
                    Err(_) => std::thread::sleep(Duration::from_millis(500)),
                }
            }
        })?;
        Ok(Web { stop, thread: Some(thread), port })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The page itself: no file to install, no outside resource.
const PAGE: &str = include_str!("web.html");

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use zerotorrent_core::demo;

    #[derive(Default)]
    struct Fake(Mutex<Vec<Command>>);
    impl Backend for Arc<Fake> {
        fn send(&self, c: Command) {
            self.0.lock().unwrap().push(c);
        }
        fn snapshot(&self) -> Snapshot {
            demo::snapshot()
        }
    }

    fn req(method: &str, path: &str, code: Option<&str>) -> Request {
        let (path, q) = path.split_once('?').unwrap_or((path, ""));
        let query = q.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').map(|(k, v)| (k.into(), v.into())).unwrap()).collect();
        let mut headers = HashMap::new();
        if let Some(c) = code {
            headers.insert("x-code".to_string(), c.to_string());
        }
        Request { method: method.into(), path: path.into(), query, headers }
    }

    fn ctx(tag: &str) -> (Ctx, Arc<Fake>, PathBuf) {
        let watch = std::env::temp_dir().join(format!("zerotorrent-web-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&watch);
        let fake = Arc::new(Fake::default());
        (Ctx::new("123456".into(), watch.clone(), Box::new(fake.clone())), fake, watch)
    }

    #[test]
    fn the_page_is_open_the_api_needs_the_code() {
        let (c, _, _) = ctx("code");
        let now = Instant::now();
        assert_eq!(respond(&c, &req("GET", "/", None), b"", now).status, 200);
        assert_eq!(respond(&c, &req("GET", "/api/torrents", None), b"", now).status, 403);
        let r = respond(&c, &req("GET", "/api/torrents", Some("123456")), b"", now);
        let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
        assert_eq!(v["torrents"].as_array().unwrap().len(), demo::snapshot().torrents.len());
        assert_eq!(respond(&c, &req("GET", "/etc/passwd", None), b"", now).status, 404);
    }

    #[test]
    fn too_many_wrong_codes_lock_the_api_for_a_while() {
        let (c, _, _) = ctx("lock");
        let now = Instant::now();
        for _ in 0..MAX_FAILURES {
            assert_eq!(respond(&c, &req("GET", "/api/torrents", Some("000000")), b"", now).status, 403);
        }
        assert_eq!(respond(&c, &req("GET", "/api/torrents", Some("123456")), b"", now).status, 403, "locked, even with the code");
        assert_eq!(respond(&c, &req("GET", "/api/torrents", Some("123456")), b"", now + LOCKOUT).status, 200);
    }

    #[test]
    fn commands_and_files_reach_the_engine() {
        let (c, fake, watch) = ctx("cmd");
        let now = Instant::now();
        let ok = Some("123456");
        assert_eq!(respond(&c, &req("POST", "/api/magnet", ok), b" magnet:?xt=urn:btih:abc \n", now).status, 204);
        assert_eq!(respond(&c, &req("POST", "/api/magnet", ok), b"http://evil", now).status, 422);
        assert_eq!(respond(&c, &req("POST", "/api/pause?id=3", ok), b"", now).status, 204);
        assert_eq!(respond(&c, &req("POST", "/api/remove?id=2&files=1", ok), b"", now).status, 204);
        assert_eq!(respond(&c, &req("POST", "/api/remove", ok), b"", now).status, 400);
        assert_eq!(
            *fake.0.lock().unwrap(),
            [Command::AddMagnet("magnet:?xt=urn:btih:abc".into()), Command::TogglePause(3), Command::Remove { id: 2, erase_files: true }]
        );
        assert_eq!(respond(&c, &req("POST", "/api/torrent", ok), b"<html>", now).status, 422);
        assert_eq!(respond(&c, &req("POST", "/api/torrent", ok), b"d4:infod4:name1:xee", now).status, 204);
        let dropped = zerotorrent_core::engine::waiting_files(&watch);
        assert_eq!(dropped.len(), 1, "a .torrent the engine will add, and no hidden part left");
        assert_eq!(std::fs::read(&dropped[0]).unwrap(), b"d4:infod4:name1:xee");
        let _ = std::fs::remove_dir_all(watch);
    }

    #[test]
    fn a_real_connection_gets_the_page_and_the_list() {
        let (c, _, _) = ctx("tcp");
        let web = Web::start(c, "127.0.0.1:0".parse().unwrap()).unwrap();
        let get = |path: &str, code: &str| {
            let mut s = TcpStream::connect(("127.0.0.1", web.port)).unwrap();
            write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\nX-Code: {code}\r\n\r\n").unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        };
        assert!(get("/", "").starts_with("HTTP/1.1 200") && get("/", "").contains("ZeroTorrent"));
        assert!(get("/api/torrents", "123456").contains("\"torrents\""));
        assert!(get("/api/torrents", "1").starts_with("HTTP/1.1 403"));
        web.stop();
    }

    #[test]
    fn codes_have_six_digits() {
        for _ in 0..20 {
            let c = new_code();
            assert!(c.len() == 6 && c.bytes().all(|b| b.is_ascii_digit()), "{c}");
        }
    }
}
