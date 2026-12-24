// SPDX-License-Identifier: MIT
//! Where ZeroTorrent reads and writes. Everything is under $HOME (Gh0st OS lets an app write nowhere else).

use std::path::{Path, PathBuf};

pub const APP: &str = "zerotorrent";

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from)
}

fn xdg(var: &str, fallback: &[&str]) -> Option<PathBuf> {
    match std::env::var_os(var).filter(|v| !v.is_empty()) {
        Some(dir) => Some(PathBuf::from(dir)),
        None => home().map(|h| fallback.iter().fold(h, |p, part| p.join(part))),
    }
}

/// `~/.local/share/zerotorrent`: the log, the engine's resume data and its DHT table.
pub fn data_dir() -> Option<PathBuf> {
    xdg("XDG_DATA_HOME", &[".local", "share"]).map(|d| d.join(APP))
}

/// `~/.config/zerotorrent`: the settings.
pub fn config_dir() -> Option<PathBuf> {
    xdg("XDG_CONFIG_HOME", &[".config"]).map(|d| d.join(APP))
}

/// Default folder of the downloaded files: `~/Downloads/torrents`.
pub fn default_download_dir() -> PathBuf {
    home().unwrap_or_else(|| PathBuf::from("/tmp")).join("Downloads").join("torrents")
}

/// Folder watched for `.torrent` files, inside the download folder.
pub fn watch_dir(download_dir: &Path) -> PathBuf {
    download_dir.join("watch")
}

/// The path as the screen shows it: `~/...` under the home folder.
pub fn tilde(path: &Path) -> String {
    match home() {
        Some(h) => match path.strip_prefix(&h) {
            Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        },
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_named_after_the_app() {
        if let Some(d) = data_dir() {
            assert!(d.ends_with(APP));
        }
        assert!(default_download_dir().ends_with("Downloads/torrents"));
        assert!(watch_dir(Path::new("/x/torrents")).ends_with("torrents/watch"));
    }

    #[test]
    fn home_is_shown_as_a_tilde() {
        let Some(h) = home() else { return };
        assert_eq!(tilde(&h.join("Downloads/torrents")), "~/Downloads/torrents");
        assert_eq!(tilde(Path::new("/etc")), "/etc");
    }
}
