// SPDX-License-Identifier: MIT
//! Palette (dark only): the ZeroStack family look with ZeroTorrent's teal as the accent. Each colour exists twice: as a
//! canvas pixel and as the ratatui colour the screens use (the grid turns one back into the other).

use crate::canvas::Rgb;
use ratatui::style::Color;

pub const BACKGROUND: Rgb = 0x0f1215;
pub const SURFACE: Rgb = 0x18202a;
pub const BAR: Rgb = 0x0a0d10;
pub const BORDER: Rgb = 0x3a4a56;
pub const TEXT: Rgb = 0xeee8d6;
pub const ACCENT: Rgb = 0x1fa58f;
pub const PRIMARY: Rgb = 0x6fe3c9;
pub const OK: Rgb = 0x8fd48a;
pub const WARN: Rgb = 0xe8c070;
pub const ERROR: Rgb = 0xe88080;
pub const DIM: Rgb = 0x9aa3a8;
pub const SELECTED_ROW: Rgb = 0x173a36;

/// The ratatui colour of a pixel value.
pub const fn c(rgb: Rgb) -> Color {
    Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
