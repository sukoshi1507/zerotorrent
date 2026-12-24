// SPDX-License-Identifier: MIT
//! ratatui without a terminal: the screens lay out a grid of cells with ratatui's widgets, and this module paints that
//! grid on the canvas. There is no terminal on the CardputerZero (the launcher gives none), and the family draws to the
//! framebuffer, so ratatui is used for its layout, not its backends.
//!
//! - Each cell has its background filled.
//! - Box-drawing and block characters (borders, bars) are drawn as lines and rectangles: crisp at any size.
//! - The other characters are text in Noto, which is proportional: consecutive cells of one style make a run, drawn from
//!   the run's first cell and clipped to the run's width. A run ends at a change of style or at two blank cells, so
//!   that columns laid out by ratatui stay where they were put.
//! - A run with the [`RIGHT`] modifier is aligned on its last cell instead (numbers at the right of a row).

use crate::canvas::{Canvas, Rgb};
use crate::font::Fonts;
use crate::style;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use unicode_width::UnicodeWidthStr;

pub const CELL_W: i32 = 6;
pub const CELL_H: i32 = 12;
pub const COLS: u16 = (crate::SCREEN_W / CELL_W) as u16; // 53
pub const ROWS: u16 = (crate::SCREEN_H / CELL_H) as u16; // 14
/// The grid is centred on the screen: 320 - 53 * 6 = 2 and 170 - 14 * 12 = 2 pixels are left over.
pub const LEFT: i32 = (crate::SCREEN_W - COLS as i32 * CELL_W) / 2;
pub const TOP: i32 = (crate::SCREEN_H - ROWS as i32 * CELL_H) / 2;
// the grid fits the screen
const _: () = assert!(COLS == 53 && ROWS == 14 && LEFT >= 0 && TOP >= 0);
const _: () = assert!(LEFT + COLS as i32 * CELL_W <= crate::SCREEN_W && TOP + ROWS as i32 * CELL_H <= crate::SCREEN_H);
/// Noto pixel size of the text in a cell.
pub const TEXT_PX: u32 = 10;

/// A modifier no terminal feature is needed for here, reused to mean "align this run on its right end".
pub const RIGHT: Modifier = Modifier::RAPID_BLINK;

/// An empty buffer the size of the screen.
pub fn buffer() -> Buffer {
    Buffer::empty(Rect::new(0, 0, COLS, ROWS))
}

fn rgb(color: Color, default: Rgb) -> Rgb {
    match color {
        Color::Rgb(r, g, b) => (r as u32) << 16 | (g as u32) << 8 | b as u32,
        Color::Reset => default,
        Color::Black => style::BACKGROUND,
        Color::White | Color::Gray => style::TEXT,
        Color::DarkGray => style::DIM,
        Color::Red | Color::LightRed => style::ERROR,
        Color::Green | Color::LightGreen => style::OK,
        Color::Yellow | Color::LightYellow => style::WARN,
        Color::Cyan | Color::LightCyan | Color::Blue | Color::LightBlue => style::PRIMARY,
        Color::Magenta | Color::LightMagenta => style::ACCENT,
        Color::Indexed(_) => default,
    }
}

/// Lines from the middle of a cell: (left, right, up, down) and the thickness.
fn box_lines(c: char) -> Option<([bool; 4], i32)> {
    let light = |l, r, u, d| Some(([l, r, u, d], 1));
    let heavy = |l, r, u, d| Some(([l, r, u, d], 3));
    match c {
        '─' => light(true, true, false, false),
        '│' => light(false, false, true, true),
        '┌' | '╭' => light(false, true, false, true),
        '┐' | '╮' => light(true, false, false, true),
        '└' | '╰' => light(false, true, true, false),
        '┘' | '╯' => light(true, false, true, false),
        '├' => light(false, true, true, true),
        '┤' => light(true, false, true, true),
        '┬' => light(true, true, false, true),
        '┴' => light(true, true, true, false),
        '┼' => light(true, true, true, true),
        '━' => heavy(true, true, false, false),
        '┃' => heavy(false, false, true, true),
        _ => None,
    }
}

/// Block elements as a rectangle within the cell, in eighths: (x0, x1, y0, y1), or a shade (alpha).
enum Block {
    Rect(i32, i32, i32, i32),
    Shade(u8),
}

fn block(c: char) -> Option<Block> {
    Some(match c {
        '█' => Block::Rect(0, 8, 0, 8),
        '▀' => Block::Rect(0, 8, 0, 4),
        '▄' => Block::Rect(0, 8, 4, 8),
        '▌' => Block::Rect(0, 4, 0, 8),
        '▐' => Block::Rect(4, 8, 0, 8),
        '▏' => Block::Rect(0, 1, 0, 8),
        '▎' => Block::Rect(0, 2, 0, 8),
        '▍' => Block::Rect(0, 3, 0, 8),
        '▋' => Block::Rect(0, 5, 0, 8),
        '▊' => Block::Rect(0, 6, 0, 8),
        '▉' => Block::Rect(0, 7, 0, 8),
        '░' => Block::Shade(64),
        '▒' => Block::Shade(128),
        '▓' => Block::Shade(192),
        _ => return None,
    })
}

/// Draws a box or block character; false when `symbol` is neither.
fn draw_shape(canvas: &mut Canvas, symbol: &str, x: i32, y: i32, fg: Rgb) -> bool {
    let mut chars = symbol.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else { return false };
    if let Some(([l, r, u, d], t)) = box_lines(c) {
        let (mx, my) = (x + CELL_W / 2, y + CELL_H / 2);
        let (hx0, hx1) = (if l { x } else { mx - t / 2 }, if r { x + CELL_W } else { mx + t - t / 2 });
        if l || r {
            canvas.fill_rect(hx0, my - t / 2, hx1 - hx0, t, fg);
        }
        let (vy0, vy1) = (if u { y } else { my - t / 2 }, if d { y + CELL_H } else { my + t - t / 2 });
        if u || d {
            canvas.fill_rect(mx - t / 2, vy0, t, vy1 - vy0, fg);
        }
        return true;
    }
    match block(c) {
        Some(Block::Rect(x0, x1, y0, y1)) => {
            let px = |e: i32| x + (e * CELL_W + 4) / 8;
            let py = |e: i32| y + (e * CELL_H + 4) / 8;
            canvas.fill_rect(px(x0), py(y0), px(x1) - px(x0), py(y1) - py(y0), fg);
            true
        }
        Some(Block::Shade(alpha)) => {
            for yy in y..y + CELL_H {
                for xx in x..x + CELL_W {
                    canvas.blend(xx, yy, fg, alpha);
                }
            }
            true
        }
        None => false,
    }
}

/// Text cells waiting to be drawn together.
struct Run {
    col: u16,
    end: u16,
    /// The next cell with something in it after the run: the text may spread over the blank cells before it.
    room: u16,
    text: String,
    fg: Rgb,
    bold: bool,
    right: bool,
}

impl Run {
    fn draw(self, canvas: &mut Canvas, fonts: &Fonts, y: i32) {
        let text = self.text.trim_end();
        if text.is_empty() {
            return;
        }
        let x = LEFT + self.col as i32 * CELL_W;
        // `end` is past the last non-blank cell. Noto is wider than the cells for some glyphs (full-width arrows, %): a
        // left-aligned run may spread over the blank cells after it, a right-aligned one over half a cell.
        let width = if self.right {
            (self.end - self.col) as i32 * CELL_W + CELL_W / 2
        } else {
            (self.room.max(self.end) - self.col) as i32 * CELL_W
        };
        // a lone mark is drawn whole: "..." would say nothing
        let text = if text.chars().count() <= 1 { text.to_owned() } else { fonts.clip(text, TEXT_PX, self.bold, width) };
        let x = if self.right { x + (self.end - self.col) as i32 * CELL_W - fonts.width(&text, TEXT_PX, self.bold) } else { x };
        let ty = y + (CELL_H - fonts.line_height(TEXT_PX, self.bold)) / 2;
        fonts.draw(canvas, &text, x, ty, TEXT_PX, self.bold, self.fg);
    }
}

/// Paints the whole buffer on the canvas.
pub fn paint(canvas: &mut Canvas, fonts: &Fonts, buf: &Buffer) {
    let area = buf.area;
    for row in 0..area.height {
        let y = TOP + row as i32 * CELL_H;
        // for each cell, the first cell at or after it with something drawn in it
        let mut ink = vec![area.width; area.width as usize + 1];
        for col in (0..area.width).rev() {
            let blank = buf[(area.x + col, area.y + row)].symbol().trim().is_empty();
            ink[col as usize] = if blank { ink[col as usize + 1] } else { col };
        }
        let mut run: Option<Run> = None;
        let mut blanks = 0;
        let mut col = 0;
        while col < area.width {
            let cell: &Cell = &buf[(area.x + col, area.y + row)];
            let symbol = cell.symbol();
            let w = (symbol.width() as u16).clamp(1, area.width - col);
            let x = LEFT + col as i32 * CELL_W;
            let fg = rgb(cell.fg, style::TEXT);
            canvas.fill_rect(x, y, w as i32 * CELL_W, CELL_H, rgb(cell.bg, style::BACKGROUND));
            let bold = cell.modifier.contains(Modifier::BOLD);
            let right = cell.modifier.contains(RIGHT);
            let blank = symbol.trim().is_empty();
            blanks = if blank { blanks + 1 } else { 0 };
            let shape = !blank && draw_shape(canvas, symbol, x, y, fg);
            let same = run.as_ref().is_some_and(|r| (r.fg == fg || blank) && r.bold == bold && r.right == right);
            if shape || blanks >= 2 || (!same && !blank) {
                if let Some(mut r) = run.take() {
                    r.room = ink[r.end as usize];
                    r.draw(canvas, fonts, y);
                }
            }
            if !shape && !(blank && run.is_none()) && blanks < 2 {
                let r = run.get_or_insert_with(|| Run { col, end: col, room: col, text: String::new(), fg, bold, right });
                r.text.push_str(symbol);
                if !blank {
                    r.end = col + w;
                }
            }
            col += w;
        }
        if let Some(mut r) = run.take() {
            r.room = ink[r.end as usize];
            r.draw(canvas, fonts, y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Style;

    #[test]
    fn backgrounds_and_shapes_need_no_font() {
        let mut canvas = Canvas::new(crate::SCREEN_W, crate::SCREEN_H, 0);
        let Ok(fonts) = Fonts::load(crate::Lang::Fr) else { return };
        let mut buf = buffer();
        buf.set_string(0, 0, "  ", Style::default().bg(style::c(0x112233)));
        buf.set_string(0, 1, "█─", Style::default().fg(style::c(0xFF0000)));
        paint(&mut canvas, &fonts, &buf);
        assert_eq!(canvas.get(LEFT + 1, TOP + 1), Some(0x112233));
        // the full block fills its cell, the line crosses the middle of the next one
        assert_eq!(canvas.get(LEFT + 3, TOP + CELL_H + 1), Some(0xFF0000));
        assert_eq!(canvas.get(LEFT + CELL_W + 1, TOP + CELL_H + CELL_H / 2), Some(0xFF0000));
        assert_eq!(canvas.get(LEFT + CELL_W + 1, TOP + CELL_H + 1), Some(style::BACKGROUND));
    }

    #[test]
    fn text_is_drawn_in_its_run_and_right_runs_end_at_their_cell() {
        let Ok(fonts) = Fonts::load(crate::Lang::Fr) else { return };
        let ink =
            |canvas: &Canvas, x0: i32, x1: i32| (x0..x1).any(|x| (0..CELL_H).any(|y| canvas.get(x, TOP + y) != Some(style::BACKGROUND)));
        let mut canvas = Canvas::new(crate::SCREEN_W, crate::SCREEN_H, style::BACKGROUND);
        let mut buf = buffer();
        buf.set_string(10, 0, "42%", Style::default().add_modifier(RIGHT));
        paint(&mut canvas, &fonts, &buf);
        let (start, end) = (LEFT + 10 * CELL_W, LEFT + 13 * CELL_W);
        assert!(ink(&canvas, start, end));
        // Noto's digits and % are a little wider than 3 cells: the text may start before its first cell, not after
        // its last one
        assert!(!ink(&canvas, 0, start - CELL_W) && !ink(&canvas, end + 1, crate::SCREEN_W));
    }
}
