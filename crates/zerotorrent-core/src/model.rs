// SPDX-License-Identifier: MIT
//! What the screens show of the torrents: a plain copy taken from the engine, so that drawing never waits on it.

/// Where a torrent stands, as one word on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Reading the metadata of a magnet link (the name and the size are not known yet).
    Metadata,
    /// Checking the pieces already on disk.
    Checking,
    Downloading,
    /// Complete and sending to others.
    Seeding,
    Paused,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TorrentView {
    /// The engine's id, stable while the app runs.
    pub id: usize,
    pub name: String,
    /// Total size in bytes (0 while the metadata is not known).
    pub size: u64,
    /// Bytes verified and written.
    pub done: u64,
    /// Bytes sent to others since the torrent was added.
    pub uploaded: u64,
    /// Download and upload speeds in bytes per second.
    pub down: u64,
    pub up: u64,
    pub peers: u32,
    /// Seconds left at the current speed, when it can be told.
    pub eta: Option<u64>,
    pub state: State,
    /// What went wrong, when `state` is `Error`.
    pub error: Option<String>,
}

impl TorrentView {
    /// 0.0 to 1.0; 0 while the size is unknown.
    pub fn fraction(&self) -> f64 {
        if self.size == 0 {
            0.0
        } else {
            (self.done as f64 / self.size as f64).clamp(0.0, 1.0)
        }
    }

    /// Whole percent, never 100 before the last byte.
    pub fn percent(&self) -> u8 {
        if self.size > 0 && self.done >= self.size {
            100
        } else {
            ((self.fraction() * 100.0).floor() as u8).min(99)
        }
    }
}

/// The list at one moment, with the totals of the footer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub torrents: Vec<TorrentView>,
    pub down: u64,
    pub up: u64,
    /// Free space where the files go, when it can be read.
    pub free: Option<u64>,
}

impl Snapshot {
    /// The totals from the rows (the engine may also give its own).
    pub fn with_totals(torrents: Vec<TorrentView>, free: Option<u64>) -> Self {
        let down = torrents.iter().map(|t| t.down).sum();
        let up = torrents.iter().map(|t| t.up).sum();
        Self { torrents, down, up, free }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(size: u64, done: u64) -> TorrentView {
        TorrentView {
            id: 0,
            name: "x".into(),
            size,
            done,
            uploaded: 0,
            down: 0,
            up: 0,
            peers: 0,
            eta: None,
            state: State::Downloading,
            error: None,
        }
    }

    #[test]
    fn percent_is_100_only_when_complete() {
        assert_eq!(view(0, 0).percent(), 0);
        assert_eq!(view(1000, 500).percent(), 50);
        assert_eq!(view(1000, 999).percent(), 99);
        assert_eq!(view(1000, 1000).percent(), 100);
        assert_eq!(view(1000, 2000).fraction(), 1.0);
    }

    #[test]
    fn totals_add_the_rows() {
        let mut a = view(10, 1);
        a.down = 100;
        a.up = 5;
        let mut b = view(10, 1);
        b.down = 20;
        let s = Snapshot::with_totals(vec![a, b], Some(7));
        assert_eq!((s.down, s.up, s.free), (120, 5, Some(7)));
    }
}
