//! The play screen: note highway, keyboard, HUD, and the results card.

use crate::audio::Cmd;
use crate::fx::{judgment_color, Fx};
use crate::game::{GameEvent, Hands, Judgment, Mode, NoteState, Session, LEAD_IN};
use crate::gfx::text::Font;
use crate::gfx::{alpha, glow, hex, mix, Layer, Rect, TextStyle, C, WHITE};
use crate::midi_in::MidiEvent;
use crate::song::{is_black, note_name, Hand, Song, PITCH_MAX, PITCH_MIN};
use crate::ui::{self, Style, DIM, TEXT};
use crate::{Ctx, Nav, StartOpts};
use std::sync::Arc;
use winit::keyboard::KeyCode;

const HUD_H: f32 = 100.0;

pub struct Play {
    pub session: Session,
    song_idx: usize,
    fx: Fx,
    wrong_flash: [f32; 128],
    /// Per-key glow that feeds the holographic equaliser under the keyboard.
    key_energy: [f32; 128],
    /// Centre x and colour of notes hit this frame (chords get lightning).
    frame_hits: Vec<(f32, C)>,
    results_age: Option<f32>,
    /// Signed timing error of the last non-perfect hit (seconds) and its age.
    timing: Option<(f32, f32)>,
    recorded: bool,
    stored_misses: Vec<u32>,
    /// A menu slider moved; settings are written once the mouse lets go.
    unsaved: bool,
    /// Fresh hits: centre x, key width, age in seconds, colour, and whether it was a Perfect.
    shocks: Vec<(f32, f32, f32, C, bool)>,
    /// Where song time zero falls in this song's backing track, when it has one.
    backing: Option<f64>,
    /// Set by the loader once the backing track has decoded (with its beat cues) or failed.
    backing_ready: Arc<std::sync::Mutex<Option<Result<Arc<crate::backing::Beats>, String>>>>,
    backing_loaded: bool,
    /// Kicks, snaps and drops of the backing track, once it has been listened to.
    beats: Option<Arc<crate::backing::Beats>>,
    /// Track time the beat effects have reached.
    beat_t: f64,
    /// Seconds into the opening title card (cover art); `None` once the song is under way.
    intro: Option<f32>,
    has_cover: bool,
    /// The pause menu is tucked away so the whole highway can be read.
    menu_hidden: bool,
    /// The song's worlds, one per section.
    sections: Vec<crate::worlds::Section>,
    /// Section on screen, the world it replaced, and how far the change has got (0..1).
    world_idx: usize,
    world_prev: (u32, [u32; 4]),
    world_prev_energy: f32,
    wipe: f32,
    /// Decaying camera swing from the last drop (radians).
    swing: f32,
    /// Seconds since the last drop, and the word stamped across the screen for it.
    drop_age: f32,
    stamp: usize,
    /// Decoration art set off by the music: (art, x, y, size, turn, age, life, colour).
    pops: Vec<(crate::decor::Art, f32, f32, f32, f32, f32, f32, C)>,
    /// Counts cues, to place pops without randomness.
    pop_n: u32,
    /// Set for the songs with a world of their own.
    story: Option<super::story::StoryFx>,
}

fn hash1(n: f32) -> f32 {
    ((n * 12.9898).sin() * 43758.547).fract().abs()
}

/// Words slammed across the backdrop on a drop.
const STAMPS: [&str; 8] = ["覚醒", "限界突破", "全開", "爆走", "閃光", "無限", "超新星", "最高潮"];

/// Plans a song's worlds; with the backing track's beats when it has been listened to.
fn plan_worlds(song: &Song, beats: Option<(&crate::backing::Beats, f64)>) -> Vec<crate::worlds::Section> {
    let seed = crate::worlds::seed_of(&song.title);
    match beats {
        Some((b, offset)) => {
            let drops: Vec<f64> = b.cues.iter().filter(|c| c.1 == crate::backing::Cue::Drop).map(|c| c.0 - offset).collect();
            let loud = |a: f64, z: f64| {
                let n = ((z - a) / 0.25).ceil().max(1.0) as usize;
                (0..n).map(|i| b.energy_at(offset + a + i as f64 * 0.25)).sum::<f32>() / n as f32
            };
            crate::worlds::plan(&song.bars, &drops, loud, seed)
        }
        None => {
            // No backing: how busy the piano is stands in for how loud the music is.
            let mean = song.notes.len() as f64 / song.duration.max(1.0);
            let busy = |a: f64, z: f64| {
                let n = song.notes.iter().filter(|x| x.start >= a && x.start < z).count() as f64;
                (n / (z - a).max(0.5) / (mean * 1.6).max(0.1)) as f32
            };
            crate::worlds::plan(&song.bars, &[], busy, seed)
        }
    }
}

/// Keeps the full story of what was wrong with a song's own world, for whoever made it.
fn note_trouble(ctx: &Ctx, why: &str) {
    ctx.store.note("last-world-error.txt", why);
}

/// How long the opening title card shows before the count-in.
const INTRO: f32 = 2.6;

/// Decodes a cover picture into a square RGBA image of `ART` pixels a side, centre-cropped.
fn load_cover(path: &std::path::Path) -> Option<Vec<u8>> {
    let img = image::open(path).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let side = w.min(h);
    let sq = image::imageops::crop_imm(&img, (w - side) / 2, (h - side) / 2, side, side).to_image();
    let n = crate::gfx::ART as u32;
    Some(image::imageops::resize(&sq, n, n, image::imageops::FilterType::Triangle).into_raw())
}

/// Left edge, width and colour class of a key, for a keyboard `w` wide.
pub fn key_rect(pitch: u8, w: f32) -> (f32, f32, bool) {
    let ww = w / 52.0;
    let whites_below = (PITCH_MIN..pitch).filter(|p| !is_black(*p)).count() as f32;
    if is_black(pitch) {
        let bw = ww * 0.62;
        (whites_below * ww - bw * 0.5, bw, true)
    } else {
        (whites_below * ww, ww, false)
    }
}

fn hand_colors(hand: Hand) -> (C, C) {
    let t = crate::theme::cur();
    match hand {
        Hand::Right => (hex(t.rh.0), hex(t.rh.1)),
        Hand::Left => (hex(t.lh.0), hex(t.lh.1)),
    }
}

pub fn rank_color(rank: char) -> C {
    match rank {
        'S' => hex(ui::GOLD),
        'A' => hex(0xff3d9a),
        'B' => hex(0x29d3ff),
        'C' => hex(0x8a5cff),
        _ => hex(0x9a94b8),
    }
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

impl Play {
    pub fn new(ctx: &mut Ctx, song: Song, opts: StartOpts) -> Play {
        let song = Arc::new(song);
        let mut session = Session::new(song.clone(), opts.mode, opts.hands, opts.speed);
        if let Some((a, b)) = opts.loop_bars {
            let start = song.bars.get(a).copied().unwrap_or(0.0);
            let end = song.bars.get(b + 1).copied().unwrap_or(song.duration + 0.5);
            session.loop_region = Some((start, end));
            session.restart();
        }
        let mut fx = Fx::new();
        fx.intensity = ctx.store.settings.fx;
        fx.opts = crate::fx::FxOpts::from_settings(&ctx.store.settings);
        let stored_misses = ctx.store.songs.get(opts.song).map(|e| e.bar_misses.clone()).unwrap_or_default();
        let cover = ctx.store.cover(opts.song).and_then(|p| load_cover(&p));
        let has_cover = cover.is_some();
        if cover.is_some() {
            ctx.cv.art = cover;
        }
        ctx.audio.send(Cmd::AllOff);
        // Each song can keep its own piano sound.
        let sound = ctx.song_sound(opts.song);
        if sound != ctx.store.settings.voice {
            ctx.audio.set_voice(&sound, &crate::banks_dir());
        }
        let backing_ready: Arc<std::sync::Mutex<Option<Result<Arc<crate::backing::Beats>, String>>>> = Default::default();
        let backing = ctx.store.backing(opts.song).map(|(path, offset)| {
            ctx.audio.send(Cmd::BackingVolume(ctx.store.settings.backing_volume));
            ctx.audio.load_backing(path, backing_ready.clone());
            offset
        });
        // A song can bring a world of its own. One that cannot be shown costs only the effects.
        let own = ctx.store.world(opts.song).filter(|_| ctx.store.settings.worlds).map(|w| w.map_err(|e| e.to_string()).and_then(|b| crate::story::World::read(&b)));
        let (sections, story) = match own {
            Some(Ok(mut world)) => {
                ctx.cv.song_world = Some(crate::gfx::SongWorld { shader: world.shader.take(), rows: world.sheet.rows, pixels: std::mem::take(&mut world.sheet.pixels) });
                (world.plan(&song), Some(super::story::StoryFx::new(world, &song)))
            }
            Some(Err(e)) => {
                ctx.toast(format!("This song's own effects could not be shown: {e}"));
                (plan_worlds(&song, None), None)
            }
            None => (plan_worlds(&song, None), None),
        };
        Play { session, song_idx: opts.song, fx, wrong_flash: [0.0; 128], key_energy: [0.0; 128], frame_hits: Vec::new(), results_age: None, timing: None, recorded: false, stored_misses, unsaved: false, shocks: Vec::new(), backing, backing_ready, backing_loaded: false, beats: None, beat_t: f64::MIN, intro: Some(0.0), has_cover, menu_hidden: false, sections, world_idx: 0, world_prev: (0, [0; 4]), world_prev_energy: 0.0, wipe: 1.0, swing: 0.0, drop_age: 99.0, stamp: 0, pops: Vec::new(), pop_n: 0, story }
    }

    /// Keeps the backing track where the song is: same place, same tempo, stopped while the
    /// song is paused, waiting for the player, or over.
    fn sync_backing(&mut self, ctx: &mut Ctx) {
        let Some(offset) = self.backing else { return };
        if !self.backing_loaded {
            match self.backing_ready.lock().unwrap().take() {
                Some(Ok(beats)) => {
                    self.backing_loaded = true;
                    if self.story.is_none() {
                        self.sections = plan_worlds(&self.session.song, Some((&beats, offset)));
                    }
                    self.world_idx = self.world_idx.min(self.sections.len().saturating_sub(1));
                    self.beats = Some(beats);
                }
                Some(Err(e)) => {
                    self.backing = None;
                    ctx.toast(e);
                    return;
                }
                None => return,
            }
        }
        let s = &self.session;
        let running = ctx.store.settings.backing && !s.paused && !s.waiting && !s.finished && self.results_age.is_none();
        let now = offset + s.time;
        ctx.audio.send(Cmd::BackingAt(now, s.speed, running));
        // Effects in time with the music: what was heard since the last frame fires now.
        let Some(beats) = self.beats.clone() else { return };
        let (from, jumped) = (self.beat_t, now < self.beat_t || now - self.beat_t > 0.5);
        self.beat_t = now;
        if !running || jumped || !ctx.store.settings.beat_fx {
            return;
        }
        let first = beats.cues.partition_point(|c| c.0 <= from);
        let w = ctx.cv.w;
        let hit_y = ctx.cv.h - (ctx.cv.h * 0.2).clamp(120.0, 200.0);
        for &(_, cue, k) in beats.cues[first..].iter().take_while(|c| c.0 <= now) {
            match cue {
                crate::backing::Cue::Kick => {
                    self.fx.kick(k);
                    if k > 0.55 {
                        self.pop(crate::decor::Art::Burst, w, hit_y, 0.35, 0.8 + k);
                    }
                }
                crate::backing::Cue::Snap => {
                    self.fx.snap(k);
                    if k > 0.5 {
                        self.pop(crate::decor::Art::Sparkle, w, hit_y, 0.3, 0.5 + k * 0.5);
                    }
                }
                crate::backing::Cue::Drop => {
                    self.fx.quake(w * 0.5, hit_y - 40.0, w, crate::theme::a());
                    self.drop_age = 0.0;
                    self.stamp = (self.stamp + 1 + (now * 7.0) as usize % 3) % STAMPS.len();
                    let col = self.world_color(1);
                    self.pops.push((crate::decor::Art::Shock, w * 0.5, hit_y * 0.5, w.max(hit_y) * 1.2, 0.0, 0.0, 0.9, col));
                    self.pops.push((crate::decor::Art::Glyph, w * 0.5, hit_y * 0.45, hit_y * 0.9, 0.0, 0.0, 1.8, self.world_color(3)));
                }
            }
        }
    }

    /// Starts the song from `t` seconds, past its title card.
    pub fn jump(&mut self, t: f64) {
        self.intro = None;
        self.session.seek(t);
    }

    /// Runs a song's own world: the piano's accents take the place of a drum track.
    fn update_story(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(sec) = self.sections.get(self.world_idx).copied() else { return };
        // The graphics card may have turned the song's backdrops down; go back to the usual worlds.
        if let Some(e) = ctx.cv.song_world_failed.take() {
            ctx.toast("This song's own effects could not be shown on this computer".to_string());
            note_trouble(ctx, &e);
            self.story = None;
            self.sections = plan_worlds(&self.session.song, self.beats.as_deref().zip(self.backing));
            self.world_idx = 0;
            return;
        }
        let Some(st) = self.story.as_mut() else { return };
        if let Some(e) = st.trouble.take() {
            ctx.toast("Some of this song's animations could not be shown".to_string());
            note_trouble(ctx, &e);
        }
        let running = !self.session.paused && self.intro.is_none();
        st.update(if self.session.paused { 0.0 } else { dt }, sec.energy);
        let struck = st.accents_until(self.session.time);
        if !running || !ctx.store.settings.beat_fx || self.backing.is_some() {
            return;
        }
        for k in struck {
            st.ping = st.ping.max(k);
            if sec.energy > 0.55 {
                self.fx.kick(k * sec.energy);
            } else {
                // Quiet places breathe with the accent and hold still.
                self.fx.zoom = self.fx.zoom.max(0.35 * k);
                self.fx.pulse = (self.fx.pulse + 0.3 * k).min(1.0);
            }
        }
    }

    /// What a song's own world needs to know to draw this frame.
    fn story_now(&self, ctx: &Ctx, hit_y: f32) -> super::story::Now {
        let (t, song) = (self.session.time, &self.session.song);
        let b = song.bar_of(t.max(0.0));
        let b0 = song.bars.get(b).copied().unwrap_or(0.0);
        let b1 = song.bars.get(b + 1).copied().unwrap_or(b0 + 2.0);
        let bar = ((t - b0) / (b1 - b0).max(0.1)).clamp(0.0, 0.999) as f32;
        super::story::Now { w: ctx.cv.w, hit_y, time: ctx.time, beat: (bar * 2.0).fract(), wipe: self.wipe, k: ctx.store.settings.fx.min(1.2) }
    }

    /// Tells a song's own world that a key sounded.
    fn story_note(&mut self, ctx: &Ctx, pitch: u8, hand: Hand, vel: u8, hit_y: f32) {
        let now = self.story_now(ctx, hit_y);
        if let (Some(st), Some(sec)) = (self.story.as_mut(), self.sections.get(self.world_idx)) {
            let (x, kw, _) = key_rect(pitch, now.w);
            st.note(x + kw * 0.5, kw, pitch, hand, vel as f32 / 127.0, &now, sec);
        }
    }

    /// A world colour of the section playing now (0..3), or the theme's when worlds are off.
    fn world_color(&self, k: usize) -> C {
        match self.sections.get(self.world_idx) {
            Some(sec) => hex(sec.colors[k % 4]),
            None => if k % 2 == 0 { crate::theme::a() } else { crate::theme::b() },
        }
    }

    /// Sets off a piece of decoration art somewhere above the highway's end.
    fn pop(&mut self, art: crate::decor::Art, w: f32, hit_y: f32, life: f32, scale: f32) {
        self.pop_n += 1;
        let n = self.pop_n as f32;
        let (x, y) = (w * (0.08 + 0.84 * hash1(n)), hit_y * (0.12 + 0.6 * hash1(n + 7.3)));
        let size = hit_y * (0.18 + 0.16 * hash1(n + 3.1)) * scale;
        let col = self.world_color(self.pop_n as usize % 4);
        self.pops.push((art, x, y, size, hash1(n + 9.9) * 6.283, 0.0, life, col));
        if self.pops.len() > 40 {
            self.pops.remove(0);
        }
    }

    /// The world's decoration art, behind the notes: a slow centrepiece that keeps time with
    /// the bar, shapes drifting around it, and whatever the music set off.
    fn draw_decor(&mut self, ctx: &mut Ctx, w: f32, hit_y: f32, dt: f32) {
        use crate::decor::Art;
        for p in self.pops.iter_mut() {
            p.5 += dt;
        }
        self.pops.retain(|p| p.5 < p.6);
        if !ctx.store.settings.worlds || ctx.store.settings.fx <= 0.0 {
            return;
        }
        let Some(sec) = self.sections.get(self.world_idx).copied() else { return };
        let t = self.session.time;
        let song = &self.session.song;
        let b = song.bar_of(t.max(0.0));
        let (b0, b1) = (song.bars.get(b).copied().unwrap_or(0.0), song.bars.get(b + 1).copied().unwrap_or(song.bars.get(b).copied().unwrap_or(0.0) + 2.0));
        let bar = (((t - b0) / (b1 - b0).max(0.1)).clamp(0.0, 0.999)) as f32;
        let kick = self.fx.zoom.min(1.0);
        let k = ctx.store.settings.fx.min(1.2);
        let now = self.story_now(ctx, hit_y);
        if let Some(st) = self.story.as_mut() {
            st.draw_back(&mut ctx.cv, &now, &sec);
            if ctx.store.settings.kana && self.intro.is_none() {
                st.draw_name(&mut ctx.cv, &sec, hit_y);
            }
            return;
        }
        let pal = sec.colors.map(hex);
        let local = (t - sec.start.max(0.0)).max(0.0) as f32;
        let cv = &mut ctx.cv;
        let (cx, cy) = (w * 0.5, hit_y * 0.48);
        let big = w.min(hit_y * 1.6);
        // Centrepiece: a mandala that turns once a bar in loud parts, ripples in calm ones.
        let loud = sec.drop || sec.energy > 0.6;
        let (art, frame) = if loud { (Art::Mandala, (bar * 16.0) as usize) } else { (Art::Ripple, ((bar * 2.0).fract() * 16.0) as usize) };
        cv.sprite(art, frame, cx, cy, big * (0.95 + 0.08 * kick), sec.spin * local * 2.0, alpha(pal[0], 0.20 * k * self.wipe), true);
        // A rune draws itself in as each new world arrives.
        if local < 1.6 {
            cv.sprite(Art::Glyph, (local / 1.6 * 16.0) as usize, cx, cy, big * 0.55, 0.0, alpha(pal[3], 0.35 * k), true);
        }
        // Drifting shapes, two kinds per world.
        let kinds = match sec.scene % 3 {
            0 => (Art::Shard, Art::Sparkle),
            1 => (Art::Ring, Art::Orb),
            _ => (Art::HexRing, Art::Tile),
        };
        let time = ctx.time;
        for i in 0..12 {
            let fi = i as f32 + sec.palette as f32 * 13.0;
            let orbit = 0.3 + 0.65 * hash1(fi + 1.0);
            let ang = time * (0.05 + 0.12 * hash1(fi + 2.0)) * if i % 2 == 0 { 1.0 } else { -1.0 } + fi * 2.4;
            let (x, y) = (cx + ang.cos() * orbit * w * 0.5, cy + ang.sin() * orbit * hit_y * 0.5);
            let size = hit_y * (0.05 + 0.08 * hash1(fi + 3.0)) * (1.0 + 0.35 * kick);
            let art = if i % 2 == 0 { kinds.0 } else { kinds.1 };
            cv.sprite(art, 0, x, y, size, time * (0.3 + hash1(fi + 4.0)) * if i % 3 == 0 { -1.0 } else { 1.0 }, alpha(pal[i % 4], (0.28 + 0.3 * sec.energy) * k), true);
        }
        // What the music set off.
        for &(art, x, y, size, rot, age, life, col) in &self.pops {
            let f = age / life;
            let frame = (f * art.frames() as f32) as usize;
            let fade = if art.frames() == 1 { (1.0 - f) * (1.0 + 0.6 * (1.0 - f)) } else { 1.0 - f * f };
            let grow = if art.frames() == 1 { 0.6 + 0.6 * f } else { 1.0 };
            cv.sprite(art, frame, x, y, size * grow, rot + f * 1.2, alpha(col, 0.75 * fade * k), true);
        }
    }

    /// Moves through the song's worlds: a new one opens out of the centre at each section,
    /// the backdrop camera drifts, and drops swing the whole picture.
    fn update_world(&mut self, ctx: &mut Ctx, dt: f32) {
        if !ctx.store.settings.worlds || self.sections.is_empty() {
            return;
        }
        let t = self.session.time;
        let i = crate::worlds::at(&self.sections, t);
        let pal = |s: &crate::worlds::Section| s.colors;
        if i != self.world_idx {
            let old = self.sections[self.world_idx.min(self.sections.len() - 1)];
            self.world_prev = (old.scene, pal(&old));
            self.world_idx = i;
            self.wipe = 0.0;
            self.world_prev_energy = old.energy;
            let hit_y = ctx.fp.steady * ctx.cv.h;
            let now = self.story_now(ctx, hit_y);
            if let Some(st) = self.story.as_mut() {
                st.place_changed();
                if self.sections[i].drop && self.intro.is_none() && ctx.store.settings.beat_fx {
                    st.drop(&now, &self.sections[i]);
                    let col = hex(pal(&self.sections[i])[0]);
                    self.fx.quake(ctx.cv.w * 0.5, hit_y - 40.0, ctx.cv.w, col);
                }
            }
            if self.sections[i].drop && self.intro.is_none() {
                let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
                self.swing = 0.055 * dir;
                if self.drop_age > 1.0 {
                    self.drop_age = 0.0;
                    self.stamp = (self.stamp + 3) % STAMPS.len();
                }
            }
        }
        let sec = self.sections[i];
        self.wipe = (self.wipe + dt / if sec.drop { 0.45 } else { 0.9 }).min(1.0);
        self.swing *= (-dt * 2.2).exp();
        self.drop_age += dt;
        let local = (t - sec.start.max(0.0)).max(0.0) as f32;
        let fxk = ctx.store.settings.fx.min(1.2);
        let kick = self.fx.zoom.min(1.0);
        ctx.fp.world = Some(crate::gfx::World {
            scene: sec.scene,
            pal: pal(&sec),
            prev_scene: self.world_prev.0,
            prev_pal: self.world_prev.1,
            wipe: self.wipe,
            kick,
            angle: sec.spin * local + self.swing * 9.0 + 0.04 * kick * fxk * if i % 2 == 0 { 1.0 } else { -1.0 },
            zoom: (1.0 + sec.drift * local).clamp(0.8, 1.3) + 0.14 * kick * fxk,
            snap: self.fx.flicker.min(1.0) * fxk,
            drop_age: self.drop_age,
            story: [local, sec.energy, self.story.as_ref().map_or(0.0, |s| s.ping), self.world_prev_energy],
            hits: self.story.as_ref().map_or(crate::gfx::NO_HITS, |s| s.hits),
        });
        if ctx.store.settings.shake && ctx.store.settings.beat_fx {
            ctx.fp.roll = self.swing * fxk;
        }
    }

    /// The opening title card: cover art (or the song's name on its own), fading into the count-in.
    fn draw_intro(&self, ctx: &mut Ctx, t: f32, title: &str) {
        let (w, h) = (ctx.cv.w, ctx.cv.h);
        let fade_in = (t / 0.35).min(1.0);
        let fade_out = ((INTRO - t) / 0.45).clamp(0.0, 1.0);
        let a = fade_in.min(fade_out);
        ctx.cv.rect(Rect::new(0.0, HUD_H, w, h - HUD_H), 0.0, [0.0, 0.0, 0.03, 0.82 * a]);
        let side = (h - HUD_H - 170.0).min(w * 0.5).clamp(160.0, 420.0) * (0.94 + 0.06 * fade_in);
        let (cx, cy) = (w * 0.5, HUD_H + 30.0 + side * 0.5);
        let r = Rect::new(cx - side * 0.5, cy - side * 0.5, side, side);
        ctx.cv.halo(r, 18.0, 60.0, alpha(crate::theme::a(), 0.35 * a));
        if self.has_cover {
            ctx.cv.image(r, 18.0, [1.0, 1.0, 1.0, a]);
        } else {
            ctx.cv.grad(r, 18.0, alpha(crate::theme::a(), a), alpha(crate::theme::b(), a));
            ctx.cv.text("♪", cx, cy, ui::display(side * 0.4, alpha(WHITE, a), alpha(WHITE, a * 0.7)).center());
        }
        let name = crate::fit(&mut ctx.cv, title, 34.0, Font::Bold, w - 120.0);
        ctx.cv.text(&name, cx, r.y + side + 44.0, ui::display(34.0, alpha(WHITE, a), alpha(crate::theme::a(), a)).center());
        let hint = match self.session.mode {
            Mode::Watch => "WATCH",
            Mode::Practice => "PRACTICE",
            Mode::Play => "PLAY",
        };
        ctx.cv.text(&format!("{hint}   ·   Enter to skip"), cx, r.y + side + 76.0, TextStyle::new(12.0, Font::Bold, alpha(DIM, a)).center());
    }

    fn silence(&self, ctx: &Ctx) {
        ctx.audio.send(Cmd::AllOff);
    }

    fn restart(&mut self, ctx: &Ctx) {
        self.intro = None;
        self.session.restart();
        self.session.paused = false;
        self.results_age = None;
        self.recorded = false;
        self.fx.clear();
        if let Some(st) = self.story.as_mut() {
            st.clear();
        }
        self.silence(ctx);
    }

    fn handle(&mut self, ctx: &mut Ctx, events: Vec<GameEvent>, hit_y: f32) {
        let w = ctx.cv.w;
        for ev in events {
            match ev {
                GameEvent::Hit { idx, j } => {
                    let n = &self.session.song.notes[idx];
                    let (x, kw, _) = key_rect(n.pitch, w);
                    let (top, bottom) = hand_colors(n.hand);
                    let color = if j == Judgment::Perfect { mix(top, hex(ui::GOLD), 0.35) } else { mix(top, bottom, 0.4) };
                    self.fx.hit(x + kw * 0.5, kw, hit_y, color, j, self.session.combo);
                    self.frame_hits.push((x + kw * 0.5, color));
                    self.shocks.push((x + kw * 0.5, kw, 0.0, color, j == Judgment::Perfect));
                    let (p, hand, vel) = (n.pitch, n.hand, n.vel);
                    self.story_note(ctx, p, hand, vel, hit_y);
                    self.timing = if j != Judgment::Perfect && self.session.mode == Mode::Play { Some((self.session.last_offset as f32, 0.0)) } else { None };
                }
                GameEvent::Miss { idx } => {
                    let n = &self.session.song.notes[idx];
                    let (x, kw, _) = key_rect(n.pitch, w);
                    self.fx.miss(x + kw * 0.5, hit_y);
                }
                GameEvent::Wrong { pitch } => {
                    if (PITCH_MIN..=PITCH_MAX).contains(&pitch) {
                        let (x, kw, _) = key_rect(pitch, w);
                        if self.session.mode == Mode::Practice {
                            self.fx.wrong(x + kw * 0.5, kw);
                            self.wrong_flash[pitch as usize] = 1.0;
                            self.fx.glitch = 0.6;
                        } else {
                            self.fx.tap(x + kw * 0.5, kw, hex(0x8a7cff));
                        }
                    }
                }
                GameEvent::AutoOn { pitch, vel } => {
                    ctx.audio.send(Cmd::On(pitch, vel));
                    let now = self.session.time;
                    let notes = &self.session.song.notes;
                    let end = notes.partition_point(|n| n.start <= now + 0.001);
                    let hand = notes[..end].iter().rev().take(24).find(|n| n.pitch == pitch).map_or(if pitch < 60 { Hand::Left } else { Hand::Right }, |n| n.hand);
                    self.story_note(ctx, pitch, hand, vel, hit_y);
                    if self.session.mode == Mode::Watch {
                        let (x, kw, _) = key_rect(pitch, w);
                        let col = if pitch >= 60 { crate::theme::b() } else { crate::theme::a() };
                        self.shocks.push((x + kw * 0.5, kw, 0.0, col, false));
                    }
                }
                GameEvent::AutoOff { pitch } => ctx.audio.send(Cmd::Off(pitch)),
                GameEvent::LoopRestart => {
                    self.silence(ctx);
                }
                GameEvent::Finished => {
                    self.silence(ctx);
                    self.results_age = Some(0.0);
                    if !self.recorded && self.session.mode != Mode::Watch {
                        let scored = self.session.mode == Mode::Play && self.session.loop_region.is_none();
                        ctx.store.record_result(self.song_idx, scored, self.session.score, self.session.accuracy(), &self.session.bar_misses);
                        self.recorded = true;
                    }
                    if self.session.mode != Mode::Watch {
                        self.fx.celebrate(w * 0.5, ctx.cv.h * 0.4, rank_color(self.session.rank()));
                    }
                }
            }
        }
    }

    pub fn frame(&mut self, ctx: &mut Ctx) -> Nav {
        let (w, h) = (ctx.cv.w, ctx.cv.h);
        let dt = ctx.dt;
        // The keyboard sits at the very bottom so the whole height is reading room.
        let kh = (h * 0.2).clamp(120.0, 200.0);
        let hit_y = h - kh;
        let top_y = HUD_H + 16.0;
        let pps = 250.0 * ctx.store.settings.note_speed;
        let mut nav = Nav::None;

        // ---- Input ----
        let latency = ctx.store.settings.latency_ms as f64 / 1000.0;
        let player: Vec<(MidiEvent, f64)> = ctx.events.clone();
        self.frame_hits.clear();
        for (ev, age) in player {
            if let MidiEvent::On(p, _) = ev {
                self.key_energy[(p & 127) as usize] = 1.0;
                if self.results_age.is_none() && !self.session.paused {
                    let evs = self.session.note_on_aged(p, (age + latency).max(0.0));
                    self.handle(ctx, evs, hit_y);
                }
            }
        }
        // Esc and Space both open and close the menu; nothing leaves the song by accident.
        let paused = self.session.paused && self.results_age.is_none();
        if ctx.inp.key(KeyCode::Escape) && self.results_age.is_some() {
            self.silence(ctx);
            return Nav::Library;
        }
        if paused && ctx.inp.key(KeyCode::Backspace) {
            self.silence(ctx);
            return Nav::Library;
        }
        if self.results_age.is_none() && (ctx.inp.key(KeyCode::Escape) || ctx.inp.key(KeyCode::Space) || (paused && (ctx.inp.key(KeyCode::Enter) || ctx.inp.key(KeyCode::NumpadEnter)))) {
            self.session.paused = !self.session.paused;
            self.silence(ctx);
        }
        if self.results_age.is_some() && (ctx.inp.key(KeyCode::Enter) || ctx.inp.key(KeyCode::NumpadEnter)) {
            self.restart(ctx);
        }
        if ctx.inp.key(KeyCode::KeyR) {
            self.restart(ctx);
        }
        if ctx.inp.key(KeyCode::ArrowUp) {
            self.session.set_speed(((self.session.speed + 0.05) * 20.0).round() / 20.0);
        }
        if ctx.inp.key(KeyCode::ArrowDown) {
            self.session.set_speed(((self.session.speed - 0.05) * 20.0).round() / 20.0);
        }
        let bar_now = self.session.song.bar_of(self.session.time.max(0.0));
        if ctx.inp.key(KeyCode::ArrowLeft) || ctx.inp.key(KeyCode::ArrowRight) {
            let target = if ctx.inp.key(KeyCode::ArrowLeft) { bar_now.saturating_sub(1) } else { (bar_now + 1).min(self.session.song.bars.len() - 1) };
            self.session.seek(self.session.song.bars[target] - 0.6);
            self.results_age = None;
            self.silence(ctx);
        }
        let mut set_a = ctx.inp.key(KeyCode::BracketLeft);
        let mut set_b = ctx.inp.key(KeyCode::BracketRight);
        let mut clear_loop = ctx.inp.key(KeyCode::Backslash);

        // ---- Simulation ----
        if let Some(t) = self.intro.as_mut() {
            *t += dt;
            let skip = ctx.inp.key(KeyCode::Enter) || ctx.inp.key(KeyCode::NumpadEnter) || (ctx.inp.pressed && ctx.inp.mouse.1 > HUD_H);
            if *t >= INTRO || skip || self.session.paused {
                self.intro = None;
            }
        }
        let evs = if self.intro.is_some() { Vec::new() } else { self.session.update(dt as f64) };
        self.handle(ctx, evs, hit_y);
        self.sync_backing(ctx);
        // Chords arc lightning between their keys.
        self.frame_hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in self.frame_hits.clone().windows(2) {
            self.fx.bolt((pair[0].0, hit_y - 4.0), (pair[1].0, hit_y - 4.0), mix(pair[0].1, pair[1].1, 0.5));
        }
        self.fx.update(dt);
        for sh in self.shocks.iter_mut() {
            sh.2 += dt;
        }
        self.shocks.retain(|sh| sh.2 < 0.5);
        for e in self.key_energy.iter_mut() {
            *e *= (-dt * 4.5).exp();
        }
        ctx.fp.horizon = 0.0;
        ctx.fp.progress = self.session.progress();
        self.fx.intensity = ctx.store.settings.fx;
        self.fx.opts = crate::fx::FxOpts::from_settings(&ctx.store.settings);
        if self.story.as_ref().map_or(false, |s| s.own_hits) && self.fx.opts.hit_style < 2 {
            // Bubbles and ice take the place of the sparks.
            self.fx.opts.hit_style = 2;
        }
        for f in self.wrong_flash.iter_mut() {
            *f *= (-dt * 7.0).exp();
        }
        if let Some(age) = self.results_age.as_mut() {
            *age += dt;
        }
        if let Some((_, age)) = self.timing.as_mut() {
            *age += dt;
        }
        ctx.fp.energy = 0.2 + 0.8 * (self.session.combo as f32 / 60.0).min(1.0);
        if let (Some(b), Some(off), true) = (self.beats.as_ref(), self.backing, ctx.store.settings.beat_fx && ctx.store.settings.backing) {
            ctx.fp.energy = ctx.fp.energy.max(0.15 + 0.85 * b.energy_at(off + self.session.time));
        }
        ctx.fp.pulse = self.fx.pulse;
        let fxk = ctx.store.settings.fx.min(1.2);
        ctx.fp.flicker = self.fx.flicker * fxk;
        ctx.fp.zoom = self.fx.zoom * fxk;
        ctx.fp.tear = if ctx.store.settings.glitch { self.fx.tear * fxk } else { 0.0 };
        ctx.fp.steady = hit_y / h;
        self.update_world(ctx, dt);
        self.update_story(ctx, dt);

        // ---- World: decoration art behind everything ----
        ctx.cv.layer = Layer::World;
        ctx.cv.shake = self.fx.shake_offset();
        self.draw_decor(ctx, w, hit_y, dt);

        let story_now = self.story_now(ctx, hit_y);
        let s = &self.session;
        let song = s.song.clone();
        let time = s.time;

        // ---- World: highway ----
        ctx.cv.layer = Layer::World;
        ctx.cv.shake = self.fx.shake_offset();
        if ctx.store.settings.kana && ctx.store.settings.beat_fx && self.drop_age < 1.4 {
            // A drop slams a word across the backdrop, behind the notes.
            let a = self.drop_age;
            let k = 1.0 + 1.8 * (-a * 13.0).exp();
            let fade = if a < 1.0 { 1.0 } else { (1.4 - a) / 0.4 } * 0.34;
            let size = (h * 0.24 * k).min(w * 0.5);
            let own = self.story.as_ref().zip(self.sections.get(self.world_idx)).and_then(|(st, sec)| st.places.get(sec.palette)).map(|p| p.stamp.as_str());
            let word = own.filter(|s| !s.is_empty()).unwrap_or(STAMPS[self.stamp]);
            let y = h * 0.40 - size * 0.5;
            let split = 4.0 + 26.0 * (-a * 6.0).exp();
            ctx.cv.text(word, w * 0.5 - split, y, TextStyle::new(size, Font::Display, alpha(hex(0xff2a6a), fade * 0.7)).slant(-0.12).center());
            ctx.cv.text(word, w * 0.5 + split, y, TextStyle::new(size, Font::Display, alpha(hex(0x2ae0ff), fade * 0.7)).slant(-0.12).center());
            ctx.cv.text(word, w * 0.5, y, TextStyle::new(size, Font::Display, alpha(WHITE, fade)).grad(alpha(crate::theme::a(), fade)).slant(-0.12).center());
        }
        let cv = &mut ctx.cv;
        cv.grad(Rect::new(-20.0, 0.0, w + 40.0, hit_y), 0.0, [0.0, 0.0, 0.02, 0.06], [0.0, 0.0, 0.03, 0.40]);
        // The highway: by default an angled 3D track that narrows toward a vanishing point.
        let persp = !ctx.store.settings.flat_highway;
        // Tilt 0 is a gentle slope; 1 leans the highway far back, so lanes rush together into
        // the distance and the notes come at the keys from a steep 3D angle.
        let tilt = ctx.store.settings.highway_tilt.clamp(0.0, 1.0);
        let (vx, vy) = (w * 0.5, top_y - (hit_y - top_y) * (0.9 - 0.7 * tilt));
        let kd = (0.37 + 0.45 * tilt) / ctx.store.settings.note_speed;
        let sc = |t: f64| if persp { 1.0 / (1.0 + kd * ((t - time) as f32).max(0.0)) } else { 1.0 };
        let y_of = |t: f64| if persp { vy + (hit_y - vy) * sc(t) } else { hit_y - ((t - time) as f32) * pps };
        let x_of = |x: f32, t: f64| vx + (x - vx) * sc(t);
        let sc_top = ((top_y - vy) / (hit_y - vy)).max(0.05);
        let horizon = if persp { time + ((1.0 / sc_top - 1.0) * 1.08 / kd) as f64 } else { time + ((hit_y - top_y + 60.0) / pps) as f64 };
        let y_far = y_of(horizon);
        // The pulse of the music: 1 on each beat, falling away until the next.
        let bar_a = song.bars[bar_now.min(song.bars.len() - 1)];
        let bar_len = (song.bars.get(bar_now + 1).copied().unwrap_or(bar_a + 2.0) - bar_a).max(0.2);
        let beat_pos = (((time - bar_a) / bar_len) * 4.0).max(0.0) as f32;
        let beat_p = if time >= 0.0 && !s.paused { (1.0 - beat_pos.fract()).powi(3) } else { 0.0 };
        let down_p = if beat_pos < 1.0 { beat_p } else { 0.0 };
        let (ta, tb) = (crate::theme::a(), crate::theme::b());
        let fxk = ctx.store.settings.fx.min(1.5);
        // The deck takes the deep tone of each hand's colour: warm for the left, cool for the right.
        let (fa, fb) = (hand_colors(Hand::Left).1, hand_colors(Hand::Right).1);
        if persp {
            // Where the track meets the sky: a band of light the notes fly out of.
            let (hx0, hx1) = (x_of(0.0, horizon), x_of(w, horizon));
            cv.halo(Rect::new(hx0, y_far - 3.0, hx1 - hx0, 6.0), 3.0, 70.0 + 50.0 * beat_p, alpha(mix(ta, tb, 0.5), (0.13 + 0.10 * beat_p + 0.12 * self.fx.pulse) * fxk.max(0.4)));
            cv.halo(Rect::new(hx0, y_far - 1.5, hx1 - hx0, 3.0), 1.5, 14.0, alpha(glow(mix(WHITE, tb, 0.4), 1.6), 0.35 + 0.35 * down_p));
            let hot = alpha(glow(WHITE, 2.2), 0.55 + 0.4 * beat_p);
            cv.add(Rect::new(hx0, y_far - 1.0, hx1 - hx0, 2.0), hot, hot);
            // The floor itself: a dark glass deck that carries the music. Bars alternate tint,
            // every beat is a band of light sliding toward the keys, and the whole deck
            // breathes on the downbeat.
            let step = 3.0;
            let mut y = y_far;
            let mut bi = bar_now.min(song.bars.len() - 1);
            let mut rows: Vec<(f32, f64)> = Vec::new();
            while y < hit_y {
                let sy = ((y - vy) / (hit_y - vy)).max(0.05);
                rows.push((y, time + ((1.0 / sy - 1.0) / kd) as f64));
                y += step;
            }
            // Nearest rows first, so the bar index only ever moves forward.
            for &(y, t) in rows.iter().rev() {
                while bi + 1 < song.bars.len() && song.bars[bi + 1] <= t {
                    bi += 1;
                }
                let b0 = song.bars[bi];
                let bl = (song.bars.get(bi + 1).copied().unwrap_or(b0 + bar_len) - b0).max(0.2);
                let pos = (((t - b0) / bl) * 4.0) as f32;
                let sy = (y - vy) / (hit_y - vy);
                let (x0, x1) = (vx + (0.0 - vx) * sy, vx + (w - vx) * sy);
                let depth = ((sy - 0.455) / 0.545).clamp(0.0, 1.0);
                let tint = mix(fa, fb, (bi % 2) as f32);
                cv.rect(Rect::new(x0, y, x1 - x0, step + 0.5), 0.0, [0.015, 0.02, 0.07, 0.30 + 0.25 * depth]);
                if t < 0.0 || pos < 0.0 {
                    continue;
                }
                let d = (pos - pos.round()).abs();
                let on_bar = pos.round() as i32 % 4 == 0;
                let band = (1.0 - d / if on_bar { 0.16 } else { 0.07 }).max(0.0).powi(2);
                let wash = 0.045 + 0.05 * down_p + 0.03 * self.fx.pulse;
                let a = (wash + band * if on_bar { 0.50 } else { 0.16 }) * (0.35 + 0.65 * depth) * fxk.clamp(0.4, 1.2);
                let c = alpha(glow(mix(tint, WHITE, band * 0.3), 1.0 + band), a);
                cv.add(Rect::new(x0, y, x1 - x0, step + 0.5), c, c);
            }
            // Rays fanning out across the floor from the far end.
            for k in 0..9 {
                let fx = (k as f32 + 0.5) / 9.0;
                let sway = 0.5 + 0.5 * (ctx.time * 0.7 + k as f32 * 1.9).sin();
                let c = alpha(mix(fa, fb, fx), (0.06 + 0.09 * sway + 0.08 * down_p) * fxk.max(0.3));
                cv.line((x_of(w * fx, horizon), y_far), (w * fx, hit_y), 26.0, alpha(c, 0.0), c);
            }
            // Lanes: every white-key edge, with the C and F edges drawn as glowing guide rails.
            for i in 0..=52 {
                let x = w * i as f32 / 52.0;
                let (is_c, is_f) = (i % 7 == 2, i % 7 == 5);
                if is_c {
                    let c = alpha(glow(mix(WHITE, ta, 0.6), 1.3), 0.30 + 0.25 * beat_p);
                    cv.line((x, hit_y), (x_of(x, horizon), y_far), 5.0, alpha(ta, 0.10 + 0.08 * beat_p), alpha(ta, 0.0));
                    cv.line((x, hit_y), (x_of(x, horizon), y_far), 1.4, c, alpha(c, 0.0));
                } else {
                    let c = alpha(WHITE, if is_f { 0.12 } else { 0.035 });
                    cv.line((x, hit_y), (x_of(x, horizon), y_far), 1.0, c, alpha(c, 0.0));
                }
            }
            let beat = 0.5 + 0.5 * (ctx.time * 3.0).sin();
            for (x, col) in [(0.0, ta), (w, tb)] {
                let far = (x_of(x, horizon), y_far);
                cv.line((x, hit_y), far, 9.0, alpha(glow(col, 1.0), 0.22 + 0.15 * self.fx.pulse + 0.2 * beat_p), alpha(col, 0.0));
                cv.line((x, hit_y), far, 2.0, alpha(glow(mix(WHITE, col, 0.5), 1.8 + beat * 0.5), 0.9), alpha(col, 0.0));
                // Lights racing down the rails toward the player.
                for k in 0..5 {
                    let ph = ((ctx.time * 0.45 + k as f32 * 0.2).fract()) as f64;
                    let tt = time + (horizon - time) * (1.0 - ph) * (1.0 - ph);
                    cv.spark(x_of(x, tt), y_of(tt), 5.0 + 16.0 * sc(tt), 1.0, 0.0, alpha(glow(WHITE, 2.4), 0.8 * sc(tt)), alpha(col, 0.0));
                }
            }
            // Gates: every bar is an arch of light you fly through, so speed and place in the
            // music are felt, not just read. Each beat is a row of lights on the guide rails.
            let gate_h = (hit_y - top_y) * 0.62;
            let last_bar = song.bars.last().copied().unwrap_or(0.0);
            for (i, b) in song.bars.iter().enumerate() {
                let next = song.bars.get(i + 1).copied().unwrap_or(*b + bar_len);
                for q in 0..4 {
                    let bt = *b + (next - *b) * q as f64 / 4.0;
                    if bt <= time || bt > horizon || bt > last_bar + 0.01 {
                        continue;
                    }
                    let k = sc(bt);
                    let fade = ((k - 0.455) / 0.08).clamp(0.0, 1.0);
                    for oct in 0..8 {
                        let x = w * (2 + oct * 7) as f32 / 52.0;
                        let big = q == 0;
                        cv.spark(x_of(x, bt), y_of(bt), (if big { 9.0 } else { 5.0 }) * k, 1.0, 0.0, alpha(glow(mix(WHITE, ta, 0.4), 2.0), (if big { 0.85 } else { 0.45 }) * fade), alpha(ta, 0.0));
                    }
                }
                // The gate keeps growing for a moment after it passes the keys, then is gone.
                let dt = (*b - time) as f32;
                if dt < -0.22 || *b > horizon {
                    continue;
                }
                let g = 1.0 / (1.0 + kd * dt).max(0.2);
                let fade = ((g - 0.455) / 0.1).clamp(0.0, 1.0) * (1.0 - ((g - 1.0) / 0.09).clamp(0.0, 1.0));
                let (gx0, gx1, gy) = (vx + (0.0 - vx) * g, vx + (w - vx) * g, vy + (hit_y - vy) * g);
                let top = gy - gate_h * g;
                let col = mix(fa, fb, (i % 2) as f32);
                let a = (0.22 + 0.45 * g.min(1.0).powi(2)) * fade * fxk.max(0.35);
                for gx in [gx0, gx1] {
                    cv.line((gx, gy), (gx, top), 14.0 * g, alpha(col, a * 0.8), alpha(col, 0.0));
                    cv.line((gx, gy), (gx, top), 1.6, alpha(glow(mix(WHITE, col, 0.4), 1.8), a * 2.0), alpha(glow(col, 1.4), a));
                    cv.spark(gx, top, 10.0 * g, 1.0, 0.0, alpha(glow(WHITE, 2.2), a * 2.2), alpha(col, 0.0));
                }
                cv.line((gx0, top), (gx1, top), 14.0 * g, alpha(col, a * 0.5), alpha(col, 0.0));
                cv.line((gx0, top), (gx1, top), 1.4, alpha(glow(mix(WHITE, col, 0.4), 1.8), a * 1.6), alpha(glow(mix(WHITE, col, 0.4), 1.8), a * 1.6));
                if g < 1.0 {
                    cv.text(&format!("{}", i + 1), gx0 + 8.0 * g + 4.0, top + 12.0 * g + 4.0, TextStyle::new((11.0 + 9.0 * g).round(), Font::Bold, alpha(mix(WHITE, col, 0.3), (0.35 + 0.5 * g) * fade)));
                }
            }
        } else {
            for p in (PITCH_MIN..=PITCH_MAX).filter(|p| p % 12 == 0 || p % 12 == 5) {
                let (x, _, _) = key_rect(p, w);
                cv.rect(Rect::new(x - 0.5, top_y - 40.0, 1.0, hit_y - top_y + 40.0), 0.0, alpha(WHITE, if p % 12 == 0 { 0.10 } else { 0.045 }));
            }
            // Lane stripes continue the black keys up the highway, so a note's column reads at a glance.
            for p in (PITCH_MIN..=PITCH_MAX).filter(|p| is_black(*p)) {
                let (x, kw, _) = key_rect(p, w);
                cv.rect(Rect::new(x, top_y - 40.0, kw, hit_y - top_y + 40.0), 0.0, [0.0, 0.0, 0.04, 0.20]);
            }
        }
        for (i, b) in song.bars.iter().enumerate() {
            // Beat lines: four to a bar, fainter than the bar line.
            let next = song.bars.get(i + 1).copied().unwrap_or(*b + 2.0);
            for q in 1..4 {
                let bt = *b + (next - *b) * q as f64 / 4.0;
                if bt >= time && bt <= horizon {
                    let (x0, x1) = (x_of(0.0, bt), x_of(w, bt));
                    cv.rect(Rect::new(x0, y_of(bt) - 0.5, x1 - x0, 1.0), 0.0, alpha(WHITE, 0.05 * sc(bt).max(0.4)));
                }
            }
            if *b >= time && *b <= horizon {
                let y = y_of(*b);
                let (x0, x1) = (x_of(0.0, *b), x_of(w, *b));
                cv.rect(Rect::new(x0, y - 0.75, x1 - x0, 1.5), 0.0, alpha(WHITE, 0.16 * sc(*b).max(0.45)));
                if !persp {
                    cv.text(&format!("{}", i + 1), x0 + 10.0, y - 10.0, TextStyle::new(11.0, Font::Bold, alpha(WHITE, 0.4)));
                }
            }
        }
        if let Some((a, b)) = s.loop_region {
            for (t, lab) in [(a, "LOOP START"), (b, "LOOP END")] {
                if t >= time && t <= horizon {
                    let y = y_of(t);
                    let (x0, x1) = (x_of(0.0, t), x_of(w, t));
                    cv.add(Rect::new(x0, y - 1.5, x1 - x0, 3.0), alpha(glow(crate::theme::b(), 1.6), 0.8), alpha(glow(crate::theme::b(), 1.6), 0.8));
                    cv.text(lab, x1 - 12.0, y - 12.0, TextStyle::new(11.0, Font::Bold, alpha(crate::theme::b(), 0.9)).right());
                }
            }
        }
        if let Some(st) = self.story.as_mut() {
            st.draw_floor(cv, &story_now, &self.sections[self.world_idx]);
        }
        self.fx.draw_combo(cv, w * 0.5, top_y + (hit_y - top_y) * 0.36, s.combo);
        let heat = if self.fx.opts.fever { ((s.combo as f32 - 20.0) / 40.0).clamp(0.0, 1.0) } else { 0.0 };
        self.fx.draw_fever(cv, heat);

        // ---- World: notes ----
        let mut lit: [Option<C>; 128] = [None; 128];
        let mut owed = [false; 128];
        // How close the next note for each key is (0..1) and its colour: keys light up ahead of time.
        let mut approach = [0.0f32; 128];
        let mut appr_col = [WHITE; 128];
        let mut appr_finger = [0u8; 128];
        let fingers_on = ctx.store.settings.fingers;
        let ornate = cv.ornate;
        let first = song.notes.partition_point(|n| n.start < time - 30.0);
        let ww = w / 52.0;
        let names = ctx.store.settings.note_names;
        let mut embers: Vec<(f32, f32, C)> = Vec::new();
        // The head of the previous note, to tie the notes of a chord together.
        let mut chord_prev: Option<(f64, Hand, f32, f32)> = None;
        for (i, n) in song.notes.iter().enumerate().skip(first) {
            if n.start > horizon {
                break;
            }
            let end = n.start + n.dur;
            if end < time {
                continue;
            }
            let state = s.states[i];
            if state == NoteState::Skipped {
                continue;
            }
            let (kx, kw, black) = key_rect(n.pitch, w);
            let (x, nw) = if black { (kx, kw) } else { (kx + ww * 0.13, ww * 0.74) };
            let y_bot = y_of(n.start).min(hit_y);
            let y_top = y_of(end.min(horizon)).max(top_y - 60.0);
            if y_bot - y_top < 1.0 {
                continue;
            }
            // Depth: scale at the near and far ends of the note.
            let (sb, st) = (sc(n.start), sc(end.min(horizon)));
            let (xb, xt) = (x_of(x + nw * 0.5, n.start.max(time)), x_of(x + nw * 0.5, end.min(horizon)));
            let nw = nw * (sb + st) * 0.5;
            let x = (xb + xt) * 0.5 - nw * 0.5;
            let (mut top, mut bottom) = hand_colors(n.hand);
            if black {
                top = glow(top, 0.8);
                bottom = glow(bottom, 0.8);
            }
            let sounding = time >= n.start && time < end;
            let mut energy = 0.0;
            let mut opacity = 1.0;
            match state {
                NoteState::Hit(_) => {
                    let held = ctx.held[n.pitch as usize];
                    energy = if sounding && held { 1.0 } else { 0.25 };
                    if sounding && held {
                        lit[n.pitch as usize] = Some(mix(top, bottom, 0.35));
                        embers.push((kx + kw * 0.5, kw, top));
                    }
                }
                NoteState::AutoOn => {
                    energy = 0.75;
                    lit[n.pitch as usize] = Some(mix(top, bottom, 0.35));
                    if s.mode == Mode::Watch {
                        embers.push((kx + kw * 0.5, kw, top));
                    }
                }
                NoteState::Missed => {
                    top = hex(0x5c5674);
                    bottom = hex(0x3a3550);
                    opacity = 0.6;
                }
                NoteState::Pending => {
                    if n.start - time < 0.02 {
                        owed[n.pitch as usize] = true;
                    }
                }
                _ => {}
            }
            // Notes the app plays for you sit back so your own part stands out.
            if matches!(state, NoteState::Auto | NoteState::AutoOn | NoteState::AutoDone) && s.mode != Mode::Watch {
                opacity *= 0.42;
            }
            if persp {
                opacity *= ((sb - 0.455) / 0.06).clamp(0.0, 1.0);
            }
            let r = Rect::new(x, y_top, nw, y_bot - y_top);
            let radius = (nw * 0.32).min(7.0);
            let shear = (xt - xb) / r.h.max(1.0);
            let alive = !matches!(state, NoteState::Missed | NoteState::AutoDone);
            let seed = i as f32 * 12.9898;
            let tnow = ctx.time;
            // Restless glow: two flickers beating against each other, stronger near the keys.
            let flick = 0.72 + 0.28 * (tnow * 23.0 + seed).sin() * (tnow * 37.0 + seed * 1.7).sin() + 0.12 * (tnow * 61.0 + seed).sin();
            let near = (1.0 - ((n.start - time) as f32 / 1.6)).clamp(0.0, 1.0);
            if alive && !ornate {
                let aura = mix(top, bottom, 0.55);
                cv.halo_sheared(r, radius, 26.0 * sb, alpha(aura, (0.20 + 0.25 * near + 0.4 * energy) * flick * opacity * fxk.max(0.3)), shear);
                cv.halo_sheared(r, radius, 8.0 * sb, alpha(glow(aura, 1.6), (0.45 + 0.35 * near + 0.5 * energy) * flick * opacity), shear);
            } else if shear.abs() < 0.12 {
                cv.halo(r, radius, 13.0, alpha(mix(top, bottom, 0.5), (0.16 + 0.4 * energy) * opacity));
            }
            if ornate {
                cv.note_sheared(r, radius, alpha(top, opacity), alpha(bottom, opacity), energy, shear);
            } else {
                // Solid body in the hand's colour with a white-hot core line.
                cv.note_sheared(r, radius, alpha(mix(top, bottom, 0.25), opacity), alpha(bottom, opacity), energy * 0.6, shear);
                let core = Rect::new(r.cx() - nw * 0.11, r.y + radius, nw * 0.22, (r.h - radius * 2.0).max(0.0));
                cv.halo_sheared(core, nw * 0.1, 2.0, alpha(WHITE, (0.55 + 0.35 * flick) * opacity), shear);
                // Sparks shed off the edges and trail behind the note.
                if alive && fxk > 0.05 {
                    let count = (((r.h / 26.0).ceil() as usize).clamp(2, 7) as f32 * fxk).ceil() as usize;
                    for k in 0..count {
                        let h1 = ((seed + k as f32 * 78.233).sin() * 43758.547).fract().abs();
                        let h2 = ((seed * 1.31 + k as f32 * 39.425).sin() * 24634.633).fract().abs();
                        let life = (tnow * (1.1 + h1 * 1.6) + h2 * 7.0).fract();
                        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                        let along = h2;
                        let py = r.y + r.h * along - life * 34.0 * sb;
                        let lean = (0.5 - along) * r.h * shear;
                        let px = r.cx() + lean + side * (nw * 0.5 + 2.0 + life * (10.0 + 22.0 * h1) * sb);
                        let a = (1.0 - life).powi(2) * (0.55 + 0.45 * near) * opacity;
                        let rad = (2.2 + 4.5 * h1) * sb.max(0.5) * (1.0 - 0.5 * life);
                        cv.spark(px, py, rad, 1.0 + 1.5 * h2, h1 * 6.28 + tnow * 3.0, alpha(glow(mix(WHITE, top, 0.35), 2.4), a), alpha(bottom, 0.0));
                    }
                }
            }
            // A held note pours into its key: bright bands run down its length.
            if alive && energy >= 0.7 && r.h > 18.0 {
                for j in 0..3 {
                    let ph = (tnow * 1.7 + j as f32 / 3.0 + seed).fract();
                    let lean = (0.5 - ph) * r.h * shear;
                    let band = Rect::new(r.cx() + lean - nw * 0.5, r.y + r.h * ph - 5.0, nw, 10.0);
                    let c = alpha(glow(WHITE, 2.0), 0.55 * (std::f32::consts::PI * ph).sin() * opacity);
                    cv.add(band, alpha(c, 0.0), c);
                }
            }
            // Arrival: a note bursts out of the light at the far end.
            if persp && alive {
                let born = (horizon - n.start) as f32;
                if (0.0..0.4).contains(&born) {
                    let k = 1.0 - born / 0.4;
                    cv.spark(x_of(kx + kw * 0.5, n.start), y_of(n.start), 5.0 + 16.0 * k, 2.5, 0.0, alpha(glow(mix(WHITE, top, 0.3), 2.4), 0.9 * k), alpha(top, 0.0));
                }
            }
            // Comet head: the leading edge flares as it closes on the keys.
            let lead = (n.start - time) as f32;
            if state == NoteState::Pending && lead > 0.0 && lead < 0.9 {
                let k = 1.0 - lead / 0.9;
                cv.spark(xb, y_bot - 2.0, nw * (0.9 + 0.9 * k), 1.0, 0.0, alpha(glow(WHITE, 2.2), 0.75 * k), alpha(bottom, 0.0));
            }
            // The notes of a chord are tied head to head, so a chord reads as one shape.
            if alive && lead > 0.0 && matches!(state, NoteState::Pending | NoteState::Auto) {
                if let Some((pt, ph, px, py)) = chord_prev {
                    if (pt - n.start).abs() < 0.02 && ph == n.hand && (px - xb).abs() < w * 0.2 {
                        let c = alpha(glow(mix(WHITE, top, 0.45), 1.6), (0.35 + 0.35 * near) * opacity);
                        cv.line((px, py - 3.0), (xb, y_bot - 3.0), 6.0 * sb, alpha(top, 0.22 * opacity), alpha(top, 0.0));
                        cv.line((px, py - 3.0), (xb, y_bot - 3.0), 1.6, c, c);
                    }
                }
                chord_prev = Some((n.start, n.hand, xb, y_bot));
            }
            // Closing brackets on the hit line show the exact moment to strike.
            if state == NoteState::Pending && lead > 0.0 && lead < 0.55 {
                let k = lead / 0.55;
                let gap = kw * 0.5 + 2.0 + k * kw * 2.4;
                let c = alpha(glow(mix(WHITE, top, 0.35), 1.8), (1.0 - k).powf(0.7));
                for side in [-1.0f32, 1.0] {
                    let bx = kx + kw * 0.5 + side * gap;
                    cv.rect(Rect::new(bx - 1.5, hit_y - 20.0, 3.0, 20.0), 1.5, c);
                    cv.rect(Rect::new(bx - if side < 0.0 { 1.5 } else { 6.5 }, hit_y - 20.0, 8.0, 3.0), 1.5, c);
                }
            }
            if sounding && lit[n.pitch as usize].is_some() {
                self.key_energy[n.pitch as usize] = self.key_energy[n.pitch as usize].max(0.85);
            }
            if matches!(state, NoteState::Pending | NoteState::Auto) && lead > 0.0 && lead < 1.3 {
                let k = 1.0 - lead / 1.3;
                if k > approach[n.pitch as usize] {
                    approach[n.pitch as usize] = k;
                    appr_col[n.pitch as usize] = mix(top, bottom, 0.4);
                    appr_finger[n.pitch as usize] = n.finger;
                }
                // Runway: the lane between the note and its key lights up as it closes in.
                cv.line((kx + kw * 0.5, hit_y), (xb, y_bot), nw * 1.5, alpha(top, (0.10 + 0.30 * k * k) * opacity), alpha(top, 0.0));
                cv.line((xb, y_bot), (kx + kw * 0.5, hit_y), 1.5, alpha(glow(mix(WHITE, top, 0.5), 1.4), 0.55 * k * opacity), alpha(top, 0.0));
            }
            // Finger badge rides the head of the note; the name sits above it.
            let mut head = y_bot;
            if fingers_on && n.finger > 0 && y_bot > top_y + 6.0 && state != NoteState::Missed && sb > 0.42 {
                let rad = (ww * 0.37 * sb).clamp(5.5, 10.0);
                let cy = y_bot - rad - 2.0;
                cv.circle(xb, cy, rad + 1.5, [0.02, 0.02, 0.08, 0.9 * opacity]);
                cv.circle(xb, cy, rad, alpha(mix(WHITE, top, 0.45), 0.98 * opacity));
                cv.text(&n.finger.to_string(), xb, cy, TextStyle::new(rad * 1.5, Font::Bold, [0.03, 0.03, 0.12, opacity]).center());
                head = cy - rad;
            }
            if names && y_bot > top_y + 16.0 && sb > 0.5 && state != NoteState::Missed {
                // A dark tag beside the note head, so the letter reads on any note style.
                let size = (ww * 0.5 * sb).clamp(9.5, 14.0);
                let label = note_name(n.pitch);
                let tw = size * if label.len() > 1 { 1.55 } else { 1.15 };
                let cy = if head < y_bot { (head + y_bot) * 0.5 } else { y_bot - size * 0.8 };
                let tag = Rect::new(xb + nw * 0.5 + 5.0, cy - size * 0.72, tw, size * 1.44);
                cv.rect(tag, size * 0.4, [0.02, 0.02, 0.08, 0.78 * opacity]);
                cv.text(label, tag.cx(), tag.cy(), TextStyle::new(size, Font::Bold, alpha(mix(WHITE, top, 0.25), opacity)).center());
            }
            let _ = (head, ornate);
        }
        if !s.paused && self.results_age.is_none() {
            for (x, kw, c) in embers {
                self.fx.ember(x, kw, hit_y, c);
                // White-hot flare where a sounding note meets its key.
                let flick = 0.85 + 0.15 * (ctx.time * 31.0 + x).sin();
                cv.spark(x, hit_y, kw * 3.2, 1.0, 0.0, alpha(glow(mix(WHITE, c, 0.25), 3.0), 0.9 * flick), alpha(c, 0.0));
                cv.line((x - kw * 5.0, hit_y), (x + kw * 5.0, hit_y), 2.2, alpha(glow(WHITE, 2.6), 0.75 * flick), alpha(c, 0.0));
                cv.beam(Rect::new(x - kw * 0.9, hit_y - 150.0, kw * 1.8, 150.0), alpha(glow(mix(WHITE, c, 0.4), 1.8), 0.55 * flick));
            }
        }

        // ---- World: impacts ----
        // A struck note sends a bolt of light back up its lane and a ripple out across the floor.
        for &(x, kw, age, col, perfect) in &self.shocks {
            let u = age / 0.5;
            let out = 1.0 - u;
            let power = if perfect { 1.0 } else { 0.65 } * fxk.max(0.3);
            let reach = time + (horizon - time) * (u * 0.9) as f64;
            let tip = (x_of(x, reach), y_of(reach));
            let tail_t = time + (horizon - time) * ((u - 0.25).max(0.0) * 0.9) as f64;
            let tail = (x_of(x, tail_t), y_of(tail_t));
            cv.line(tail, tip, kw * 1.3 * sc(reach), alpha(col, 0.0), alpha(glow(col, 1.8), 0.55 * out * power));
            cv.line(tail, tip, 2.2, alpha(col, 0.0), alpha(glow(WHITE, 2.4), 0.9 * out * power));
            cv.spark(tip.0, tip.1, kw * 1.6 * sc(reach) + 3.0, 1.0, 0.0, alpha(glow(WHITE, 2.6), 0.9 * out * power), alpha(col, 0.0));
            // Ripples: one along the hit line, two more rolling away down the floor.
            let hw = kw * (0.8 + u * 9.0);
            cv.line((x - hw, hit_y), (x + hw, hit_y), 2.0 + 4.0 * out, alpha(glow(mix(WHITE, col, 0.3), 2.4), 0.85 * out * out * power), alpha(col, 0.0));
            for ring in 1..3 {
                let rt = time + (0.22 * ring as f32 * u) as f64;
                let rw = kw * (1.0 + u * 5.0 * ring as f32);
                cv.line((x_of(x - rw, rt), y_of(rt)), (x_of(x + rw, rt), y_of(rt)), 1.5 + 2.0 * out, alpha(glow(col, 1.8), 0.5 * out * power), alpha(col, 0.0));
            }
        }

        // ---- World: hit line, effects, keyboard ----
        let line = glow(mix(hex(0xffffff), crate::theme::a(), 0.25), 1.3 + self.fx.pulse + 0.5 * beat_p);
        cv.halo(Rect::new(0.0, hit_y - 2.0, w, 4.0), 2.0, 16.0 + 14.0 * down_p, alpha(crate::theme::a(), 0.22 + 0.2 * self.fx.pulse + 0.25 * beat_p));
        cv.rect(Rect::new(-20.0, hit_y - 1.5, w + 40.0, 3.0), 1.5, line);
        self.fx.draw_world(cv, hit_y, top_y);
        if let Some(st) = self.story.as_mut() {
            st.draw_air(cv, &story_now, &self.sections[self.world_idx]);
        }
        self.fx.draw_calls(cv, w * 0.5, hit_y - 96.0);
        if let Some((off, age)) = self.timing {
            if age < 0.6 {
                let fade = 1.0 - (age / 0.6).powi(2);
                let (word, col) = if off < 0.0 { ("EARLY", hex(0x5ab8ff)) } else { ("LATE", hex(0xff7a5a)) };
                let mut st = TextStyle::new(17.0, Font::Bold, alpha(glow(col, 1.4), fade)).center();
                st.additive = 0.4;
                cv.text(&format!("{word}  {:+.0} ms", off * 1000.0), w * 0.5, hit_y - 56.0, st);
            }
        }
        // Countdown into the first bar.
        if time < 0.0 && !s.paused && s.mode != Mode::Watch {
            let (word, k) = if time < -0.7 { ("READY", ((time + 2.0) as f32 * 4.0).clamp(0.0, 1.0)) } else { ("GO", 1.0 + (0.7 + time as f32) * 0.5) };
            let col = if word == "GO" { hex(ui::GOLD) } else { WHITE };
            let mut st = ui::display(92.0 * k.max(0.3), glow(WHITE, 1.4), glow(col, 1.2)).center();
            st.additive = 0.5;
            cv.text(word, w * 0.5, top_y + (hit_y - top_y) * 0.42, st);
        }

        cv.grad(Rect::new(-20.0, hit_y + 1.5, w + 40.0, kh), 0.0, hex(0x120d24), hex(0x07050f));
        let pulse = 0.5 + 0.5 * (ctx.time * 9.0).sin();
        let waiting = s.waiting;
        let key_tint = |p: u8, base_top: C, base_bot: C, flash: f32| -> (C, C, Option<C>) {
            let i = p as usize;
            let (mut a, mut b, mut halo) = (base_top, base_bot, None);
            if let Some(c) = lit[i] {
                a = mix(a, glow(c, 1.5), 0.8);
                b = mix(b, glow(c, 1.2), 0.9);
                halo = Some(c);
            } else if owed[i] && waiting {
                let hc = hex(ui::GOLD);
                a = mix(a, hc, 0.35 + 0.4 * pulse);
                b = mix(b, hc, 0.5 + 0.4 * pulse);
                halo = Some(alpha(hc, 0.5 + 0.5 * pulse));
            } else if ctx.held[i] {
                a = mix(a, hex(0x9a8cff), 0.45);
                b = mix(b, hex(0x7466e0), 0.55);
            }
            if lit[i].is_none() && approach[i] > 0.01 {
                a = mix(a, appr_col[i], 0.45 * approach[i]);
                b = mix(b, appr_col[i], 0.65 * approach[i]);
            }
            if flash > 0.02 {
                a = mix(a, hex(0xff3355), flash * 0.8);
                b = mix(b, hex(0xff3355), flash * 0.8);
            }
            (a, b, halo)
        };
        // The piano never shakes, so it can always be read.
        cv.shake = (0.0, 0.0);
        for p in (PITCH_MIN..=PITCH_MAX).filter(|p| !is_black(*p)) {
            let (x, kw, _) = key_rect(p, w);
            let down = lit[p as usize].is_some() || ctx.held[p as usize];
            let r = Rect::new(x + 0.8, hit_y + 4.0 + if down { 2.0 } else { 0.0 }, kw - 1.6, kh - 10.0);
            let (a, b, halo) = key_tint(p, hex(0xfbfaff), hex(0xc6c0e0), self.wrong_flash[p as usize]);
            if let Some(c) = halo {
                cv.halo(r, 4.0, 14.0, alpha(c, 0.5));
            }
            cv.grad(r, 4.0, a, b);
            let soon = approach[p as usize] > 0.01 || lit[p as usize].is_some();
            if p % 12 == 0 || names || soon {
                let label = if p % 12 == 0 { format!("C{}", p / 12 - 1) } else { note_name(p).to_string() };
                let (size, ink) = if soon { ((kw * 0.5).clamp(10.0, 14.0), [0.04, 0.02, 0.16, 0.95]) } else { ((kw * 0.42).clamp(8.0, 11.0), [0.1, 0.08, 0.25, 0.5]) };
                cv.text(&label, r.cx(), r.y + r.h - 13.0, TextStyle::new(size, Font::Bold, ink).center());
            }
            let fg = appr_finger[p as usize];
            if fingers_on && fg > 0 && approach[p as usize] > 0.01 && lit[p as usize].is_none() {
                let rad = (kw * 0.36).clamp(7.0, 11.0);
                let cy = r.y + r.h - 34.0 - rad;
                cv.circle(r.cx(), cy, rad, alpha(mix(appr_col[p as usize], hex(0x0a0a20), 0.55), 0.6 + 0.4 * approach[p as usize]));
                cv.text(&fg.to_string(), r.cx(), cy, TextStyle::new(rad * 1.5, Font::Bold, WHITE).center());
            }
        }
        for p in (PITCH_MIN..=PITCH_MAX).filter(|p| is_black(*p)) {
            let (x, kw, _) = key_rect(p, w);
            let down = lit[p as usize].is_some() || ctx.held[p as usize];
            let r = Rect::new(x, hit_y + 3.0, kw, kh * 0.60 + if down { 2.0 } else { 0.0 });
            let (a, b, halo) = key_tint(p, hex(0x35304e), hex(0x0d0a18), self.wrong_flash[p as usize]);
            if let Some(c) = halo {
                cv.halo(r, 3.0, 12.0, alpha(c, 0.55));
            }
            cv.shadow(r, 3.0, 5.0, 0.5);
            cv.grad(r, 3.0, a, b);
            cv.rect(Rect::new(r.x + kw * 0.2, r.y + 3.0, kw * 0.6, 2.0), 1.0, alpha(WHITE, 0.16));
            if approach[p as usize] > 0.01 || lit[p as usize].is_some() {
                let fg = appr_finger[p as usize];
                let label = if fingers_on && fg > 0 && lit[p as usize].is_none() { fg.to_string() } else { note_name(p).to_string() };
                cv.text(&label, r.cx(), r.y + r.h - 12.0, TextStyle::new((kw * 0.7).clamp(9.0, 12.0), Font::Bold, WHITE).center());
            }
        }

        // ---- UI: HUD ----
        ctx.cv.layer = Layer::Ui;
        ctx.cv.shake = (0.0, 0.0);
        let bar = Rect::new(12.0, 10.0, w - 24.0, HUD_H - 10.0);
        ctx.ui.panel(&mut ctx.cv, bar, 24.0);
        let menu_open = self.session.paused && self.results_age.is_none();
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "menu", Rect::new(26.0, 22.0, 96.0, 34.0), "Menu", if menu_open { Style::On } else { Style::Glass }) && self.results_age.is_none() {
            self.session.paused = !self.session.paused;
            self.silence(ctx);
        }
        let title = crate::fit(&mut ctx.cv, &song.title, 17.0, Font::Bold, 250.0);
        ctx.cv.text(&title, 136.0, 39.0, TextStyle::new(17.0, Font::Bold, TEXT));

        // Progress bar with trouble-spot ticks and loop range.
        let pb = Rect::new(410.0, 34.0, (w - 410.0 - 470.0).max(80.0), 10.0);
        let dur = song.duration.max(0.001);
        ctx.cv.rect(pb, 5.0, [0.0, 0.0, 0.08, 0.5]);
        if let Some((a, b)) = self.session.loop_region {
            let (xa, xb) = (pb.x + pb.w * (a / dur) as f32, pb.x + pb.w * (b / dur).min(1.0) as f32);
            ctx.cv.rect(Rect::new(xa, pb.y - 3.0, (xb - xa).max(3.0), pb.h + 6.0), 4.0, alpha(crate::theme::b(), 0.35));
        }
        let fill = Rect::new(pb.x, pb.y, (pb.w * self.session.progress()).max(10.0), pb.h);
        ctx.cv.halo(fill, 5.0, 8.0, alpha(crate::theme::a(), 0.22));
        ctx.cv.grad(fill, 5.0, crate::theme::b(), crate::theme::a());
        let worst = self.stored_misses.iter().copied().max().unwrap_or(0).max(1) as f32;
        for (i, m) in self.stored_misses.iter().enumerate() {
            if *m > 0 && i < song.bars.len() {
                let x = pb.x + pb.w * (song.bars[i] / dur) as f32;
                ctx.cv.rect(Rect::new(x, pb.y - 7.0, 2.0, 5.0), 1.0, alpha(hex(0xff5577), 0.35 + 0.65 * *m as f32 / worst));
            }
        }
        let grab = Rect::new(pb.x, pb.y - 10.0, pb.w, pb.h + 20.0);
        if grab.contains(ctx.inp.mouse) && ctx.inp.pressed && !menu_open {
            let t = ((ctx.inp.mouse.0 - pb.x) / pb.w) as f64 * dur;
            self.session.seek(t - 0.6);
            self.results_age = None;
            self.silence(ctx);
        }
        let bars_total = song.bars.len().max(1);
        ctx.cv.text(&format!("Bar {} / {}", (bar_now + 1).min(bars_total), bars_total), pb.x + pb.w, 58.0, TextStyle::new(11.0, Font::Regular, DIM).right());

        // Stats live up here, clear of the notes.
        let rank = self.session.rank();
        let watch = self.session.mode == Mode::Watch;
        let stat = |cv: &mut crate::gfx::Canvas, x: f32, label: &str, value: &str, top: C, bottom: C| {
            cv.text(label, x, 25.0, TextStyle::new(10.0, Font::Bold, DIM).right());
            cv.text(value, x, 47.0, ui::display(21.0, top, bottom).right());
        };
        let dash = "-".to_string();
        stat(&mut ctx.cv, w - 34.0, "SCORE", &if watch { dash.clone() } else { thousands(self.session.score) }, WHITE, hex(0xffc8ea));
        stat(&mut ctx.cv, w - 190.0, "ACCURACY", &if watch { dash.clone() } else { format!("{:.1}%  {}", self.session.accuracy() * 100.0, rank) }, WHITE, rank_color(rank));
        stat(&mut ctx.cv, w - 345.0, "COMBO  /  MAX", &if watch { dash } else { format!("{}  /  {}", self.session.combo, self.session.max_combo) }, WHITE, crate::theme::b());

        // What comes next, by hand and by name.
        let show_f = ctx.store.settings.fingers;
        let octave_name = |n: &crate::song::Note| if show_f && n.finger > 0 { format!("{}{} ·{}", note_name(n.pitch), n.pitch as i32 / 12 - 1, n.finger) } else { format!("{}{}", note_name(n.pitch), n.pitch as i32 / 12 - 1) };
        for (hand, label, right) in [(Hand::Left, "NEXT  LEFT", false), (Hand::Right, "NEXT  RIGHT", true)] {
            let st = &self.session.states;
            let mut it = song.notes.iter().enumerate().filter(|(i, n)| n.hand == hand && n.start > time - 0.02 && matches!(st[*i], NoteState::Pending | NoteState::Auto));
            if let Some((_, first)) = it.next() {
                let mut names_txt = octave_name(first);
                for (_, n) in it.take_while(|(_, n)| n.start - first.start < 0.03).take(5) {
                    names_txt.push_str("    ");
                    names_txt.push_str(&octave_name(n));
                }
                let (top, _) = hand_colors(hand);
                let x = if right { w - 30.0 } else { 30.0 };
                let (l, v) = (TextStyle::new(10.0, Font::Bold, alpha(top, 0.8)), TextStyle::new(19.0, Font::Bold, mix(WHITE, top, 0.45)));
                ctx.cv.text(label, x, HUD_H + 22.0, if right { l.right() } else { l });
                ctx.cv.text(&names_txt, x, HUD_H + 44.0, if right { v.right() } else { v });
            }
        }

        // Second row: where things stand. Every setting lives in the menu.
        let mode_name = match self.session.mode {
            Mode::Play => "PLAY",
            Mode::Practice => "PRACTICE",
            Mode::Watch => "WATCH",
        };
        let hands_name = match self.session.hands {
            Hands::Left => "LEFT HAND",
            Hands::Both => "BOTH HANDS",
            Hands::Right => "RIGHT HAND",
        };
        let loop_bars = self.session.loop_region.map(|(a, b)| (song.bar_of(a) + 1, song.bar_of(b - 0.01) + 1));
        let _ = mode_name;
        let mut mode_i = match self.session.mode {
            Mode::Watch => 0,
            Mode::Practice => 1,
            Mode::Play => 2,
        };
        if self.results_age.is_none() && ctx.ui.segmented(&mut ctx.cv, &ctx.inp, "hudmode", Rect::new(26.0, 64.0, 270.0, 28.0), &["Watch", "Practice", "Play"], &mut mode_i) {
            self.session.set_mode([Mode::Watch, Mode::Practice, Mode::Play][mode_i]);
            self.silence(ctx);
        }
        let mut status = format!("{hands_name}   ·   TEMPO {:.0}%", self.session.speed * 100.0);
        if let Some((a, b)) = loop_bars {
            status += &if a == b { format!("   ·   LOOPING BAR {a}") } else { format!("   ·   LOOPING BARS {a}–{b}") };
        }
        ctx.cv.text(&status, 314.0, 80.0, TextStyle::new(11.5, Font::Bold, alpha(TEXT, 0.85)));
        ctx.cv.text("Esc  menu      ← →  move a bar      ↑ ↓  tempo", w - 34.0, 80.0, TextStyle::new(11.0, Font::Regular, DIM).right());

        // ---- The menu: one place for everything, with buttons big enough to hit ----
        if !menu_open {
            self.menu_hidden = false;
        } else if ctx.inp.key(KeyCode::Tab) {
            self.menu_hidden = !self.menu_hidden;
        }
        if menu_open && self.menu_hidden {
            let pill = Rect::new(w * 0.5 - 170.0, HUD_H + 8.0, 340.0, 40.0);
            ctx.ui.panel(&mut ctx.cv, pill, 20.0);
            ctx.cv.text("PAUSED", pill.x + 20.0, pill.cy(), TextStyle::new(13.0, Font::Bold, WHITE));
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, "mshow", Rect::new(pill.x + 96.0, pill.y + 5.0, 110.0, 30.0), "Show menu", Style::Glass) {
                self.menu_hidden = false;
            }
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, "mres2", Rect::new(pill.x + 214.0, pill.y + 5.0, 110.0, 30.0), "Resume", Style::Primary) {
                self.session.paused = false;
            }
        }
        if menu_open && !self.menu_hidden {
            // A slim panel at the side, with no dimming, so the paused notes stay readable.
            let rows: f32 = if self.backing.is_some() { 8.0 } else { 7.0 };
            let card_h = 112.0 + rows * 40.0 + 30.0;
            let cw_card = 430.0_f32.min(w * 0.42);
            let card = Rect::new(w - cw_card - 16.0, HUD_H + 8.0, cw_card, card_h.min(h - HUD_H - 16.0));
            ctx.ui.panel(&mut ctx.cv, card, 20.0);
            ctx.cv.text("PAUSED", card.x + 22.0, card.y + 30.0, ui::display(20.0, WHITE, crate::theme::a()));
            ctx.cv.text(&format!("bar {} of {}", (bar_now + 1).min(song.bars.len()), song.bars.len()), card.x + 120.0, card.y + 30.0, ui::label(11.5));
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, "mhide", Rect::new(card.x + card.w - 22.0 - 100.0, card.y + 14.0, 100.0, 28.0), "Hide  ·  Tab", Style::Glass) {
                self.menu_hidden = true;
            }

            let by = card.y + 52.0;
            let bw = (card.w - 44.0 - 16.0) / 3.0;
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, "mresume", Rect::new(card.x + 22.0, by, bw, 38.0), "Resume", Style::Primary) {
                self.session.paused = false;
            }
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, "mrestart", Rect::new(card.x + 30.0 + bw, by, bw, 38.0), "Restart", Style::Glass) {
                self.restart(ctx);
            }
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, "mquit", Rect::new(card.x + 38.0 + bw * 2.0, by, bw, 38.0), "Songs", Style::Glass) {
                self.silence(ctx);
                nav = Nav::Library;
            }

            let (lx, cx0, cw) = (card.x + 22.0, card.x + 122.0, card.w - 144.0);
            let mut y = card.y + 104.0;
            let mut line = |ctx: &mut Ctx, y: &mut f32, title: &str, _hint: &str| -> Rect {
                ctx.cv.text(title, lx, *y + 17.0, TextStyle::new(12.5, Font::Bold, TEXT));
                let r = Rect::new(cx0, *y + 2.0, cw, 30.0);
                *y += 40.0;
                r
            };

            let r = line(ctx, &mut y, "Mode", "Practice waits for you");
            let mut mode_i = match self.session.mode {
                Mode::Play => 0,
                Mode::Practice => 1,
                Mode::Watch => 2,
            };
            mode_i = 2 - mode_i;
            if ctx.ui.segmented(&mut ctx.cv, &ctx.inp, "mode", r, &["Watch", "Practice", "Play"], &mut mode_i) {
                self.session.set_mode([Mode::Watch, Mode::Practice, Mode::Play][mode_i]);
                self.silence(ctx);
            }
            let r = line(ctx, &mut y, "Hands", "The game plays the other");
            let mut hands_i = match self.session.hands {
                Hands::Left => 0,
                Hands::Both => 1,
                Hands::Right => 2,
            };
            if ctx.ui.segmented(&mut ctx.cv, &ctx.inp, "hands", r, &["Left", "Both", "Right"], &mut hands_i) {
                self.session.set_hands([Hands::Left, Hands::Both, Hands::Right][hands_i]);
                self.silence(ctx);
            }
            let r = line(ctx, &mut y, "Tempo", "Slow it down to learn");
            ctx.cv.text(&format!("{:.0}%", self.session.speed * 100.0), r.x + r.w, r.cy(), TextStyle::new(14.0, Font::Bold, TEXT).right());
            let mut speed = self.session.speed;
            if ctx.ui.slider(&mut ctx.cv, &ctx.inp, "tempo", Rect::new(r.x, r.y + 7.0, r.w - 64.0, 20.0), &mut speed, 0.3, 1.5) {
                self.session.set_speed((speed * 20.0).round() / 20.0);
            }
            let loop_hint = match loop_bars {
                Some((a, b)) if a == b => format!("Repeating bar {a}"),
                Some((a, b)) => format!("Repeating bars {a}–{b}"),
                None => "Repeat a hard passage".to_string(),
            };
            let r = line(ctx, &mut y, "Loop", &loop_hint);
            let third = (r.w - 16.0) / 3.0;
            set_a |= ctx.ui.button(&mut ctx.cv, &ctx.inp, "loopa", Rect::new(r.x, r.y, third, r.h), "Start here", Style::Glass);
            set_b |= ctx.ui.button(&mut ctx.cv, &ctx.inp, "loopb", Rect::new(r.x + third + 8.0, r.y, third, r.h), "End here", Style::Glass);
            if self.session.loop_region.is_some() {
                clear_loop |= ctx.ui.button(&mut ctx.cv, &ctx.inp, "loopx", Rect::new(r.x + (third + 8.0) * 2.0, r.y, third, r.h), "Clear", Style::On);
            }
            let r = line(ctx, &mut y, "Show on notes", "Letters and finger numbers");
            let half = (r.w - 8.0) / 2.0;
            let mut names_on = ctx.store.settings.note_names;
            if ctx.ui.toggle(&mut ctx.cv, &ctx.inp, "names", Rect::new(r.x, r.y, half, r.h), "Note names", &mut names_on) {
                ctx.store.settings.note_names = names_on;
                ctx.store.save();
            }
            let mut fingers_t = ctx.store.settings.fingers;
            if ctx.ui.toggle(&mut ctx.cv, &ctx.inp, "fingers", Rect::new(r.x + half + 8.0, r.y, half, r.h), "Fingers", &mut fingers_t) {
                ctx.store.settings.fingers = fingers_t;
                ctx.store.save();
            }
            let own = ctx.store.songs.get(self.song_idx).map_or(false, |e| !e.voice.is_empty());
            let r = line(ctx, &mut y, "Piano sound", if own { "Kept for this song" } else { "For this song" });
            let loading = ctx.audio.loading.load(std::sync::atomic::Ordering::Relaxed);
            let mut step = 0;
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, "msndl", Rect::new(r.x, r.y, 40.0, r.h), "‹", Style::Glass) {
                step = -1;
            }
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, "msndr", Rect::new(r.x + r.w - 40.0, r.y, 40.0, r.h), "›", Style::Glass) {
                step = 1;
            }
            let voice = if loading { "Loading…".to_string() } else { ctx.song_sound(self.song_idx).trim_end_matches(".sf2").trim_end_matches(".SF2").to_string() };
            let voice = crate::fit(&mut ctx.cv, &voice, 14.0, Font::Bold, r.w - 100.0);
            ctx.cv.text(&voice, r.cx(), r.cy(), TextStyle::new(14.0, Font::Bold, TEXT).center());
            if step != 0 && !loading {
                ctx.step_song_sound(self.song_idx, step);
            }
            let r = line(ctx, &mut y, "Volume", "The piano sound");
            ctx.cv.text(&format!("{:.0}%", ctx.store.settings.volume * 100.0), r.x + r.w, r.cy(), TextStyle::new(14.0, Font::Bold, TEXT).right());
            let mut vol = ctx.store.settings.volume;
            if ctx.ui.slider(&mut ctx.cv, &ctx.inp, "mvol", Rect::new(r.x, r.y + 7.0, r.w - 64.0, 20.0), &mut vol, 0.0, 1.0) {
                ctx.store.settings.volume = (vol * 100.0).round() / 100.0;
                ctx.audio.send(Cmd::Volume(ctx.store.settings.volume));
                self.unsaved = true;
            }
            if self.backing.is_some() {
                let hint = if self.backing_loaded { "The other instruments" } else { "Loading…" };
                let r = line(ctx, &mut y, "Backing track", hint);
                let tw = 96.0;
                let mut on = ctx.store.settings.backing;
                if ctx.ui.toggle(&mut ctx.cv, &ctx.inp, "backing", Rect::new(r.x, r.y, tw, r.h), if on { "On" } else { "Off" }, &mut on) {
                    ctx.store.settings.backing = on;
                    ctx.store.save();
                }
                ctx.cv.text(&format!("{:.0}%", ctx.store.settings.backing_volume * 100.0), r.x + r.w, r.cy(), TextStyle::new(14.0, Font::Bold, TEXT).right());
                let mut bv = ctx.store.settings.backing_volume;
                if ctx.ui.slider(&mut ctx.cv, &ctx.inp, "bvol", Rect::new(r.x + tw + 16.0, r.y + 7.0, r.w - tw - 16.0 - 64.0, 20.0), &mut bv, 0.0, 1.0) {
                    ctx.store.settings.backing_volume = (bv * 100.0).round() / 100.0;
                    ctx.audio.send(Cmd::BackingVolume(ctx.store.settings.backing_volume));
                    self.unsaved = true;
                }
            }
            ctx.cv.text("Esc  resume    Tab  hide    R  restart    Backspace  songs", card.cx(), card.y + card.h - 16.0, ui::label(10.5).center());
        }
        if self.unsaved && !ctx.inp.down {
            ctx.store.save();
            self.unsaved = false;
        }

        // Loop edits snap to whole bars.
        let bars = &song.bars;
        if set_a {
            let a = bars[bar_now.min(bars.len() - 1)];
            let b = self.session.loop_region.map(|r| r.1).filter(|b| *b > a + 0.2).unwrap_or_else(|| bars.get(bar_now + 1).copied().unwrap_or(song.duration + 0.5));
            self.session.loop_region = Some((a, b));
        }
        if set_b {
            let b = bars.get(bar_now + 1).copied().unwrap_or(song.duration + 0.5);
            let a = self.session.loop_region.map(|r| r.0).filter(|a| *a < b - 0.2).unwrap_or(bars[bar_now.min(bars.len() - 1)]);
            self.session.loop_region = Some((a, b));
        }
        if clear_loop {
            self.session.loop_region = None;
        }

        // ---- UI: overlays ----
        if let Some(t) = self.intro {
            self.draw_intro(ctx, t, &song.title);
        } else if menu_open {
        } else if self.session.time < 0.0 && self.session.time > -LEAD_IN {
            // Count-in: 3, 2, 1, each number landing big and shrinking away.
            let left = -self.session.time / LEAD_IN * 3.0;
            let n = left.ceil().clamp(1.0, 3.0);
            let f = (n - left) as f32; // 0 as the number lands, 1 as it leaves
            let size = 120.0 * (1.25 - 0.35 * f);
            let cy = top_y + (hit_y - top_y) * 0.42;
            let col = alpha(WHITE, (1.0 - f * f).max(0.0));
            ctx.cv.text(&format!("{}", n as i32), w * 0.5, cy, ui::display(size, col, alpha(crate::theme::a(), 1.0 - f * f)).center());
        }
        if let Some(age) = self.results_age {
            if let Some(n) = self.results(ctx, age) {
                nav = n;
            }
        }
        nav
    }

    fn results(&mut self, ctx: &mut Ctx, age: f32) -> Option<Nav> {
        let (w, h) = (ctx.cv.w, ctx.cv.h);
        let fade = (age * 3.0).min(1.0);
        ctx.cv.rect(Rect::new(0.0, 0.0, w, h), 0.0, [0.0, 0.0, 0.05, 0.5 * fade]);
        let watch = self.session.mode == Mode::Watch;
        let weak = Session::weak_bars(&self.session.bar_misses, 3);
        let ch = if watch { 230.0 } else { 440.0 + weak.len() as f32 * 44.0 + if weak.is_empty() { 0.0 } else { 34.0 } };
        let rise = (1.0 - fade).powi(2) * 40.0;
        let card = Rect::new(w * 0.5 - 290.0, (h - ch) * 0.5 + rise, 580.0, ch);
        ctx.cv.glass_a(card, 34.0, ui::PANE, 1.0, fade);
        let cx = card.cx();
        let mut y = card.y + 40.0;
        let mut out = None;

        if watch {
            ctx.cv.text("THAT'S THE SONG", cx, y + 14.0, ui::display(30.0, WHITE, crate::theme::b()).center());
            ctx.cv.text("Your turn. Practice waits for you; Play keeps time.", cx, y + 58.0, ui::label(14.0).center());
            y += 100.0;
        } else {
            ctx.cv.text(if self.session.mode == Mode::Practice { "PRACTICE COMPLETE" } else { "SONG COMPLETE" }, cx, y, TextStyle::new(13.0, Font::Bold, DIM).center());
            let rank = self.session.rank();
            let rc = rank_color(rank);
            let pop = 1.0 + 1.2 * (-(age - 0.25).max(0.0) * 9.0).exp() * if age > 0.25 { 1.0 } else { 0.0 };
            if age > 0.25 {
                ctx.cv.halo(Rect::new(cx - 40.0, y + 50.0, 80.0, 80.0), 40.0, 70.0, alpha(rc, 0.4));
                ctx.cv.text(&rank.to_string(), cx - 6.0, y + 92.0, ui::display(128.0 * pop, mix(WHITE, rc, 0.25), rc).center());
            }
            y += 178.0;
            ctx.cv.text(&thousands(self.session.score), cx, y, ui::display(38.0, WHITE, hex(0xffc8ea)).center());
            y += 38.0;
            ctx.cv.text(&format!("{:.1}% accuracy   ·   best combo {}", self.session.accuracy() * 100.0, self.session.max_combo), cx, y, TextStyle::new(14.0, Font::Bold, TEXT).center());
            y += 42.0;
            let labels = [("PERFECT", Judgment::Perfect), ("GREAT", Judgment::Great), ("GOOD", Judgment::Good), ("MISS", Judgment::Miss)];
            for (i, (name, j)) in labels.iter().enumerate() {
                let x = card.x + 40.0 + (card.w - 80.0) * (i as f32 + 0.5) / 4.0;
                let (a, b) = judgment_color(*j);
                ctx.cv.text(&self.session.counts[i].to_string(), x, y, ui::display(26.0, a, b).center());
                ctx.cv.text(name, x, y + 26.0, TextStyle::new(10.0, Font::Bold, DIM).center());
            }
            y += 62.0;
            if !weak.is_empty() {
                ctx.cv.text("TROUBLE SPOTS", card.x + 36.0, y, TextStyle::new(11.0, Font::Bold, DIM));
                y += 22.0;
                for (bar, misses) in &weak {
                    let row = Rect::new(card.x + 28.0, y, card.w - 56.0, 38.0);
                    ctx.cv.rect(row, 12.0, [1.0, 1.0, 1.0, 0.06]);
                    let plural = if *misses == 1 { "slip" } else { "slips" };
                    ctx.cv.text(&format!("Bar {}  ·  {} {}", bar + 1, misses, plural), row.x + 16.0, row.cy(), TextStyle::new(14.0, Font::Bold, TEXT));
                    if ctx.ui.button(&mut ctx.cv, &ctx.inp, &format!("drill{bar}"), Rect::new(row.x + row.w - 124.0, row.y + 4.0, 118.0, 30.0), "Drill this bar", Style::On) {
                        let last = self.session.song.bars.len().saturating_sub(1);
                        out = Some(Nav::Start(StartOpts { song: self.song_idx, mode: Mode::Practice, hands: self.session.hands, speed: 0.7, loop_bars: Some((bar.saturating_sub(1), (*bar).min(last))) }));
                    }
                    y += 44.0;
                }
                y += 12.0;
            }
        }
        let by = card.y + card.h - 66.0;
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "again", Rect::new(cx - 190.0, by, 184.0, 44.0), if watch { "Watch again  ·  Enter" } else { "Play again  ·  Enter" }, Style::Primary) {
            self.restart(ctx);
        }
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "tolib", Rect::new(cx + 6.0, by, 184.0, 44.0), "Song select  ·  Esc", Style::Glass) {
            out = Some(Nav::Library);
        }
        let _ = y;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_spans_the_width() {
        let (x0, w0, b0) = key_rect(PITCH_MIN, 1040.0);
        assert_eq!((x0, w0, b0), (0.0, 20.0, false));
        let (x1, w1, _) = key_rect(PITCH_MAX, 1040.0);
        assert!((x1 + w1 - 1040.0).abs() < 0.01);
        let (xb, wb, black) = key_rect(22, 1040.0);
        assert!(black && (xb + wb * 0.5 - 20.0).abs() < 0.01, "A#0 sits on the A0/B0 boundary");
    }

    #[test]
    fn score_formatting() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1234567), "1,234,567");
    }
}
