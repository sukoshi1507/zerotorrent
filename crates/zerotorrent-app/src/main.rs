// SPDX-License-Identifier: MIT
//! ZeroTorrent: a lightweight BitTorrent client for the CardputerZero. See [`cli::USAGE`].
//!
//! The librqbit engine runs on its own thread; the loop here is the family's Gh0st OS loop (sleep on the keyboard, draw
//! only what changed, nothing drawn when behind) and never asks to keep the screen on: downloads go on with it off.

mod app;
mod cli;
mod log;
mod share;
mod web;

use app::App;
use cli::{Command, Options, Scene};
use std::path::Path;
use std::time::{Duration, Instant};
use zerostack_cardputer3d::chiptune::{Music, Track};
use zerostack_platform::input::{Hotplug, Key, KeyRouter, Keypad, Routed};
use zerostack_platform::{fb, gh0st, screenshot};
use zerotorrent_core::engine::Engine;
use zerotorrent_core::settings::{Settings, WEB_PORT};
use zerotorrent_core::{demo, paths, Snapshot};
use zerotorrent_ui::i18n::{tr, Str};
use zerotorrent_ui::screens;
use zerotorrent_ui::{Canvas, Fonts, Lang, SCREEN_H, SCREEN_W};

fn fail(msg: &str) -> ! {
    log::line(msg);
    std::process::exit(1)
}

fn main() {
    match cli::parse(std::env::args().skip(1)) {
        Ok(Command::Help) => print!("{}", cli::USAGE),
        Ok(Command::Version) => println!("zerotorrent {}", env!("CARGO_PKG_VERSION")),
        Ok(Command::Run(o)) => start(&o),
        Err(e) => {
            eprintln!("zerotorrent: {e}\n\n{}", cli::USAGE);
            std::process::exit(2)
        }
    }
}

/// How often the list is read from the engine while it is on screen.
const REFRESH: Duration = Duration::from_secs(1);
/// What is left of the 3 s Gh0st OS gives after SIGTERM, for the engine to save its state.
const STOP_WITHIN: Duration = Duration::from_millis(2500);

fn start(o: &Options) {
    let env_lang = Lang::from_code(&std::env::var("LANG").unwrap_or_default());
    match &o.png {
        // a capture neither reads nor writes the user's settings
        Some(out) => capture(o, o.lang.unwrap_or(env_lang), out).unwrap_or_else(|e| fail(&e)),
        None => {
            let data = paths::data_dir().unwrap_or_else(|| fail("no HOME: nowhere to keep the resume data"));
            log::open(&data);
            log::line(&format!("zerotorrent {}", env!("CARGO_PKG_VERSION")));
            let config = paths::config_dir();
            let (settings, problem) = config.as_deref().map_or_else(|| (Settings::default(), None), Settings::load);
            if let Some(p) = problem {
                log::line(&format!("settings ignored: {p}"));
            }
            let lang = o.lang.or_else(|| (!settings.lang.is_empty()).then(|| Lang::from_code(&settings.lang))).unwrap_or(env_lang);
            log::line(&format!("files in {}, peers {} per torrent", settings.download_dir.display(), settings.peer_limit));
            let engine = Engine::start(&settings, &data);
            let mut app = App::new(lang, Snapshot::default(), settings.clone());
            let watch = paths::watch_dir(&settings.download_dir);
            let share = settings.localsend.then(|| share::Share::start(data.join("localsend"), watch.clone())).and_then(|r| match r {
                Ok(s) => {
                    log::line(&format!("LocalSend on port {}, files to {}", s.port(), watch.display()));
                    Some(s)
                }
                Err(e) => {
                    log::line(&format!("LocalSend not started: {e}"));
                    None
                }
            });
            app.localsend = share.is_some();
            let web = settings.web.then(|| start_web(&engine, watch, &mut app)).flatten();
            run(app, engine, share, web, config.as_deref());
        }
    }
}

/// The phone page, with a new code; its address goes to the settings screen.
fn start_web(engine: &Engine, watch: std::path::PathBuf, app: &mut App) -> Option<web::Web> {
    let code = web::new_code();
    let ctx = web::Ctx::new(code.clone(), watch, Box::new(engine.remote()));
    match web::Web::start(ctx, std::net::SocketAddr::from(([0, 0, 0, 0], WEB_PORT))) {
        Ok(w) => {
            let ip = zerotorrent_send::discovery::lan_addresses().first().map_or("<ip>".to_owned(), ToString::to_string);
            log::line(&format!("web page on http://{ip}:{}", w.port)); // the code stays off the log
            app.web = Some(format!("http://{ip}:{}  {} {code}", w.port, tr(app.lang, Str::WebCode)));
            Some(w)
        }
        Err(e) => {
            log::line(&format!("web page not started on port {WEB_PORT}: {e}"));
            None
        }
    }
}

/// `--png`: one screen of the demo list, always the same picture (no clock, no network, no settings read).
fn capture(o: &Options, lang: Lang, out: &Path) -> Result<(), String> {
    let scene = o.scene;
    let snapshot = if scene == Scene::Empty { Snapshot::default() } else { demo::snapshot() };
    // the default folder, shown from ~: the same picture whoever takes it
    let mut app = App::new(lang, snapshot, Settings::default());
    let now = Instant::now();
    match scene {
        Scene::List | Scene::Empty => {}
        Scene::Add => {
            app.on_key(Key::Char('a'), now);
            for c in "magnet:?xt=urn:btih:5a8062c076fa85e8056451c0d9aa04349ae27909&dn=debian-13.2.0-arm64-netinst.iso".chars() {
                app.on_key(Key::Char(c), now);
            }
        }
        Scene::Delete => {
            app.on_key(Key::Down, now);
            app.on_key(Key::Char('d'), now);
        }
        Scene::Help => app.open_help(now, o.at.unwrap_or(2.0)),
        Scene::Detail => app.on_key(Key::Enter, now),
        Scene::Incoming => {
            let (answer, _) = std::sync::mpsc::channel();
            let files = vec![("debian-13.2.0-arm64-netinst.iso.torrent".to_owned(), 51_200)];
            // asked 4 s ago: the panel is in place and the time left has started to go down
            let asked = now.checked_sub(Duration::from_secs(4)).unwrap_or(now);
            app.on_share(share::ShareEvent::Incoming { from: "Pixel 8".into(), files, answer }, asked);
        }
        Scene::Web => {
            app.web = Some(format!("http://192.168.1.20:{WEB_PORT}  {} 482913", tr(lang, Str::WebCode)));
            app.settings.web = true;
            app.on_key(Key::Char('s'), now);
            for _ in 0..8 {
                app.on_key(Key::Down, now);
            }
        }
        Scene::Settings => {
            app.on_key(Key::Char('s'), now);
            app.on_key(Key::Down, now);
            app.on_key(Key::Right, now);
            app.on_key(Key::Right, now);
            let _ = app.take_commands();
        }
    }
    let fonts = Fonts::load(lang)?;
    let mut canvas = Canvas::new(SCREEN_W, SCREEN_H, 0);
    app.with_view(now, |v| screens::render(&mut canvas, &fonts, v));
    screenshot::write_png(out, &canvas.to_rgba(), SCREEN_W as u32, SCREEN_H as u32)
}

fn run(mut app: App, mut engine: Engine, share: Option<share::Share>, web: Option<web::Web>, config: Option<&Path>) {
    gh0st::catch_signals();
    // before anything that starts a program: the link's descriptor must not be inherited
    let mut shell = gh0st::Shell::new(Instant::now());
    let framebuffer = fb::Framebuffer::open(SCREEN_W as usize, SCREEN_H as usize).unwrap_or_else(|e| fail(&e));
    let mut fonts = Fonts::load(app.lang).unwrap_or_else(|e| fail(&e));
    let mut keypads = Keypad::discover();
    if keypads.is_empty() {
        log::line("no keyboard found in /dev/input (the screen still works)");
    }
    let mut router = KeyRouter::default();
    let mut hotplug = Hotplug::new("/dev/input", Instant::now());
    let mut canvas = Canvas::new(SCREEN_W, SCREEN_H, 0);
    // the help's music, by cue; None inside when no player program could be started (the help stays silent)
    let mut music: Option<(u32, Option<Music>)> = None;
    while !app.want_quit && !gh0st::quit_requested() {
        let now = Instant::now();
        // behind another app or with the screen off: nothing is drawn, the keyboard is closed, the engine goes on
        match shell.follow(now, &mut keypads, &mut router, Keypad::discover) {
            Some(gh0st::Change::Pause) => log::line("paused by the shell"),
            Some(gh0st::Change::Resume) => {
                log::line("resumed");
                framebuffer.invalidate();
            }
            None => {}
        }
        if !shell.behind && hotplug.changed(now) {
            keypads = Keypad::discover();
            router = KeyRouter::default();
        }
        for kp in &mut keypads {
            for ev in kp.poll() {
                shell.touch(now);
                for r in router.on_event(ev, now) {
                    match r {
                        Routed::Down(Key::PrintScreen) => {
                            match screenshot::save(paths::APP, &canvas.to_rgba(), SCREEN_W as u32, SCREEN_H as u32) {
                                Ok(p) => log::line(&format!("screenshot {}", p.display())),
                                Err(e) => log::line(&e),
                            }
                        }
                        Routed::Down(key) if !shell.behind => app.on_key(key, now),
                        _ => {}
                    }
                }
            }
        }
        app.tick(now);
        for c in app.take_commands() {
            log::line(&format!("{c:?}"));
            engine.send(c);
        }
        while let Some(e) = share.as_ref().and_then(|s| s.events.try_recv().ok()) {
            log::line(&format!("localsend: {e:?}"));
            app.on_share(e, now);
        }
        for e in engine.take_events() {
            log::line(&format!("{e:?}"));
            app.on_event(&e, now);
        }
        // read while behind too: the list is ready at once when the app comes back
        if let Some(s) = engine.snapshot() {
            app.update(s);
        }
        if std::mem::take(&mut app.settings_changed) {
            if let Some(Err(e)) = config.map(|d| app.settings.save(d)) {
                log::line(&format!("settings not saved: {e}"));
            }
        }
        // the screen may turn off while torrents move: kept on only while the help's demo plays
        shell.link.awake(!shell.behind && app.animating());
        let wanted = if shell.behind { None } else { app.music(now) };
        if wanted.map(|(cue, _)| cue) != music.as_ref().map(|(cue, _)| *cue) {
            drop(music.take()); // the old player goes first
            music = wanted.map(|(cue, at)| (cue, Music::start(Track::Demo, at)));
        }
        if !fonts.serves(app.lang) {
            match Fonts::load(app.lang) {
                Ok(f) => fonts = f,
                Err(e) => log::line(&e),
            }
        }
        if shell.frame(app.take_dirty(), now) {
            app.with_view(now, |v| screens::render(&mut canvas, &fonts, v));
            if let Err(e) = framebuffer.present(&canvas) {
                log::line(&format!("framebuffer: {e}"));
            }
        }
        let after = Instant::now();
        let due = if shell.behind { None } else { Some(app.due(after).map_or(REFRESH, |d| d.min(REFRESH))) };
        shell.sleep(keypads.iter().map(Keypad::fd), after, due);
    }
    drop(music); // no player left behind
    log::line("quit");
    // the servers end with the process; stopping them first would eat into the 3 s Gh0st OS gives
    drop((share, web));
    let t = Instant::now();
    let stopped = engine.stop(STOP_WITHIN);
    log::line(&format!("engine {} in {} ms", if stopped { "stopped" } else { "still stopping" }, t.elapsed().as_millis()));
    // leave a black screen rather than the last picture
    canvas.fill_rect(0, 0, SCREEN_W, SCREEN_H, 0);
    let _ = framebuffer.present(&canvas);
}
