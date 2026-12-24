// SPDX-License-Identifier: MIT
//! The screens, laid out with ratatui on the 53x14 grid (see [`crate::grid`]) and painted on the canvas.
//!
//! ```text
//! row 0        title bar: name, total speeds, free space
//! rows 1-12    the list, two rows per torrent (six on screen)
//! row 13       key hints, or a message
//! ```

use crate::canvas::Canvas;
use crate::font::Fonts;
use crate::grid::{self, COLS, RIGHT, ROWS};
use crate::i18n::{self, tr, Lang, Str};
use crate::style::{self, c};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph, StatefulWidget, Widget, Wrap};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use zerotorrent_core::settings::{Field, Settings, FIELDS};
use zerotorrent_core::{Snapshot, State, TorrentView};

/// A window over the list.
#[derive(Clone, Debug, PartialEq)]
pub enum Overlay {
    None,
    /// Typing a magnet link.
    Add {
        text: String,
    },
    /// Asking how to remove the selected torrent.
    Delete,
    /// The help, played as a demo (see [`crate::demo`]).
    Help,
    /// Everything known about the selected torrent.
    Detail,
    /// The settings; `edit` holds the text of a row being typed.
    Settings {
        row: usize,
        edit: Option<String>,
    },
    /// A LocalSend transfer waiting for the person's answer: who sends, and the files (name, size).
    Incoming {
        from: String,
        files: Vec<(String, u64)>,
    },
}

/// Everything a screen needs, owned by the app.
pub struct View<'a> {
    pub lang: Lang,
    pub snapshot: &'a Snapshot,
    pub selected: usize,
    pub overlay: &'a Overlay,
    /// A message in place of the key hints, and whether it is an error.
    pub banner: Option<(&'a str, bool)>,
    /// Folders as shown (`~/...`).
    pub download_dir: &'a str,
    pub watch_dir: &'a str,
    pub settings: &'a Settings,
    /// Seconds into the help's demo (used while it is open).
    pub help_t: f32,
    /// The phone page's address and code when it runs (`http://192.168.1.20:8090  code 123456`).
    pub web: Option<&'a str>,
    /// LocalSend runs.
    pub localsend: bool,
}

const LIST_ROWS: u16 = ROWS - 2;
const BAR_CELLS: usize = 18;

fn st(fg: u32) -> Style {
    Style::default().fg(c(fg))
}

fn title_bar(buf: &mut Buffer, v: &View) {
    let area = Rect::new(0, 0, COLS, 1);
    buf.set_style(area, Style::default().bg(c(style::BAR)));
    buf.set_line(1, 0, &Line::from(Span::styled("ZeroTorrent", st(style::PRIMARY).add_modifier(Modifier::BOLD))), 14);
    let s = v.snapshot;
    let mut right = vec![
        Span::styled("↓ ", st(style::ACCENT)),
        Span::styled(i18n::speed(v.lang, s.down), st(style::TEXT)),
        Span::raw(" "),
        Span::styled("↑ ", st(style::ACCENT)),
        Span::styled(i18n::speed(v.lang, s.up), st(style::TEXT)),
    ];
    if let Some(free) = s.free {
        right.push(Span::raw("  "));
        right.push(Span::styled(format!("{} {}", i18n::size(v.lang, free), tr(v.lang, Str::Free)), st(style::DIM)));
    }
    let line = Line::from(right).right_aligned();
    line.render(Rect::new(14, 0, COLS - 15, 1), buf);
}

/// The icon and colour of a state.
fn mark(state: State) -> (&'static str, u32) {
    match state {
        State::Downloading => ("↓", style::ACCENT),
        State::Seeding => ("↑", style::OK),
        State::Paused => ("‖", style::DIM),
        State::Metadata | State::Checking => ("○", style::WARN),
        State::Error => ("×", style::ERROR),
    }
}

/// A thin bar of `cells` cells: the done part in `fill`, the rest in the border colour.
fn bar(fraction: f64, cells: usize, fill: u32) -> Vec<Span<'static>> {
    let done = ((fraction * cells as f64).round() as usize).min(cells);
    vec![Span::styled("━".repeat(done), st(fill)), Span::styled("━".repeat(cells - done), st(style::BORDER))]
}

fn item(lang: Lang, t: &TorrentView) -> ListItem<'static> {
    let (icon, color) = mark(t.state);
    let name = if t.name.is_empty() { tr(lang, Str::NoName).to_owned() } else { t.name.clone() };
    let first =
        Line::from(vec![Span::styled(format!("{icon} "), st(color).add_modifier(Modifier::BOLD)), Span::styled(name, st(style::TEXT))]);
    // the percentage goes at the end of the first row: written by `list` over the name's last cells
    let mut second = vec![Span::raw("  ")];
    second.extend(bar(t.fraction(), BAR_CELLS, color));
    second.push(Span::raw("  "));
    let detail = match t.state {
        State::Downloading => {
            let mut d = format!("↓{}  {}", i18n::speed(lang, t.down), i18n::peers(lang, t.peers));
            if let Some(eta) = t.eta {
                d.push_str(&format!("  {}", i18n::eta(lang, eta)));
            }
            d
        }
        State::Seeding => format!("{} ↑{}", i18n::state(lang, t.state), i18n::speed(lang, t.up)),
        State::Metadata => format!("{}  {}", i18n::state(lang, t.state), i18n::peers(lang, t.peers)),
        State::Error => format!("{} : {}", i18n::state(lang, t.state), t.error.as_deref().unwrap_or("")),
        State::Paused | State::Checking => i18n::state(lang, t.state).to_owned(),
    };
    // cut here with "…": ratatui would cut it at the edge without saying so
    let room = COLS as usize - 2 - BAR_CELLS - 2 - 1;
    let detail = if detail.width() > room {
        let mut cut = String::new();
        for ch in detail.chars() {
            if cut.width() + ch.width().unwrap_or(1) + 1 > room {
                break;
            }
            cut.push(ch);
        }
        cut + "…"
    } else {
        detail
    };
    second.push(Span::styled(detail, st(if t.state == State::Error { style::ERROR } else { style::DIM })));
    ListItem::new(vec![first, Line::from(second)])
}

fn list(buf: &mut Buffer, v: &View) {
    let area = Rect::new(0, 1, COLS, LIST_ROWS);
    let s = v.snapshot;
    if s.torrents.is_empty() {
        let text = vec![
            Line::raw(""),
            Line::styled(tr(v.lang, Str::Empty), st(style::TEXT).add_modifier(Modifier::BOLD)),
            Line::raw(""),
            Line::styled(tr(v.lang, Str::EmptyAdd), st(style::DIM)),
            Line::styled(tr(v.lang, Str::EmptyWatch), st(style::DIM)),
            Line::styled(v.watch_dir.to_owned(), st(style::PRIMARY)),
        ];
        Paragraph::new(text).centered().render(area, buf);
        return;
    }
    let items: Vec<_> = s.torrents.iter().map(|t| item(v.lang, t)).collect();
    let mut state = ListState::default().with_selected(Some(v.selected.min(s.torrents.len() - 1)));
    let list = List::new(items).highlight_style(Style::default().bg(c(style::SELECTED_ROW)));
    StatefulWidget::render(list, area, buf, &mut state);
    // percentages, right-aligned on the name rows of the torrents on screen
    let first = state.offset();
    for (i, t) in s.torrents.iter().enumerate().skip(first).take(LIST_ROWS as usize / 2) {
        if t.size == 0 {
            continue;
        }
        let y = 1 + (i - first) as u16 * 2;
        let text = format!(" {}%", t.percent());
        let w = text.chars().count() as u16;
        let bg = if i == v.selected { style::SELECTED_ROW } else { style::BACKGROUND };
        buf.set_string(COLS - w - 1, y, &text, st(style::TEXT).bg(c(bg)).add_modifier(RIGHT));
    }
}

/// Key caps and their labels, or the banner.
fn footer(buf: &mut Buffer, v: &View, keys: &[(&str, Str)]) {
    let area = Rect::new(0, ROWS - 1, COLS, 1);
    buf.set_style(area, Style::default().bg(c(style::BAR)));
    if let Some((msg, error)) = v.banner {
        buf.set_line(1, ROWS - 1, &Line::styled(msg.to_owned(), st(if error { style::ERROR } else { style::PRIMARY })), COLS - 2);
        return;
    }
    // five keys and their labels fill the 53 cells exactly in French: no margin on the left
    let mut spans = Vec::new();
    for (key, label) in keys {
        spans.push(Span::styled(format!(" {key} "), st(style::TEXT).bg(c(style::SURFACE)).add_modifier(Modifier::BOLD)));
        spans.push(Span::raw(" "));
        spans.push(Span::styled(tr(v.lang, *label), st(style::DIM)));
        spans.push(Span::raw(" "));
    }
    buf.set_line(0, ROWS - 1, &Line::from(spans), COLS);
}

/// A window with a rounded border and a title, centred over the list and cleared under it; returns the inside.
fn window(buf: &mut Buffer, height: u16, title: &str) -> Rect {
    // as wide as the screen: a run of proportional text cut by a narrower window would leave odd pieces at its sides
    let area = Rect::new(0, 1 + (LIST_ROWS - height) / 2, COLS, height);
    Clear.render(area, buf);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(st(style::ACCENT))
        .style(Style::default().bg(c(style::SURFACE)))
        .title(Span::styled(format!(" {title} "), st(style::PRIMARY).add_modifier(Modifier::BOLD)));
    let inner = block.inner(area);
    block.render(area, buf);
    inner
}

fn add(buf: &mut Buffer, v: &View, text: &str) {
    let inner = window(buf, 8, tr(v.lang, Str::AddTitle));
    let hint = Paragraph::new(Line::styled(tr(v.lang, Str::AddHint), st(style::DIM)));
    hint.render(Rect::new(inner.x + 1, inner.y, inner.width - 2, 1), buf);
    let field = Rect::new(inner.x + 1, inner.y + 2, inner.width - 2, inner.height - 2);
    buf.set_style(field, Style::default().bg(c(style::BACKGROUND)));
    // the end of a long link is what is being typed: show the last lines
    let cells = field.width as usize;
    let chars: Vec<char> = text.chars().chain(std::iter::once('▏')).collect();
    let lines: Vec<Line> = chars.chunks(cells).map(|chunk| Line::raw(chunk.iter().collect::<String>())).collect();
    let skip = lines.len().saturating_sub(field.height as usize);
    let shown: Vec<Line> = lines.into_iter().skip(skip).collect();
    Paragraph::new(shown).style(st(style::TEXT).bg(c(style::BACKGROUND))).render(field, buf);
    // the cursor in the accent colour
    let end = chars.len() - 1 - skip * cells;
    let (cx, cy) = (field.x + (end % cells) as u16, field.y + (end / cells) as u16);
    if cy < field.y + field.height {
        buf[(cx, cy)].set_fg(c(style::PRIMARY));
    }
}

fn delete(buf: &mut Buffer, v: &View) {
    let name = v.snapshot.torrents.get(v.selected).map_or(String::new(), |t| t.name.clone());
    let inner = window(buf, 6, tr(v.lang, Str::DeleteTitle));
    let text = vec![
        Line::styled(name, st(style::TEXT)),
        Line::raw(""),
        Line::from(vec![
            Span::styled(" 1 ", st(style::TEXT).bg(c(style::BACKGROUND))),
            Span::raw(" "),
            Span::raw(tr(v.lang, Str::DeleteKeep)),
        ]),
        Line::from(vec![
            Span::styled(" 2 ", st(style::TEXT).bg(c(style::BACKGROUND))),
            Span::raw(" "),
            Span::styled(tr(v.lang, Str::DeleteFiles), st(style::ERROR)),
        ]),
    ];
    Paragraph::new(text).style(st(style::TEXT)).render(Rect::new(inner.x + 1, inner.y, inner.width - 2, inner.height), buf);
}

fn incoming(buf: &mut Buffer, v: &View, from: &str, files: &[(String, u64)]) {
    let inner = window(buf, 8, tr(v.lang, Str::IncomingTitle));
    let mut text = vec![Line::from(vec![
        Span::styled(from.to_owned(), st(style::PRIMARY).add_modifier(Modifier::BOLD)),
        Span::raw(" "),
        Span::styled(tr(v.lang, Str::IncomingFrom), st(style::DIM)),
    ])];
    let room = inner.height as usize - 1;
    for (i, (name, size)) in files.iter().enumerate() {
        if i + 1 == room && files.len() > room {
            text.push(Line::styled(format!("+ {}", files.len() - i), st(style::DIM)));
            break;
        }
        // a magnet link has no size yet
        let size = if *size > 0 { format!("  {}", i18n::size(v.lang, *size)) } else { String::new() };
        text.push(Line::from(vec![Span::styled(name.clone(), st(style::TEXT)), Span::styled(size, st(style::DIM))]));
    }
    Paragraph::new(text).style(st(style::TEXT)).render(Rect::new(inner.x + 1, inner.y, inner.width - 2, inner.height), buf);
}

fn detail(buf: &mut Buffer, v: &View) {
    let Some(t) = v.snapshot.torrents.get(v.selected) else { return };
    let l = v.lang;
    let name = if t.name.is_empty() { tr(l, Str::NoName).to_owned() } else { t.name.clone() };
    let inner = window(buf, LIST_ROWS, tr(l, Str::KeyDetail));
    let row = |label: Str, value: String| {
        Line::from(vec![Span::styled(format!("{} ", tr(l, label)), st(style::DIM)), Span::styled(value, st(style::TEXT))])
    };
    let (icon, color) = mark(t.state);
    let mut lines = vec![
        Line::styled(name, st(style::PRIMARY).add_modifier(Modifier::BOLD)),
        Line::from(vec![
            Span::styled(format!("{} ", tr(l, Str::DetailState)), st(style::DIM)),
            Span::styled(format!("{icon} {}", i18n::state(l, t.state)), st(color)),
            Span::styled(format!("  {}", i18n::peers(l, t.peers)), st(style::TEXT)),
        ]),
    ];
    if t.size > 0 {
        lines.push(row(
            Str::DetailSize,
            format!("{}  ({} {} · {}%)", i18n::size(l, t.size), tr(l, Str::DetailGot), i18n::size(l, t.done), t.percent()),
        ));
    }
    let ratio = if t.done == 0 { 0.0 } else { t.uploaded as f64 / t.done as f64 };
    let ratio = if l == Lang::Fr { format!("{ratio:.2}").replace('.', ",") } else { format!("{ratio:.2}") };
    lines.push(row(Str::DetailSent, format!("{}  ({} {ratio})", i18n::size(l, t.uploaded), tr(l, Str::DetailRatio))));
    lines.push(row(Str::DetailSpeed, format!("↓ {}   ↑ {}", i18n::speed(l, t.down), i18n::speed(l, t.up))));
    if let Some(eta) = t.eta {
        lines.push(row(Str::DetailLeft, i18n::eta(l, eta)));
    }
    if let Some(e) = &t.error {
        lines.push(Line::styled(format!("{} {e}", tr(l, Str::Failed)), st(style::ERROR)));
    }
    lines.push(row(Str::DetailFolder, v.download_dir.to_owned()));
    Paragraph::new(lines).wrap(Wrap { trim: true }).render(Rect::new(inner.x + 1, inner.y, inner.width - 2, inner.height), buf);
}

/// The value of a settings row as shown.
fn setting_value(l: Lang, s: &Settings, f: Field) -> String {
    let yes_no = |b: bool| tr(l, if b { Str::Yes } else { Str::No }).to_owned();
    match f {
        Field::Lang => i18n::lang_name(if s.lang.is_empty() { l } else { Lang::from_code(&s.lang) }).to_owned(),
        Field::Down => i18n::limit(l, s.download_limit_kbps),
        Field::Up => i18n::limit(l, s.upload_limit_kbps),
        Field::Peers => s.peer_limit.to_string(),
        Field::Port if s.listen_port == 0 => tr(l, Str::Auto).to_owned(),
        Field::Port | Field::Dir => s.text(f),
        Field::Upnp => yes_no(s.upnp),
        Field::LocalSend => yes_no(s.localsend),
        Field::Web => yes_no(s.web),
    }
}

fn setting_label(f: Field) -> Str {
    match f {
        Field::Lang => Str::SetLang,
        Field::Down => Str::SetDown,
        Field::Up => Str::SetUp,
        Field::Peers => Str::SetPeers,
        Field::Port => Str::SetPort,
        Field::Upnp => Str::SetUpnp,
        Field::Dir => Str::SetDir,
        Field::LocalSend => Str::SetLocalSend,
        Field::Web => Str::SetWeb,
    }
}

fn settings(buf: &mut Buffer, v: &View, selected: usize, edit: Option<&str>) {
    let l = v.lang;
    let inner = window(buf, LIST_ROWS, tr(l, Str::SettingsTitle));
    for (i, f) in FIELDS.iter().enumerate() {
        let y = inner.y + i as u16;
        let chosen = i == selected;
        let bg = if chosen { style::SELECTED_ROW } else { style::SURFACE };
        buf.set_style(Rect::new(inner.x, y, inner.width, 1), Style::default().bg(c(bg)));
        let star = if f.needs_restart() { "*" } else { "" };
        buf.set_line(inner.x + 1, y, &Line::styled(format!("{}{star}", tr(l, setting_label(*f))), st(style::TEXT)), 24);
        let (value, color) = match edit {
            Some(text) if chosen => (format!("{text}▏"), style::PRIMARY),
            _ if chosen && !f.typed() => (format!("◀ {} ▶", setting_value(l, v.settings, *f)), style::PRIMARY),
            _ => (setting_value(l, v.settings, *f), style::TEXT),
        };
        // the end of a long folder is what matters
        let room = (inner.width - 27) as usize;
        let value = if value.width() > room {
            format!("…{}", value.chars().rev().take(room - 1).collect::<Vec<_>>().into_iter().rev().collect::<String>())
        } else {
            value
        };
        let w = value.width() as u16;
        buf.set_string(inner.x + inner.width - 1 - w, y, &value, st(color).bg(c(bg)).add_modifier(RIGHT));
    }
    let note = Rect::new(inner.x + 1, inner.y + inner.height - 1, inner.width - 2, 1);
    // on the LocalSend and web rows, what is running now (what to type on the phone)
    let line = match (FIELDS[selected], v.web) {
        (Field::Web, Some(web)) => Line::styled(web.to_owned(), st(style::PRIMARY)),
        (Field::LocalSend, _) if v.localsend => Line::styled(tr(l, Str::LocalSendOn), st(style::PRIMARY)),
        _ => Line::styled(tr(l, Str::NextStart), st(style::DIM)),
    };
    Paragraph::new(line).render(note, buf);
}

/// The grid of the screen (kept apart from the painting for the tests).
pub fn layout(v: &View) -> Buffer {
    let mut buf = grid::buffer();
    buf.set_style(buf.area, Style::default().bg(c(style::BACKGROUND)).fg(c(style::TEXT)));
    title_bar(&mut buf, v);
    list(&mut buf, v);
    let keys: &[(&str, Str)] = match v.overlay {
        // q (quit) is in the help: five keys do not fit on the row
        Overlay::None => &[("a", Str::KeyAdd), ("p", Str::KeyPause), ("d", Str::KeyDelete), ("s", Str::KeySettings), ("h", Str::KeyHelp)],
        Overlay::Detail => &[("p", Str::KeyPause), ("d", Str::KeyDelete), ("Esc", Str::KeyBack)],
        Overlay::Settings { edit: Some(_), .. } => &[("Enter", Str::KeyOk), ("Esc", Str::KeyCancel)],
        Overlay::Settings { row, .. } if FIELDS[*row].typed() => &[("↑↓", Str::KeyChoose), ("Enter", Str::KeyEdit), ("Esc", Str::KeyBack)],
        Overlay::Settings { .. } => &[("↑↓", Str::KeyChoose), ("←→", Str::KeyChange), ("Esc", Str::KeyBack)],
        Overlay::Add { .. } => &[("Enter", Str::KeyOk), ("Esc", Str::KeyCancel)],
        Overlay::Delete => &[("1", Str::DeleteKeep), ("Esc", Str::KeyCancel)],
        Overlay::Help => &[("Esc", Str::KeyBack), ("F2", Str::KeyLang)],
        Overlay::Incoming { .. } => &[("1", Str::KeyAccept), ("Esc", Str::KeyRefuse)],
    };
    match v.overlay {
        Overlay::None => {}
        Overlay::Add { text } => add(&mut buf, v, text),
        Overlay::Delete => delete(&mut buf, v),
        Overlay::Help => {} // drawn by `render`, off the grid
        Overlay::Detail => detail(&mut buf, v),
        Overlay::Settings { row, edit } => settings(&mut buf, v, *row, edit.as_deref()),
        Overlay::Incoming { from, files } => incoming(&mut buf, v, from, files),
    }
    footer(&mut buf, v, keys);
    buf
}

pub fn render(canvas: &mut Canvas, fonts: &Fonts, v: &View) {
    if *v.overlay == Overlay::Help {
        let help = crate::demo::Help { lang: v.lang, t: v.help_t, watch_dir: v.watch_dir, download_dir: v.download_dir };
        return crate::demo::render(canvas, fonts, &help);
    }
    canvas.fill_rect(0, 0, canvas.w, canvas.h, style::BACKGROUND);
    grid::paint(canvas, fonts, &layout(v));
}

#[cfg(test)]
mod tests {
    use super::*;
    use zerotorrent_core::demo;

    fn text_of(buf: &Buffer) -> String {
        let mut s = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                s.push_str(buf[(x, y)].symbol());
            }
            s.push('\n');
        }
        s
    }

    fn view<'a>(snapshot: &'a Snapshot, overlay: &'a Overlay, lang: Lang) -> View<'a> {
        static SETTINGS: std::sync::OnceLock<Settings> = std::sync::OnceLock::new();
        let settings = SETTINGS.get_or_init(Settings::default);
        View {
            settings,
            lang,
            snapshot,
            selected: 0,
            overlay,
            banner: None,
            download_dir: "~/Downloads/torrents",
            watch_dir: "~/Downloads/torrents/watch",
            help_t: 0.0,
            web: Some("http://192.168.1.20:8090  code 123456"),
            localsend: true,
        }
    }

    #[test]
    fn the_list_shows_names_percentages_and_totals() {
        let s = demo::snapshot();
        let t = text_of(&layout(&view(&s, &Overlay::None, Lang::Fr)));
        assert!(t.contains("ZeroTorrent"), "{t}");
        assert!(t.contains("debian-13.2.0"), "{t}");
        assert!(t.contains("64%"), "{t}");
        assert!(t.contains("↓1,8 Mo/s"), "{t}");
        assert!(t.contains("libre"), "{t}");
        assert!(t.contains("ajout"), "{t}");
    }

    #[test]
    fn an_empty_list_says_how_to_add() {
        let s = Snapshot::default();
        let t = text_of(&layout(&view(&s, &Overlay::None, Lang::En)));
        assert!(t.contains("No torrents."), "{t}");
        assert!(t.contains("watch"), "{t}");
    }

    #[test]
    fn a_long_magnet_shows_its_end_and_the_cursor() {
        let s = demo::snapshot();
        let link = format!("magnet:?xt=urn:btih:{}&dn=end-of-the-link", "0123456789abcdef".repeat(8));
        let t = text_of(&layout(&view(&s, &Overlay::Add { text: link }, Lang::Fr)));
        assert!(t.contains("end-of-the-link▏"), "{t}");
    }

    #[test]
    fn settings_show_values_and_the_restart_note() {
        let s = demo::snapshot();
        let t = text_of(&layout(&view(&s, &Overlay::Settings { row: 1, edit: None }, Lang::Fr)));
        assert!(t.contains("Limite de réception") && t.contains("◀ aucune ▶"), "{t}");
        assert!(t.contains("Pairs par torrent*") && t.contains("30"), "{t}");
        assert!(t.contains("au prochain démarrage"), "{t}");
        assert!(t.contains("réglages") || t.contains("choisir"), "{t}");
    }

    #[test]
    fn the_web_row_shows_the_address_and_code_and_a_transfer_is_asked() {
        let s = demo::snapshot();
        let t = text_of(&layout(&view(&s, &Overlay::Settings { row: 8, edit: None }, Lang::Fr)));
        assert!(t.contains("Page web (téléphone)*") && t.contains("http://192.168.1.20:8090  code 123456"), "{t}");
        let t = text_of(&layout(&view(&s, &Overlay::Settings { row: 7, edit: None }, Lang::Fr)));
        assert!(t.contains("Recevoir par LocalSend*") && t.contains("ZeroTorrent"), "{t}");
        let o = Overlay::Incoming { from: "Pixel 8".into(), files: vec![("debian.torrent".into(), 50_000)] };
        let t = text_of(&layout(&view(&s, &o, Lang::Fr)));
        assert!(t.contains("Pixel 8") && t.contains("debian.torrent") && t.contains("accepter"), "{t}");
    }

    #[test]
    fn the_detail_tells_sizes_speeds_and_folder() {
        let s = demo::snapshot();
        let t = text_of(&layout(&view(&s, &Overlay::Detail, Lang::En)));
        assert!(t.contains("debian-13.2.0") && t.contains("512 MB") && t.contains("ratio"), "{t}");
        assert!(t.contains("~/Downloads/torrents"), "{t}");
    }

    #[test]
    fn every_overlay_lays_out_in_every_language() {
        let s = demo::snapshot();
        for lang in i18n::LANGS {
            let overlays = [
                Overlay::None,
                Overlay::Add { text: "magnet:?xt=".into() },
                Overlay::Delete,
                Overlay::Help,
                Overlay::Detail,
                Overlay::Settings { row: 0, edit: None },
                Overlay::Settings { row: 6, edit: Some("/media/sd".into()) },
                Overlay::Settings { row: 8, edit: None },
                Overlay::Incoming { from: "Pixel 8".into(), files: vec![("debian.torrent".into(), 50_000); 9] },
            ];
            for o in overlays {
                let _ = layout(&view(&s, &o, lang));
            }
        }
    }
}
