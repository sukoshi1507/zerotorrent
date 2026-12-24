// SPDX-License-Identifier: MIT
//! The app without its screen and keyboard: what is selected, which window is open, what the keys do. The engine sends
//! its snapshots and events here and takes the commands; the settings changed on screen are saved by the loop.

use crate::share::{ShareEvent, ASK_TIMEOUT};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use zerostack_platform::input::Key;
use zerotorrent_core::engine::{Command, Event};
use zerotorrent_core::settings::{Settings, FIELDS};
use zerotorrent_core::{paths, Snapshot};
use zerotorrent_ui::demo;
use zerotorrent_ui::i18n::{tr, Str};
use zerotorrent_ui::screens::{Overlay, View};
use zerotorrent_ui::Lang;

/// How long a message stays in place of the key hints.
const BANNER_FOR: Duration = Duration::from_secs(4);
/// A magnet link longer than this is not one (the longest real ones carry many trackers).
const MAX_LINK: usize = 4096;
/// The help's demo is drawn at 20 frames a second.
pub const HELP_FRAME: Duration = Duration::from_millis(50);

/// The clock of the help's demo: where it was at `since`. Each start, jump or unmute is a new `cue` for the music.
#[derive(Clone, Copy, Debug)]
struct HelpClock {
    since: Instant,
    at: f32,
    cue: u32,
}

impl HelpClock {
    fn t(&self, now: Instant) -> f32 {
        self.at + now.duration_since(self.since).as_secs_f32()
    }
}

/// The arrows of the CardputerZero are Fn + f, z, x, c: those letters alone move too wherever nothing is being typed.
pub fn arrow(key: Key) -> Key {
    match key {
        Key::Char('f') => Key::Up,
        Key::Char('x') => Key::Down,
        Key::Char('z') => Key::Left,
        Key::Char('c') => Key::Right,
        k => k,
    }
}

/// What waits for the person's answer to a LocalSend question.
#[derive(Debug)]
enum Pending {
    /// Files: the sender waits for the answer.
    Files(Sender<bool>),
    /// A magnet link sent as text: added on yes.
    Magnet(String),
}

pub struct App {
    pub lang: Lang,
    pub snapshot: Snapshot,
    pub selected: usize,
    pub overlay: Overlay,
    banner: Option<(String, bool, Instant)>,
    /// Where the running engine puts the files (a new folder in the settings applies at the next start).
    pub download_dir: PathBuf,
    pub settings: Settings,
    pub want_quit: bool,
    dirty: bool,
    /// Commands not yet taken by the engine.
    commands: Vec<Command>,
    /// The settings were changed on screen: to be saved.
    pub settings_changed: bool,
    help: Option<HelpClock>,
    cues: u32,
    /// The help's music is off (`m`), for the rest of the run.
    pub muted: bool,
    /// What a LocalSend question is about, and when it was asked.
    incoming: Option<(Pending, Instant)>,
    /// The phone page's address and code, when it runs.
    pub web: Option<String>,
    pub localsend: bool,
}

impl App {
    pub fn new(lang: Lang, snapshot: Snapshot, settings: Settings) -> Self {
        Self {
            lang,
            snapshot,
            selected: 0,
            overlay: Overlay::None,
            banner: None,
            download_dir: settings.download_dir.clone(),
            settings,
            want_quit: false,
            dirty: true,
            commands: Vec::new(),
            settings_changed: false,
            help: None,
            cues: 0,
            muted: false,
            incoming: None,
            web: None,
            localsend: false,
        }
    }

    /// What the LocalSend server reports.
    pub fn on_share(&mut self, e: ShareEvent, now: Instant) {
        let l = self.lang;
        match e {
            ShareEvent::Incoming { from, files, answer } => {
                if self.incoming.is_some() {
                    let _ = answer.send(false); // one at a time: the sender may try again
                    return;
                }
                self.help = None;
                self.overlay = Overlay::Incoming { from, files };
                self.incoming = Some((Pending::Files(answer), now));
            }
            ShareEvent::Magnet { from, link } => {
                if self.incoming.is_some() {
                    return; // one question at a time
                }
                self.help = None;
                self.overlay = Overlay::Incoming { from, files: vec![(crate::share::magnet_name(&link), 0)] };
                self.incoming = Some((Pending::Magnet(link), now));
            }
            ShareEvent::Refused { from, file } => self.say(&format!("{} {file} ({from})", tr(l, Str::RefusedNotTorrent)), true, now),
            ShareEvent::Saved(name) => self.say(&format!("{} {name}", tr(l, Str::Received)), false, now),
        }
        self.dirty = true;
    }

    fn answer(&mut self, yes: bool, now: Instant) {
        match self.incoming.take() {
            Some((Pending::Files(answer), _)) => {
                let _ = answer.send(yes);
            }
            Some((Pending::Magnet(link), _)) if yes => self.send(Command::AddMagnet(link), now),
            _ => {}
        }
        self.overlay = Overlay::None;
    }

    fn cue(&mut self) -> u32 {
        self.cues += 1;
        self.cues
    }

    /// Opens the help `at` seconds into its demo.
    pub fn open_help(&mut self, now: Instant, at: f32) {
        self.overlay = Overlay::Help;
        let cue = self.cue();
        self.help = Some(HelpClock { since: now, at, cue });
        self.dirty = true;
    }

    /// The help or a LocalSend question is on screen: the screen is kept on and redrawn at [`HELP_FRAME`].
    pub fn animating(&self) -> bool {
        self.help.is_some() || self.incoming.is_some()
    }

    /// The music wanted now: its cue (a new one restarts it) and where to start in the track.
    pub fn music(&self, now: Instant) -> Option<(u32, f32)> {
        self.help.filter(|_| !self.muted).map(|h| (h.cue, h.t(now)))
    }

    fn say(&mut self, msg: &str, error: bool, now: Instant) {
        self.banner = Some((msg.to_owned(), error, now));
    }

    fn selected_id(&self) -> Option<usize> {
        self.snapshot.torrents.get(self.selected).map(|t| t.id)
    }

    fn send(&mut self, c: Command, now: Instant) {
        if matches!(c, Command::AddMagnet(_)) {
            self.say(tr(self.lang, Str::Adding), false, now);
        }
        self.commands.push(c);
    }

    /// What the engine reports, as a message.
    pub fn on_event(&mut self, e: &Event, now: Instant) {
        let l = self.lang;
        match e {
            Event::Started { .. } => return,
            Event::Added(name) => self.say(&format!("{} {name}", tr(l, Str::Added)), false, now),
            Event::AlreadyThere(name) => self.say(&format!("{} {name}", tr(l, Str::AlreadyThere)), false, now),
            Event::Failed(why) => self.say(&format!("{} {why}", tr(l, Str::Failed)), true, now),
        }
        self.dirty = true;
    }

    pub fn on_key(&mut self, key: Key, now: Instant) {
        self.dirty = true;
        if key == Key::F2 {
            self.lang = self.lang.next();
            self.settings.lang = self.lang.code().into();
            self.settings_changed = true;
            return;
        }
        // nothing is typed outside the magnet window and a settings field being edited
        let typing = matches!(self.overlay, Overlay::Add { .. } | Overlay::Settings { edit: Some(_), .. });
        let key = if typing { key } else { arrow(key) };
        match &mut self.overlay {
            Overlay::Add { text } => match key {
                Key::Esc => self.overlay = Overlay::None,
                Key::Backspace => {
                    text.pop();
                }
                Key::Enter => {
                    let link = text.trim().to_owned();
                    self.overlay = Overlay::None;
                    if !link.is_empty() {
                        self.send(Command::AddMagnet(link), now);
                    }
                }
                Key::Char(c) if text.len() < MAX_LINK => text.push(c),
                _ => {}
            },
            Overlay::Delete => match key {
                Key::Char('1') | Key::Char('2') => {
                    let erase_files = key == Key::Char('2');
                    self.overlay = Overlay::None;
                    if let Some(id) = self.selected_id() {
                        self.send(Command::Remove { id, erase_files }, now);
                    }
                }
                Key::Esc => self.overlay = Overlay::None,
                _ => {}
            },
            Overlay::Incoming { .. } => match key {
                Key::Char('1') | Key::Enter => self.answer(true, now),
                Key::Char('2') | Key::Esc => self.answer(false, now),
                _ => {}
            },
            Overlay::Help => match key {
                Key::Esc | Key::Enter | Key::Help | Key::Char('h') | Key::Char('q') => {
                    self.overlay = Overlay::None;
                    self.help = None;
                }
                Key::Left | Key::Right => {
                    let cue = self.cue();
                    if let Some(h) = &mut self.help {
                        *h = HelpClock { since: now, at: demo::TIMELINE.jump(h.t(now), if key == Key::Right { 1 } else { -1 }), cue };
                    }
                }
                Key::Char('m') => {
                    self.muted = !self.muted;
                    let cue = self.cue();
                    if let Some(h) = &mut self.help {
                        *h = HelpClock { since: now, at: h.t(now), cue };
                    }
                }
                _ => {}
            },
            Overlay::Detail => match key {
                Key::Esc | Key::Enter => self.overlay = Overlay::None,
                Key::Char('p') => {
                    if let Some(id) = self.selected_id() {
                        self.send(Command::TogglePause(id), now);
                    }
                }
                Key::Char('d') => self.overlay = Overlay::Delete,
                Key::Up => self.selected = self.selected.saturating_sub(1),
                Key::Down => self.selected = (self.selected + 1).min(self.snapshot.torrents.len().saturating_sub(1)),
                _ => {}
            },
            Overlay::Settings { row, edit } => {
                let field = FIELDS[*row];
                match edit {
                    Some(text) => match key {
                        Key::Esc => *edit = None,
                        Key::Backspace => {
                            text.pop();
                        }
                        Key::Enter => {
                            let typed = std::mem::take(text);
                            *edit = None;
                            match self.settings.set_text(field, &typed) {
                                Ok(changed) => self.changed(field, changed, now),
                                Err(hint) => self.say(&format!("{} {hint}", tr(self.lang, Str::Failed)), true, now),
                            }
                        }
                        Key::Char(c) if text.len() < 512 => text.push(c),
                        _ => {}
                    },
                    None => match key {
                        Key::Esc | Key::Char('s') => self.overlay = Overlay::None,
                        Key::Up => *row = row.saturating_sub(1),
                        Key::Down => *row = (*row + 1).min(FIELDS.len() - 1),
                        Key::Enter if field.typed() => *edit = Some(self.settings.text(field)),
                        Key::Left | Key::Right | Key::Enter => {
                            let changed = self.settings.step(field, key != Key::Left);
                            self.changed(field, changed, now);
                        }
                        _ => {}
                    },
                }
            }
            Overlay::None => match key {
                Key::Up => self.selected = self.selected.saturating_sub(1),
                Key::Down => self.selected = (self.selected + 1).min(self.snapshot.torrents.len().saturating_sub(1)),
                Key::Char('a') => self.overlay = Overlay::Add { text: String::new() },
                Key::Char('p') => {
                    if let Some(id) = self.selected_id() {
                        self.send(Command::TogglePause(id), now);
                    }
                }
                Key::Char('d') if self.selected_id().is_some() => self.overlay = Overlay::Delete,
                Key::Enter if self.selected_id().is_some() => self.overlay = Overlay::Detail,
                Key::Char('s') => self.overlay = Overlay::Settings { row: 0, edit: None },
                Key::Char('h') | Key::Help => self.open_help(now, 0.0),
                Key::Char('q') | Key::Esc => self.want_quit = true,
                _ => self.dirty = false,
            },
        }
    }

    /// A settings row changed: saved, applied at once when it can be, else said to take effect at the next start.
    fn changed(&mut self, field: zerotorrent_core::settings::Field, changed: bool, now: Instant) {
        use zerotorrent_core::settings::Field;
        if !changed {
            return;
        }
        self.settings_changed = true;
        match field {
            Field::Lang => self.lang = Lang::from_code(&self.settings.lang),
            Field::Down | Field::Up => self
                .commands
                .push(Command::SetLimits { down_kbps: self.settings.download_limit_kbps, up_kbps: self.settings.upload_limit_kbps }),
            _ => self.say(tr(self.lang, Str::Restart), false, now),
        }
    }

    /// A new list from the engine; the selection follows the same torrent when it can.
    pub fn update(&mut self, snapshot: Snapshot) {
        let id = self.selected_id();
        self.snapshot = snapshot;
        if let Some(i) = id.and_then(|id| self.snapshot.torrents.iter().position(|t| t.id == id)) {
            self.selected = i;
        }
        self.selected = self.selected.min(self.snapshot.torrents.len().saturating_sub(1));
        self.dirty = true;
    }

    pub fn tick(&mut self, now: Instant) {
        // the sender stopped waiting: the question goes away
        if self.incoming.as_ref().is_some_and(|(_, at)| now.duration_since(*at) >= ASK_TIMEOUT) {
            self.answer(false, now);
            self.dirty = true;
        }
        if self.animating() {
            self.dirty = true;
        }
        if self.banner.as_ref().is_some_and(|(_, _, at)| now.duration_since(*at) >= BANNER_FOR) {
            self.banner = None;
            self.dirty = true;
        }
    }

    /// When something has to change on the screen without a key: the end of a message.
    pub fn due(&self, now: Instant) -> Option<Duration> {
        if self.animating() {
            return Some(HELP_FRAME);
        }
        self.banner.as_ref().map(|(_, _, at)| (*at + BANNER_FOR).saturating_duration_since(now))
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn take_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }

    /// Draws with the folders as the screen shows them.
    pub fn with_view<R>(&self, now: Instant, f: impl FnOnce(&View) -> R) -> R {
        let download_dir = paths::tilde(&self.download_dir);
        let watch_dir = paths::tilde(&paths::watch_dir(&self.download_dir));
        let view = View {
            lang: self.lang,
            snapshot: &self.snapshot,
            selected: self.selected,
            overlay: &self.overlay,
            banner: self.banner.as_ref().map(|(m, e, _)| (m.as_str(), *e)),
            download_dir: &download_dir,
            watch_dir: &watch_dir,
            settings: &self.settings,
            help_t: self.help.map_or(0.0, |h| h.t(now)),
            web: self.web.as_deref(),
            localsend: self.localsend,
            incoming_t: self.incoming.as_ref().map_or(0.0, |(_, at)| now.duration_since(*at).as_secs_f32()),
            incoming_left: self
                .incoming
                .as_ref()
                .map_or(1.0, |(_, at)| 1.0 - now.duration_since(*at).as_secs_f32() / ASK_TIMEOUT.as_secs_f32()),
        };
        f(&view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zerotorrent_core::demo;

    fn app() -> App {
        App::new(Lang::Fr, demo::snapshot(), Settings { download_dir: PathBuf::from("/tmp/t"), ..Settings::default() })
    }

    #[test]
    fn arrows_stay_in_the_list() {
        let (mut a, now) = (app(), Instant::now());
        a.on_key(Key::Up, now);
        assert_eq!(a.selected, 0);
        for _ in 0..10 {
            a.on_key(Key::Down, now);
        }
        assert_eq!(a.selected, a.snapshot.torrents.len() - 1);
    }

    #[test]
    fn a_typed_magnet_becomes_a_command() {
        let (mut a, now) = (app(), Instant::now());
        a.on_key(Key::Char('a'), now);
        for c in "magnet:?xx".chars() {
            a.on_key(Key::Char(c), now);
        }
        a.on_key(Key::Backspace, now);
        // q is a letter of the link here, not quit
        a.on_key(Key::Char('q'), now);
        assert!(!a.want_quit);
        a.on_key(Key::Enter, now);
        assert_eq!(a.take_commands(), [Command::AddMagnet("magnet:?xq".into())]);
        assert_eq!(a.overlay, Overlay::None);
    }

    #[test]
    fn delete_asks_how() {
        let (mut a, now) = (app(), Instant::now());
        a.on_key(Key::Down, now);
        a.on_key(Key::Char('d'), now);
        assert_eq!(a.overlay, Overlay::Delete);
        a.on_key(Key::Char('2'), now);
        assert_eq!(a.take_commands(), [Command::Remove { id: 2, erase_files: true }]);
        a.on_key(Key::Char('d'), now);
        a.on_key(Key::Esc, now);
        assert!(a.take_commands().is_empty() && !a.want_quit);
    }

    #[test]
    fn the_selection_follows_its_torrent() {
        let mut a = app();
        a.selected = 2; // id 3
        let mut s = demo::snapshot();
        s.torrents.remove(0);
        a.update(s);
        assert_eq!(a.selected_id(), Some(3));
        a.update(Snapshot::default());
        assert_eq!(a.selected, 0);
    }

    #[test]
    fn settings_change_live_or_at_the_next_start() {
        let (mut a, now) = (app(), Instant::now());
        a.on_key(Key::Char('s'), now);
        a.on_key(Key::Down, now); // download limit
        a.on_key(Key::Right, now);
        assert_eq!(a.take_commands(), [Command::SetLimits { down_kbps: 50, up_kbps: 0 }]);
        assert!(std::mem::take(&mut a.settings_changed));
        for _ in 0..3 {
            a.on_key(Key::Down, now); // port
        }
        a.on_key(Key::Enter, now);
        a.on_key(Key::Backspace, now);
        for c in "6881".chars() {
            a.on_key(Key::Char(c), now);
        }
        a.on_key(Key::Enter, now);
        assert_eq!(a.settings.listen_port, 6881);
        assert!(a.due(now).is_some(), "the restart is said");
        a.on_key(Key::Up, now);
        a.on_key(Key::Up, now);
        a.on_key(Key::Up, now);
        a.on_key(Key::Up, now); // language
        a.on_key(Key::Right, now);
        assert_eq!(a.lang, Lang::En);
        a.on_key(Key::Esc, now);
        assert_eq!(a.overlay, Overlay::None);
    }

    #[test]
    fn enter_opens_the_detail_and_keys_still_work_there() {
        let (mut a, now) = (app(), Instant::now());
        a.on_key(Key::Enter, now);
        assert_eq!(a.overlay, Overlay::Detail);
        a.on_key(Key::Char('p'), now);
        assert_eq!(a.take_commands(), [Command::TogglePause(1)]);
        a.on_key(Key::Esc, now);
        assert_eq!(a.overlay, Overlay::None);
    }

    #[test]
    fn the_help_plays_jumps_and_goes_quiet() {
        let (mut a, now) = (app(), Instant::now());
        a.on_key(Key::Char('h'), now);
        assert!(a.animating());
        assert_eq!(a.due(now), Some(HELP_FRAME));
        let (cue, at) = a.music(now).unwrap();
        assert_eq!(at, 0.0);
        a.on_key(Key::Right, now);
        let (next, at) = a.music(now).unwrap();
        assert!(next != cue && at == zerotorrent_ui::demo::TIMELINE.starts()[1]);
        a.on_key(Key::Char('m'), now);
        assert!(a.muted && a.music(now).is_none());
        a.on_key(Key::Char('m'), now);
        assert!(a.music(now).is_some());
        // q closes the help, it does not quit
        a.on_key(Key::Char('q'), now);
        assert!(!a.want_quit && !a.animating() && a.music(now).is_none());
        assert_eq!(a.overlay, Overlay::None);
    }

    #[test]
    fn a_localsend_transfer_is_asked_and_answered_once() {
        let (mut a, now) = (app(), Instant::now());
        let (tx, rx) = std::sync::mpsc::channel();
        a.on_share(ShareEvent::Incoming { from: "Pixel".into(), files: vec![("a.torrent".into(), 10)], answer: tx }, now);
        assert!(matches!(a.overlay, Overlay::Incoming { .. }));
        // a second one while the first is asked is refused at once
        let (tx2, rx2) = std::sync::mpsc::channel();
        a.on_share(ShareEvent::Incoming { from: "Other".into(), files: vec![], answer: tx2 }, now);
        assert_eq!(rx2.recv(), Ok(false));
        a.on_key(Key::Char('1'), now);
        assert_eq!(rx.recv(), Ok(true));
        assert_eq!(a.overlay, Overlay::None);
        // nobody answers: refused when the sender gives up
        let (tx, rx) = std::sync::mpsc::channel();
        a.on_share(ShareEvent::Incoming { from: "Pixel".into(), files: vec![], answer: tx }, now);
        a.tick(now + ASK_TIMEOUT);
        assert_eq!((rx.recv(), &a.overlay), (Ok(false), &Overlay::None));
        a.on_share(ShareEvent::Saved("b.torrent".into()), now);
        // a magnet sent as text: asked, then added
        a.on_share(ShareEvent::Magnet { from: "Pixel".into(), link: "magnet:?xt=urn:btih:ab&dn=x".into() }, now);
        assert_eq!(a.overlay, Overlay::Incoming { from: "Pixel".into(), files: vec![("x".into(), 0)] });
        a.on_key(Key::Enter, now);
        assert_eq!(a.take_commands(), [Command::AddMagnet("magnet:?xt=urn:btih:ab&dn=x".into())]);
        assert!(a.due(now).is_some(), "said in the banner");
    }

    #[test]
    fn f_z_x_c_move_without_fn_but_not_while_typing() {
        let (mut a, now) = (app(), Instant::now());
        a.on_key(Key::Char('x'), now);
        assert_eq!(a.selected, 1, "x is down in the list");
        a.on_key(Key::Char('s'), now);
        a.on_key(Key::Char('x'), now); // download limit
        a.on_key(Key::Char('c'), now);
        assert_eq!(a.take_commands(), [Command::SetLimits { down_kbps: 50, up_kbps: 0 }]);
        a.on_key(Key::Char('z'), now);
        a.on_key(Key::Char('f'), now);
        assert_eq!(a.settings.download_limit_kbps, 0);
        a.on_key(Key::Esc, now);
        a.on_key(Key::Char('a'), now);
        for ch in "fzxc".chars() {
            a.on_key(Key::Char(ch), now);
        }
        assert_eq!(a.overlay, Overlay::Add { text: "fzxc".into() }, "letters of a magnet link stay letters");
    }

    #[test]
    fn messages_go_away() {
        let (mut a, now) = (app(), Instant::now());
        a.on_event(&Event::Failed("disk".into()), now);
        assert!(a.due(now).is_some());
        a.tick(now + BANNER_FOR);
        assert!(a.due(now).is_none());
    }
}
