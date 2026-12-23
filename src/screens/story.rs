//! The moving things in a song's own world (see `crate::story`): jellyfish, koi, bubbles and
//! the red thread between the hands in Drowning Love; snow, ice growing on the keys and
//! breaking glass in Frostbound. The places themselves are drawn by `gfx/story.wgsl`.

use crate::decor::Art;
use crate::gfx::text::Font;
use crate::gfx::{alpha, glow, hex, mix, Canvas, Rect, TextStyle, C, WHITE};
use crate::song::Hand;
use crate::story::{self, Tale};
use crate::worlds::{Section, PALETTES};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Bubble,
    Flame,
    Flake,
    Shard,
}

struct Bit {
    kind: Kind,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    size: f32,
    turn: f32,
    spin: f32,
    col: C,
}

/// Ice that has grown over a struck key: centre, key width, height, age, lean.
struct Spike {
    x: f32,
    kw: f32,
    tall: f32,
    age: f32,
    lean: f32,
    broke: bool,
}

const SPIKE_LIFE: f32 = 0.75;
const THREAD: u32 = 0xff2038;

pub struct StoryFx {
    pub tale: Tale,
    /// Where the piano strikes hard, and how far through them the song has got.
    accents: Vec<(f64, f32)>,
    heard: f64,
    /// Latest notes for the backdrop: x 0..1, age, strength, pitch 0..1.
    pub hits: [[f32; 4]; 8],
    next_hit: usize,
    /// Decaying 0..1 after an accent.
    pub ping: f32,
    bits: Vec<Bit>,
    spikes: Vec<Spike>,
    /// The two ends of the red thread (left hand, right hand): x, where it is heading, warmth.
    ends: [(f32, f32, f32); 2],
    pluck: f32,
    /// Seconds since the last break, and since the place last changed.
    since_drop: f32,
    since_place: f32,
    /// Height of the hit line, where the keys begin.
    floor: f32,
    seed: u32,
}

fn h1(n: f32) -> f32 {
    ((n * 12.9898).sin() * 43758.547).fract().abs()
}

impl StoryFx {
    pub fn new(tale: Tale, song: &crate::song::Song) -> Self {
        StoryFx { tale, accents: story::accents(&song.notes), heard: f64::MIN, hits: crate::gfx::NO_HITS, next_hit: 0, ping: 0.0, bits: Vec::new(), spikes: Vec::new(), ends: [(0.0, 0.0, 0.0); 2], pluck: 0.0, since_drop: 99.0, since_place: 0.0, floor: 600.0, seed: 0x2545_f491 }
    }

    /// Forgets everything in the air (the song starts over).
    pub fn clear(&mut self) {
        self.hits = crate::gfx::NO_HITS;
        self.bits.clear();
        self.spikes.clear();
        self.ping = 0.0;
        self.heard = f64::MIN;
        self.since_drop = 99.0;
        self.since_place = 0.0;
    }

    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    /// The accents that fell since the last call. Jumps through the song set nothing off.
    pub fn accents_until(&mut self, now: f64) -> Vec<f32> {
        let from = std::mem::replace(&mut self.heard, now);
        if now < from || now - from > 0.5 {
            return Vec::new();
        }
        let first = self.accents.partition_point(|a| a.0 <= from);
        self.accents[first..].iter().take_while(|a| a.0 <= now).map(|a| a.1).collect()
    }

    fn throw(&mut self, kind: Kind, x: f32, y: f32, n: usize, power: f32, col: C) {
        for _ in 0..n {
            let (a, b, c, d) = (self.rand(), self.rand(), self.rand(), self.rand());
            let bit = match kind {
                Kind::Bubble => Bit { kind, x: x + (a - 0.5) * 16.0, y, vx: (a - 0.5) * 90.0 * power, vy: -(70.0 + 260.0 * b) * power, age: 0.0, life: 0.8 + 1.6 * c, size: 3.0 + 9.0 * d * d, turn: a * 6.28, spin: 0.0, col },
                Kind::Flame => Bit { kind, x: x + (a - 0.5) * 14.0, y, vx: (a - 0.5) * 120.0 * power, vy: -(150.0 + 330.0 * b) * power, age: 0.0, life: 0.4 + 0.8 * c, size: 3.0 + 5.0 * d, turn: a * 6.28, spin: 0.0, col },
                Kind::Flake => Bit { kind, x, y, vx: (a - 0.5) * 180.0 * power, vy: -(40.0 + 150.0 * b) * power, age: 0.0, life: 0.7 + 0.9 * c, size: 14.0 + 22.0 * d, turn: a * 6.28, spin: (b - 0.5) * 3.0, col },
                Kind::Shard => {
                    let ang = -1.57 + (a - 0.5) * 2.9;
                    let v = (180.0 + 520.0 * b) * power;
                    Bit { kind, x, y, vx: ang.cos() * v, vy: ang.sin() * v, age: 0.0, life: 0.45 + 0.6 * c, size: 4.0 + 9.0 * d * d, turn: a * 6.28, spin: (c - 0.5) * 22.0, col }
                }
            };
            self.bits.push(bit);
        }
        if self.bits.len() > 700 {
            let cut = self.bits.len() - 700;
            self.bits.drain(0..cut);
        }
    }

    /// A note sounded: `x` is its key's centre, `kw` the key's width, `k` the effects level.
    pub fn note(&mut self, x: f32, kw: f32, w: f32, hit_y: f32, pitch: u8, hand: Hand, strength: f32, scene: u32, k: f32) {
        self.hits[self.next_hit] = [x / w, 0.0, 0.35 + 0.65 * strength, pitch as f32 / 127.0];
        self.next_hit = (self.next_hit + 1) % self.hits.len();
        self.floor = hit_y;
        let end = &mut self.ends[(hand == Hand::Right) as usize];
        *end = (if end.2 < 0.02 { x } else { end.0 }, x, 1.0);
        self.pluck = 1.0;
        let pal = PALETTES[scene as usize].map(hex);
        match self.tale {
            Tale::Drown if scene == story::FIRE => {
                self.throw(Kind::Flame, x, hit_y - 4.0, (7.0 * k) as usize, 0.7 + 0.6 * strength, pal[1]);
                self.throw(Kind::Bubble, x, hit_y - 4.0, (2.0 * k) as usize, 0.8, pal[3]);
            }
            Tale::Drown => self.throw(Kind::Bubble, x, hit_y - 4.0, (6.0 * k).ceil() as usize, 0.7 + 0.6 * strength, mix(pal[0], WHITE, 0.4)),
            Tale::Frost => {
                let lean = (self.rand() - 0.5) * 0.5;
                self.spikes.push(Spike { x, kw, tall: 34.0 + 60.0 * strength, age: 0.0, lean, broke: false });
                self.throw(Kind::Flake, x, hit_y - 6.0, (1.0 + k) as usize, 0.8, mix(pal[0], WHITE, 0.5));
            }
        }
    }

    /// The song breaks open.
    pub fn drop(&mut self, w: f32, hit_y: f32, scene: u32, k: f32) {
        self.since_drop = 0.0;
        self.ping = 1.0;
        let pal = PALETTES[scene as usize].map(hex);
        for i in 0..14 {
            let x = w * (i as f32 + 0.5) / 14.0;
            let (kind, n) = match self.tale {
                Tale::Drown if scene == story::FIRE => (Kind::Flame, 12.0),
                Tale::Drown => (Kind::Bubble, 10.0),
                Tale::Frost => (Kind::Shard, 11.0),
            };
            self.throw(kind, x, hit_y - 6.0, (n * k) as usize, 1.7, mix(pal[(i % 2) as usize], WHITE, 0.35));
        }
    }

    pub fn place_changed(&mut self) {
        self.since_place = 0.0;
    }

    pub fn update(&mut self, dt: f32, wind: f32) {
        for h in self.hits.iter_mut() {
            h[1] += dt;
        }
        self.ping *= (-dt * 4.0).exp();
        self.pluck *= (-dt * 3.5).exp();
        self.since_drop += dt;
        self.since_place += dt;
        for e in self.ends.iter_mut() {
            e.0 += (e.1 - e.0) * (1.0 - (-dt * 16.0).exp());
            e.2 *= (-dt * 0.55).exp();
        }
        let mut broken: Vec<(f32, f32, f32)> = Vec::new();
        for s in self.spikes.iter_mut() {
            s.age += dt;
            if s.age > SPIKE_LIFE * 0.75 && !s.broke {
                s.broke = true;
                broken.push((s.x, s.tall, s.kw));
            }
        }
        self.spikes.retain(|s| s.age < SPIKE_LIFE);
        for b in self.bits.iter_mut() {
            b.age += dt;
            b.turn += b.spin * dt;
            match b.kind {
                Kind::Bubble => {
                    b.vx = b.vx * (-dt * 1.5).exp() + (b.age * 5.0 + b.turn).sin() * 90.0 * dt;
                    b.vy -= 60.0 * dt;
                }
                Kind::Flame => {
                    b.vx += (b.age * 9.0 + b.turn).sin() * 300.0 * dt;
                    b.vy *= (-dt * 0.9).exp();
                }
                Kind::Flake => {
                    b.vx += (wind * 420.0 - b.vx * 1.2) * dt;
                    b.vy += (60.0 - b.vy) * 1.4 * dt;
                }
                Kind::Shard => b.vy += 900.0 * dt,
            }
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
        self.bits.retain(|b| b.age < b.life);
        self.shatter_spikes(broken);
    }

    fn shatter_spikes(&mut self, broken: Vec<(f32, f32, f32)>) {
        for (x, tall, _) in broken {
            let y = self.floor - tall * 0.5;
            self.throw(Kind::Shard, x, y, 4, 0.45, hex(0xd8f2ff));
        }
    }

    /// Creatures and weather behind the highway. `beat` is 0..1 through the beat.
    pub fn draw_back(&self, cv: &mut Canvas, sec: &Section, hit_y: f32, time: f32, beat: f32, wipe: f32, k: f32) {
        let w = cv.w;
        let pal = PALETTES[sec.palette].map(hex);
        let scene = sec.scene;
        match self.tale {
            Tale::Drown => {
                // Jellyfish climb the sides, squeezing once a beat.
                let shoal = if scene == story::ABYSS { 9 } else if scene == story::SINK { 4 } else { 0 };
                for i in 0..shoal {
                    let f = i as f32;
                    let rise = (time * (0.018 + 0.014 * h1(f + 0.3)) + h1(f + 5.1)).fract();
                    let near = h1(f + 2.2);
                    let side = if i % 2 == 0 { 0.03 + 0.21 * h1(f + 8.0) } else { 0.97 - 0.21 * h1(f + 8.0) };
                    let size = hit_y * (0.16 + 0.26 * near);
                    let (x, y) = (w * side + (time * 0.4 + f).sin() * 22.0, hit_y * (1.2 - 1.45 * rise));
                    let frame = ((beat + h1(f + 1.0) * 0.4) * 16.0) as usize;
                    let c = alpha(mix(pal[i % 2], pal[3], 0.25 * h1(f + 3.0)), (0.75 + 0.35 * near + 0.6 * self.ping) * k * wipe);
                    cv.spark(x, y, size * 0.52, 1.0, 0.0, alpha(pal[i % 2], 0.24 * k * wipe), alpha(pal[i % 2], 0.0));
                    cv.sprite(Art::Jelly, frame, x, y, size, 0.12 * (time * 0.5 + f * 2.0).sin(), c, true);
                }
                // Two koi, one red and one white, forever circling each other.
                let pair = match scene {
                    s if s == story::SHORE => Some((0.80, 0.25, 0.10, 0.70)),
                    s if s == story::SINK => Some((0.48, 0.42, 0.30, 0.45)),
                    s if s == story::MAEL => Some((0.48, 0.30, 0.34, 1.9)),
                    _ => None,
                };
                if let Some((cy, rx, ry, speed)) = pair {
                    for i in 0..2 {
                        let a = time * speed + i as f32 * std::f32::consts::PI;
                        let (x, y) = (w * 0.5 + a.cos() * rx * w, hit_y * (cy + ry * a.sin()));
                        let turn = (a.cos() * ry * hit_y).atan2(-a.sin() * rx * w);
                        let size = hit_y * (0.20 + 0.05 * a.sin());
                        let c = if i == 0 { hex(0xff4a3a) } else { hex(0xf4f6ff) };
                        let frame = ((time * (0.9 + speed * 0.5)).fract() * 16.0) as usize;
                        for (lag, fade) in [(0.10, 0.18), (0.05, 0.32), (0.0, 0.9)] {
                            let b = a - lag * (1.0 + 0.2 / speed);
                            let (gx, gy) = if lag == 0.0 { (x, y) } else { (w * 0.5 + b.cos() * rx * w, hit_y * (cy + ry * b.sin())) };
                            cv.sprite(Art::Koi, frame, gx, gy, size, turn, alpha(c, fade * k * wipe), true);
                        }
                    }
                }
                if scene == story::FIRE {
                    // Paper lanterns drifting out on the tide.
                    for i in 0..14 {
                        let f = i as f32;
                        let z = (h1(f + 0.7) + time * 0.012).fract();
                        let x = w * (h1(f + 4.0) + 0.02 * (time * 0.3 + f).sin());
                        let y = hit_y * (0.99 - 0.30 * z) + (time * 1.3 + f * 2.0).sin() * 3.0;
                        let s = 26.0 * (1.15 - 0.85 * z);
                        let flick = 0.8 + 0.2 * (time * 9.0 + f * 5.0).sin() + 0.5 * self.ping;
                        let c = mix(pal[0], pal[1], h1(f + 9.0));
                        cv.halo(Rect::new(x - s * 0.5, y - s * 1.3, s, s * 1.3), 3.0, s * 1.6, alpha(c, 0.30 * flick * k * wipe));
                        cv.grad(Rect::new(x - s * 0.5, y - s * 1.3, s, s * 1.3), 3.0, alpha(c, 0.55 * wipe), alpha(glow(pal[3], 1.3 * flick), 0.85 * wipe));
                        cv.line((x, y), (x, y + s * 1.8), s * 0.45, alpha(c, 0.35 * flick * wipe), alpha(c, 0.0));
                    }
                }
                // Bubbles always finding their way up.
                if scene != story::FIRE && scene != story::SHORE {
                    for i in 0..26 {
                        let f = i as f32;
                        let up = (time * (0.05 + 0.10 * h1(f + 0.9)) + h1(f + 6.0)).fract();
                        let x = w * h1(f + 11.0) + (time * 1.4 + f * 3.0 + up * 9.0).sin() * 12.0;
                        self.bubble(cv, x, hit_y * (1.02 - 1.05 * up), 2.5 + 9.0 * h1(f + 13.0).powi(2), alpha(pal[3], 0.55 * (1.0 - up) * k * wipe));
                    }
                }
                self.heart(cv, w * 0.5, hit_y * 0.46, hit_y * 0.36, k);
            }
            Tale::Frost => {
                // A great crystal grows through each new place, then hangs there turning.
                let g = (self.since_place / 5.0).min(1.0);
                let calm = 0.13 + 0.10 * self.ping;
                cv.sprite(Art::Snow, (g * 15.0) as usize, w * 0.5, hit_y * 0.44, hit_y * 1.15, time * 0.03, alpha(pal[0], (calm + 0.35 * (1.0 - g)) * k * wipe), true);
                // Crystals falling at every distance; the harder the wind, the flatter they fly.
                let wind = sec.energy * sec.energy * if scene == story::BLIZZARD { 1.0 } else { 0.25 };
                let n = 26 + (34.0 * wind) as usize;
                for i in 0..n {
                    let f = i as f32;
                    let near = h1(f + 0.4);
                    let fall = (time * (0.035 + 0.06 * near + 0.18 * wind) + h1(f + 3.0)).fract();
                    let across = (h1(f + 7.0) + time * wind * (0.15 + 0.35 * near) + 0.02 * (time * 0.7 + f).sin()).fract();
                    let size = hit_y * (0.018 + 0.055 * near * near);
                    let turn = time * (0.3 + h1(f + 5.0)) * if i % 2 == 0 { 1.0 } else { -1.0 };
                    cv.sprite(Art::Snow, 9 + i % 7, w * (across * 1.1 - 0.05), hit_y * (fall * 1.1 - 0.05), size * 2.0, turn, alpha(mix(pal[0], WHITE, near), (0.25 + 0.45 * near) * k * wipe), true);
                }
                // The break: glass bursting outward, one pane after another.
                for (i, (px, py, big, late)) in [(0.5, 0.42, 1.9, 0.0), (0.2, 0.55, 1.0, 0.10), (0.8, 0.50, 1.1, 0.16), (0.5, 0.75, 1.3, 0.24)].into_iter().enumerate() {
                    let u = (self.since_drop - late) / 1.5;
                    if (0.0..1.0).contains(&u) {
                        cv.sprite(Art::Shatter, (u * 16.0) as usize, w * px, hit_y * py, hit_y * big, i as f32 * 1.3, alpha(mix(pal[i % 2], WHITE, 0.5), 0.95 * k), true);
                    }
                }
            }
        }
    }

    /// The thread's heart: drawn in one stroke when the song breaks open, then let go.
    fn heart(&self, cv: &mut Canvas, cx: f32, cy: f32, r: f32, k: f32) {
        let t = self.since_drop;
        if t > 2.6 {
            return;
        }
        let drawn = (t / 0.7).min(1.0);
        let fade = (1.0 - (t - 1.5).max(0.0) / 1.1).powi(2);
        let beat = 1.0 + 0.07 * (-((t * 2.2).fract()) * 6.0).exp();
        let at = |u: f32| {
            let a = std::f32::consts::PI + (u - 0.5) * std::f32::consts::TAU;
            let (x, y) = (16.0 * a.sin().powi(3), 13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos());
            let loose = (t - 1.4).max(0.0) * 26.0 * (u * 37.0 + t * 5.0).sin();
            (cx + x / 16.0 * r * beat + loose, cy - y / 16.0 * r * beat + loose * 0.6)
        };
        let n = 90;
        for i in 0..(n as f32 * drawn) as usize {
            let (a, b) = (at((i as f32 - 0.6) / n as f32), at((i as f32 + 1.6) / n as f32));
            cv.line(a, b, 20.0, alpha(hex(THREAD), 0.55 * fade * k), alpha(hex(THREAD), 0.0));
            cv.line(a, b, 5.0, alpha(glow(hex(0xff7080), 2.4), fade), alpha(hex(THREAD), 0.0));
        }
        if drawn < 1.0 {
            let p = at(drawn);
            cv.spark(p.0, p.1, 34.0, 1.0, 0.0, alpha(glow(WHITE, 2.4), 0.9), alpha(hex(THREAD), 0.0));
        }
    }

    fn bubble(&self, cv: &mut Canvas, x: f32, y: f32, r: f32, c: C) {
        cv.ring(x, y, r, (r * 0.16).max(1.0), c, true);
        cv.spark(x - r * 0.35, y - r * 0.38, r * 0.42, 1.0, 0.0, alpha(glow(WHITE, 1.6), c[3]), alpha(c, 0.0));
    }

    /// Between the floor and the notes: the thread tying the hands together, or ice on the keys.
    pub fn draw_floor(&self, cv: &mut Canvas, hit_y: f32, time: f32, k: f32, burning: bool) {
        match self.tale {
            Tale::Drown => {
                let ((x0, _, a0), (x1, _, a1)) = (self.ends[0], self.ends[1]);
                let warm = a0.min(a1).min(1.0);
                if warm < 0.03 {
                    return;
                }
                let span = (x1 - x0).abs();
                let col = if burning { hex(0xff7a20) } else { hex(THREAD) };
                let at = |u: f32| {
                    let bow = 4.0 * u * (1.0 - u);
                    let hum = (u * std::f32::consts::PI * 5.0).sin() * (time * 38.0).sin() * 9.0 * self.pluck;
                    let sway = (u * 7.0 - time * 1.8).sin() * 9.0 * bow;
                    (x0 + (x1 - x0) * u, hit_y - 5.0 - bow * (22.0 + span * 0.16) + (hum + sway) * bow.sqrt())
                };
                let n = 44;
                for i in 0..n {
                    let (a, b) = (at((i as f32 - 0.6) / n as f32), at((i as f32 + 1.6) / n as f32));
                    cv.line(a, b, 9.0, alpha(col, (0.22 + 0.3 * self.pluck) * warm * k), alpha(col, 0.0));
                    cv.line(a, b, 2.4, alpha(glow(mix(col, WHITE, 0.25), 1.8), 0.9 * warm), alpha(col, 0.0));
                }
                for (x, a) in [(x0, a0), (x1, a1)] {
                    // Tied in a loop round each key.
                    cv.ring(x, hit_y - 6.0, 9.0, 2.0, alpha(glow(col, 1.8), 0.9 * a.min(1.0)), true);
                }
            }
            Tale::Frost => {
                for s in &self.spikes {
                    let grow = 1.0 - (1.0 - (s.age / 0.14).min(1.0)).powi(3);
                    let fade = if s.broke { (1.0 - (s.age / SPIKE_LIFE - 0.75) / 0.25).max(0.0) } else { 1.0 } * k.min(1.0);
                    for i in 0..5 {
                        let f = i as f32 - 2.0;
                        let tall = s.tall * grow * (1.0 - 0.17 * f.abs());
                        let (bx, lean) = (s.x + f * s.kw * 0.28, f * 0.30 + s.lean);
                        let tip = (bx + tall * lean, hit_y - tall);
                        let half = s.kw * 0.17;
                        for (dx, a) in [(-half, 0.85), (half, 0.45)] {
                            cv.line((bx + dx, hit_y), tip, 1.8, alpha(glow(hex(0xc8ecff), 1.5), a * fade), alpha(hex(0x80c8ff), 0.0));
                        }
                        cv.line((bx, hit_y), tip, half * 1.7, alpha(hex(0x8fd8ff), 0.26 * fade), alpha(hex(0x8fd8ff), 0.0));
                        cv.spark(tip.0, tip.1, 5.0, 1.0, 0.0, alpha(glow(WHITE, 2.2), 0.7 * fade), alpha(WHITE, 0.0));
                    }
                }
            }
        }
    }

    /// Whatever is in the air in front of the notes. Nothing is drawn over the piano.
    pub fn draw_air(&self, cv: &mut Canvas, hit_y: f32, k: f32) {
        for b in &self.bits {
            if b.y > hit_y - 2.0 {
                continue;
            }
            let u = b.age / b.life;
            let fade = (1.0 - u * u) * k.min(1.0);
            match b.kind {
                Kind::Bubble => self.bubble(cv, b.x, b.y, b.size * (0.7 + 0.5 * u), alpha(b.col, 0.75 * fade)),
                Kind::Flame => cv.spark(b.x, b.y, b.size * (1.6 - u), 1.8, b.vy.atan2(b.vx), alpha(glow(mix(hex(0xfff0b0), hex(0xff4010), u), 2.0), fade), alpha(hex(0xff3010), 0.0)),
                Kind::Flake => cv.sprite(Art::Snow, (4.0 + 11.0 * (u * 3.0).min(1.0)) as usize, b.x, b.y, b.size * 1.6, b.turn, alpha(b.col, 0.8 * fade), true),
                Kind::Shard => {
                    // A sliver turning in the light: bright when it faces us.
                    let face = (b.turn * 1.7).cos().abs();
                    let (dx, dy) = (b.turn.cos() * b.size * 1.6, b.turn.sin() * b.size * 1.6);
                    cv.line((b.x - dx, b.y - dy), (b.x + dx, b.y + dy), b.size * (0.25 + 0.6 * face), alpha(glow(b.col, 1.0 + 1.2 * face), (0.35 + 0.65 * face) * fade), alpha(b.col, 0.0));
                }
            }
        }
    }

    /// The name of the place, brushed down both sides as the song arrives there.
    pub fn draw_name(&self, cv: &mut Canvas, sec: &Section, hit_y: f32) {
        let t = self.since_place;
        if t > 3.4 || sec.drop {
            return;
        }
        let pal = PALETTES[sec.palette].map(hex);
        let size = hit_y * 0.15;
        for (n, ch) in story::word(sec.scene, sec.drop).chars().enumerate() {
            let own = t - 0.16 * n as f32;
            let a = (own / 0.35).clamp(0.0, 1.0) * ((3.4 - t) / 0.9).clamp(0.0, 1.0) * 0.6;
            let y = hit_y * 0.36 + size * 1.08 * n as f32 + (1.0 - (own / 0.5).clamp(0.0, 1.0)).powi(2) * 26.0;
            for x in [cv.w * 0.07, cv.w * 0.93] {
                cv.text(&ch.to_string(), x, y, TextStyle::new(size, Font::Display, alpha(WHITE, a)).grad(alpha(pal[0], a)).center());
            }
        }
    }
}
