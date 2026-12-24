// SPDX-License-Identifier: MIT
//! ZeroTorrent screens: laid out with ratatui on a grid of cells, painted on the 320x170 family canvas with Noto
//! (no terminal: see [`grid`]).

pub mod demo;
pub mod font;
pub mod grid;
pub mod i18n;
pub mod screens;
pub mod style;

pub use font::Fonts;
pub use i18n::{Lang, Str};
pub use zerostack_platform::canvas::{self, Canvas, Rgb};

pub const SCREEN_W: i32 = 320;
pub const SCREEN_H: i32 = 170;
