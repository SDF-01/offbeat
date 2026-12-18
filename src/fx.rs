//! Hit effects: particles, shockwaves, key beams, judgment and combo flair, screen shake.

use crate::game::Judgment;
use crate::gfx::text::Font;
use crate::gfx::{alpha, glow, hex, mix, Canvas, Rect, TextStyle, C, WHITE};

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    size: f32,
    color: C,
    gravity: f32,
}

struct Ring {
    x: f32,
    y: f32,
    age: f32,
    life: f32,
    reach: f32,
    color: C,
}

struct Beam {
    x: f32,
    w: f32,
    age: f32,
    life: f32,
    color: C,
}

struct Bolt {
    pts: Vec<(f32, f32)>,
    age: f32,
    life: f32,
    color: C,
}

struct Slash {
    x: f32,
    y: f32,
    rot: f32,
    len: f32,
    age: f32,
    life: f32,
    color: C,
}

/// Which effects are switched on (from Options).
#[derive(Clone, Copy)]
pub struct FxOpts {
    pub shake: bool,
    pub bolts: bool,
    pub slashes: bool,
    pub fever: bool,
    pub kana: bool,
    pub glitch: bool,
    pub combo_ghost: bool,
    pub banners: bool,
    pub hit_style: usize,
}

impl FxOpts {
    pub fn from_settings(s: &crate::store::Settings) -> Self {
        Self { shake: s.shake, bolts: s.bolts, slashes: s.slashes, fever: s.fever, kana: s.kana, glitch: s.glitch, combo_ghost: s.combo_ghost, banners: s.combo_banners, hit_style: s.hit_style }
    }
}

impl Default for FxOpts {
    fn default() -> Self {
        Self { shake: true, bolts: true, slashes: true, fever: true, kana: true, glitch: true, combo_ghost: true, banners: true, hit_style: 0 }
    }
}

pub struct Fx {
    pub opts: FxOpts,
    bolts: Vec<Bolt>,
    slashes: Vec<Slash>,
    /// 0..1 after a miss: displays jitter and tint red.
    pub glitch: f32,
    particles: Vec<Particle>,
    rings: Vec<Ring>,
    beams: Vec<Beam>,
    shake: f32,
    pub pulse: f32,
    flash: f32,
    flash_color: C,
    judge: Option<(Judgment, f32)>,
    combo_pop: f32,
    banner: Option<(String, f32)>,
    /// Beat effects, 0..1, decaying: zoom punch, strobe flicker, torn picture.
    pub zoom: f32,
    pub flicker: f32,
    pub tear: f32,
    last_flicker: f32,
    /// 0..1.5 from settings.
    pub intensity: f32,
    seed: u32,
    time: f32,
}

pub fn judgment_color(j: Judgment) -> (C, C) {
    match j {
        Judgment::Perfect => (hex(0xfff3a0), hex(0xff5fb0)),
        Judgment::Great => (hex(0xa8f4ff), hex(0x3b8bff)),
        Judgment::Good => (hex(0xc8ffb0), hex(0x2fd08a)),
        Judgment::Miss => (hex(0xb0a8c8), hex(0x6a5f8a)),
    }
}

impl Fx {
    pub fn new() -> Self {
        Self {
            opts: FxOpts::default(),
            bolts: Vec::new(),
            slashes: Vec::new(),
            glitch: 0.0,
            particles: Vec::new(),
            rings: Vec::new(),
            beams: Vec::new(),
            shake: 0.0,
            pulse: 0.0,
            flash: 0.0,
            flash_color: WHITE,
            judge: None,
            combo_pop: 0.0,
            banner: None,
            zoom: 0.0,
            flicker: 0.0,
            tear: 0.0,
            last_flicker: -1.0,
            intensity: 1.0,
            seed: 0x9e3779b9,
            time: 0.0,
        }
    }

    pub fn clear(&mut self) {
        let (intensity, opts) = (self.intensity, self.opts);
        *self = Self::new();
        self.intensity = intensity;
        self.opts = opts;
    }

    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    /// Spray of sparks from a point, biased upward.
    pub fn burst(&mut self, x: f32, y: f32, color: C, count: usize, power: f32) {
        let n = (count as f32 * self.intensity) as usize;
        for _ in 0..n {
            let ang = -std::f32::consts::FRAC_PI_2 + (self.rand() - 0.5) * 2.6;
            let sp = power * (0.25 + self.rand() * 0.9);
            let life = 0.35 + self.rand() * 0.55;
            let size = 2.0 + self.rand() * 3.5;
            let tint = mix(color, WHITE, self.rand() * 0.6);
            self.particles.push(Particle { x, y, vx: ang.cos() * sp, vy: ang.sin() * sp, age: 0.0, life, size, color: tint, gravity: 520.0 });
        }
        if self.particles.len() > 4000 {
            let cut = self.particles.len() - 4000;
            self.particles.drain(0..cut);
        }
    }

    /// Lightning between two points (chords, big moments).
    pub fn bolt(&mut self, a: (f32, f32), b: (f32, f32), color: C) {
        if self.intensity < 0.15 || !self.opts.bolts {
            return;
        }
        let dist = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let n = ((dist / 34.0) as usize).clamp(3, 40);
        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let jitter = if i == 0 || i == n { 0.0 } else { (self.rand() - 0.5) * 44.0 };
            let lift = -(t * (1.0 - t)) * dist.min(260.0) * 0.35;
            pts.push((a.0 + (b.0 - a.0) * t + jitter * 0.3, a.1 + (b.1 - a.1) * t + lift + jitter));
        }
        self.bolts.push(Bolt { pts, age: 0.0, life: 0.22, color });
    }

    fn slash(&mut self, x: f32, y: f32, len: f32, color: C) {
        if !self.opts.slashes {
            return;
        }
        let side = if self.rand() > 0.5 { 1.0 } else { -1.0 };
        let rot = side * (0.45 + self.rand() * 0.5);
        self.slashes.push(Slash { x, y, rot, len, age: 0.0, life: 0.2, color });
    }

    /// A key was pressed outside any note: a small acknowledgement.
    pub fn tap(&mut self, x: f32, w: f32, color: C) {
        self.beams.push(Beam { x, w, age: 0.0, life: 0.22, color });
    }

    /// Slow embers rising from a held note.
    pub fn ember(&mut self, x: f32, w: f32, y: f32, color: C) {
        if self.rand() > 0.55 * self.intensity {
            return;
        }
        let px = x + (self.rand() - 0.5) * w;
        let vx = (self.rand() - 0.5) * 60.0;
        let vy = -(80.0 + self.rand() * 220.0);
        let life = 0.3 + self.rand() * 0.5;
        let size = 1.5 + self.rand() * 2.5;
        self.particles.push(Particle { x: px, y, vx, vy, age: 0.0, life, size, color: mix(color, WHITE, 0.4), gravity: -60.0 });
    }

    pub fn hit(&mut self, x: f32, w: f32, y: f32, color: C, j: Judgment, combo: u32) {
        let (count, power, reach) = match j {
            Judgment::Perfect => (26, 520.0, 74.0),
            Judgment::Great => (16, 420.0, 56.0),
            _ => (9, 320.0, 40.0),
        };
        if self.opts.hit_style == 0 || self.opts.hit_style == 1 {
            self.burst(x, y, color, count, power);
        }
        if self.opts.hit_style == 0 || self.opts.hit_style == 2 {
            self.rings.push(Ring { x, y, age: 0.0, life: 0.38, reach, color });
        }
        self.beams.push(Beam { x, w: w * 1.6, age: 0.0, life: 0.42, color });
        self.judge = Some((j, 0.0));
        self.combo_pop = 1.0;
        match j {
            Judgment::Perfect => self.slash(x, y - 6.0, 170.0, WHITE),
            Judgment::Great => self.slash(x, y - 6.0, 100.0, color),
            _ => {}
        }
        if j == Judgment::Perfect {
            self.pulse = (self.pulse + 0.25).min(1.0);
        }
        if self.opts.banners && combo > 0 && (combo % 50 == 0 || combo == 10 || combo == 25) {
            self.banner = Some((format!("{combo} COMBO"), 0.0));
            self.flash = 0.55;
            self.flash_color = color;
            self.shake = 9.0;
            self.pulse = 1.0;
            for i in 0..5 {
                self.rings.push(Ring { x, y, age: -(i as f32) * 0.05, life: 0.7, reach: 240.0 + i as f32 * 90.0, color });
            }
        }
    }

    pub fn miss(&mut self, x: f32, y: f32) {
        self.judge = Some((Judgment::Miss, 0.0));
        self.shake = self.shake.max(3.0);
        if self.opts.glitch {
            self.glitch = 1.0;
        }
        let n = (6.0 * self.intensity) as usize;
        for _ in 0..n {
            let vx = (self.rand() - 0.5) * 120.0;
            let vy = 40.0 + self.rand() * 80.0;
            self.particles.push(Particle { x, y, vx, vy, age: 0.0, life: 0.4, size: 3.0, color: hex(0x7a6f9a), gravity: 300.0 });
        }
    }

    pub fn wrong(&mut self, x: f32, w: f32) {
        self.beams.push(Beam { x, w: w * 1.2, age: 0.0, life: 0.3, color: hex(0xff3355) });
    }

    pub fn celebrate(&mut self, x: f32, y: f32, color: C) {
        self.burst(x, y, color, 90, 900.0);
        self.flash = 0.6;
        self.flash_color = color;
        self.pulse = 1.0;
        for i in 0..4 {
            self.rings.push(Ring { x, y, age: -(i as f32) * 0.08, life: 0.9, reach: 300.0 + i as f32 * 140.0, color });
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        for p in self.particles.iter_mut() {
            p.age += dt;
            p.vy += p.gravity * dt;
            let drag = (-dt * 1.8).exp();
            p.vx *= drag;
            p.vy *= drag;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
        self.particles.retain(|p| p.age < p.life);
        self.rings.iter_mut().for_each(|r| r.age += dt);
        self.rings.retain(|r| r.age < r.life);
        self.beams.iter_mut().for_each(|b| b.age += dt);
        self.beams.retain(|b| b.age < b.life);
        self.bolts.iter_mut().for_each(|b| b.age += dt);
        self.bolts.retain(|b| b.age < b.life);
        self.slashes.iter_mut().for_each(|b| b.age += dt);
        self.slashes.retain(|b| b.age < b.life);
        self.glitch *= (-dt * 8.0).exp();
        self.zoom *= (-dt * 9.0).exp();
        self.flicker *= (-dt * 16.0).exp();
        self.tear *= (-dt * 7.0).exp();
        self.shake *= (-dt * 14.0).exp();
        self.pulse *= (-dt * 3.2).exp();
        self.flash *= (-dt * 6.0).exp();
        self.combo_pop *= (-dt * 12.0).exp();
        if let Some((_, age)) = self.judge.as_mut() {
            *age += dt;
            if *age > 0.7 {
                self.judge = None;
            }
        }
        if let Some((_, age)) = self.banner.as_mut() {
            *age += dt;
            if *age > 1.5 {
                self.banner = None;
            }
        }
    }

    /// The kick drum: the highway jolts and punches in.
    pub fn kick(&mut self, strength: f32) {
        let k = strength.clamp(0.0, 1.0) * self.intensity.min(1.2);
        self.shake = self.shake.max(3.0 + 8.0 * k);
        self.zoom = self.zoom.max(0.35 + 0.65 * k);
        self.pulse = (self.pulse + 0.3 * k).min(1.0);
    }

    /// A snare, clap or stab: the picture flickers.
    /// Flickers are kept to about three a second, and only the clearer hits get one.
    pub fn snap(&mut self, strength: f32) {
        if strength < 0.4 || self.time - self.last_flicker < 0.33 {
            return;
        }
        self.last_flicker = self.time;
        let k = strength.clamp(0.0, 1.0) * self.intensity.min(1.2);
        self.flicker = self.flicker.max(0.25 + 0.6 * k);
        if k > 0.75 {
            self.tear = self.tear.max(0.35 * k);
        }
    }

    /// The music drops: a quake across the whole screen.
    pub fn quake(&mut self, x: f32, y: f32, w: f32, color: C) {
        let k = self.intensity.min(1.2);
        self.shake = 22.0 * k;
        self.zoom = 1.0;
        self.flicker = 1.0;
        self.tear = 1.0 * k;
        self.pulse = 1.0;
        self.flash = 0.7;
        self.flash_color = color;
        for i in 0..5 {
            let px = x + (i as f32 - 2.0) * w * 0.2;
            self.rings.push(Ring { x: px, y, age: 0.0, life: 0.7 + 0.1 * i as f32, reach: 220.0 + 40.0 * i as f32, color });
            self.burst(px, y, color, 14, 1.4);
        }
    }

    /// Screen-shake offset for this frame.
    pub fn shake_offset(&self) -> (f32, f32) {
        let k = if self.opts.shake { self.shake * self.intensity.min(1.2) } else { 0.0 };
        ((self.time * 91.0).sin() * k, (self.time * 127.0).cos() * k)
    }

    /// Sideways jitter for holographic displays while glitching.
    pub fn glitch_x(&self, seed: f32) -> f32 {
        ((self.time * 173.0 + seed * 91.0).sin() * 14.0 * self.glitch).round()
    }

    /// Fever: the screen edges burn while the combo is hot. `heat` is 0..1.
    pub fn draw_fever(&self, cv: &mut Canvas, heat: f32) {
        if heat <= 0.01 {
            return;
        }
        let beat = 0.7 + 0.3 * (self.time * 8.0).sin();
        let k = heat * beat * self.intensity.min(1.2);
        let (w, h) = (cv.w, cv.h);
        cv.halo(Rect::new(-40.0, 0.0, 20.0, h), 0.0, 150.0, alpha(hex(0xff2f8f), 0.34 * k));
        cv.halo(Rect::new(w + 20.0, 0.0, 20.0, h), 0.0, 150.0, alpha(hex(0x2fc8ff), 0.34 * k));
        for i in 0..7 {
            let f = i as f32;
            let y = (self.time * (260.0 + 70.0 * f) + f * 311.0).rem_euclid(h + 200.0) - 100.0;
            let x = if i % 2 == 0 { 10.0 + 9.0 * f } else { w - 10.0 - 9.0 * f };
            let c = if i % 2 == 0 { hex(0xff5fb0) } else { hex(0x6fe0ff) };
            cv.line((x, y), (x, y - 130.0), 2.0, alpha(glow(c, 2.0), 0.7 * k), alpha(c, 0.0));
        }
    }

    /// Ghosted combo counter. Draw before the notes so they always stay readable.
    pub fn draw_combo(&self, cv: &mut Canvas, cx: f32, cy: f32, combo: u32) {
        if combo < 3 || !self.opts.combo_ghost {
            return;
        }
        let heat = (combo as f32 / 100.0).min(1.0);
        let size = 130.0 * (1.0 + 0.16 * self.combo_pop);
        let top = alpha(mix(hex(0x8fdcff), hex(0xfff0a0), heat), 0.34 + 0.2 * self.combo_pop);
        let bottom = alpha(mix(hex(0x6a5cff), hex(0xff4f9a), heat), 0.30 + 0.2 * self.combo_pop);
        cv.text(&combo.to_string(), cx, cy, TextStyle::new(size, Font::Display, top).grad(bottom).slant(0.2).center());
        cv.text("COMBO", cx - 8.0, cy + size * 0.52, TextStyle::new(20.0, Font::Display, alpha(WHITE, 0.4)).slant(0.2).center());
    }

    /// Beams, rings, particles, flash. Drawn over the notes, all additive.
    pub fn draw_world(&self, cv: &mut Canvas, hit_y: f32, top_y: f32) {
        for b in &self.beams {
            let k = 1.0 - b.age / b.life;
            let h = (hit_y - top_y) * (0.35 + 0.45 * k);
            cv.beam(Rect::new(b.x - b.w * 0.5, hit_y - h, b.w, h), alpha(glow(b.color, 1.6), k * k * 0.85));
        }
        for r in &self.rings {
            if r.age < 0.0 {
                continue;
            }
            let k = r.age / r.life;
            let ease = 1.0 - (1.0 - k) * (1.0 - k);
            cv.ring(r.x, r.y, 6.0 + r.reach * ease, 3.5 * (1.0 - k) + 0.8, alpha(glow(r.color, 2.0), (1.0 - k) * 0.9), true);
        }
        for b in &self.bolts {
            let k = 1.0 - b.age / b.life;
            let flick = if ((b.age * 90.0) as i32) % 2 == 0 { 1.0 } else { 0.55 };
            for seg in b.pts.windows(2) {
                cv.line(seg[0], seg[1], 7.0, alpha(glow(b.color, 1.2), 0.35 * k * flick), alpha(b.color, 0.0));
                cv.line(seg[0], seg[1], 2.2, alpha(glow(WHITE, 2.6), k * flick), alpha(b.color, 0.0));
            }
        }
        for s in &self.slashes {
            let k = s.age / s.life;
            let reach = s.len * (1.0 - (1.0 - k).powi(3));
            let (dx, dy) = (s.rot.sin() * reach, -s.rot.cos() * reach);
            cv.line((s.x - dx, s.y - dy * 0.25), (s.x + dx, s.y + dy), 3.2 * (1.0 - k) + 0.6, alpha(glow(mix(s.color, WHITE, 0.6), 2.8), 1.0 - k), alpha(s.color, 0.0));
        }
        for p in &self.particles {
            let k = 1.0 - p.age / p.life;
            let speed = (p.vx * p.vx + p.vy * p.vy).sqrt();
            let rot = p.vy.atan2(p.vx);
            cv.spark(p.x, p.y, p.size * (0.5 + 0.5 * k), 1.0 + speed * 0.012, rot, alpha(glow(p.color, 2.4), k), alpha(p.color, 0.0));
        }
        if self.flash > 0.01 {
            let c = alpha(self.flash_color, self.flash * 0.3);
            cv.add(Rect::new(-50.0, -50.0, cv.w + 100.0, cv.h + 100.0), c, c);
        }
    }

    /// Judgment word and combo banner, additive so notes show through.
    pub fn draw_calls(&self, cv: &mut Canvas, cx: f32, y: f32) {
        if let Some((j, age)) = self.judge {
            let pop = 1.0 + 0.5 * (-age * 26.0).exp();
            let fade = (1.0 - ((age - 0.4) / 0.3).clamp(0.0, 1.0)).powi(2);
            let (a, b) = judgment_color(j);
            let word = match j {
                Judgment::Perfect => "PERFECT",
                Judgment::Great => "GREAT",
                Judgment::Good => "GOOD",
                Judgment::Miss => "MISS",
            };
            let mut st = TextStyle::new(44.0 * pop, Font::Display, alpha(glow(a, 1.5), fade)).grad(alpha(glow(b, 1.5), fade)).slant(0.2).center();
            st.additive = 0.55;
            cv.text(word, cx, y - age * 26.0, st);
        }
        if let Some((text, age)) = &self.banner {
            let slide = (1.0 - (age * 5.0).min(1.0)).powi(3) * 420.0;
            let fade = (1.0 - ((age - 1.0) / 0.5).clamp(0.0, 1.0)).powi(2);
            let band = Rect::new(-20.0, y - 150.0, cv.w + 40.0, 64.0);
            cv.add(band, [0.9, 0.2, 0.6, fade * 0.25], [0.2, 0.5, 1.0, fade * 0.25]);
            let mut st = TextStyle::new(46.0, Font::Display, alpha(glow(hex(0xfff6c0), 1.8), fade)).grad(alpha(glow(hex(0xff6fb5), 1.8), fade)).slant(0.22).center();
            st.additive = 0.4;
            cv.text(text, cx - slide, y - 118.0, st);
        }
    }
}
