//! Colour schemes. The active one is global so any drawing code can ask for it.

use crate::gfx::{hex, C};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Theme {
    pub name: &'static str,
    /// Which animated backdrop to draw: 0 colour fields, 1 moonlit night, 2 sakura, 3 ember, 4 aurora.
    pub scene: u32,
    /// Primary accent, secondary accent, and the colour between them.
    pub a: u32,
    pub b: u32,
    pub c: u32,
    /// Right-hand and left-hand note colours (top, bottom): always one cool, one warm.
    pub rh: (u32, u32),
    pub lh: (u32, u32),
    /// Backdrop light colours.
    pub bg: [u32; 4],
}

pub const THEMES: [Theme; 6] = [
    Theme { name: "Moonlight", scene: 1, a: 0xbfd8ff, b: 0xffe2a8, c: 0x7f9ae8, rh: (0xbfe6ff, 0x2f86ff), lh: (0xffd98a, 0xff8a1f), bg: [0xa8c8ff, 0x4060c0, 0x101a40, 0xffd9a0] },
    Theme { name: "Sakura Night", scene: 2, a: 0xff9ac4, b: 0xffe8f2, c: 0xd06a9a, rh: (0xa8f4ff, 0x2fa8ff), lh: (0xffb0d6, 0xff3d8a), bg: [0xffb0d0, 0x8a4a8a, 0x2a1030, 0xffd8c0] },
    Theme { name: "Ember", scene: 3, a: 0xff8a3d, b: 0xffe08a, c: 0xe0452a, rh: (0xa8ecff, 0x2f9bff), lh: (0xffc878, 0xff4a1f), bg: [0xff7a30, 0xa02818, 0x200808, 0xffd070] },
    Theme { name: "Aurora", scene: 4, a: 0x5fffc8, b: 0x9fd0ff, c: 0x4a8ae0, rh: (0xb8ffdc, 0x1fd98a), lh: (0xd8b8ff, 0x8a4aff), bg: [0x40ffb0, 0x3060ff, 0x08182a, 0xa0ffe0] },
    Theme { name: "Neon Tokyo", scene: 0, a: 0xff3d9a, b: 0x29d3ff, c: 0x8a5cff, rh: (0x7af0ff, 0x2f7bff), lh: (0xffa0d6, 0xff2fa0), bg: [0xff2994, 0x1aa8ff, 0x7538ff, 0xff7542] },
    Theme { name: "Monochrome", scene: 1, a: 0xffffff, b: 0xff3355, c: 0x9a9ab0, rh: (0xffffff, 0xaab4d0), lh: (0xff9aa8, 0xff2244), bg: [0xd0d0e0, 0x606080, 0x101018, 0xff8090] },
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn set(i: usize) {
    CURRENT.store(i.min(THEMES.len() - 1), Ordering::Relaxed);
}
pub fn cur() -> &'static Theme {
    &THEMES[CURRENT.load(Ordering::Relaxed).min(THEMES.len() - 1)]
}
pub fn a() -> C {
    hex(cur().a)
}
pub fn b() -> C {
    hex(cur().b)
}
pub fn c() -> C {
    hex(cur().c)
}
