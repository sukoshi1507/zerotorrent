// SPDX-License-Identifier: MIT
//! The engine without a screen, for a test on the network:
//! `cargo run --release -p zerotorrent-core --example fetch -- <file.torrent | magnet:...> <seconds> <folder>`.
//! A `.torrent` file goes through the watched folder (as on the device), a magnet through the command. Every 2 s one
//! line: state, progress, speeds, peers and the memory of the process. At the end the torrent and its files are
//! removed and the time the engine takes to stop is printed.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use zerotorrent_core::engine::{Command, Engine};
use zerotorrent_core::paths;
use zerotorrent_core::settings::Settings;

fn rss_mb() -> String {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).map(|l| l.split_whitespace().nth(1).unwrap_or("0").to_owned()))
        .and_then(|kb| kb.parse::<u64>().ok())
        .map_or("?".into(), |kb| format!("{} MB", kb / 1024))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [what, seconds, folder] = args.as_slice() else {
        eprintln!("usage: fetch <file.torrent | magnet:...> <seconds> <folder>");
        std::process::exit(2)
    };
    let seconds: u64 = seconds.parse().expect("seconds");
    let base = PathBuf::from(folder);
    let settings = Settings { download_dir: base.join("dl"), ..Settings::default() };
    let mut engine = Engine::start(&settings, &base.join("data"));
    std::thread::sleep(Duration::from_secs(1));
    if what.starts_with("magnet:") {
        engine.send(Command::AddMagnet(what.clone()));
    } else {
        let watch = paths::watch_dir(&settings.download_dir);
        std::fs::create_dir_all(&watch).unwrap();
        std::fs::copy(what, watch.join(Path::new(what).file_name().unwrap())).unwrap();
    }
    let start = Instant::now();
    let mut last = None;
    while start.elapsed() < Duration::from_secs(seconds) {
        std::thread::sleep(Duration::from_secs(2));
        for e in engine.take_events() {
            println!("{:5.0}s event {e:?}", start.elapsed().as_secs_f64());
        }
        if let Some(s) = engine.snapshot() {
            for t in &s.torrents {
                println!(
                    "{:5.0}s {:?} {}% {}/{} MB down {} kB/s up {} kB/s peers {} eta {:?} rss {}",
                    start.elapsed().as_secs_f64(),
                    t.state,
                    t.percent(),
                    t.done / 1_000_000,
                    t.size / 1_000_000,
                    t.down / 1000,
                    t.up / 1000,
                    t.peers,
                    t.eta,
                    rss_mb()
                );
            }
            last = s.torrents.first().map(|t| t.id);
        }
    }
    if let Some(id) = last {
        engine.send(Command::Remove { id, erase_files: true });
        std::thread::sleep(Duration::from_secs(1));
    }
    let t = Instant::now();
    let stopped = engine.stop(Duration::from_millis(2500));
    println!("stopped in time: {stopped} ({} ms), rss {}", t.elapsed().as_millis(), rss_mb());
}
