//! Song select: shelves along the top, a carousel of covers, and the launch bar.

use super::play::rank_color;
use crate::exercises;
use crate::game::{rank_for, Hands, Mode, Session};
use crate::gfx::text::Font;
use crate::gfx::{alpha, hex, mix, Layer, Quad, Rect, TextStyle, C, WHITE};
use crate::store::SongEntry;
use crate::ui::{self, Style, DIM, TEXT};
use crate::{fit, Ctx, Nav, StartOpts};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use winit::keyboard::KeyCode;

/// The song last looked at, so coming back from a play lands on it again.
static LAST: AtomicUsize = AtomicUsize::new(usize::MAX);

/// The song the library should show next time it opens.
pub fn remember(i: usize) {
    LAST.store(i, Ordering::Relaxed);
}

/// Tab label and the store category behind it (the first and last are special).
const SHELVES: [(&str, &str); 9] = [("MY SONGS", ""), ("BASICS", "SCALE BASICS"), ("SCALES", "FULL SCALES"), ("ARPEGGIOS", "ARPEGGIOS"), ("TECHNIQUE", "TECHNIQUE"), ("VIRTUOSO", "VIRTUOSO"), ("POWER", "POWER"), ("JAZZ", "JAZZ & RHYTHM"), ("ALL", "")];
const ALL: usize = SHELVES.len() - 1;

pub struct Library {
    shelf: usize,
    /// Position within the current shelf.
    cursor: usize,
    /// Animated carousel position; eases towards `cursor`.
    pos: f32,
    mode: usize,
    hands: usize,
    speed: f32,
    wheel: f32,
    confirm_remove: bool,
    /// Cover details for built-in exercises: key label, pitch classes used, tonic.
    art: HashMap<String, (String, u16, u8)>,
    /// A song to jump to on the next frame (index in the store).
    pending: Option<usize>,
}

fn clock(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn hsv(h: f32, s: f32, v: f32) -> C {
    let h = h.rem_euclid(1.0) * 6.0;
    let f = h.fract();
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match h as u32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [r, g, b, 1.0]
}

/// Difficulty 1..9: the exercise's own level, or a guess from how busy the song is.
fn level_of(e: &SongEntry) -> u8 {
    if e.level > 0 {
        return e.level;
    }
    let per_sec = e.note_count as f64 / e.duration.max(1.0);
    (0.5 + per_sec * 0.6).round().clamp(1.0, 9.0) as u8
}

fn tier(level: u8) -> (&'static str, C) {
    match level {
        0..=2 => ("BASIC", hex(0x49f2b0)),
        3..=4 => ("ADVANCED", hex(0xffd45a)),
        5..=6 => ("EXPERT", hex(0xff4d6d)),
        7..=8 => ("MASTER", hex(0xb56bff)),
        _ => ("VIRTUOSO", hex(0xf4f6ff)),
    }
}

fn slant(ctx: &mut Ctx, r: Rect, shear: f32, top: C, bottom: C, additive: bool) {
    let q = Quad { pos: [r.cx(), r.cy()], half: [r.w * 0.5, r.h * 0.5], color: top, color2: bottom, p: [5.0, 0.0, 0.0, 0.0], q: [if additive { 1.0 } else { 0.0 }, shear, 0.0, 0.0], ..Default::default() };
    ctx.cv.push(q);
}

impl Library {
    pub fn new(selected: Option<usize>) -> Self {
        let art = exercises::catalogue().into_iter().map(|e| (e.id.clone(), (e.key_label.clone(), e.pcs, e.tonic()))).collect();
        let mut l = Self { shelf: 0, cursor: 0, pos: 0.0, mode: 2, hands: 1, speed: 1.0, wheel: 0.0, confirm_remove: false, art, pending: None };
        l.pending = selected.or(Some(LAST.load(Ordering::Relaxed)).filter(|i| *i != usize::MAX));
        l
    }

    /// Jump to a song by its index in the store.
    pub fn select(&mut self, i: usize) {
        self.pending = Some(i);
        self.confirm_remove = false;
    }

    fn shelf_songs(&self, songs: &[SongEntry], shelf: usize) -> Vec<usize> {
        (0..songs.len())
            .filter(|i| match shelf {
                0 => songs[*i].builtin.is_empty(),
                ALL => true,
                s => songs[*i].category == SHELVES[s].1,
            })
            .collect()
    }

    /// Songs are added at once; sheet music is handed to the reader on the Import screen.
    fn add_dialog(&mut self, ctx: &mut Ctx) -> Option<Nav> {
        let picked = rfd::FileDialog::new()
            .set_title("Add songs or sheet music")
            .add_filter("Songs and sheet music", &["ob", "mid", "midi", "musicxml", "mxl", "xml", "pdf", "png", "jpg", "jpeg", "tif", "tiff"])
            .add_filter("Offbeat song packages", &["ob"])
            .add_filter("Sheet music (PDF or picture)", &["pdf", "png", "jpg", "jpeg", "tif", "tiff"])
            .add_filter("MIDI and MusicXML", &["mid", "midi", "musicxml", "mxl", "xml"])
            .pick_files();
        let mut sheet = None;
        for path in picked.unwrap_or_default() {
            if crate::import::is_sheet(&path) {
                sheet = sheet.or(Some(path));
                continue;
            }
            match ctx.store.add_song(&path) {
                Ok(i) => {
                    self.select(i);
                    ctx.toast(format!("Added \"{}\"", ctx.store.songs[i].title));
                }
                Err(e) => ctx.toast(e),
            }
        }
        sheet.map(Nav::Sheet)
    }

    /// One cover. `k` is its size relative to the centre card; `lit` is 1 for the chosen one.
    fn cover(&self, ctx: &mut Ctx, e: &SongEntry, r: Rect, k: f32, lit: f32, fade: f32) {
        let builtin = self.art.get(&e.builtin);
        let hue = match builtin {
            // Round the circle of fifths, so neighbouring keys get neighbouring colours.
            Some((_, _, tonic)) => (*tonic as f32 * 7.0 % 12.0) / 12.0 + 0.55,
            None => (e.id % 360) as f32 / 360.0,
        };
        let (bright, deep) = (hsv(hue, 0.72, 1.0), hsv(hue + 0.08, 0.85, 0.34));
        let level = level_of(e);
        let (tier_name, tier_c) = tier(level);
        let a = |c: C, o: f32| alpha(c, o * fade);

        ctx.cv.shadow(r, 20.0 * k, 30.0 * k, 0.55 * fade);
        if lit > 0.01 {
            let beat = 0.75 + 0.25 * (ctx.time * 3.2).sin();
            ctx.cv.halo(r, 20.0 * k, 34.0, a(bright, 0.42 * lit * beat));
        }
        ctx.cv.grad(r, 20.0 * k, a(mix(deep, hex(0x05060f), 0.25), 0.97), a(hex(0x05060f), 0.97));
        // Light bands cutting across the cover.
        for (i, (off, wd, o)) in [(0.10, 0.20, 0.16), (0.42, 0.07, 0.22), (0.58, 0.30, 0.09)].iter().enumerate() {
            let band = Rect::new(r.x + r.w * off, r.y + r.h * 0.06, r.w * wd, r.h * 0.56);
            let drift = 0.5 + 0.5 * (ctx.time * 0.6 + i as f32 * 2.1 + hue * 20.0).sin();
            slant(ctx, band, 0.45, a(bright, o * (0.6 + 0.4 * drift) * (0.5 + 0.5 * lit)), a(bright, 0.0), true);
        }
        ctx.cv.ring(r.x + r.w * 0.76, r.y + r.h * 0.30, r.w * 0.17, 1.5 * k, a(bright, 0.35), true);
        ctx.cv.ring(r.x + r.w * 0.76, r.y + r.h * 0.30, r.w * 0.11, 3.0 * k, a(WHITE, 0.12), true);

        let pad = 20.0 * k;
        match builtin {
            Some((label, pcs, tonic)) => {
                let size = if label.len() > 2 { 74.0 } else { 96.0 } * k;
                ctx.cv.text(label, r.x + pad, r.y + r.h * 0.33, ui::display(size, a(WHITE, 1.0), a(bright, 1.0)).slant(0.12));
                let kind = e.title.split('·').nth(1).unwrap_or(&e.title).trim().to_uppercase();
                ctx.cv.text(&kind, r.x + pad + 2.0, r.y + r.h * 0.33 + size * 0.62 + 6.0 * k, TextStyle::new(12.5 * k, Font::Bold, a(WHITE, 0.92)));
                // One octave showing which keys the exercise lives on.
                let kb = Rect::new(r.x + pad, r.y + r.h - pad - 66.0 * k, r.w - pad * 2.0, 66.0 * k);
                let ww = kb.w / 7.0;
                for (i, pc) in [0u8, 2, 4, 5, 7, 9, 11].iter().enumerate() {
                    let on = pcs & (1 << pc) != 0;
                    let key = Rect::new(kb.x + i as f32 * ww + 1.0, kb.y, ww - 2.0, kb.h);
                    let c = if *pc == *tonic { WHITE } else if on { mix(bright, WHITE, 0.35) } else { hex(0x1c1d30) };
                    ctx.cv.grad(key, 4.0 * k, a(c, if on { 0.95 } else { 0.85 }), a(mix(c, hex(0x05060f), 0.35), if on { 0.95 } else { 0.85 }));
                }
                for (i, pc) in [(0usize, 1u8), (1, 3), (3, 6), (4, 8), (5, 10)] {
                    let on = pcs & (1 << pc) != 0;
                    let key = Rect::new(kb.x + (i as f32 + 1.0) * ww - ww * 0.3, kb.y, ww * 0.6, kb.h * 0.6);
                    ctx.cv.rect(key.inset(-1.5), 3.0 * k, a(hex(0x05060f), 1.0));
                    let c = if pc == *tonic { WHITE } else if on { bright } else { hex(0x0c0d1a) };
                    ctx.cv.rect(key, 3.0 * k, a(c, 1.0));
                }
            }
            None => {
                // A skyline of bars drawn from the song's id: every song gets its own.
                let base = r.y + r.h * 0.62;
                let n = 16;
                let bw = (r.w - pad * 2.0) / n as f32;
                let mut seed = e.id | 1;
                for i in 0..n {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    let hgt = (0.18 + 0.82 * ((seed % 1000) as f32 / 1000.0)) * r.h * 0.36 * (0.85 + 0.15 * (ctx.time * 2.0 + i as f32).sin() * lit);
                    let bar = Rect::new(r.x + pad + i as f32 * bw + 1.5 * k, base - hgt, bw - 3.0 * k, hgt);
                    ctx.cv.grad(bar, 2.0 * k, a(mix(bright, WHITE, 0.4), 0.95), a(deep, 0.5));
                }
                ctx.cv.rect(Rect::new(r.x + pad, base + 4.0 * k, r.w - pad * 2.0, 1.5), 0.0, a(WHITE, 0.3));
                let size = 19.0 * k;
                let title = fit(&mut ctx.cv, &e.title, size, Font::Bold, r.w - pad * 2.0);
                ctx.cv.text(&title, r.x + pad, base + 30.0 * k, TextStyle::new(size, Font::Bold, a(TEXT, 1.0)));
                ctx.cv.text(&format!("{}  ·  {} notes", clock(e.duration), e.note_count), r.x + pad, base + 56.0 * k, TextStyle::new(12.0 * k, Font::Regular, a(DIM, 1.0)));
                ctx.cv.text(if e.file.is_empty() { "WARM-UP" } else { "MY SONG" }, r.x + pad, r.y + pad + 8.0 * k, TextStyle::new(11.0 * k, Font::Bold, a(bright, 1.0)));
            }
        }

        // Level plate, top right.
        let plate = Rect::new(r.x + r.w - 76.0 * k, r.y + 14.0 * k, 64.0 * k, 58.0 * k);
        slant(ctx, plate, 0.18, a(mix(tier_c, hex(0x05060f), 0.15), 0.96), a(mix(tier_c, hex(0x05060f), 0.55), 0.96), false);
        ctx.cv.text("LV", plate.cx() + 3.0 * k, plate.y + 13.0 * k, TextStyle::new(9.5 * k, Font::Bold, a(hex(0x05060f), 0.85)).center());
        ctx.cv.text(&level.to_string(), plate.cx(), plate.y + 36.0 * k, ui::display(30.0 * k, a(hex(0x05060f), 1.0), a(hex(0x05060f), 1.0)).center());
        ctx.cv.text(tier_name, plate.x + plate.w - 2.0 * k, plate.y + plate.h + 12.0 * k, TextStyle::new(9.5 * k, Font::Bold, a(tier_c, 1.0)).right());

        // Best rank, stamped over the corner.
        if e.plays > 0 {
            let rank = rank_for(e.best_acc);
            let rc = rank_color(rank);
            let (x, y) = (r.x + r.w - 40.0 * k, r.y + r.h * 0.52);
            ctx.cv.halo(Rect::new(x - 20.0 * k, y - 20.0 * k, 40.0 * k, 40.0 * k), 20.0 * k, 16.0, a(rc, 0.5));
            ctx.cv.text(&rank.to_string(), x, y, ui::display(50.0 * k, a(mix(WHITE, rc, 0.2), 1.0), a(rc, 1.0)).center().slant(0.12));
        }
        ctx.cv.stroke(r, 20.0 * k, 1.0 + lit, a(mix(WHITE, bright, 0.5), 0.25 + 0.6 * lit));
    }

    pub fn frame(&mut self, ctx: &mut Ctx) -> Nav {
        let (w, h) = (ctx.cv.w, ctx.cv.h);
        ctx.fp.energy = 0.2;
        ctx.fp.pulse = 0.0;

        // Resolve a requested song into a shelf and a place on it.
        if let Some(i) = self.pending.take() {
            if let Some(e) = ctx.store.songs.get(i) {
                self.shelf = if e.builtin.is_empty() { 0 } else { SHELVES.iter().position(|s| s.1 == e.category).unwrap_or(ALL) };
                self.cursor = self.shelf_songs(&ctx.store.songs, self.shelf).iter().position(|j| *j == i).unwrap_or(0);
                self.pos = self.cursor as f32;
            }
        }
        let mut list = self.shelf_songs(&ctx.store.songs, self.shelf);

        ctx.cv.layer = Layer::World;
        let t = ctx.time;
        for i in 0..4 {
            let f = i as f32;
            let x = w * (0.5 + 0.42 * (t * (0.11 + 0.02 * f) + f * 1.7).sin());
            let y = h * (0.45 + 0.3 * (t * (0.09 + 0.015 * f) + f * 2.3).cos());
            let c = mix(crate::theme::a(), crate::theme::b(), (f / 3.0 + 0.5 * (t * 0.1).sin()).rem_euclid(1.0));
            ctx.cv.spark(x, y, 150.0 + 40.0 * f, 1.0, 0.0, alpha(c, 0.22), alpha(c, 0.0));
        }
        ctx.cv.layer = Layer::Ui;

        let mut nav = super::menubar(ctx, 1);
        if ctx.inp.key(KeyCode::Escape) {
            nav = Nav::Home;
        }

        // ---- Shelves ----
        let mut shelf = self.shelf;
        if ctx.inp.key(KeyCode::ArrowDown) || ctx.inp.key(KeyCode::Tab) {
            shelf = (shelf + 1) % SHELVES.len();
        }
        if ctx.inp.key(KeyCode::ArrowUp) {
            shelf = (shelf + SHELVES.len() - 1) % SHELVES.len();
        }
        let mut tx = 44.0;
        for (i, (name, _)) in SHELVES.iter().enumerate() {
            let count = self.shelf_songs(&ctx.store.songs, i).len();
            let tw = ctx.cv.text_width(name, 13.0, Font::Bold) + 54.0;
            let r = Rect::new(tx, 84.0, tw, 36.0);
            let over = r.contains(ctx.inp.mouse);
            let on = i == self.shelf;
            if on {
                ctx.cv.halo(r, 6.0, 14.0, alpha(crate::theme::a(), 0.35));
                slant(ctx, r, 0.3, crate::theme::a(), crate::theme::b(), false);
            } else {
                slant(ctx, r, 0.3, [0.10, 0.11, 0.24, if over { 0.9 } else { 0.62 }], [0.04, 0.05, 0.13, if over { 0.9 } else { 0.62 }], false);
            }
            let ink = if on { hex(0x05060f) } else { TEXT };
            ctx.cv.text(name, r.x + 16.0, r.cy(), TextStyle::new(13.0, Font::Bold, ink));
            ctx.cv.text(&count.to_string(), r.x + r.w - 12.0, r.cy(), TextStyle::new(11.5, Font::Bold, alpha(ink, 0.7)).right());
            if over && ctx.inp.released {
                shelf = i;
            }
            tx += tw + 5.0;
        }
        if shelf != self.shelf {
            self.shelf = shelf;
            self.cursor = 0;
            self.pos = -0.6; // new shelf slides in
            self.confirm_remove = false;
            list = self.shelf_songs(&ctx.store.songs, self.shelf);
        }
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "yt", Rect::new(w - 44.0 - 140.0 - 10.0 - 150.0, 82.0, 150.0, 40.0), "Import", Style::Glass) {
            nav = Nav::YouTube;
        }
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "add", Rect::new(w - 44.0 - 140.0, 82.0, 140.0, 40.0), "+  Add file", Style::Primary) {
            return self.add_dialog(ctx).unwrap_or(nav);
        }

        // ---- Layout ----
        let bar_y = h - 132.0;
        let card_h = (bar_y - 136.0 - 152.0).clamp(210.0, 400.0);
        let card_w = card_h * 0.84;
        let top = 140.0;
        let mid_y = top + card_h * 0.5;

        if list.is_empty() {
            ctx.cv.text("NOTHING HERE YET", w * 0.5, mid_y - 16.0, ui::display(30.0, WHITE, crate::theme::a()).center());
            ctx.cv.text("Add a MIDI file, drop one on this window, or import a song from YouTube.", w * 0.5, mid_y + 24.0, ui::label(14.0).center());
            return nav;
        }

        // ---- Moving through the shelf ----
        let last = list.len() - 1;
        self.cursor = self.cursor.min(last);
        let mut step = 0i32;
        if ctx.inp.key(KeyCode::ArrowRight) {
            step += 1;
        }
        if ctx.inp.key(KeyCode::ArrowLeft) {
            step -= 1;
        }
        if ctx.inp.key(KeyCode::PageDown) {
            step += 12;
        }
        if ctx.inp.key(KeyCode::PageUp) {
            step -= 12;
        }
        if ctx.inp.mouse.1 > 128.0 && ctx.inp.mouse.1 < bar_y {
            self.wheel -= ctx.inp.scroll;
            while self.wheel >= 1.0 {
                step += 1;
                self.wheel -= 1.0;
            }
            while self.wheel <= -1.0 {
                step -= 1;
                self.wheel += 1.0;
            }
        }
        let arrow_y = mid_y - 30.0;
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "prev", Rect::new(22.0, arrow_y, 46.0, 60.0), "<", Style::Glass) {
            step -= 1;
        }
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "next", Rect::new(w - 68.0, arrow_y, 46.0, 60.0), ">", Style::Glass) {
            step += 1;
        }

        // ---- Carousel ----
        self.pos += (self.cursor as f32 - self.pos) * (1.0 - (-ctx.dt * 13.0).exp());
        let place = |d: f32| -> (Rect, f32) {
            let ad = d.abs();
            let k = if ad < 1.0 { 1.0 - 0.34 * ad } else { (0.66 - 0.04 * (ad - 1.0)).max(0.5) };
            let gap = card_w * 0.5 + card_w * 0.33 + 34.0;
            let x = w * 0.5 + d.signum() * if ad < 1.0 { gap * ad } else { gap + (ad - 1.0) * (card_w * 0.62 + 22.0) };
            (Rect::new(x - card_w * k * 0.5, mid_y - card_h * k * 0.5 + 16.0 * ad.min(1.0), card_w * k, card_h * k), k)
        };
        let reach = ((w * 0.5) / (card_w * 0.62 + 22.0)).ceil() as i32 + 1;
        let centre = self.pos.round() as i32;
        let mut order: Vec<i32> = (centre - reach..=centre + reach).filter(|i| *i >= 0 && *i <= last as i32).collect();
        order.sort_by(|a, b| (*b as f32 - self.pos).abs().total_cmp(&(*a as f32 - self.pos).abs()));
        let mut clicked: Option<usize> = None;
        for i in order {
            let d = i as f32 - self.pos;
            let (r, k) = place(d);
            if r.x > w || r.x + r.w < 0.0 {
                continue;
            }
            let lit = (1.0 - d.abs() * 1.6).clamp(0.0, 1.0);
            let fade = (1.0 - (d.abs() - 2.5).max(0.0) * 0.3).clamp(0.25, 1.0);
            let e = ctx.store.songs[list[i as usize]].clone();
            self.cover(ctx, &e, r, k, lit, fade);
            if r.contains(ctx.inp.mouse) && ctx.inp.released && !ctx.ui.dragging() {
                clicked = Some(i as usize);
            }
        }
        let mut start = ctx.inp.key(KeyCode::Enter) || ctx.inp.key(KeyCode::NumpadEnter);
        if let Some(i) = clicked {
            if i == self.cursor {
                start = true;
            } else {
                step = 0;
                self.cursor = i;
                self.confirm_remove = false;
            }
        }
        if step != 0 {
            self.cursor = (self.cursor as i32 + step).clamp(0, last as i32) as usize;
            self.confirm_remove = false;
        }
        let song = list[self.cursor];
        LAST.store(song, Ordering::Relaxed);
        let e = ctx.store.songs[song].clone();

        // ---- About the chosen song ----
        let mut y = top + card_h + 46.0;
        let title = fit(&mut ctx.cv, &e.title, 26.0, Font::Bold, w - 360.0);
        ctx.cv.text(&title, w * 0.5, y, TextStyle::new(26.0, Font::Bold, TEXT).center());
        ctx.cv.text(&format!("{} / {}", self.cursor + 1, list.len()), w - 90.0, y, TextStyle::new(13.0, Font::Bold, DIM).right());
        y += 30.0;
        let mut facts = vec![clock(e.duration), format!("{} notes", e.note_count)];
        if e.plays > 0 {
            facts.push(format!("best {:.1}%", e.best_acc * 100.0));
            facts.push(if e.plays == 1 { "1 play".to_string() } else { format!("{} plays", e.plays) });
        } else {
            facts.push("not played yet".to_string());
        }
        let line = if e.subtitle.is_empty() { facts.join("   ·   ") } else { format!("{}   ·   {}", e.subtitle, facts.join("   ·   ")) };
        ctx.cv.text(&line, w * 0.5, y, ui::label(13.5).center());
        y += 22.0;

        // Trouble spots and removing, on one slim row.
        let hands = [Hands::Left, Hands::Both, Hands::Right][self.hands];
        let weak = Session::weak_bars(&e.bar_misses, 3);
        if !weak.is_empty() && y + 34.0 < bar_y {
            let total: f32 = 130.0 + weak.len() as f32 * 158.0;
            let mut x = w * 0.5 - total * 0.5;
            ctx.cv.text("TROUBLE SPOTS", x, y + 16.0, TextStyle::new(11.0, Font::Bold, DIM));
            x += 130.0;
            for (bar, misses) in weak {
                let label = format!("Drill bar {}  ·  {} {}", bar + 1, misses, if misses == 1 { "slip" } else { "slips" });
                if ctx.ui.button(&mut ctx.cv, &ctx.inp, &format!("ldrill{bar}"), Rect::new(x, y, 150.0, 32.0), &label, Style::On) {
                    let end = e.bar_misses.len().saturating_sub(1);
                    nav = Nav::Start(StartOpts { song, mode: Mode::Practice, hands, speed: 0.7, loop_bars: Some((bar.saturating_sub(1), bar.min(end))) });
                }
                x += 158.0;
            }
        }
        if e.builtin.is_empty() && !e.file.is_empty() {
            let ry = top + card_h + 30.0;
            if self.confirm_remove {
                if ctx.ui.button(&mut ctx.cv, &ctx.inp, "rmyes", Rect::new(84.0, ry, 110.0, 32.0), "Remove", Style::Danger) {
                    ctx.store.remove_song(song);
                    self.confirm_remove = false;
                    self.cursor = self.cursor.saturating_sub(1);
                    LAST.store(usize::MAX, Ordering::Relaxed);
                    ctx.toast("Song removed".to_string());
                    return nav;
                }
                if ctx.ui.button(&mut ctx.cv, &ctx.inp, "rmno", Rect::new(202.0, ry, 90.0, 32.0), "Keep", Style::Glass) {
                    self.confirm_remove = false;
                }
            } else if ctx.ui.button(&mut ctx.cv, &ctx.inp, "rm", Rect::new(84.0, ry, 110.0, 32.0), "Remove", Style::Glass) {
                self.confirm_remove = true;
            }
            // A recording of the other instruments to play along with.
            let has = !e.backing.is_empty();
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, "bk", Rect::new(w - 84.0 - 180.0, ry, 180.0, 32.0), if has { "Backing track  ✓" } else { "+  Backing track" }, if has { Style::On } else { Style::Glass }) {
                let picked = rfd::FileDialog::new().set_title("Pick a recording of the other instruments").add_filter("Audio", &crate::backing::EXTENSIONS).pick_file();
                if let Some(path) = picked {
                    match ctx.store.set_backing(song, Some(&path), 0.0) {
                        Ok(()) => ctx.toast("Backing track added. Switch it on or off in the pause menu".to_string()),
                        Err(err) => ctx.toast(err),
                    }
                }
            }
            if !self.confirm_remove && ctx.ui.button(&mut ctx.cv, &ctx.inp, "pkg", Rect::new(202.0, ry, 130.0, 32.0), "Save as .ob", Style::Glass) {
                let name: String = e.title.chars().map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
                let picked = rfd::FileDialog::new().set_title("Save as an Offbeat song package").add_filter("Offbeat song package", &["ob"]).set_file_name(format!("{name}.ob")).save_file();
                if let Some(path) = picked {
                    match ctx.store.export_package(song).and_then(|b| std::fs::write(&path, b).map_err(|e| format!("Could not save the package ({e})"))) {
                        Ok(()) => ctx.toast(format!("Saved \"{}\"", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())),
                        Err(err) => ctx.toast(err),
                    }
                }
            }
            if has && ctx.ui.button(&mut ctx.cv, &ctx.inp, "bkx", Rect::new(w - 84.0 - 180.0 - 98.0, ry, 90.0, 32.0), "No backing", Style::Glass) {
                let _ = ctx.store.set_backing(song, None, 0.0);
                ctx.toast("Backing track removed".to_string());
            }
        }

        // ---- Launch bar ----
        let bar = Rect::new(44.0, bar_y, w - 88.0, 92.0);
        ctx.ui.panel(&mut ctx.cv, bar, 26.0);
        let unit = (bar.w - 48.0 - 3.0 * 22.0) / 4.0;
        let (c1, c2, c3, c4) = (bar.x + 24.0, bar.x + 24.0 + unit + 22.0, bar.x + 24.0 + 2.0 * (unit + 22.0), bar.x + 24.0 + 3.0 * (unit + 22.0));
        let (ly, cy) = (bar.y + 20.0, bar.y + 36.0);
        ctx.cv.text("MODE", c1, ly, TextStyle::new(11.0, Font::Bold, DIM));
        ctx.ui.segmented(&mut ctx.cv, &ctx.inp, "lmode", Rect::new(c1, cy, unit, 38.0), &["Play", "Practice", "Watch"], &mut self.mode);
        ctx.cv.text("HANDS", c2, ly, TextStyle::new(11.0, Font::Bold, DIM));
        ctx.ui.segmented(&mut ctx.cv, &ctx.inp, "lhands", Rect::new(c2, cy, unit, 38.0), &["Left", "Both", "Right"], &mut self.hands);
        ctx.cv.text("TEMPO", c3, ly, TextStyle::new(11.0, Font::Bold, DIM));
        ctx.cv.text(&format!("{:.0}%", self.speed * 100.0), c3 + unit, ly, TextStyle::new(13.0, Font::Bold, TEXT).right());
        if ctx.ui.slider(&mut ctx.cv, &ctx.inp, "lspeed", Rect::new(c3 + 4.0, cy + 9.0, unit - 8.0, 20.0), &mut self.speed, 0.3, 1.5) {
            self.speed = (self.speed * 20.0).round() / 20.0;
        }
        let label = ["START", "START PRACTICE", "WATCH IT"][self.mode];
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "start", Rect::new(c4, bar.y + 18.0, unit, 56.0), label, Style::Primary) {
            start = true;
        }
        if start && matches!(nav, Nav::None) {
            nav = Nav::Start(StartOpts { song, mode: [Mode::Play, Mode::Practice, Mode::Watch][self.mode], hands, speed: self.speed, loop_bars: None });
        }
        let blurb = ["Keep time with the song. Scored and ranked.", "The song waits until you find each note.", "Sit back: see and hear how it goes."][self.mode];
        ctx.cv.text(&format!("{blurb}     LEFT / RIGHT  choose     UP / DOWN  shelf     ENTER  start"), w * 0.5, h - 20.0, ui::label(12.0).center());
        nav
    }
}
