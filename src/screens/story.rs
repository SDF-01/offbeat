//! Plays a song's own world (see `crate::story`): runs its little script, which draws the
//! moving things, and flies its particles. The places themselves are drawn by its shader.
//!
//! The script comes from whoever made the song, so it is kept to drawing: it cannot load
//! anything, wait, or run for long, and if it goes wrong it is switched off and the song
//! plays on.

use crate::gfx::text::Font;
use crate::gfx::{alpha, glow, hex, mix, Canvas, Rect, TextStyle, C, WHITE};
use crate::song::{Hand, Song};
use crate::story::{self, Look, Particle, Place, Sheet, World};
use crate::worlds::Section;
use rhai::packages::Package;
use rhai::{CallFnOptions, Dynamic, Engine, EvalAltResult, Map, Scope, AST};
use std::cell::RefCell;
use std::rc::Rc;

/// Shapes one frame of a script may draw, and particles in the air at once.
const MAX_SHAPES: usize = 6000;
const MAX_BITS: usize = 700;
/// Steps a script may take in one call.
const MAX_STEPS: u64 = 400_000;

enum Shape {
    Sprite([f32; 4], f32, f32, f32, f32, C),
    Decor(crate::decor::Art, usize, f32, f32, f32, f32, C),
    Spark(f32, f32, f32, f32, f32, C, C),
    Line((f32, f32), (f32, f32), f32, C, C),
    Ring(f32, f32, f32, f32, C),
    Halo(Rect, f32, f32, C),
    Block(Rect, f32, C, C),
    Text(String, f32, f32, f32, C),
}

/// What a script has asked for during one call.
struct Board {
    sheet: Sheet,
    kinds: Vec<(String, Particle)>,
    shapes: Vec<Shape>,
    bits: Vec<Bit>,
    seed: u32,
}

struct Bit {
    kind: usize,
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

type Fail = Box<EvalAltResult>;
/// A colour, as scripts hold it.
#[derive(Clone, Copy)]
struct Ink(C);

/// Any number a script passes, whole or not. What is not a sensible number counts as 0.
fn num(d: &Dynamic) -> f32 {
    let v = d.as_float().map(|f| f as f32).or_else(|_| d.as_int().map(|i| i as f32)).unwrap_or(0.0);
    if v.is_finite() { v.clamp(-1e6, 1e6) } else { 0.0 }
}

fn hash1(n: f32) -> f32 {
    ((n * 12.9898).sin() * 43758.547).fract().abs()
}

impl Board {
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    fn put(&mut self, s: Shape) -> Result<(), Fail> {
        if self.shapes.len() >= MAX_SHAPES {
            return Err("too many shapes in one frame".into());
        }
        self.shapes.push(s);
        Ok(())
    }

    fn sprite(&mut self, name: &str, frame: i64, p: [f32; 4], col: C) -> Result<(), Fail> {
        let [x, y, size, turn] = p;
        if let Some(uv) = self.sheet.uv(name, frame) {
            return self.put(Shape::Sprite(uv, x, y, size, turn, col));
        }
        match crate::decor::Art::ALL.into_iter().find(|a| a.name() == name) {
            Some(a) => self.put(Shape::Decor(a, frame.rem_euclid(a.frames() as i64) as usize, x, y, size, turn, col)),
            None => Err(format!("there is no picture called \"{name}\"").into()),
        }
    }

    fn throw(&mut self, kind: &str, x: f32, y: f32, n: usize, power: f32, col: C) -> Result<(), Fail> {
        let kind = self.kinds.iter().position(|k| k.0 == kind).ok_or_else(|| format!("there is no particle called \"{kind}\""))?;
        let p = self.kinds[kind].1.clone();
        for _ in 0..n.min(MAX_BITS) {
            let mut pick = |r: [f32; 2]| r[0] + (r[1] - r[0]) * self.rand();
            let (vx, vy) = match p.angle {
                Some(a) => {
                    let (a, v) = (pick(a), pick(p.speed));
                    (a.cos() * v, a.sin() * v)
                }
                None => (pick(p.vx), pick(p.vy)),
            };
            // Mostly small, a few big.
            let big = pick([0.0, 1.0]).powi(2);
            let bit = Bit { kind, x: x + pick([-0.5, 0.5]) * p.scatter, y, vx: vx * power, vy: vy * power, age: 0.0, life: pick(p.life).max(0.02), size: p.size[0] + (p.size[1] - p.size[0]) * big, turn: pick([0.0, 6.28]), spin: pick(p.spin), col };
            self.bits.push(bit);
        }
        if self.bits.len() > MAX_BITS {
            let cut = self.bits.len() - MAX_BITS;
            self.bits.drain(0..cut);
        }
        Ok(())
    }
}

/// The language scripts are written in: arithmetic, lists and maps, and the drawing calls.
fn engine(board: &Rc<RefCell<Board>>) -> Engine {
    let mut e = Engine::new_raw();
    // Picked one by one: the standard set also has `sleep`.
    rhai::packages::ArithmeticPackage::new().register_into_engine(&mut e);
    rhai::packages::LogicPackage::new().register_into_engine(&mut e);
    rhai::packages::BasicMathPackage::new().register_into_engine(&mut e);
    rhai::packages::BasicIteratorPackage::new().register_into_engine(&mut e);
    rhai::packages::BasicArrayPackage::new().register_into_engine(&mut e);
    rhai::packages::BasicMapPackage::new().register_into_engine(&mut e);
    rhai::packages::BasicStringPackage::new().register_into_engine(&mut e);
    e.disable_symbol("eval");
    e.set_max_operations(MAX_STEPS).set_max_call_levels(16).set_max_expr_depths(64, 64).set_max_array_size(2000).set_max_map_size(400).set_max_string_size(2000).set_max_variables(400).set_max_functions(200);

    e.register_type_with_name::<Ink>("Color");
    e.register_fn("hex", |s: &str| -> Result<Ink, Fail> { u32::from_str_radix(s.trim_start_matches('#'), 16).map(|v| Ink(hex(v))).map_err(|_| format!("\"{s}\" is not a colour").into()) });
    e.register_fn("mix", |a: Ink, b: Ink, t: Dynamic| Ink(mix(a.0, b.0, num(&t))));
    e.register_fn("mix", |a: f64, b: f64, t: f64| a + (b - a) * t);
    e.register_fn("fade", |a: Ink, t: Dynamic| Ink(alpha(a.0, num(&t).max(0.0))));
    e.register_fn("glow", |a: Ink, t: Dynamic| Ink(glow(a.0, num(&t).clamp(0.0, 8.0))));
    e.register_fn("fract", |a: f64| a.fract());
    e.register_fn("hash", |a: Dynamic| hash1(num(&a)) as f64);
    e.register_fn("clamp", |v: Dynamic, a: Dynamic, b: Dynamic| num(&v).max(num(&a)).min(num(&b)) as f64);
    e.register_fn("atan2", |y: f64, x: f64| y.atan2(x));
    let b = board.clone();
    e.register_fn("rand", move || b.borrow_mut().rand() as f64);
    let b = board.clone();
    e.register_fn("sprite", move |name: &str, frame: Dynamic, x: Dynamic, y: Dynamic, size: Dynamic, turn: Dynamic, c: Ink| b.borrow_mut().sprite(name, num(&frame).floor() as i64, [num(&x), num(&y), num(&size), num(&turn)], c.0));
    let b = board.clone();
    e.register_fn("spark", move |x: Dynamic, y: Dynamic, r: Dynamic, stretch: Dynamic, turn: Dynamic, core: Ink, edge: Ink| b.borrow_mut().put(Shape::Spark(num(&x), num(&y), num(&r), num(&stretch), num(&turn), core.0, edge.0)));
    let b = board.clone();
    e.register_fn("line", move |x0: Dynamic, y0: Dynamic, x1: Dynamic, y1: Dynamic, width: Dynamic, core: Ink, edge: Ink| b.borrow_mut().put(Shape::Line((num(&x0), num(&y0)), (num(&x1), num(&y1)), num(&width), core.0, edge.0)));
    // Lines taper off at both ends, so the pieces of a curve have to overlap to read as one.
    let b = board.clone();
    e.register_fn("curve", move |points: rhai::Array, width: Dynamic, core: Ink, edge: Ink| -> Result<(), Fail> {
        let at = |d: &Dynamic| -> Option<(f32, f32)> { d.read_lock::<rhai::Array>().filter(|p| p.len() == 2).map(|p| (num(&p[0]), num(&p[1]))) };
        let pts: Vec<(f32, f32)> = points.iter().map(at).collect::<Option<_>>().ok_or("a curve is a list of [x, y] points")?;
        for p in pts.windows(2) {
            let (dx, dy) = ((p[1].0 - p[0].0) * 0.6, (p[1].1 - p[0].1) * 0.6);
            b.borrow_mut().put(Shape::Line((p[0].0 - dx, p[0].1 - dy), (p[1].0 + dx, p[1].1 + dy), num(&width), core.0, edge.0))?;
        }
        Ok(())
    });
    let b = board.clone();
    e.register_fn("ring", move |x: Dynamic, y: Dynamic, r: Dynamic, width: Dynamic, c: Ink| b.borrow_mut().put(Shape::Ring(num(&x), num(&y), num(&r), num(&width), c.0)));
    let b = board.clone();
    e.register_fn("halo", move |x: Dynamic, y: Dynamic, w: Dynamic, h: Dynamic, round: Dynamic, soft: Dynamic, c: Ink| b.borrow_mut().put(Shape::Halo(Rect::new(num(&x), num(&y), num(&w), num(&h)), num(&round), num(&soft), c.0)));
    let b = board.clone();
    e.register_fn("block", move |x: Dynamic, y: Dynamic, w: Dynamic, h: Dynamic, round: Dynamic, top: Ink, bottom: Ink| b.borrow_mut().put(Shape::Block(Rect::new(num(&x), num(&y), num(&w), num(&h)), num(&round), top.0, bottom.0)));
    let b = board.clone();
    e.register_fn("write", move |s: &str, x: Dynamic, y: Dynamic, size: Dynamic, c: Ink| b.borrow_mut().put(Shape::Text(s.chars().take(60).collect(), num(&x), num(&y), num(&size).clamp(4.0, 400.0), c.0)));
    let b = board.clone();
    e.register_fn("emit", move |kind: &str, x: Dynamic, y: Dynamic, n: Dynamic, power: Dynamic, c: Ink| b.borrow_mut().throw(kind, num(&x), num(&y), num(&n).max(0.0) as usize, num(&power), c.0));
    e
}

struct Actors {
    engine: Engine,
    ast: AST,
    /// What the script remembers between calls (`this`).
    state: Dynamic,
}

/// The moment being drawn, as scripts see it.
#[derive(Clone, Copy)]
pub struct Now {
    pub w: f32,
    /// Height of the hit line, where the keys begin.
    pub hit_y: f32,
    pub time: f32,
    /// 0..1 through the beat.
    pub beat: f32,
    /// 0..1 as this place opens over the last one.
    pub wipe: f32,
    /// Effects level.
    pub k: f32,
}

pub struct StoryFx {
    pub places: Vec<Place>,
    pub own_hits: bool,
    /// Where the piano strikes hard, and how far through them the song has got.
    accents: Vec<(f64, f32)>,
    heard: f64,
    /// Latest notes for the backdrop: x 0..1, age, strength, pitch 0..1.
    pub hits: [[f32; 4]; 8],
    next_hit: usize,
    /// Decaying 0..1 after an accent.
    pub ping: f32,
    /// Seconds since the last break, and since the place last changed.
    since_drop: f32,
    since_place: f32,
    dt: f32,
    board: Rc<RefCell<Board>>,
    actors: Option<Actors>,
    /// What went wrong with the script, to be told once.
    pub trouble: Option<String>,
}

impl StoryFx {
    /// Takes a world to play. Its shader and artwork go to the renderer separately.
    pub fn new(world: World, song: &Song) -> Self {
        let sheet = world.sheet;
        let board = Rc::new(RefCell::new(Board { sheet, kinds: world.particles, shapes: Vec::new(), bits: Vec::new(), seed: 0x2545_f491 }));
        let mut fx = StoryFx { places: world.places, own_hits: world.own_hits, accents: story::accents(&song.notes), heard: f64::MIN, hits: crate::gfx::NO_HITS, next_hit: 0, ping: 0.0, since_drop: 99.0, since_place: 0.0, dt: 0.0, board, actors: None, trouble: None };
        if let Some(src) = &world.script {
            let engine = engine(&fx.board);
            match engine.compile(src) {
                Ok(ast) => fx.actors = Some(Actors { engine, ast, state: Dynamic::from_map(Map::new()) }),
                Err(e) => fx.trouble = Some(format!("actors.rhai: {e}")),
            }
        }
        fx.call("start", &mut Scope::new());
        fx
    }

    /// Forgets everything in the air (the song starts over).
    pub fn clear(&mut self) {
        self.hits = crate::gfx::NO_HITS;
        self.board.borrow_mut().bits.clear();
        self.ping = 0.0;
        self.heard = f64::MIN;
        self.since_drop = 99.0;
        self.since_place = 0.0;
        if let Some(a) = self.actors.as_mut() {
            a.state = Dynamic::from_map(Map::new());
        }
        self.call("start", &mut Scope::new());
    }

    /// Runs one of the script's functions, when it has it.
    fn call(&mut self, name: &str, scope: &mut Scope) {
        let Some(a) = self.actors.as_mut() else { return };
        if !a.ast.iter_functions().any(|f| f.name == name && f.params.is_empty()) {
            return;
        }
        let opts = CallFnOptions::new().eval_ast(false).bind_this_ptr(&mut a.state);
        if let Err(e) = a.engine.call_fn_with_options::<Dynamic>(opts, scope, &a.ast, name, ()) {
            self.trouble = Some(format!("actors.rhai: {e}"));
            self.actors = None;
            self.board.borrow_mut().shapes.clear();
        }
    }

    fn scope(&self, now: &Now, sec: &Section) -> Scope<'static> {
        let mut s = Scope::new();
        for (name, v) in [("w", now.w), ("h", now.hit_y), ("time", now.time), ("dt", self.dt), ("beat", now.beat), ("wipe", now.wipe), ("k", now.k), ("ping", self.ping), ("power", sec.energy), ("since_place", self.since_place), ("since_drop", self.since_drop), ("PI", std::f32::consts::PI)] {
            s.push_constant(name, v as f64);
        }
        for (name, c) in ["c0", "c1", "c2", "c3"].into_iter().zip(sec.colors) {
            s.push_constant(name, Ink(hex(c)));
        }
        s.push_constant("white", Ink(WHITE));
        s.push_constant("place", self.places.get(sec.palette).map_or(String::new(), |p| p.id.clone()));
        s
    }

    fn act(&mut self, name: &str, cv: &mut Canvas, now: &Now, sec: &Section) {
        let mut scope = self.scope(now, sec);
        self.call(name, &mut scope);
        for shape in self.board.borrow_mut().shapes.drain(..) {
            match shape {
                Shape::Sprite(uv, x, y, size, turn, c) => cv.song_sprite(uv, x, y, size, turn, c),
                Shape::Decor(a, f, x, y, size, turn, c) => cv.sprite(a, f, x, y, size, turn, c, true),
                Shape::Spark(x, y, r, len, turn, a, b) => cv.spark(x, y, r, len, turn, a, b),
                Shape::Line(a, b, w, c, d) => cv.line(a, b, w, c, d),
                Shape::Ring(x, y, r, w, c) => cv.ring(x, y, r, w, c, true),
                Shape::Halo(r, round, soft, c) => cv.halo(r, round, soft, c),
                Shape::Block(r, round, a, b) => cv.grad(r, round, a, b),
                Shape::Text(s, x, y, size, c) => drop(cv.text(&s, x, y, TextStyle::new(size, Font::Display, c).center())),
            }
        }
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

    /// A note sounded: `x` is its key's centre, `kw` the key's width.
    pub fn note(&mut self, x: f32, kw: f32, pitch: u8, hand: Hand, strength: f32, now: &Now, sec: &Section) {
        self.hits[self.next_hit] = [x / now.w, 0.0, 0.35 + 0.65 * strength, pitch as f32 / 127.0];
        self.next_hit = (self.next_hit + 1) % self.hits.len();
        let mut scope = self.scope(now, sec);
        for (name, v) in [("x", x), ("key", kw), ("strength", strength)] {
            scope.push_constant(name, v as f64);
        }
        scope.push_constant("pitch", pitch as i64);
        scope.push_constant("right", hand == Hand::Right);
        self.call("note", &mut scope);
        self.board.borrow_mut().shapes.clear();
    }

    /// The song breaks open.
    pub fn drop(&mut self, now: &Now, sec: &Section) {
        self.since_drop = 0.0;
        self.ping = 1.0;
        let mut scope = self.scope(now, sec);
        self.call("drop", &mut scope);
        self.board.borrow_mut().shapes.clear();
    }

    pub fn place_changed(&mut self) {
        self.since_place = 0.0;
    }

    pub fn update(&mut self, dt: f32, wind: f32) {
        self.dt = dt;
        for h in self.hits.iter_mut() {
            h[1] += dt;
        }
        self.ping *= (-dt * 4.0).exp();
        self.since_drop += dt;
        self.since_place += dt;
        let board = &mut *self.board.borrow_mut();
        for b in board.bits.iter_mut() {
            let p = &board.kinds[b.kind].1;
            b.age += dt;
            b.turn += b.spin * dt;
            b.vx += (wind * p.wind - b.vx) * (1.0 - (-dt * p.drag[0]).exp()) + (b.age * p.wobble[1] + b.turn).sin() * p.wobble[0] * dt;
            b.vy += (p.fall - b.vy) * (1.0 - (-dt * p.drag[1]).exp()) + p.gravity * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
        board.bits.retain(|b| b.age < b.life);
    }

    /// Creatures and weather behind the highway.
    pub fn draw_back(&mut self, cv: &mut Canvas, now: &Now, sec: &Section) {
        self.act("back", cv, now, sec);
    }

    /// Between the floor and the notes.
    pub fn draw_floor(&mut self, cv: &mut Canvas, now: &Now, sec: &Section) {
        self.act("floor", cv, now, sec);
    }

    /// Whatever is in the air in front of the notes. No particle is drawn over the piano.
    pub fn draw_air(&mut self, cv: &mut Canvas, now: &Now, sec: &Section) {
        self.act("front", cv, now, sec);
        let board = self.board.borrow();
        for b in &board.bits {
            if b.y > now.hit_y - 2.0 {
                continue;
            }
            let p = &board.kinds[b.kind].1;
            let u = b.age / b.life;
            let fade = (1.0 - u * u) * now.k.min(1.0) * p.opacity;
            let size = b.size * (p.grow[0] + (p.grow[1] - p.grow[0]) * u);
            match p.look {
                Look::Bubble => {
                    let c = alpha(b.col, fade);
                    cv.ring(b.x, b.y, size, (size * 0.16).max(1.0), c, true);
                    cv.spark(b.x - size * 0.35, b.y - size * 0.38, size * 0.42, 1.0, 0.0, alpha(glow(WHITE, 1.6), c[3]), alpha(c, 0.0));
                }
                Look::Spark => {
                    let (c, edge) = p.ramp_colors.map_or((b.col, b.col), |[from, to]| (mix(hex(from), hex(to), u), hex(to)));
                    cv.spark(b.x, b.y, size, 1.8, b.vy.atan2(b.vx), alpha(glow(c, 2.0), fade), alpha(edge, 0.0));
                }
                Look::Sprite => {
                    let frame = p.frames[0] + (p.frames[1] - p.frames[0]) * (u / p.quick.max(0.01)).min(1.0);
                    if let Some(uv) = board.sheet.uv(&p.art, frame as i64) {
                        cv.song_sprite(uv, b.x, b.y, size, b.turn, alpha(b.col, fade));
                    }
                }
                Look::Sliver => {
                    // Turning in the light: bright when it faces us.
                    let face = (b.turn * 1.7).cos().abs();
                    let (dx, dy) = (b.turn.cos() * size * 1.6, b.turn.sin() * size * 1.6);
                    cv.line((b.x - dx, b.y - dy), (b.x + dx, b.y + dy), size * (0.25 + 0.6 * face), alpha(glow(b.col, 1.0 + 1.2 * face), (0.35 + 0.65 * face) * fade), alpha(b.col, 0.0));
                }
            }
        }
    }

    /// The name of the place, brushed down both sides as the song arrives there.
    pub fn draw_name(&self, cv: &mut Canvas, sec: &Section, hit_y: f32) {
        let t = self.since_place;
        let Some(place) = self.places.get(sec.palette).filter(|_| t <= 3.4 && !sec.drop) else { return };
        let size = hit_y * 0.15;
        for (n, ch) in place.name.chars().enumerate() {
            let own = t - 0.16 * n as f32;
            let a = (own / 0.35).clamp(0.0, 1.0) * ((3.4 - t) / 0.9).clamp(0.0, 1.0) * 0.6;
            let y = hit_y * 0.36 + size * 1.08 * n as f32 + (1.0 - (own / 0.5).clamp(0.0, 1.0)).powi(2) * 26.0;
            for x in [cv.w * 0.07, cv.w * 0.93] {
                cv.text(&ch.to_string(), x, y, TextStyle::new(size, Font::Display, alpha(WHITE, a)).grad(alpha(hex(sec.colors[0]), a)).center());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Song {
        Song { title: "x".into(), notes: Vec::new(), duration: 100.0, bars: vec![0.0] }
    }

    fn board(sheet: Sheet, kinds: Vec<(String, Particle)>) -> Rc<RefCell<Board>> {
        Rc::new(RefCell::new(Board { sheet, kinds, shapes: Vec::new(), bits: Vec::new(), seed: 1 }))
    }

    /// Runs `body` as a script's only function; the error, if any, as text.
    fn run(body: &str) -> Result<(), String> {
        let (_, w) = crate::story::tests::repository_worlds().remove(0);
        let e = engine(&board(w.sheet, w.particles));
        let ast = e.compile(format!("fn act() {{ {body} }}")).map_err(|e| e.to_string())?;
        e.call_fn::<Dynamic>(&mut Scope::new(), &ast, "act", ()).map(drop).map_err(|e| e.to_string())
    }

    #[test]
    fn repository_scripts_draw_in_every_place() {
        for (name, world) in crate::story::tests::repository_worlds() {
            let plan = world.plan(&Song { duration: 1000.0, bars: (0..500).map(|i| i as f64 * 2.0).collect(), ..song() });
            let mut fx = StoryFx::new(world, &song());
            assert!(fx.actors.is_some(), "{name}: {:?}", fx.trouble);
            // Call by call, without a canvas (that needs Windows' fonts).
            for sec in &plan {
                let now = Now { w: 1440.0, hit_y: 680.0, time: 12.3, beat: 0.4, wipe: 1.0, k: 1.0 };
                fx.place_changed();
                fx.drop(&now, sec);
                for i in 0..90 {
                    if i % 5 == 0 {
                        fx.note(300.0 + i as f32 * 5.0, 27.0, 60, if i % 2 == 0 { Hand::Left } else { Hand::Right }, 0.7, &now, sec);
                    }
                    fx.update(1.0 / 60.0, sec.energy);
                    let mut drawn = 0;
                    for f in ["back", "floor", "front"] {
                        let mut scope = fx.scope(&now, sec);
                        fx.call(f, &mut scope);
                        drawn += fx.board.borrow_mut().shapes.drain(..).count();
                    }
                    assert!(fx.trouble.is_none(), "{name} in {}: {:?}", fx.places[sec.palette].id, fx.trouble);
                    assert!(drawn > 5, "{name} draws nothing in {}", fx.places[sec.palette].id);
                    assert!(!fx.board.borrow().bits.is_empty());
                }
            }
            fx.clear();
            assert!(fx.trouble.is_none() && fx.board.borrow().bits.is_empty());
        }
    }

    #[test]
    fn scripts_cannot_reach_out_or_run_away() {
        run("let x = 1 + 2.0; spark(1, 2, 3, 1, 0, hex(\"#ffffff\"), hex(\"ff0000\"));").unwrap();
        run("curve([[1, 2], [3.5, 4], [5, 6]], 2, hex(\"#ffffff\"), hex(\"#ffffff\"));").unwrap();
        for bad in ["curve([1, 2], 2, hex(\"#ffffff\"), hex(\"#ffffff\"));", "import \"x\" as x;", "eval(\"1\");", "sleep(5);", "timestamp();", "open_file(\"x\");", "loop { }", "let a = []; loop { a.push(1); }", "let s = \"x\"; loop { s += s; }", "for i in 0..9000 { ring(1, 1, 1, 1, hex(\"#ffffff\")); }", "sprite(\"nothing\", 0, 1, 1, 1, 0, hex(\"#ffffff\"));", "emit(\"nothing\", 0, 0, 1, 1, hex(\"#ffffff\"));"] {
            assert!(run(bad).is_err(), "{bad}");
        }
        assert!(run("fn a() { a() } a()").is_err());
        // Nonsense numbers draw nothing worse than nothing.
        run("ring(0.0 / 0.0, 1.0e300, -5, 1, hex(\"#ffffff\")); emit(\"bubble\", 0, 0, 1.0e30, 1, hex(\"#ffffff\"));").or_else(|e| if e.contains("particle") { Ok(()) } else { Err(e) }).unwrap();
    }

    #[test]
    fn a_failing_script_is_dropped_and_told_once() {
        let (_, mut world) = crate::story::tests::repository_worlds().remove(0);
        let plan = world.plan(&song());
        world.script = Some("fn note() { nothing_like_this(); }".into());
        let mut fx = StoryFx::new(world, &song());
        let now = Now { w: 1440.0, hit_y: 680.0, time: 0.0, beat: 0.0, wipe: 1.0, k: 1.0 };
        fx.note(1.0, 1.0, 60, Hand::Left, 0.5, &now, &plan[0]);
        assert!(fx.trouble.take().unwrap().contains("nothing_like_this"));
        fx.note(1.0, 1.0, 60, Hand::Left, 0.5, &now, &plan[0]);
        assert!(fx.trouble.is_none() && fx.hits[1][1] == 0.0);
    }
}
