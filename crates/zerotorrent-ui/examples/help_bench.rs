// SPDX-License-Identifier: MIT
//! Time to draw a frame of the help's demo, per scene: `cargo run --release -p zerotorrent-ui --example help_bench [lang]`.
//! The demo runs at 20 frames a second: a frame must stay well under 50 ms on the CardputerZero.

use std::time::Instant;
use zerotorrent_ui::demo::{self, Help, TIMELINE};
use zerotorrent_ui::{Canvas, Fonts, Lang, SCREEN_H, SCREEN_W};

fn main() {
    let lang = Lang::from_code(&std::env::args().nth(1).unwrap_or_default());
    let fonts = Fonts::load(lang).expect("Noto fonts");
    let mut c = Canvas::new(SCREEN_W, SCREEN_H, 0);
    let frames = 40;
    for (i, start) in TIMELINE.starts().iter().enumerate() {
        let t0 = Instant::now();
        for f in 0..frames {
            let t = start + 0.5 + f as f32 * 0.05;
            demo::render(&mut c, &fonts, &Help { lang, t, watch_dir: "~/Downloads/torrents/watch", download_dir: "~/Downloads/torrents" });
        }
        println!("scene {i}: {:?} per frame", t0.elapsed() / frames);
    }
}
