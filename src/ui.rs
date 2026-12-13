//! Immediate-mode liquid glass widgets.

use crate::gfx::text::Font;
use crate::gfx::{alpha, glow, hex, mix, Canvas, Rect, TextStyle, C, WHITE};
use std::collections::HashMap;
use winit::keyboard::KeyCode;

pub const PINK: u32 = 0xff3d9a;
pub const VIOLET: u32 = 0x8a5cff;
pub const CYAN: u32 = 0x29d3ff;
pub const GOLD: u32 = 0xffd45a;
pub const TEXT: C = [0.96, 0.95, 1.0, 1.0];
pub const DIM: C = [0.78, 0.76, 0.92, 0.72];
/// Standard pane tint: cool, slightly frosted.
pub const PANE: C = [0.04, 0.06, 0.15, 0.46];

#[derive(Default)]
pub struct Input {
    pub mouse: (f32, f32),
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub scroll: f32,
    pub keys: Vec<KeyCode>,
    /// Characters typed (or pasted) this frame; only filled while a text field has focus.
    pub text: String,
    pub backspace: bool,
}

impl Input {
    pub fn key(&self, k: KeyCode) -> bool {
        self.keys.contains(&k)
    }
    pub fn end_frame(&mut self) {
        self.pressed = false;
        self.released = false;
        self.scroll = 0.0;
        self.keys.clear();
        self.text.clear();
        self.backspace = false;
    }
}

pub fn id(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    /// Accent gradient: the one main action on a screen.
    Primary,
    Glass,
    /// Glass that is lit because it is switched on.
    On,
    Danger,
}

#[derive(Default)]
pub struct Ui {
    hover: HashMap<u64, f32>,
    active: Option<u64>,
    pub dt: f32,
    /// Set when the pointer is over any widget this frame.
    pub hot: bool,
}

fn approach(v: &mut f32, target: f32, dt: f32, rate: f32) {
    *v += (target - *v) * (1.0 - (-dt * rate).exp());
}

impl Ui {
    fn hover_anim(&mut self, id: u64, over: bool) -> f32 {
        let dt = self.dt;
        let h = self.hover.entry(id).or_insert(0.0);
        approach(h, if over { 1.0 } else { 0.0 }, dt, 16.0);
        if over {
            self.hot = true;
        }
        *h
    }

    pub fn panel(&mut self, cv: &mut Canvas, r: Rect, radius: f32) {
        cv.glass(r, radius, PANE, 0.9);
    }

    pub fn button(&mut self, cv: &mut Canvas, inp: &Input, key: &str, r: Rect, label: &str, style: Style) -> bool {
        let id = id(key);
        let over = r.contains(inp.mouse);
        let h = self.hover_anim(id, over);
        let pressing = over && inp.down;
        let r = r.scaled(1.0 + 0.025 * h - if pressing { 0.045 } else { 0.0 });
        let radius = (r.h * 0.5).min(18.0);
        match style {
            Style::Primary => {
                cv.halo(r, radius, 22.0, alpha(crate::theme::a(), 0.20 + 0.25 * h));
                cv.glass(r, radius, alpha(mix(crate::theme::a(), crate::theme::c(), 0.45), 0.78), 1.25);
                cv.grad(r.inset(1.0), radius, alpha(crate::theme::a(), 0.30 + 0.15 * h), alpha(crate::theme::c(), 0.42));
            }
            Style::On => {
                cv.halo(r, radius, 16.0, alpha(crate::theme::b(), 0.16 + 0.12 * h));
                cv.glass(r, radius, alpha(mix(crate::theme::b(), crate::theme::c(), 0.35), 0.62), 1.2);
            }
            Style::Danger => cv.glass(r, radius, [0.75, 0.12, 0.28, 0.45 + 0.2 * h], 1.0),
            Style::Glass => cv.glass(r, radius, [0.16 + 0.12 * h, 0.13 + 0.10 * h, 0.32 + 0.14 * h, 0.40 + 0.10 * h], 0.95 + 0.3 * h),
        }
        let size = (r.h * 0.36).clamp(12.0, 19.0);
        cv.text(label, r.cx(), r.cy(), TextStyle::new(size, Font::Bold, TEXT).center());
        over && inp.released
    }

    /// A row of mutually exclusive options. Returns true when the choice changed.
    pub fn segmented(&mut self, cv: &mut Canvas, inp: &Input, key: &str, r: Rect, labels: &[&str], value: &mut usize) -> bool {
        cv.glass(r, r.h * 0.5, PANE, 0.8);
        let w = r.w / labels.len() as f32;
        let mut changed = false;
        for (i, label) in labels.iter().enumerate() {
            let cell = Rect::new(r.x + w * i as f32, r.y, w, r.h);
            let over = cell.contains(inp.mouse);
            let h = self.hover_anim(id(key) ^ (i as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15), over);
            let on = *value == i;
            if on {
                let pill = cell.inset(3.0);
                cv.halo(pill, pill.h * 0.5, 10.0, alpha(crate::theme::c(), 0.22));
                cv.grad(pill, pill.h * 0.5, alpha(crate::theme::a(), 0.78), alpha(crate::theme::c(), 0.85));
                cv.stroke(pill, pill.h * 0.5, 1.0, alpha(WHITE, 0.35));
            } else if h > 0.01 {
                cv.rect(cell.inset(3.0), r.h * 0.5, alpha(WHITE, 0.07 * h));
            }
            let st = TextStyle::new((r.h * 0.38).clamp(11.0, 16.0), Font::Bold, if on { TEXT } else { DIM }).center();
            cv.text(label, cell.cx(), cell.cy(), st);
            if over && inp.released && !on {
                *value = i;
                changed = true;
            }
        }
        changed
    }

    /// Horizontal slider. Returns true while the value is changing.
    pub fn slider(&mut self, cv: &mut Canvas, inp: &Input, key: &str, r: Rect, value: &mut f32, min: f32, max: f32) -> bool {
        let id = id(key);
        let over = Rect::new(r.x - 8.0, r.y - 6.0, r.w + 16.0, r.h + 12.0).contains(inp.mouse);
        let h = self.hover_anim(id, over || self.active == Some(id));
        if over && inp.pressed {
            self.active = Some(id);
        }
        let mut changed = false;
        if self.active == Some(id) {
            if inp.down {
                let t = ((inp.mouse.0 - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
                let v = min + (max - min) * t;
                changed = (v - *value).abs() > 1e-6;
                *value = v;
            } else {
                self.active = None;
            }
        }
        let t = ((*value - min) / (max - min)).clamp(0.0, 1.0);
        let track = Rect::new(r.x, r.cy() - 4.0, r.w, 8.0);
        cv.rect(track, 4.0, [0.0, 0.0, 0.1, 0.45]);
        cv.stroke(track, 4.0, 1.0, alpha(WHITE, 0.14));
        let fill = Rect::new(track.x, track.y, track.w * t, track.h);
        cv.halo(fill, 4.0, 8.0, alpha(crate::theme::a(), 0.18 + 0.15 * h));
        cv.grad(Rect::new(fill.x, fill.y, fill.w.max(8.0), fill.h), 4.0, crate::theme::b(), crate::theme::c());
        let kx = track.x + track.w * t;
        cv.shadow(Rect::new(kx - 9.0, r.cy() - 9.0, 18.0, 18.0), 9.0, 8.0, 0.4);
        cv.circle(kx, r.cy(), 9.0 + 1.5 * h, WHITE);
        cv.circle(kx, r.cy(), 4.0, mix(crate::theme::c(), crate::theme::a(), h));
        changed
    }

    /// True while a slider is being dragged (so clicks do not fall through).
    pub fn dragging(&self) -> bool {
        self.active.is_some()
    }

    pub fn toggle(&mut self, cv: &mut Canvas, inp: &Input, key: &str, r: Rect, label: &str, value: &mut bool) -> bool {
        let clicked = self.button(cv, inp, key, r, label, if *value { Style::On } else { Style::Glass });
        if clicked {
            *value = !*value;
        }
        clicked
    }

    pub fn begin(&mut self, dt: f32) {
        self.dt = dt;
        self.hot = false;
    }
}

/// Big slanted display text with a bright gradient, for titles and scores.
pub fn display(size: f32, top: C, bottom: C) -> TextStyle {
    TextStyle::new(size, Font::Display, top).grad(bottom).slant(0.18)
}

pub fn label(size: f32) -> TextStyle {
    TextStyle::new(size, Font::Regular, DIM)
}

pub fn accent(k: f32) -> C {
    glow(mix(crate::theme::a(), crate::theme::b(), k), 1.0)
}
