// SPDX-License-Identifier: MIT
//! ZeroTorrent without a screen: what the list shows, where the files go, settings and the librqbit engine.

pub mod demo;
pub mod engine;
pub mod model;
pub mod paths;
pub mod settings;

pub use model::{Snapshot, State, TorrentView};
