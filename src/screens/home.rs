//! Home: a slanted, off-centre scrolling menu over the animated backdrop.

use super::{menubar, BAR_H};
use crate::gfx::text::Font;
use crate::gfx::{alpha, glow, mix, Layer, Quad, Rect, TextStyle, C, WHITE};
use crate::ui::{self, DIM, TEXT};
use crate::{Ctx, Nav};
use winit::keyboard::KeyCode;

const ITEMS: [(&str, &str, &str); 5] = [
    ("PLAY", "SONGS", "Pick a song and learn it"),
    ("ADD MIDI", "FILE", "Bring in a .mid file from your computer"),
    ("YOUTUBE", "IMPORT", "Turn a piano video into a playable song"),
    ("OPTIONS", "SETUP", "Colours, effects, piano and timing"),
    ("EXIT", "QUIT", "Close the game"),
];

pub struct Home {
    target: usize,
    pos: f32,
}

fn slant(ctx: &mut Ctx, r: Rect, shear: f32, top: C, bottom: C, additive: bool) {
    let q = Quad { pos: [r.cx(), r.cy()], half: [r.w * 0.5, r.h * 0.5], color: top, color2: bottom, p: [6.0, 0.0, 0.0, 0.0], q: [if additive { 1.0 } else { 0.0 }, shear, 0.0, 0.0], ..Default::default() };
    ctx.cv.push(q);
}

impl Home {
    pub fn new() -> Self {
        Self { target: 0, pos: 0.0 }
    }

    fn activate(&self, ctx: &mut Ctx) -> Nav {
        match self.target {
            0 => Nav::Library,
            1 => {
                let picked = rfd::FileDialog::new()
                    .set_title("Add songs")
                    .add_filter("Songs", &["ob", "mid", "midi", "musicxml", "mxl", "xml"])
                    .add_filter("Offbeat song packages", &["ob"])
                    .add_filter("MIDI and MusicXML", &["mid", "midi", "musicxml", "mxl", "xml"])
                    .pick_files();
                let mut any = false;
                for path in picked.unwrap_or_default() {
                    match ctx.store.add_song(&path) {
                        Ok(i) => {
                            any = true;
                            ctx.toast(format!("Added \"{}\"", ctx.store.songs[i].title));
                        }
                        Err(e) => ctx.toast(e),
                    }
                }
                if any { Nav::Library } else { Nav::None }
            }
            2 => Nav::YouTube,
            3 => Nav::Options,
            _ => Nav::Quit,
        }
    }

    pub fn frame(&mut self, ctx: &mut Ctx) -> Nav {
        let (w, h) = (ctx.cv.w, ctx.cv.h);
        let t = ctx.time;
        let (ca, cb, cc) = (crate::theme::a(), crate::theme::b(), crate::theme::c());
        ctx.fp.energy = 0.35;
        ctx.fp.pulse = 0.25 * (0.5 + 0.5 * (t * 2.0).sin()).powi(6);
        ctx.fp.horizon = if ctx.store.settings.grid { 0.80 } else { 0.0 };

        // ---- Art: slashes, target rings, a giant kanji ----
        ctx.cv.layer = Layer::World;
        slant(ctx, Rect::new(w * 0.36, -60.0, 150.0, h + 120.0), 0.42, alpha(ca, 0.10), alpha(cc, 0.02), true);
        slant(ctx, Rect::new(w * 0.36 + 190.0, -60.0, 36.0, h + 120.0), 0.42, alpha(cb, 0.14), alpha(cb, 0.02), true);
        slant(ctx, Rect::new(w * 0.36 - 70.0, -60.0, 10.0, h + 120.0), 0.42, alpha(WHITE, 0.16), alpha(WHITE, 0.0), true);
        let (cx, cy) = (w * 0.25, h * 0.60);
        let beat = (0.5 + 0.5 * (t * 2.0).sin()).powi(6);
        for (i, rad) in [118.0f32, 176.0, 240.0, 320.0].iter().enumerate() {
            let c = if i % 2 == 0 { ca } else { cb };
            ctx.cv.ring(cx, cy, rad + beat * 6.0, if i == 1 { 5.0 } else { 1.6 }, alpha(glow(c, 1.5), 0.42 - 0.07 * i as f32), true);
        }
        for k in 0..36 {
            let ang = k as f32 / 36.0 * std::f32::consts::TAU + t * 0.12;
            let (r0, r1) = if k % 3 == 0 { (188.0, 226.0) } else { (200.0, 214.0) };
            ctx.cv.line((cx + ang.cos() * r0, cy + ang.sin() * r0), (cx + ang.cos() * r1, cy + ang.sin() * r1), 1.4, alpha(glow(WHITE, 1.6), 0.55), alpha(ca, 0.0));
        }
        for k in 0..3 {
            let ang = -t * 0.5 + k as f32 * 2.094;
            ctx.cv.spark(cx + ang.cos() * 176.0, cy + ang.sin() * 176.0, 13.0, 1.0, 0.0, glow(WHITE, 2.6), alpha(cb, 0.0));
        }
        // An equaliser inside the rings instead of a glyph.
        for k in 0..15 {
            let f = k as f32;
            let lvl = 0.25 + 0.75 * (0.5 + 0.5 * (t * (1.6 + 0.23 * f) + f * 1.9).sin()) * (1.0 - (f - 7.0).abs() / 9.0);
            let bh = 150.0 * lvl;
            ctx.cv.add(Rect::new(cx - 97.0 + f * 13.0, cy - bh * 0.5, 7.0, bh), alpha(mix(ca, WHITE, 0.3), 0.30), alpha(cb, 0.10));
        }

        // ---- Title block ----
        ctx.cv.layer = Layer::Ui;
        let mut nav = menubar(ctx, 0);
        let ty = BAR_H + (h - BAR_H) * 0.16;
        ctx.cv.text(&crate::APP_NAME.to_uppercase(), 58.0, ty, ui::display(96.0, WHITE, mix(ca, WHITE, 0.25)));
        ctx.cv.text("P I A N O   R H Y T H M   T R A I N E R", 66.0, ty + 66.0, TextStyle::new(14.0, Font::Bold, alpha(cb, 0.95)));
        ctx.cv.text("Learn the song.  Then play it like a boss fight.", 66.0, ty + 96.0, ui::label(15.0));
        let songs = ctx.store.songs.len();
        let played = ctx.store.songs.iter().filter(|s| s.plays > 0).count();
        let strip = Rect::new(58.0, h - 108.0, 380.0, 64.0);
        ctx.cv.holo(strip, 8.0, alpha(cb, 0.5), alpha(ca, 0.3), 0.2);
        ctx.cv.holo_text(&format!("{songs} SONGS   ·   {played} PLAYED"), strip.x + 20.0, strip.y + 23.0, TextStyle::new(14.0, Font::Bold, WHITE), 1.0);
        ctx.cv.holo_text("↑ ↓ or scroll to choose   ·   Enter to go", strip.x + 20.0, strip.y + 45.0, TextStyle::new(11.5, Font::Regular, alpha(WHITE, 0.8)), 0.6);

        // ---- Scrolling menu, stepping away down a diagonal ----
        let n = ITEMS.len();
        if ctx.inp.key(KeyCode::ArrowDown) || ctx.inp.scroll < 0.0 {
            self.target = (self.target + 1).min(n - 1);
        }
        if ctx.inp.key(KeyCode::ArrowUp) || ctx.inp.scroll > 0.0 {
            self.target = self.target.saturating_sub(1);
        }
        self.pos += (self.target as f32 - self.pos) * (1.0 - (-ctx.dt * 12.0).exp());
        let mut go = ctx.inp.key(KeyCode::Enter) || ctx.inp.key(KeyCode::NumpadEnter);
        let base_x = (w * 0.56).max(w - 620.0);
        let mid_y = BAR_H + (h - BAR_H) * 0.50;
        let mut hover: Option<usize> = None;
        // Draw far items first so the chosen one sits on top.
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|a, b| (*b as f32 - self.pos).abs().total_cmp(&(*a as f32 - self.pos).abs()));
        for i in order {
            let off = i as f32 - self.pos;
            let near = (1.0 - off.abs()).clamp(0.0, 1.0);
            let k = 1.0 - 0.13 * off.abs().min(3.0);
            let (pw, ph) = (470.0 * k, 84.0 * k);
            let r = Rect::new(base_x + off.abs() * 62.0 + off * 26.0, mid_y + off * 100.0 - ph * 0.5, pw, ph);
            if r.y > h || r.y + r.h < BAR_H {
                continue;
            }
            if r.contains(ctx.inp.mouse) {
                hover = Some(i);
            }
            let fade = (1.0 - 0.24 * off.abs()).clamp(0.15, 1.0);
            let (label, kana, blurb) = ITEMS[i];
            if near > 0.02 {
                ctx.cv.halo(r, 8.0, 30.0, alpha(ca, 0.30 * near));
            }
            slant(ctx, Rect::new(r.x + 10.0, r.y + 8.0, r.w, r.h), 0.26, [0.0, 0.0, 0.04, 0.45 * fade], [0.0, 0.0, 0.04, 0.45 * fade], false);
            let dark_a = [0.05, 0.07, 0.16, 0.82 * fade];
            let dark_b = [0.02, 0.03, 0.09, 0.82 * fade];
            slant(ctx, r, 0.26, mix(dark_a, alpha(mix(WHITE, ca, 0.35), 0.98), near), mix(dark_b, alpha(mix(ca, cc, 0.55), 0.98), near), false);
            slant(ctx, Rect::new(r.x - 14.0, r.y, 7.0, r.h), 0.26, alpha(mix(cb, WHITE, near), fade), alpha(cb, fade), false);
            let ink: C = mix(alpha(TEXT, fade), [0.03, 0.03, 0.12, 1.0], near);
            ctx.cv.text(&format!("{:02}", i + 1), r.x + 30.0, r.cy(), ui::display(20.0 * k, alpha(ink, 0.55), alpha(ink, 0.55)));
            ctx.cv.text(label, r.x + 78.0, r.cy() - 8.0 * near, ui::display(38.0 * k, ink, ink));
            ctx.cv.text(kana, r.x + r.w - 26.0, r.y + 20.0 * k, TextStyle::new(11.0 * k, Font::Bold, alpha(ink, 0.6)).right());
            if near > 0.5 {
                ctx.cv.text(blurb, r.x + 80.0, r.cy() + 22.0, TextStyle::new(12.5, Font::Bold, alpha(ink, 0.8 * near)));
            }
        }
        if let Some(i) = hover {
            ctx.ui.hot = true;
            if ctx.inp.released {
                if i == self.target {
                    go = true;
                } else {
                    self.target = i;
                }
            }
        }
        if go && matches!(nav, Nav::None) {
            nav = self.activate(ctx);
        }
        let _ = DIM;
        nav
    }
}
