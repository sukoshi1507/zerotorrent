// SPDX-License-Identifier: MIT
//! The help, shown as a small demo in the family style: the CardputerZero with pieces flying into it, the keys, the
//! swarm filling a torrent from the watched folder, the screen going dark while the download goes on, and the credits.
//! Effects, timeline and music come from `zerostack-cardputer3d`; the scenes change on the bar lines of its `Demo`
//! track (32 bars at 150 bpm, sections of 4/8/8/8/4 bars). Drawn straight on the canvas, outside the ratatui grid.

use crate::font::Fonts;
use crate::i18n::{self, tr, Lang, Str};
use crate::style::{ACCENT, BAR, BORDER, DIM, OK, PRIMARY, TEXT, WARN};
use crate::{Canvas, Rgb, SCREEN_W};
use zerostack_cardputer3d::cardputer::Cardputer;
use zerostack_cardputer3d::chiptune;
use zerostack_cardputer3d::demo::fx::{background, copper, copper_span, fade, panel, wave_glyphs};
use zerostack_cardputer3d::demo::starfield::Starfield;
use zerostack_cardputer3d::demo::tesseract::tesseract;
use zerostack_cardputer3d::demo::Timeline;
use zerostack_cardputer3d::{hsv, line, mix, smooth, v3, Camera, Scene, Xf, V3};
use zerotorrent_core::State;

/// Bars of each scene: the sections of [`chiptune::Track::Demo`].
const SCENE_BARS: [u32; 5] = [4, 8, 8, 8, 4];
pub const TIMELINE: Timeline = Timeline::new(chiptune::BPM, &SCENE_BARS);
const TITLE: usize = 0;
const KEYS: usize = 1;
const SWARM: usize = 2;
const DARK: usize = 3;
/// The teal of ZeroTorrent, as a hue for the backdrop.
const HUE: f32 = 0.47;
const SCROLL_PX_PER_S: f32 = 55.0;
/// The keys scene: two columns, a key cap then its label.
const KEY_COLS: [i32; 2] = [20, 166];
const CAP_W: i32 = 40;
pub const LABEL_MAX: i32 = 100;
/// Pieces of the torrent drawn in the swarm scene.
const PIECES: i32 = 46;

/// What the demo shows besides the clock.
pub struct Help<'a> {
    pub lang: Lang,
    /// Seconds into the demo (wraps around it).
    pub t: f32,
    pub watch_dir: &'a str,
    pub download_dir: &'a str,
}

fn centred(c: &mut Canvas, f: &Fonts, s: &str, px: u32, bold: bool, color: Rgb, y: i32) {
    let x = (SCREEN_W - f.width(s, px, bold)) / 2;
    f.draw(c, s, x + 1, y + 1, px, bold, 0x000000);
    f.draw(c, s, x, y, px, bold, color);
}

/// A small cube per piece, flying from the edge of the picture into the device's screen.
fn pieces(s: &mut Scene, t: f32, target: V3) {
    for i in 0..14u32 {
        let h = i.wrapping_mul(2_654_435_761);
        let age = (t * 0.7 + (h >> 20) as f32 / 4096.0).fract();
        let angle = (h & 1023) as f32 / 1023.0 * std::f32::consts::TAU;
        let from = v3(angle.cos() * 4.2, 1.6 + ((h >> 10) & 7) as f32 * 0.2, angle.sin() * 2.6);
        let k = age * age;
        let pos = v3(from.x + (target.x - from.x) * k, from.y + (target.y - from.y) * k, from.z + (target.z - from.z) * k);
        let spin = Xf { yaw: age * 6.0 + i as f32, pitch: age * 4.0, roll: 0.0, pos };
        let size = 0.22 * (1.0 - age * 0.7);
        s.cuboid(V3::default(), v3(size, size, size), hsv(HUE + (i % 5) as f32 * 0.03, 0.55, 1.0), &spin);
    }
}

/// The screen of the 3D unit, laid over the model's own: `glow` 0 is off (black), 1 is lit.
fn screen_cover(s: &mut Scene, m: &Xf, glow: f32, t: f32) {
    s.bias = 4.5;
    let lit = mix(0x0b3b36, PRIMARY, 0.35 + 0.15 * (t * 3.0).sin());
    s.cuboid(v3(-0.35, 0.215, -0.62), v3(1.14, 0.02, 0.69), mix(0x030405, lit, glow), m);
    s.bias = 0.0;
}

fn camera() -> Camera {
    Camera { yaw: 0.0, pitch: -0.72, pivot: V3::default(), dist: 7.2, focal: 190.0, cx: 160.0, cy: 74.0 }
}

/// The opening picture: the unit drops into place and the pieces of a torrent fly into its screen.
fn title(c: &mut Canvas, t: f32, local: f32, kick: f32) {
    let mut s = Scene::new(camera());
    let arrive = smooth(0.0, 1.6, local);
    let m = Xf { yaw: (t * 0.7).sin() * 0.4 + (1.0 - arrive) * 3.0, pitch: 0.0, roll: 0.0, pos: v3(0.0, (1.0 - arrive) * 2.5, 0.0) };
    Cardputer::new().led(if kick > 0.4 { PRIMARY } else { ACCENT }).with_back_edge().with_front_edge().draw(&mut s, &m);
    screen_cover(&mut s, &m, 1.0, t);
    if arrive >= 1.0 {
        pieces(&mut s, t, m.apply(v3(-0.35, 0.3, -0.62)));
    }
    s.paint(c);
}

fn keys(c: &mut Canvas, f: &Fonts, lang: Lang, local: f32) {
    let rows = key_rows();
    for (i, (cap, label)) in rows.iter().enumerate() {
        // one key more on each beat
        let shown = smooth(i as f32 * TIMELINE.beat(), i as f32 * TIMELINE.beat() + 0.25, local);
        if shown <= 0.0 {
            continue;
        }
        let x = KEY_COLS[i / 4] - ((1.0 - shown) * 30.0) as i32;
        let y = 40 + (i as i32 % 4) * 19;
        let w = f.width(cap, 9, true) + 8;
        c.fill_rounded(x, y - 1, w, 14, mix(0x10161c, BORDER, shown));
        f.draw(c, cap, x + 4, y, 9, true, mix(0x10161c, PRIMARY, shown));
        f.draw(c, tr(lang, *label), x + CAP_W, y + 1, 9, false, mix(0x10161c, TEXT, shown));
    }
}

/// The keys of the list and what they do, in the order shown.
pub fn key_rows() -> [(&'static str, Str); 8] {
    [
        ("↑ ↓", Str::HelpMove),
        ("a", Str::HelpMagnet),
        ("p", Str::HelpPause),
        ("d", Str::HelpRemove),
        ("Enter", Str::KeyDetail),
        ("s", Str::KeySettings),
        ("F2", Str::KeyLang),
        ("q", Str::KeyQuit),
    ]
}

/// The swarm: peers around the device, pieces travelling from them to it on the beat, and the torrent filling up.
fn swarm(c: &mut Canvas, t: f32, local: f32, kick: f32) {
    let (cx, cy) = (160.0f32, 60.0f32);
    let peers = 9;
    for i in 0..peers {
        let a = i as f32 / peers as f32 * std::f32::consts::TAU + t * 0.25;
        let (px, py) = (cx + a.cos() * 122.0, cy + a.sin() * 21.0);
        let busy = !(i * 7 + (t / TIMELINE.beat()) as usize).is_multiple_of(3);
        line(c, (px as i32, py as i32), (cx as i32, cy as i32), if busy { mix(BORDER, ACCENT, 0.6) } else { 0x1c2a32 });
        if busy {
            let k = (t / TIMELINE.beat() + i as f32 * 0.37).fract();
            let (x, y) = (px + (cx - px) * k, py + (cy - py) * k);
            c.fill_rect(x as i32 - 2, y as i32 - 2, 4, 4, hsv(HUE + i as f32 * 0.02, 0.5, 1.0));
        }
        c.fill_circle(px, py, 4.0, if busy { OK } else { DIM });
    }
    c.fill_circle(cx, cy, 8.0 + kick * 2.0, PRIMARY);
    c.fill_circle(cx, cy, 4.0, BAR);
    // the pieces, gathered out of order as they come from different peers
    let got = (smooth(0.4, 11.0, local) * PIECES as f32) as i32;
    let (x0, y0, cell) = (160 - PIECES * 3, 88, 6);
    for p in 0..PIECES {
        let order = (p * 17 + 5) % PIECES;
        let col = if order < got { mix(ACCENT, PRIMARY, (order % 3) as f32 * 0.4) } else { 0x1c2a32 };
        c.fill_rect(x0 + p * cell, y0, cell - 1, 6, col);
    }
}

/// Screen off, the download goes on: the unit's screen fades to black, its light keeps blinking and the bar keeps
/// climbing, up to seeding.
fn dark(c: &mut Canvas, f: &Fonts, lang: Lang, t: f32, local: f32) {
    Starfield { count: 70, speed: 0.12, centre: (160, 60), sky: 0x05080a, star: 0xbfeee4 }.draw(c, t);
    let cam = Camera { dist: 7.8, cy: 56.0, ..camera() };
    let mut s = Scene::new(cam);
    let m = Xf { yaw: (t * 0.5).sin() * 0.35, pitch: 0.0, roll: 0.0, pos: V3::default() };
    let blink = (t * 6.0).fract() < 0.3;
    Cardputer::new().led(if blink { OK } else { 0x12301c }).with_back_edge().with_front_edge().draw(&mut s, &m);
    let glow = 1.0 - smooth(2.0, 3.6, local) + smooth(10.4, 11.6, local);
    screen_cover(&mut s, &m, glow, t);
    s.paint(c);
    if glow < 0.5 {
        let z = ((t * 1.2).fract() * 10.0) as i32;
        f.draw(c, "z", 226, 52 - z, 9, true, DIM);
        f.draw(c, "Z", 234, 43 - z, 11, true, DIM);
    }
    let pct = (12.0 + smooth(1.0, 10.0, local) * 88.0).round() as u32;
    let (x, y, w) = (60, 92, 200);
    c.fill_rect(x, y, w, 5, 0x1c2a32);
    c.fill_rect(x, y, w * pct as i32 / 100, 5, if pct >= 100 { OK } else { ACCENT });
    let label = if pct >= 100 { format!("100 %  ↑ {}", i18n::state(lang, State::Seeding)) } else { format!("{pct} %") };
    centred(c, f, &label, 9, true, if pct >= 100 { OK } else { TEXT }, 98);
}

/// Draws the help at `h.t` seconds.
pub fn render(c: &mut Canvas, f: &Fonts, h: &Help) {
    let t = h.t.rem_euclid(TIMELINE.length());
    let (scene, local) = TIMELINE.scene_at(t);
    let kick = TIMELINE.kick(t);
    let s = |k: Str| tr(h.lang, k);
    match scene {
        TITLE => {
            background(c, t, HUE, kick);
            title(c, t, local, kick);
        }
        KEYS => {
            background(c, t, HUE + 0.08, kick);
            panel(c, 8, 14, SCREEN_W - 16, 108, PRIMARY);
        }
        SWARM => {
            background(c, t, HUE - 0.06, kick);
            panel(c, 8, 14, SCREEN_W - 16, 108, ACCENT);
            swarm(c, t, local, kick);
        }
        DARK => dark(c, f, h.lang, t, local),
        _ => {
            Starfield { count: 90, speed: 0.22, centre: (160, 66), sky: 0x05080a, star: 0xd8fff6 }.draw(c, t);
            tesseract(c, t * 0.8, 160, 66, 62.0 + kick * 8.0, HUE);
            fade(c, 0.72, 0x05080a); // behind the credits
        }
    }
    copper(c, 0, 9, t);
    c.fill_rect(0, 152, SCREEN_W, c.h - 152, BAR);
    // every scene comes out of the dark
    fade(c, 1.0 - local / 0.35, 0x000000);

    match scene {
        TITLE => {
            centred(c, f, "ZEROTORRENT", 19, true, PRIMARY, 13);
            centred(c, f, s(Str::HelpTagline), 10, false, TEXT, 110);
        }
        KEYS => {
            centred(c, f, s(Str::HelpKeysTitle), 12, true, PRIMARY, 18);
            keys(c, f, h.lang, local);
        }
        SWARM => {
            centred(c, f, s(Str::HelpSwarmTitle), 12, true, ACCENT, 18);
            centred(c, f, s(Str::HelpWatch), 9, false, TEXT, 97);
            centred(c, f, &f.clip(h.watch_dir, 9, true, SCREEN_W - 24), 9, true, PRIMARY, 109);
        }
        DARK => {
            centred(c, f, s(Str::HelpScreenTitle), 12, true, WARN, 12);
            centred(c, f, s(Str::HelpScreen), 9, false, TEXT, 110);
            let files = format!("{} {}", s(Str::HelpFiles), h.download_dir);
            centred(c, f, &f.clip(&files, 9, false, SCREEN_W - 24), 9, false, DIM, 121);
        }
        _ => {
            centred(c, f, s(Str::HelpCreditsTitle), 12, true, PRIMARY, 18);
            for (i, l) in CREDITS.iter().enumerate() {
                centred(c, f, l, 10, false, TEXT, 44 + i as i32 * 16);
            }
        }
    }
    // the wavy scroller, in every scene but the dark one (its text is there)
    if scene != DARK {
        let text = s(Str::HelpScroller);
        let advance = |ch: &str| f.width(ch, 11, true);
        let width: i32 = text.chars().map(|ch| advance(&ch.to_string()) + 1).sum();
        let x = SCREEN_W - ((t * SCROLL_PX_PER_S) as i32).rem_euclid(width + SCREEN_W);
        let (glyphs, _) = wave_glyphs(text, x, 132, t, 4.0, HUE, advance);
        for g in glyphs.iter().filter(|g| g.x > -24 && g.x < SCREEN_W) {
            f.draw(c, &g.ch, g.x + 1, g.y + 1, 11, true, 0x000000);
            f.draw(c, &g.ch, g.x, g.y, 11, true, g.color);
        }
    }
    centred(c, f, s(Str::HelpHint), 9, false, DIM, 155);
}

/// A LocalSend question, drawn as a demo scene in the middle of the screen: who sends, what, the time left to answer
/// (`left` 1 to 0) and the keys. `t`: seconds since it was asked.
pub fn incoming(c: &mut Canvas, f: &Fonts, lang: Lang, t: f32, left: f32, from: &str, files: &[(String, u64)]) {
    let kick = TIMELINE.kick(t);
    Starfield { count: 80, speed: 0.3, centre: (160, 85), sky: 0x05080a, star: 0xd8fff6 }.draw(c, t);
    copper(c, 0, 9, t);
    copper(c, 161, 9, t + 1.7);
    // the panel comes in from small, then breathes on the beat
    let grow = smooth(0.0, 0.35, t);
    let (w, h) = ((280.0 * grow) as i32, (118.0 * grow) as i32 + (kick * 2.0) as i32);
    let (x, y) = ((SCREEN_W - w) / 2, (crate::SCREEN_H - h) / 2);
    if w < 40 {
        return;
    }
    panel(c, x, y, w, h, mix(ACCENT, PRIMARY, kick));
    copper_span(c, x + 1, w - 2, y + 1, 6, t * 1.3);
    if grow < 1.0 {
        return;
    }
    // the title rides a wave
    let title = tr(lang, Str::IncomingTitle);
    let advance = |ch: &str| f.width(ch, 13, true);
    let tw: i32 = title.chars().map(|ch| advance(&ch.to_string()) + 1).sum();
    let (glyphs, _) = wave_glyphs(title, (SCREEN_W - tw) / 2, y + 12, t, 2.5, HUE, advance);
    for g in &glyphs {
        f.draw(c, &g.ch, g.x + 1, g.y + 1, 13, true, 0x000000);
        f.draw(c, &g.ch, g.x, g.y, 13, true, g.color);
    }
    let room = w - 24;
    let line = format!("{} {}", from, tr(lang, Str::IncomingFrom));
    centred(c, f, &f.clip(&line, 9, false, room), 9, false, TEXT, y + 36);
    for (i, (name, size)) in files.iter().take(2).enumerate() {
        let text = if *size > 0 { format!("{name}  {}", i18n::size(lang, *size)) } else { name.clone() };
        centred(c, f, &f.clip(&text, 10, true, room), 10, true, PRIMARY, y + 52 + i as i32 * 14);
    }
    if files.len() > 2 {
        centred(c, f, &format!("+ {}", files.len() - 2), 9, false, DIM, y + 80);
    }
    // the time left to answer, emptying
    let (bx, bw) = (x + 20, w - 40);
    c.fill_rect(bx, y + h - 34, bw, 3, 0x1c2a32);
    c.fill_rect(bx, y + h - 34, (bw as f32 * left.clamp(0.0, 1.0)) as i32, 3, if left < 0.25 { WARN } else { ACCENT });
    // the keys, the yes one pulsing
    let keys = [("1", tr(lang, Str::KeyAccept), mix(OK, 0xffffff, kick * 0.5)), ("Esc", tr(lang, Str::KeyRefuse), DIM)];
    let widths: Vec<i32> = keys.iter().map(|(k, l, _)| f.width(k, 10, true) + 8 + 6 + f.width(l, 10, false)).collect();
    let mut kx = (SCREEN_W - widths.iter().sum::<i32>() - 24) / 2;
    for ((k, l, col), kw) in keys.iter().zip(&widths) {
        let cap = f.width(k, 10, true) + 8;
        c.fill_rounded(kx, y + h - 24, cap, 15, BORDER);
        f.draw(c, k, kx + 4, y + h - 23, 10, true, *col);
        f.draw(c, l, kx + cap + 6, y + h - 22, 10, false, *col);
        kx += kw + 24;
    }
}

/// What ZeroTorrent is made with (names and licences, the same in every language).
pub const CREDITS: [&str; 4] = ["librqbit · Apache-2.0", "Noto Sans · SIL OFL 1.1", "zerostack-cardputer3d · MIT", "ZeroTorrent · MIT"];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::LANGS;

    #[test]
    fn the_question_draws_at_every_moment_and_in_every_language() {
        for lang in LANGS {
            let Ok(f) = Fonts::load(lang) else { return };
            assert!(f.width(tr(lang, Str::IncomingTitle), 13, true) + 30 < 280, "{lang:?}");
            let mut c = Canvas::new(SCREEN_W, crate::SCREEN_H, 0);
            let files = vec![("debian-13.8.0-arm64-netinst.iso.torrent".to_owned(), 56_748); 3];
            for t in [0.0, 0.2, 1.0, 59.0] {
                incoming(&mut c, &f, lang, t, 1.0 - t / 60.0, "Pixel 8", &files);
            }
            incoming(&mut c, &f, lang, 2.0, 0.5, "Pixel 8", &[("Film".into(), 0)]);
        }
    }

    #[test]
    fn the_scenes_follow_the_track() {
        assert_eq!(TIMELINE.total_bars() as usize, chiptune::DEMO_BARS);
        assert_eq!(TIMELINE.scene_at(TIMELINE.starts()[DARK] + 0.1).0, DARK);
    }

    #[test]
    fn every_line_fits_and_every_scene_renders() {
        for lang in LANGS {
            let Ok(f) = Fonts::load(lang) else { return }; // skipped without Noto CJK
            let texts = [(Str::HelpTagline, 10, false), (Str::HelpWatch, 9, false), (Str::HelpScreen, 9, false), (Str::HelpHint, 9, false)];
            for (k, px, bold) in texts {
                assert!(f.width(tr(lang, k), px, bold) <= SCREEN_W - 20, "{lang:?} {k:?}");
            }
            for k in [Str::HelpKeysTitle, Str::HelpSwarmTitle, Str::HelpScreenTitle, Str::HelpCreditsTitle] {
                assert!(f.width(tr(lang, k), 12, true) <= SCREEN_W - 24, "{lang:?} {k:?}");
            }
            for (cap, label) in key_rows() {
                assert!(f.width(cap, 9, true) + 8 < CAP_W, "{cap}");
                assert!(f.width(tr(lang, label), 9, false) <= LABEL_MAX, "{lang:?} {label:?}");
            }
            let mut c = Canvas::new(SCREEN_W, crate::SCREEN_H, 0);
            for start in TIMELINE.starts() {
                for dt in [0.1, 1.0, 5.0, 11.0] {
                    render(
                        &mut c,
                        &f,
                        &Help { lang, t: start + dt, watch_dir: "~/Downloads/torrents/watch", download_dir: "~/Downloads/torrents" },
                    );
                }
            }
        }
    }
}
