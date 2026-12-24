// SPDX-License-Identifier: MIT
//! Settings, in `~/.config/zerotorrent/zerotorrent.toml`. A missing file or key gives the default; a broken file is
//! said in the log and replaced by the defaults, never a reason not to start.

use crate::paths;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Where the files go.
    pub download_dir: PathBuf,
    /// Speed limits in kB/s (1000 bytes); 0 means no limit.
    pub download_limit_kbps: u32,
    pub upload_limit_kbps: u32,
    /// Connected peers per torrent: few enough for 512 MB of RAM.
    pub peer_limit: usize,
    /// TCP port for incoming peers; 0 lets the system pick one at each start.
    pub listen_port: u16,
    /// Ask the router to open the port (UPnP). Off: it talks to the local network on the user's behalf.
    pub upnp: bool,
    /// fr, en, ja or zh; empty means the system's language.
    pub lang: String,
    /// Receive `.torrent` files from phones and computers with LocalSend (each transfer is asked on screen).
    pub localsend: bool,
    /// The page for adding torrents from a phone's browser (port [`WEB_PORT`], a code shown in the settings).
    pub web: bool,
}

/// The port of the phone page.
pub const WEB_PORT: u16 = 8090;

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: paths::default_download_dir(),
            download_limit_kbps: 0,
            upload_limit_kbps: 0,
            peer_limit: 30,
            listen_port: 0,
            upnp: false,
            lang: String::new(),
            localsend: true,
            web: false,
        }
    }
}

pub const FILE: &str = "zerotorrent.toml";

impl Settings {
    /// The settings in `dir`, and what was wrong with the file if it could not be used.
    pub fn load(dir: &Path) -> (Settings, Option<String>) {
        let path = dir.join(FILE);
        match std::fs::read_to_string(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Settings::default(), None),
            Err(e) => (Settings::default(), Some(format!("{}: {e}", path.display()))),
            Ok(text) => match toml::from_str::<Settings>(&text) {
                Ok(s) => (s.checked(), None),
                Err(e) => (Settings::default(), Some(format!("{}: {e}", path.display()))),
            },
        }
    }

    /// Values a person may have typed in the file, brought back into what works.
    fn checked(mut self) -> Settings {
        self.peer_limit = self.peer_limit.clamp(5, 200);
        if self.download_dir.as_os_str().is_empty() {
            self.download_dir = paths::default_download_dir();
        }
        self
    }

    /// Written whole, through a temporary file renamed over the old one (never half a file after a power cut).
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = dir.join(format!("{FILE}.tmp"));
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, dir.join(FILE))
    }

    /// A limit in bytes per second for librqbit, `None` when there is none.
    pub fn bytes_per_second(kbps: u32) -> Option<std::num::NonZeroU32> {
        std::num::NonZeroU32::new(kbps.saturating_mul(1000))
    }
}

/// The rows of the settings screen, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Lang,
    Down,
    Up,
    Peers,
    Port,
    Upnp,
    Dir,
    LocalSend,
    Web,
}

pub const FIELDS: [Field; 9] =
    [Field::Lang, Field::Down, Field::Up, Field::Peers, Field::Port, Field::Upnp, Field::Dir, Field::LocalSend, Field::Web];
pub const LANGS: [&str; 4] = ["fr", "en", "ja", "zh"];
/// Speed limits offered by ← and →, in kB/s (0 = none).
pub const LIMITS: [u32; 9] = [0, 50, 100, 250, 500, 1000, 2000, 5000, 10_000];
pub const PEERS: [usize; 6] = [10, 20, 30, 50, 80, 120];

impl Field {
    /// Taken into account only when the engine starts again.
    pub fn needs_restart(self) -> bool {
        matches!(self, Field::Peers | Field::Port | Field::Upnp | Field::Dir | Field::LocalSend | Field::Web)
    }

    /// Changed by typing rather than by ← and →.
    pub fn typed(self) -> bool {
        matches!(self, Field::Port | Field::Dir)
    }
}

/// The value after `value` in `list` (or before it, `forward` false), staying at the ends. A value not in the list
/// (typed in the file) goes to its nearest neighbour in that direction.
fn step_in<T: Copy + PartialOrd>(list: &[T], value: T, forward: bool) -> T {
    if forward {
        list.iter().copied().find(|&v| v > value).unwrap_or(list[list.len() - 1])
    } else {
        list.iter().rev().copied().find(|&v| v < value).unwrap_or(list[0])
    }
}

impl Settings {
    /// ← or → on a row. Returns false when nothing changed.
    pub fn step(&mut self, field: Field, forward: bool) -> bool {
        let before = self.clone();
        match field {
            Field::Lang => {
                let i = LANGS.iter().position(|l| *l == self.lang).unwrap_or(0);
                let n = LANGS.len();
                self.lang = LANGS[if forward { (i + 1) % n } else { (i + n - 1) % n }].into();
            }
            Field::Down => self.download_limit_kbps = step_in(&LIMITS, self.download_limit_kbps, forward),
            Field::Up => self.upload_limit_kbps = step_in(&LIMITS, self.upload_limit_kbps, forward),
            Field::Peers => self.peer_limit = step_in(&PEERS, self.peer_limit, forward),
            Field::Upnp => self.upnp = !self.upnp,
            Field::LocalSend => self.localsend = !self.localsend,
            Field::Web => self.web = !self.web,
            Field::Port | Field::Dir => {}
        }
        *self != before
    }

    /// The text a typed row starts from.
    pub fn text(&self, field: Field) -> String {
        match field {
            Field::Port => self.listen_port.to_string(),
            Field::Dir => paths::tilde(&self.download_dir),
            _ => String::new(),
        }
    }

    /// A typed value; the reason when it cannot be used.
    pub fn set_text(&mut self, field: Field, text: &str) -> Result<bool, &'static str> {
        let before = self.clone();
        let text = text.trim();
        match field {
            Field::Port => self.listen_port = text.parse().map_err(|_| "0-65535")?,
            Field::Dir => {
                let path = match text.strip_prefix("~/") {
                    Some(rest) => std::env::var_os("HOME").map(PathBuf::from).ok_or("HOME")?.join(rest),
                    None if text == "~" => std::env::var_os("HOME").map(PathBuf::from).ok_or("HOME")?,
                    None => PathBuf::from(text),
                };
                if !path.is_absolute() {
                    return Err("/...");
                }
                self.download_dir = path;
            }
            _ => {}
        }
        Ok(*self != before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("zerotorrent-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn missing_file_gives_the_defaults() {
        let (s, err) = Settings::load(&dir("missing"));
        assert_eq!((s, err), (Settings::default(), None));
    }

    #[test]
    fn saved_settings_come_back() {
        let d = dir("roundtrip");
        let s = Settings { download_limit_kbps: 500, lang: "ja".into(), ..Settings::default() };
        s.save(&d).unwrap();
        assert_eq!(Settings::load(&d), (s, None));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_partial_or_broken_file_still_starts() {
        let d = dir("partial");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(FILE), "peer_limit = 1\n").unwrap();
        let (s, err) = Settings::load(&d);
        assert_eq!((s.peer_limit, s.upload_limit_kbps, err), (5, 0, None));
        std::fs::write(d.join(FILE), "peer_limit = \"many\"").unwrap();
        let (s, err) = Settings::load(&d);
        assert!(s == Settings::default() && err.is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn arrows_walk_the_choices() {
        let mut s = Settings::default();
        assert!(s.step(Field::Down, true));
        assert_eq!(s.download_limit_kbps, 50);
        assert!(s.step(Field::Down, false));
        assert_eq!(s.download_limit_kbps, 0);
        assert!(!s.step(Field::Down, false), "stays at none");
        s.upload_limit_kbps = 300; // typed in the file
        s.step(Field::Up, true);
        assert_eq!(s.upload_limit_kbps, 500);
        s.step(Field::Peers, false);
        assert_eq!(s.peer_limit, 20);
        s.step(Field::Lang, false);
        assert_eq!(s.lang, "zh");
        s.step(Field::Upnp, true);
        assert!(s.upnp);
        assert!(s.localsend && !s.web, "LocalSend on (asked each time), the phone page off");
        s.step(Field::Web, true);
        assert!(s.web && Field::Web.needs_restart());
    }

    #[test]
    fn typed_values() {
        let mut s = Settings::default();
        assert_eq!(s.set_text(Field::Port, " 51413 "), Ok(true));
        assert_eq!(s.listen_port, 51413);
        assert!(s.set_text(Field::Port, "70000").is_err());
        assert!(s.set_text(Field::Dir, "relative/dir").is_err());
        assert_eq!(s.set_text(Field::Dir, "/media/sd/torrents"), Ok(true));
        assert_eq!(s.text(Field::Dir), "/media/sd/torrents");
        assert!(Field::Dir.needs_restart() && !Field::Down.needs_restart());
    }

    #[test]
    fn limits_in_bytes() {
        assert_eq!(Settings::bytes_per_second(0), None);
        assert_eq!(Settings::bytes_per_second(500).map(|n| n.get()), Some(500_000));
    }
}
