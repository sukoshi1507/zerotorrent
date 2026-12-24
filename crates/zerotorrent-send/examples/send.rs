// SPDX-License-Identifier: MIT
//! Sends files to a LocalSend device by its address, the way a phone would:
//! `cargo run --release -p zerotorrent-send --example send -- <host[:port]> <file | magnet:?...>...`
//! (a magnet link is sent as a text message, the way a phone shares one)

use std::sync::Arc;
use zerotorrent_send::protocol::{DeviceInfo, FileMeta};
use zerotorrent_send::receive::Ui;
use zerotorrent_send::send::{Cancel, Outgoing};
use zerotorrent_send::service::{Config, Service};

struct Refuse;
impl Ui for Refuse {
    fn ask(&self, _: &DeviceInfo, _: std::net::IpAddr, _: &[FileMeta]) -> bool {
        false
    }
    fn message(&self, _: &DeviceInfo, _: &str) {}
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(host), files) = (args.first(), &args[1.min(args.len())..]) else {
        eprintln!("usage: send <host[:port]> <file>...");
        std::process::exit(2)
    };
    let dir = std::env::temp_dir().join("zerotorrent-send-example");
    let mut config = Config::new("ZeroTorrent test sender", dir.join("state"), dir.join("in"));
    config.bind = "0.0.0.0:0".parse().unwrap(); // any port: this side only sends
    let svc = Service::start(config, Arc::new(Refuse), Arc::new(|| {})).expect("service");
    let peer = svc.add_manual(host).expect("device not reachable");
    println!("device: {}", peer.info.alias);
    let out: Vec<Outgoing> = files
        .iter()
        .map(|f| if f.starts_with("magnet:?") { Outgoing::text(f) } else { Outgoing::from_path(std::path::Path::new(f)).expect("file") })
        .collect();
    let result = svc.send(&peer, out, &mut |e| println!("{e:?}"), &Cancel::new());
    println!("result: {result:?}");
    svc.stop();
}
