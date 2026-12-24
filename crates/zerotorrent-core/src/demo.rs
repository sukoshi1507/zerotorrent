// SPDX-License-Identifier: MIT
//! A fixed list for the captures and the tests: the same picture every time, without a network.
//! The names are freely licensed works (Debian, Blender films, a Wikipedia dump).

use crate::model::{Snapshot, State, TorrentView};

const MB: u64 = 1_000_000;

#[allow(clippy::too_many_arguments)] // one demo row, every field spelt out
fn row(id: usize, name: &str, size: u64, done: u64, down: u64, up: u64, peers: u32, state: State) -> TorrentView {
    let eta = (state == State::Downloading && down > 0).then(|| size.saturating_sub(done) / down);
    TorrentView { id, name: name.into(), size, done, uploaded: done / 3, down, up, peers, eta, state, error: None }
}

/// Five torrents in every state the list can show.
pub fn snapshot() -> Snapshot {
    let mut broken = row(5, "archlinux-2026.12.01-x86_64.iso", 1_300 * MB, 410 * MB, 0, 0, 0, State::Error);
    broken.error = Some("No space left on device".into());
    let torrents = vec![
        row(1, "debian-13.2.0-arm64-netinst.iso", 790 * MB, 512 * MB, 1_840_000, 96_000, 23, State::Downloading),
        row(2, "Big Buck Bunny (2008) 1080p", 885 * MB, 885 * MB, 0, 212_000, 7, State::Seeding),
        row(3, "Sintel.2010.720p.mkv", 650 * MB, 120 * MB, 0, 0, 0, State::Paused),
        row(4, "", 0, 0, 0, 0, 3, State::Metadata),
        broken,
    ];
    Snapshot::with_totals(torrents, Some(21_400 * MB))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_is_shown_once() {
        let s = snapshot();
        for state in [State::Metadata, State::Downloading, State::Seeding, State::Paused, State::Error] {
            assert_eq!(s.torrents.iter().filter(|t| t.state == state).count(), 1, "{state:?}");
        }
        assert_eq!(s.down, 1_840_000);
        assert_eq!(s.torrents[0].eta, Some(151));
    }
}
