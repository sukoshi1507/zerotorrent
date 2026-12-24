// SPDX-License-Identifier: MIT
//! The librqbit session on a thread of its own, with its own small tokio runtime. The app never waits on it: it sends
//! commands into a channel and reads the last snapshot, refreshed every second, from a mutex.
//!
//! - Resume data (fastresume, the list of torrents) and the DHT table are kept in `~/.local/share/zerotorrent`.
//! - A magnet link can take a long time to give its metadata: it is added on a task of its own and shown meanwhile as a
//!   row "reading the metadata", with an id far from librqbit's.
//! - The `.torrent` files dropped in the watched folder are added, then renamed `.torrent.added` (or `.torrent.failed`)
//!   so that a torrent removed from the list does not come back at the next start. librqbit's own watcher leaves the
//!   file where it is, hence this one.

use crate::model::{Snapshot, State, TorrentView};
use crate::paths;
use crate::settings::Settings;
use librqbit::dht::DhtPersistenceConfig;
use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, ListenerOptions, Magnet, Session, SessionOptions,
    SessionPersistenceConfig, TorrentStats, TorrentStatsState,
};
use std::path::{Path, PathBuf};
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

/// What the app asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    AddMagnet(String),
    TogglePause(usize),
    Remove {
        id: usize,
        erase_files: bool,
    },
    /// New speed limits in kB/s (0 = none), applied at once.
    SetLimits {
        down_kbps: u32,
        up_kbps: u32,
    },
}

/// What the app should tell the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Started { listen_port: Option<u16> },
    Added(String),
    AlreadyThere(String),
    Failed(String),
}

/// Ids of the magnet links still waiting for their metadata: counted down from the top, librqbit counts up from 0.
const PENDING_BASE: usize = usize::MAX / 2;
const REFRESH: Duration = Duration::from_secs(1);
/// How often the watched folder is looked at.
const WATCH_EVERY: u32 = 3;

#[derive(Default)]
struct Shared {
    snapshot: Snapshot,
    /// Bumped at each new snapshot, so that the app redraws only when something came.
    version: u64,
    events: Vec<Event>,
}

/// A magnet link being resolved.
struct Pending {
    id: usize,
    name: String,
}

pub struct Engine {
    commands: mpsc::UnboundedSender<Msg>,
    shared: Arc<Mutex<Shared>>,
    done: std_mpsc::Receiver<()>,
    seen: u64,
}

/// See [`Engine::remote`].
#[derive(Clone)]
pub struct Remote {
    commands: mpsc::UnboundedSender<Msg>,
    shared: Arc<Mutex<Shared>>,
}

impl Remote {
    pub fn send(&self, c: Command) {
        let _ = self.commands.send(Msg::Command(c));
    }

    /// The latest list.
    pub fn snapshot(&self) -> Snapshot {
        lock(&self.shared).snapshot.clone()
    }
}

enum Msg {
    Command(Command),
    Stop,
}

fn lock(m: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Engine {
    /// Starts the session; its errors come back as events, the app starts anyway.
    pub fn start(settings: &Settings, data_dir: &Path) -> Engine {
        let (tx, rx) = mpsc::unbounded_channel();
        let (done_tx, done) = std_mpsc::channel();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (settings, data_dir, thread_shared) = (settings.clone(), data_dir.to_owned(), shared.clone());
        let spawned = std::thread::Builder::new().name("engine".into()).spawn(move || {
            // two worker threads are plenty for a few torrents on four small cores, and keep the memory low
            match tokio::runtime::Builder::new_multi_thread().worker_threads(2).max_blocking_threads(4).enable_all().build() {
                Ok(rt) => rt.block_on(run(settings, data_dir, rx, thread_shared)),
                Err(e) => lock(&thread_shared).events.push(Event::Failed(format!("tokio: {e}"))),
            }
            let _ = done_tx.send(());
        });
        if let Err(e) = spawned {
            lock(&shared).events.push(Event::Failed(format!("engine thread: {e}")));
        }
        Engine { commands: tx, shared, done, seen: 0 }
    }

    pub fn send(&self, c: Command) {
        let _ = self.commands.send(Msg::Command(c));
    }

    /// The latest list when it changed since the last call.
    pub fn snapshot(&mut self) -> Option<Snapshot> {
        let s = lock(&self.shared);
        (s.version != self.seen).then(|| {
            self.seen = s.version;
            s.snapshot.clone()
        })
    }

    /// A handle for another thread (the phone page): it sends commands and reads the list, but cannot stop the engine.
    pub fn remote(&self) -> Remote {
        Remote { commands: self.commands.clone(), shared: self.shared.clone() }
    }

    pub fn take_events(&self) -> Vec<Event> {
        std::mem::take(&mut lock(&self.shared).events)
    }

    /// Asks the session to save its state and stop, waiting at most `timeout` (Gh0st OS kills an app 3 s after
    /// SIGTERM). True when it stopped in time.
    pub fn stop(self, timeout: Duration) -> bool {
        let _ = self.commands.send(Msg::Stop);
        self.done.recv_timeout(timeout).is_ok()
    }
}

fn options(settings: &Settings, data_dir: &Path) -> SessionOptions {
    SessionOptions {
        fastresume: true,
        persistence: Some(SessionPersistenceConfig::Json { folder: Some(data_dir.join("session")) }),
        dht: Some(DhtSessionConfig {
            persistence: Some(DhtPersistenceConfig { config_filename: Some(data_dir.join("dht.json")), dump_interval: None }),
            ..DhtSessionConfig::default()
        }),
        listen: Some(ListenerOptions {
            listen_addr: (std::net::Ipv6Addr::UNSPECIFIED, settings.listen_port).into(),
            enable_upnp_port_forwarding: settings.upnp,
            ..ListenerOptions::default()
        }),
        peer_limit: Some(settings.peer_limit),
        // one torrent checked at a time: hashing a big file is what loads the CM0 the most
        concurrent_init_limit: Some(1),
        runtime_worker_threads: Some(2),
        ratelimits: LimitsConfig {
            download_bps: Settings::bytes_per_second(settings.download_limit_kbps),
            upload_bps: Settings::bytes_per_second(settings.upload_limit_kbps),
        },
        client_name_and_version: Some(format!("ZeroTorrent {}", env!("CARGO_PKG_VERSION"))),
        ..SessionOptions::default()
    }
}

async fn run(settings: Settings, data_dir: PathBuf, mut rx: mpsc::UnboundedReceiver<Msg>, shared: Arc<Mutex<Shared>>) {
    let say = |e: Event| lock(&shared).events.push(e);
    let watch = paths::watch_dir(&settings.download_dir);
    for dir in [&settings.download_dir, &watch, &data_dir] {
        if let Err(e) = std::fs::create_dir_all(dir) {
            say(Event::Failed(format!("{}: {e}", dir.display())));
        }
    }
    let session = match Session::new_with_opts(settings.download_dir.clone(), options(&settings, &data_dir)).await {
        Ok(s) => s,
        Err(e) => {
            say(Event::Failed(format!("{e:#}")));
            return;
        }
    };
    say(Event::Started { listen_port: session.announce_port() });
    let pending: Arc<Mutex<Vec<Pending>>> = Arc::default();
    let mut next_pending = PENDING_BASE;
    let mut tick = tokio::time::interval(REFRESH);
    let mut ticks: u32 = 0;
    loop {
        tokio::select! {
            msg = rx.recv() => match msg {
                None | Some(Msg::Stop) => break,
                Some(Msg::Command(Command::AddMagnet(link))) => {
                    let name = Magnet::parse(&link).ok().and_then(|m| m.name).unwrap_or_default();
                    next_pending -= 1;
                    let id = next_pending;
                    pending.lock().unwrap_or_else(|e| e.into_inner()).push(Pending { id, name });
                    let (session, pending, shared) = (session.clone(), pending.clone(), shared.clone());
                    tokio::spawn(async move {
                        let event = match session.add_torrent(AddTorrent::from_url(link), Some(AddTorrentOptions::default())).await {
                            Ok(AddTorrentResponse::Added(_, h)) => Event::Added(h.name().unwrap_or_default()),
                            Ok(AddTorrentResponse::AlreadyManaged(_, h)) => Event::AlreadyThere(h.name().unwrap_or_default()),
                            Ok(AddTorrentResponse::ListOnly(_)) => Event::Failed("list only".into()),
                            Err(e) => Event::Failed(format!("{e:#}")),
                        };
                        pending.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| p.id != id);
                        lock(&shared).events.push(event);
                    });
                }
                Some(Msg::Command(Command::TogglePause(id))) => {
                    if let Some(h) = session.get(id.into()) {
                        let r = if h.is_paused() { session.unpause(&h).await } else { session.pause(&h).await };
                        if let Err(e) = r {
                            say(Event::Failed(format!("{e:#}")));
                        }
                    }
                }
                Some(Msg::Command(Command::SetLimits { down_kbps, up_kbps })) => {
                    session.ratelimits.set_download_bps(Settings::bytes_per_second(down_kbps));
                    session.ratelimits.set_upload_bps(Settings::bytes_per_second(up_kbps));
                }
                Some(Msg::Command(Command::Remove { id, erase_files })) => {
                    if id >= PENDING_BASE / 2 {
                        // a magnet still resolving: forget the row, its task will add nothing visible
                        pending.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| p.id != id);
                    } else if let Err(e) = session.delete(id.into(), erase_files).await {
                        say(Event::Failed(format!("{e:#}")));
                    }
                }
            },
            _ = tick.tick() => {
                ticks = ticks.wrapping_add(1);
                if ticks % WATCH_EVERY == 1 {
                    for event in add_watched(&session, &watch).await {
                        say(event);
                    }
                }
                let rows = rows(&session, &pending.lock().unwrap_or_else(|e| e.into_inner()));
                let snapshot = Snapshot::with_totals(rows, free_space(&settings.download_dir));
                let mut s = lock(&shared);
                if s.snapshot != snapshot {
                    s.snapshot = snapshot;
                    s.version += 1;
                }
            }
        }
    }
    // saves the resume data and the list
    session.stop().await;
}

/// The `.torrent` files waiting in `watch`, oldest name first.
pub fn waiting_files(watch: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(watch)
        .map(|d| {
            d.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("torrent")) && p.is_file())
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

/// Renames `a.torrent` to `a.torrent.<suffix>`.
fn mark(path: &Path, suffix: &str) {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(suffix);
    let _ = std::fs::rename(path, name);
}

/// Adds what is waiting in the watched folder. A file still being copied may not parse yet: it is tried again at the
/// next look, and marked failed only when it is more than a minute old.
async fn add_watched(session: &Arc<Session>, watch: &Path) -> Vec<Event> {
    let mut events = Vec::new();
    for path in waiting_files(watch) {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let old = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > Duration::from_secs(60));
        match session.add_torrent(AddTorrent::from_bytes(bytes), Some(AddTorrentOptions::default())).await {
            Ok(AddTorrentResponse::Added(_, h)) => {
                mark(&path, "added");
                events.push(Event::Added(h.name().unwrap_or_default()));
            }
            Ok(AddTorrentResponse::AlreadyManaged(_, h)) => {
                mark(&path, "added");
                events.push(Event::AlreadyThere(h.name().unwrap_or_default()));
            }
            Ok(AddTorrentResponse::ListOnly(_)) => {}
            Err(e) if old => {
                mark(&path, "failed");
                events.push(Event::Failed(format!("{}: {e:#}", path.file_name().unwrap_or_default().to_string_lossy())));
            }
            Err(_) => {}
        }
    }
    events
}

fn rows(session: &Session, pending: &[Pending]) -> Vec<TorrentView> {
    let mut rows: Vec<TorrentView> =
        session.with_torrents(|it| it.map(|(id, h)| view(id, h.name().unwrap_or_default(), &h.stats())).collect());
    rows.sort_by_key(|t| t.id);
    rows.extend(pending.iter().map(|p| TorrentView {
        id: p.id,
        name: p.name.clone(),
        size: 0,
        done: 0,
        uploaded: 0,
        down: 0,
        up: 0,
        peers: 0,
        eta: None,
        state: State::Metadata,
        error: None,
    }));
    rows
}

/// librqbit's speeds are in MiB/s.
fn bytes_per_second(mibps: f64) -> u64 {
    (mibps * 1024.0 * 1024.0).max(0.0) as u64
}

/// One row from librqbit's statistics.
pub fn view(id: usize, name: String, s: &TorrentStats) -> TorrentView {
    let (down, up, peers) = s.live.as_ref().map_or((0, 0, 0), |l| {
        (bytes_per_second(l.download_speed.mbps), bytes_per_second(l.upload_speed.mbps), l.snapshot.peer_stats.live)
    });
    let state = match s.state {
        TorrentStatsState::Initializing { .. } => State::Checking,
        TorrentStatsState::Live if s.finished => State::Seeding,
        TorrentStatsState::Live => State::Downloading,
        TorrentStatsState::Paused => State::Paused,
        TorrentStatsState::Error => State::Error,
    };
    let left = s.total_bytes.saturating_sub(s.progress_bytes);
    TorrentView {
        id,
        name,
        size: s.total_bytes,
        done: s.progress_bytes,
        uploaded: s.uploaded_bytes,
        down,
        up,
        peers,
        eta: (state == State::Downloading && down > 0).then(|| left / down),
        state,
        error: s.error.clone(),
    }
}

/// Free bytes on the file system of `dir`.
pub fn free_space(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    // SAFETY: a valid C string and a zeroed statvfs for the call to fill.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(c.as_ptr(), &mut st) } == 0).then(|| st.f_bavail as u64 * st.f_frsize as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_are_converted_from_mib() {
        assert_eq!(bytes_per_second(1.0), 1_048_576);
        assert_eq!(bytes_per_second(-1.0), 0);
    }

    #[test]
    fn only_torrent_files_wait() {
        let d = std::env::temp_dir().join(format!("zerotorrent-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for f in ["b.torrent", "a.torrent", "c.torrent.added", "notes.txt"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        let names: Vec<_> = waiting_files(&d).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["a.torrent", "b.torrent"]);
        mark(&d.join("a.torrent"), "added");
        assert!(d.join("a.torrent.added").is_file() && waiting_files(&d).len() == 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn free_space_of_the_temporary_folder() {
        assert!(free_space(&std::env::temp_dir()).is_some_and(|b| b > 0));
        assert_eq!(free_space(Path::new("/no/such/folder")), None);
    }

    /// A real session on the loopback only: no torrent, no network beyond binding ports. It starts, gives a snapshot,
    /// and stops well within the 3 s Gh0st OS gives after SIGTERM.
    #[test]
    fn a_session_starts_and_stops_in_time() {
        let base = std::env::temp_dir().join(format!("zerotorrent-engine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let settings = Settings { download_dir: base.join("dl"), ..Settings::default() };
        let mut engine = Engine::start(&settings, &base.join("data"));
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let mut started = false;
        while std::time::Instant::now() < deadline && !started {
            std::thread::sleep(Duration::from_millis(100));
            for e in engine.take_events() {
                assert!(!matches!(e, Event::Failed(_)), "{e:?}");
                started |= matches!(e, Event::Started { .. });
            }
        }
        assert!(started);
        std::thread::sleep(REFRESH + Duration::from_millis(200));
        let s = engine.snapshot().expect("a first snapshot");
        assert!(s.torrents.is_empty() && s.free.is_some());
        assert!(base.join("dl/watch").is_dir());
        let t = std::time::Instant::now();
        assert!(engine.stop(Duration::from_millis(2500)), "stopped in {:?}", t.elapsed());
        let _ = std::fs::remove_dir_all(&base);
    }
}
