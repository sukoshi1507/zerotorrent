// SPDX-License-Identifier: MIT
//! Receiving `.torrent` files with LocalSend (M5). The server of `zerotorrent-send` writes what the person accepted
//! into the watched folder, where the engine adds it like any dropped file: there is no second way in.
//!
//! Only `.torrent` files are offered to the person, each at most [`MAX_TORRENT`]; anything else is refused without
//! asking. A transfer is asked on screen and refused after [`ASK_TIMEOUT`] without an answer (screen off, app behind).

use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zerotorrent_send::protocol::{clean_text, DeviceInfo, FileMeta};
use zerotorrent_send::receive::Ui;
use zerotorrent_send::service::{Config, Service};

/// The name phones show for this device.
pub const ALIAS: &str = "ZeroTorrent";
/// A `.torrent` is metadata: even one for a huge torrent stays far below this.
pub const MAX_TORRENT: u64 = 8 * 1024 * 1024;
pub const ASK_TIMEOUT: Duration = Duration::from_secs(60);

/// What the network threads tell the app.
#[derive(Debug)]
pub enum ShareEvent {
    /// `from` wants to send these files (names cleaned for the screen, sizes): answer on `answer`.
    Incoming {
        from: String,
        files: Vec<(String, u64)>,
        answer: Sender<bool>,
    },
    /// A file was refused without asking (not a `.torrent`, or too big).
    Refused {
        from: String,
        file: String,
    },
    Saved(String),
    /// A magnet link sent as a text message: added if the person accepts.
    Magnet {
        from: String,
        link: String,
    },
}

/// The name a magnet link gives its torrent (`dn=`), else the start of its hash.
pub fn magnet_name(link: &str) -> String {
    let query = link.split_once('?').map_or("", |(_, q)| q);
    let param = |key: &str| query.split('&').find_map(|p| p.strip_prefix(key)).map(zerotorrent_send::http::url_decode);
    param("dn=")
        .or_else(|| param("xt=urn:btih:").map(|h| format!("{}…", h.chars().take(12).collect::<String>())))
        .map_or_else(|| "magnet".into(), |n| clean_text(&n, 80))
}

/// The files a person may be asked about: all `.torrent`, none too big.
pub fn acceptable(files: &[FileMeta]) -> Result<(), String> {
    match files.iter().find(|f| !f.file_name.to_lowercase().ends_with(".torrent") || f.size > MAX_TORRENT) {
        Some(f) => Err(clean_text(&f.file_name, 80)),
        None if files.is_empty() => Err(String::new()),
        None => Ok(()),
    }
}

struct ShareUi(Mutex<Sender<ShareEvent>>);

impl ShareUi {
    fn send(&self, e: ShareEvent) {
        let _ = self.0.lock().unwrap_or_else(|e| e.into_inner()).send(e);
    }
}

impl Ui for ShareUi {
    fn ask(&self, from: &DeviceInfo, _: IpAddr, files: &[FileMeta]) -> bool {
        let from = clean_text(&from.alias, 40);
        if let Err(file) = acceptable(files) {
            self.send(ShareEvent::Refused { from, file });
            return false;
        }
        let (answer, wait) = channel();
        let files = files.iter().map(|f| (clean_text(&f.file_name, 80), f.size)).collect();
        self.send(ShareEvent::Incoming { from, files, answer });
        wait.recv_timeout(ASK_TIMEOUT).unwrap_or(false)
    }
    fn message(&self, from: &DeviceInfo, text: &str) {
        // a magnet link is welcome; other texts are not for a torrent client
        let link = text.trim();
        if link.starts_with("magnet:?") {
            self.send(ShareEvent::Magnet { from: clean_text(&from.alias, 40), link: link.to_owned() });
        }
    }
    fn saved(&self, path: &Path) {
        self.send(ShareEvent::Saved(path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    }
}

pub struct Share {
    service: Service,
    pub events: Receiver<ShareEvent>,
}

impl Share {
    /// Starts the LocalSend server (port 53317) and the discovery; received files go to `watch`. The device's
    /// certificate is kept in `state_dir`, so that phones see the same device at each start.
    pub fn start(state_dir: PathBuf, watch: PathBuf) -> std::io::Result<Share> {
        let (tx, events) = channel();
        let ui = Arc::new(ShareUi(Mutex::new(tx)));
        let service = Service::start(Config::new(ALIAS, state_dir, watch), ui, Arc::new(|| {}))?;
        Ok(Share { service, events })
    }

    pub fn port(&self) -> u16 {
        self.service.port()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(name: &str, size: u64) -> FileMeta {
        serde_json::from_value(serde_json::json!({ "id": "1", "fileName": name, "size": size, "fileType": "application/x-bittorrent" }))
            .unwrap()
    }

    #[test]
    fn a_magnet_is_named_by_its_dn_or_its_hash() {
        assert_eq!(magnet_name("magnet:?xt=urn:btih:5a8062c076fa&dn=debian-13.iso&tr=udp%3A%2F%2Fx"), "debian-13.iso");
        assert_eq!(magnet_name("magnet:?xt=urn:btih:5a8062c076fa85e8056451c0"), "5a8062c076fa…");
        assert_eq!(magnet_name("magnet:?dn=My+Film"), "My Film");
    }

    #[test]
    fn only_torrent_files_of_a_sane_size_are_asked() {
        assert!(acceptable(&[meta("debian.torrent", 50_000), meta("B.TORRENT", 10)]).is_ok());
        assert_eq!(acceptable(&[meta("a.torrent", 1), meta("photo.jpg", 10)]), Err("photo.jpg".into()));
        assert!(acceptable(&[meta("huge.torrent", MAX_TORRENT + 1)]).is_err());
        assert!(acceptable(&[]).is_err());
    }
}
