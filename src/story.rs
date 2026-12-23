//! A song's own world: the animation package an `.ob` file can carry. No drawing here.
//!
//! A world is a zip (kept as `world.zip` inside the `.ob`, and as one file in the library) with:
//! - `world.json`: the places the song goes, their colours and names, when it goes to each,
//!   the artwork it brings and the particles it throws,
//! - `scene.wgsl` (optional): the backdrops, as shader functions,
//! - `actors.rhai` (optional): a small script that draws the moving things,
//! - the artwork, as PNG files.
//!
//! See `docs/worlds.md` for the whole format. An `.ob` can come from anyone, so everything in
//! it is checked here first and none of it can do more than draw: the shader is held to plain
//! functions with a cap on its loops, and the script (run by `screens::story`) has no way to
//! reach files, the network or the clock.

use crate::song::{Note, Song};
use crate::worlds::Section;
use serde::Deserialize;
use std::collections::BTreeMap;

const FORMAT: &str = "offbeat-world";
const VERSION: u64 = 1;
/// Backdrops from this number up are the song's own; below it are the game's.
pub const FIRST_SCENE: u32 = 10;
const SHARED_SCENES: u32 = FIRST_SCENE;
const LAST_SCENE: u32 = 255;
/// Biggest world a song may carry, packed, and the biggest text file in one.
pub const MAX_WORLD: u64 = 64 * 1024 * 1024;
const MAX_TEXT: u64 = 256 * 1024;
const MAX_PICTURE: u64 = 8 * 1024 * 1024;

fn one() -> f32 {
    1.0
}

/// Somewhere the song goes.
#[derive(Deserialize, Clone, Debug)]
pub struct Place {
    #[serde(skip)]
    pub id: String,
    /// Backdrop number: 0 to 9 are the game's own, 10 and up are drawn by `scene.wgsl`.
    pub scene: u32,
    #[serde(rename = "colors")]
    colors_text: [String; 4],
    #[serde(skip)]
    pub colors: [u32; 4],
    /// Brushed down both sides on arrival; and what is slammed across the screen when the
    /// song breaks into this place (`name` when left out).
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub stamp: String,
    /// Slow camera turn (radians per second) and zoom (per second).
    #[serde(default)]
    spin: f32,
    #[serde(default)]
    drift: f32,
}

/// One line of the script: when it starts (seconds), where it is, how strong it is (0..1),
/// and whether it breaks in as a drop.
#[derive(Deserialize, Clone, Debug)]
struct Cue {
    at: f64,
    place: String,
    #[serde(default)]
    power: f32,
    #[serde(default)]
    drop: bool,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    Bubble,
    Spark,
    Sliver,
    Sprite,
}

/// How one kind of thrown particle looks and moves. Pairs are ranges to pick from; speeds are
/// logical pixels per second (y down), times are seconds.
#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Particle {
    pub look: Look,
    /// For sprites: the picture, and the flipbook frames shown over the first `quick`th of its life.
    pub art: String,
    pub frames: [f32; 2],
    pub quick: f32,
    /// Sideways scatter where it starts.
    pub scatter: f32,
    pub vx: [f32; 2],
    pub vy: [f32; 2],
    /// Instead of `vx` and `vy`: a direction (radians, 0 right, negative up) and a speed.
    pub angle: Option<[f32; 2]>,
    pub speed: [f32; 2],
    pub life: [f32; 2],
    pub size: [f32; 2],
    /// Size multiplier at the start and end of its life.
    pub grow: [f32; 2],
    pub spin: [f32; 2],
    pub gravity: f32,
    /// How fast it settles, sideways and down, to the wind and to its falling speed.
    pub drag: [f32; 2],
    pub wind: f32,
    pub fall: f32,
    /// Side-to-side push and how fast it swings.
    pub wobble: [f32; 2],
    pub opacity: f32,
    /// For sparks: colours at the start and end of its life, in place of the one it is thrown with.
    ramp: Option<[String; 2]>,
    #[serde(skip)]
    pub ramp_colors: Option<[u32; 2]>,
}

impl Default for Particle {
    fn default() -> Self {
        Particle { look: Look::Spark, art: String::new(), frames: [0.0; 2], quick: one(), scatter: 0.0, vx: [0.0; 2], vy: [0.0; 2], angle: None, speed: [0.0; 2], life: [1.0, 1.0], size: [6.0, 6.0], grow: [1.0, 1.0], spin: [0.0; 2], gravity: 0.0, drag: [0.0; 2], wind: 0.0, fall: 0.0, wobble: [0.0; 2], opacity: 1.0, ramp: None, ramp_colors: None }
    }
}

#[derive(Deserialize)]
struct Manifest {
    format: String,
    version: u64,
    /// Length of the song the times were written against, in seconds.
    length: f64,
    places: BTreeMap<String, Place>,
    sections: Vec<Cue>,
    /// Artwork by name, with its number of frames. One frame is `name.png`, more are `name_00.png` and on.
    #[serde(default)]
    art: BTreeMap<String, usize>,
    #[serde(default)]
    particles: BTreeMap<String, Particle>,
    /// The world's own particles take the place of the game's sparks on every hit.
    #[serde(default)]
    own_hits: bool,
}

/// The song's artwork packed into one picture of `CELL`-sized squares, `COLS` across.
pub struct Sheet {
    pub rows: usize,
    pub pixels: Vec<u8>,
    /// Name, first cell, frames.
    index: Vec<(String, usize, usize)>,
}

pub struct World {
    length: f64,
    pub places: Vec<Place>,
    cues: Vec<Cue>,
    pub particles: Vec<(String, Particle)>,
    pub own_hits: bool,
    /// Checked and capped, ready to be joined to the game's backdrop shader.
    pub shader: Option<String>,
    pub script: Option<String>,
    pub sheet: Sheet,
}

fn color(text: &str) -> Result<u32, String> {
    text.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()).ok_or_else(|| format!("\"{text}\" is not a colour like #ff8040"))
}

/// A picture, decoded no larger than makes sense for one frame of artwork.
fn picture(bytes: &[u8]) -> Option<image::RgbaImage> {
    use crate::decor::CELL;
    let mut r = image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    r.limits(limits);
    let img = r.decode().ok()?.to_rgba8();
    Some(if img.dimensions() == (CELL as u32, CELL as u32) { img } else { image::imageops::resize(&img, CELL as u32, CELL as u32, image::imageops::FilterType::Triangle) })
}

impl Sheet {
    fn pack(art: &BTreeMap<String, usize>, mut get: impl FnMut(&str) -> Result<Vec<u8>, String>) -> Result<Sheet, String> {
        use crate::decor::{CELL, COLS};
        let total: usize = art.values().fold(0, |a, n| a.saturating_add(*n));
        if total > COLS * COLS {
            return Err(format!("it has {total} pictures, and {} is the most", COLS * COLS));
        }
        let rows = total.div_ceil(COLS);
        let mut sheet = Sheet { rows, pixels: vec![0; COLS * CELL * rows * CELL * 4], index: Vec::new() };
        let mut cell = 0;
        for (name, &frames) in art {
            if frames == 0 || name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return Err(format!("\"{name}\" is not a usable name for a picture"));
            }
            sheet.index.push((name.clone(), cell, frames));
            for f in 0..frames {
                let file = if frames == 1 { format!("{name}.png") } else { format!("{name}_{f:02}.png") };
                let img = picture(&get(&file)?).ok_or_else(|| format!("{file} is not a usable PNG"))?;
                let (cx, cy) = ((cell % COLS) * CELL, (cell / COLS) * CELL);
                for (y, row) in img.as_raw().chunks_exact(CELL * 4).enumerate() {
                    let at = ((cy + y) * COLS * CELL + cx) * 4;
                    sheet.pixels[at..at + CELL * 4].copy_from_slice(row);
                }
                cell += 1;
            }
        }
        Ok(sheet)
    }

    /// Where a frame sits in the sheet, as (x, y, w, h) in 0..1, inset half a texel. Frames wrap.
    pub fn uv(&self, name: &str, frame: i64) -> Option<[f32; 4]> {
        use crate::decor::{CELL, COLS};
        let (_, first, frames) = self.index.iter().find(|a| a.0 == name)?;
        let cell = first + frame.rem_euclid(*frames as i64) as usize;
        let (w, h) = ((COLS * CELL) as f32, (self.rows * CELL) as f32);
        let (x, y) = ((cell % COLS) * CELL, (cell / COLS) * CELL);
        Some([(x as f32 + 0.5) / w, (y as f32 + 0.5) / h, (CELL as f32 - 1.0) / w, (CELL as f32 - 1.0) / h])
    }
}

impl World {
    /// Reads and checks a packed world. The error says what is wrong with it.
    pub fn read(bytes: &[u8]) -> Result<World, String> {
        use crate::package::member;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| "it is damaged".to_string())?;
        let m: Manifest = serde_json::from_slice(&member(&mut zip, "world.json", MAX_TEXT)?).map_err(|e| format!("world.json: {e}"))?;
        if m.format != FORMAT {
            return Err("it is not an Offbeat world".into());
        }
        if m.version > VERSION {
            return Err("they need a newer version of Offbeat".into());
        }
        let text = |zip: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, name: &str| -> Result<Option<String>, String> {
            if zip.index_for_name(name).is_none() {
                return Ok(None);
            }
            String::from_utf8(member(zip, name, MAX_TEXT)?).map(Some).map_err(|_| format!("{name} is not plain text"))
        };
        let shader = text(&mut zip, "scene.wgsl")?.map(|s| tame(&s).map_err(|e| format!("scene.wgsl: {e}"))).transpose()?;
        let script = text(&mut zip, "actors.rhai")?;
        let sheet = Sheet::pack(&m.art, |file| member(&mut zip, file, MAX_PICTURE))?;

        if !(m.length.is_finite() && m.length > 0.0) {
            return Err("world.json: length must be the song's length in seconds".into());
        }
        let mut places = Vec::new();
        for (id, mut p) in m.places {
            if p.scene > LAST_SCENE || (p.scene >= SHARED_SCENES && shader.is_none()) {
                return Err(format!("place \"{id}\" has no backdrop {}", p.scene));
            }
            for (c, t) in p.colors.iter_mut().zip(&p.colors_text) {
                *c = color(t)?;
            }
            if p.stamp.is_empty() {
                p.stamp = p.name.clone();
            }
            p.name = p.name.chars().filter(|c| !c.is_control()).take(12).collect();
            p.stamp = p.stamp.chars().filter(|c| !c.is_control()).take(12).collect();
            p.spin = p.spin.clamp(-0.5, 0.5);
            p.drift = p.drift.clamp(-0.1, 0.1);
            p.id = id;
            places.push(p);
        }
        if m.sections.is_empty() || m.sections.len() > 1000 || m.sections[0].at != 0.0 {
            return Err("world.json: sections must start at 0".into());
        }
        if m.sections.windows(2).any(|p| !(p[0].at < p[1].at)) {
            return Err("world.json: sections must be in order".into());
        }
        if let Some(c) = m.sections.iter().find(|c| !places.iter().any(|p| p.id == c.place)) {
            return Err(format!("world.json: there is no place called \"{}\"", c.place));
        }
        let mut particles = Vec::new();
        for (name, mut p) in m.particles {
            if p.look == Look::Sprite && sheet.uv(&p.art, 0).is_none() {
                return Err(format!("particle \"{name}\" has no picture"));
            }
            p.ramp_colors = match &p.ramp {
                Some([a, b]) => Some([color(a)?, color(b)?]),
                None => None,
            };
            particles.push((name, p));
        }
        Ok(World { length: m.length, places, cues: m.sections, particles, own_hits: m.own_hits, shader, script, sheet })
    }

    /// Packs a folder of world files (as in the repository's `worlds`), and checks the result.
    pub fn pack_folder(dir: &std::path::Path) -> Result<Vec<u8>, String> {
        use std::io::Write;
        let mut files: Vec<_> = std::fs::read_dir(dir).map_err(|e| format!("Could not open {} ({e})", dir.display()))?.flatten().map(|e| e.path()).collect();
        if let Ok(art) = std::fs::read_dir(dir.join("art")) {
            files.extend(art.flatten().map(|e| e.path()));
        }
        files.retain(|p| p.extension().map_or(false, |x| x == "json" || x == "wgsl" || x == "rhai" || x == "png"));
        files.sort();
        let err = |e: zip::result::ZipError| format!("Could not pack the world ({e})");
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for f in files {
            let bytes = std::fs::read(&f).map_err(|e| format!("Could not read {} ({e})", f.display()))?;
            let how = if f.extension().map_or(false, |x| x == "png") { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
            zip.start_file(f.file_name().unwrap_or_default().to_string_lossy(), zip::write::SimpleFileOptions::default().compression_method(how)).map_err(err)?;
            zip.write_all(&bytes).map_err(|e| format!("Could not pack the world ({e})"))?;
        }
        let bytes = zip.finish().map_err(err)?.into_inner();
        World::read(&bytes)?;
        Ok(bytes)
    }

    /// The song's sections. In the copy the script was written for, each starts on the note
    /// it was written against. In a longer or shorter one the times stretch to fit, and each
    /// lands on the nearest bar line.
    pub fn plan(&self, song: &Song) -> Vec<Section> {
        let ratio = song.duration / self.length;
        let same = (ratio - 1.0).abs() < 0.08;
        let near = |mut all: Box<dyn Iterator<Item = f64> + '_>, t: f64| -> Option<f64> {
            let first = all.next()?;
            Some(all.fold(first, |a, b| if (b - t).abs() < (a - t).abs() { b } else { a }))
        };
        let snap = |t: f64| {
            if same {
                near(Box::new(song.notes.iter().map(|n| n.start)), t).filter(|s| (s - t).abs() < 0.3).unwrap_or(t)
            } else {
                near(Box::new(song.bars.iter().copied()), t * ratio).unwrap_or(t * ratio)
            }
        };
        let mut out: Vec<Section> = Vec::new();
        for (i, cue) in self.cues.iter().enumerate() {
            let start = if i == 0 { f64::MIN } else { snap(cue.at) };
            if out.last().map_or(false, |p| start <= p.start.max(0.0)) {
                continue; // a very short copy of the song can lose a line
            }
            let Some(place) = self.places.iter().position(|p| p.id == cue.place) else { continue };
            let p = &self.places[place];
            out.push(Section { start, scene: p.scene, palette: place, colors: p.colors, energy: cue.power.clamp(0.0, 1.0), drop: cue.drop, spin: p.spin, drift: p.drift });
        }
        out
    }
}

/// Loop turns one pixel may take, across the whole shader.
const MAX_TURNS: u32 = 6000;
/// Function calls one pass through the shader may lead to.
const MAX_CALLS: u64 = 5000;

/// Makes a song's shader safe to join to the game's: only plain functions, constants and
/// private variables get through (no bindings, entry points or shared memory), and every loop
/// gives up once the pixel has used its share of turns, so a mistake cannot hang the
/// graphics card. The graphics library then checks the result the way a web browser would.
fn tame(source: &str) -> Result<String, String> {
    // Without comments, so what is checked is exactly what gets compiled.
    let mut code = String::with_capacity(source.len());
    let mut it = source.chars().peekable();
    while let Some(c) = it.next() {
        match (c, it.peek()) {
            ('/', Some('/')) => {
                while it.next_if(|c| !matches!(c, '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}')).is_some() {}
            }
            ('/', Some('*')) => {
                let (mut depth, mut last) = (1, ' ');
                it.next();
                while depth > 0 {
                    let c = it.next().ok_or("a comment is never closed")?;
                    match (last, c) {
                        ('*', '/') => (depth, last) = (depth - 1, ' '),
                        ('/', '*') => (depth, last) = (depth + 1, ' '),
                        _ => last = c,
                    }
                }
                code.push(' ');
            }
            _ => code.push(c),
        }
    }
    if !code.is_ascii() {
        return Err("only plain English letters can be used outside comments".into());
    }
    if code.contains(['@', '"', '#']) {
        return Err("attributes are not allowed".into());
    }
    // Words, with where each starts.
    let mut words: Vec<(usize, &str)> = Vec::new();
    let mut from = None;
    for (i, c) in code.char_indices().chain([(code.len(), ' ')]) {
        match (c.is_alphanumeric() || c == '_', from) {
            (true, None) => from = Some(i),
            (false, Some(a)) => {
                words.push((a, &code[a..i]));
                from = None;
            }
            _ => {}
        }
    }
    for (_, w) in &words {
        if matches!(*w, "enable" | "requires" | "diagnostic" | "override" | "storage" | "workgroup" | "uniform" | "handle" | "binding_array" | "ptr") || w.starts_with("ob_") {
            return Err(format!("\"{w}\" is not allowed"));
        }
    }
    // What each function calls, to rule out towers of calls that double at every step.
    let mut funcs: Vec<(&str, Vec<&str>)> = Vec::new();
    for (i, (_, w)) in words.iter().enumerate() {
        if *w == "fn" {
            funcs.push((words.get(i + 1).map_or("", |n| n.1), Vec::new()));
        } else if i > 0 && words[i - 1].1 != "fn" {
            let (at, w) = words[i];
            if let (Some(f), true) = (funcs.last_mut(), code[at + w.len()..].trim_start().starts_with('(')) {
                f.1.push(w);
            }
        }
    }
    fn cost<'a>(name: &str, funcs: &[(&'a str, Vec<&'a str>)], known: &mut BTreeMap<&'a str, u64>, depth: usize) -> Result<u64, String> {
        let Some((name, calls)) = funcs.iter().find(|f| f.0 == name) else { return Ok(1) };
        if let Some(c) = known.get(name) {
            return Ok(*c);
        }
        if depth > 40 {
            return Err("its functions call each other too deeply".into());
        }
        let mut sum = 1u64;
        for c in calls {
            sum = sum.saturating_add(cost(c, funcs, known, depth + 1)?);
        }
        if sum > MAX_CALLS {
            return Err(format!("\"{name}\" does too much"));
        }
        known.insert(name, sum);
        Ok(sum)
    }
    let mut known = BTreeMap::new();
    for f in &funcs {
        cost(f.0, &funcs, &mut known, 0)?;
    }
    if !funcs.iter().any(|f| f.0 == "story_scene") {
        return Err("it has no story_scene function".into());
    }
    let bends = funcs.iter().any(|f| f.0 == "story_bend");
    let mut cuts: Vec<usize> = Vec::new();
    for (at, w) in &words {
        if matches!(*w, "for" | "while" | "loop") {
            cuts.push(code[*at..].find('{').map(|i| at + i + 1).ok_or("a loop has no body")?);
        }
    }
    let mut out = String::with_capacity(code.len() + cuts.len() * 40);
    let mut from = 0;
    for c in cuts {
        out += &code[from..c];
        out += " if (ob_spent()) { break; } ";
        from = c;
    }
    out += &code[from..];
    out += &format!("\nvar<private> ob_turns: u32 = 0u;\nfn ob_spent() -> bool {{ ob_turns = ob_turns + 1u; return ob_turns > {MAX_TURNS}u; }}\n");
    if !bends {
        out += "fn story_bend(q: vec2<f32>, scene: u32, aspect: f32, t: f32) -> vec3<f32> { return vec3<f32>(q, 0.0); }\n";
    }
    Ok(out)
}

/// Notes this close together are one attack.
const TOGETHER: f64 = 0.045;
/// Attacks are weighed against the music this far either side.
const AROUND: f64 = 6.0;
/// Accents are never closer than this.
const APART: f64 = 0.28;

/// Where the piano strikes hard: (time, strength 0..1). An attack is an accent when it is
/// clearly heavier (louder, thicker, deeper) than the music around it.
pub fn accents(notes: &[Note]) -> Vec<(f64, f32)> {
    let mut hits: Vec<(f64, f64)> = Vec::new();
    for n in notes {
        let v = n.vel as f64 / 127.0;
        let w = v * v * if n.pitch < 45 { 1.8 } else { 1.0 };
        match hits.last_mut() {
            Some(h) if n.start - h.0 < TOGETHER => h.1 += w,
            _ => hits.push((n.start, w)),
        }
    }
    let top = hits.iter().map(|h| h.1).fold(0.0, f64::max);
    let mut out: Vec<(f64, f32)> = Vec::new();
    let (mut lo, mut hi, mut sum) = (0, 0, 0.0);
    for &(t, w) in &hits {
        while hi < hits.len() && hits[hi].0 <= t + AROUND {
            sum += hits[hi].1;
            hi += 1;
        }
        while hits[lo].0 < t - AROUND {
            sum -= hits[lo].1;
            lo += 1;
        }
        let mean = sum / (hi - lo) as f64;
        if w < mean * 1.7 || w < top * 0.12 {
            continue;
        }
        let k = (0.35 * (w / mean / 4.0).min(1.0) + 0.65 * (w / top).sqrt()) as f32;
        match out.last_mut() {
            Some(p) if t - p.0 < APART => {
                if k > p.1 {
                    *p = (t, k);
                }
            }
            _ => out.push((t, k)),
        }
    }
    out
}


#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::song::Hand;

    fn note(start: f64, pitch: u8, vel: u8) -> Note {
        Note { start, dur: 0.2, pitch, vel, hand: Hand::Right, finger: 0 }
    }

    fn song(duration: f64, bar: f64) -> Song {
        Song { title: "x".into(), notes: Vec::new(), duration, bars: (0..(duration / bar) as usize).map(|i| i as f64 * bar).collect() }
    }

    fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    const PLAIN: &str = r##"{"format":"offbeat-world","version":1,"length":60,"places":{"a":{"scene":1,"colors":["#ff0000","#00ff00","#0000ff","#ffffff"],"name":"x"}},"sections":[{"at":0,"place":"a","power":0.4}]}"##;
    const SCENE: &str = "fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {";

    /// Every world kept in the repository, packed.
    pub fn repository_worlds() -> Vec<(String, World)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("worlds");
        let mut out = Vec::new();
        for d in std::fs::read_dir(dir).unwrap().flatten().filter(|d| d.path().is_dir()) {
            let name = d.file_name().to_string_lossy().to_string();
            let world = World::pack_folder(&d.path()).and_then(|b| World::read(&b)).unwrap_or_else(|e| panic!("{name}: {e}"));
            out.push((name, world));
        }
        assert!(out.len() >= 2);
        out
    }

    fn check(source: &str) -> Result<(), String> {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).map(drop).map_err(|e| e.emit_to_string(source))
    }

    #[test]
    fn repository_shaders_join_the_games_own() {
        check(&crate::gfx::quad_source(None)).unwrap();
        for (name, w) in repository_worlds() {
            check(&crate::gfx::quad_source(w.shader.as_deref())).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn a_world_can_use_the_games_backdrops_alone() {
        let w = World::read(&zip_of(&[("world.json", PLAIN)])).unwrap();
        assert!(w.shader.is_none() && w.script.is_none() && w.sheet.rows == 0);
        let plan = w.plan(&song(60.0, 2.0));
        assert_eq!((plan.len(), plan[0].scene, plan[0].colors[1]), (1, 1, 0x00ff00));
        assert_eq!(w.places[0].stamp, "x");
    }

    #[test]
    fn broken_worlds_are_turned_down_with_a_reason() {
        let no = |files: &[(&str, &str)], why: &str| {
            let e = World::read(&zip_of(files)).err().expect(why);
            assert!(e.contains(why), "{e} / {why}");
        };
        assert!(World::read(b"junk").is_err());
        no(&[("other.txt", "")], "world.json");
        no(&[("world.json", &PLAIN.replace("\"version\":1", "\"version\":9"))], "newer version");
        no(&[("world.json", &PLAIN.replace("\"scene\":1", "\"scene\":12"))], "no backdrop 12");
        no(&[("world.json", &PLAIN.replace("#ff0000", "red"))], "not a colour");
        no(&[("world.json", &PLAIN.replace("\"place\":\"a\"", "\"place\":\"b\""))], "no place called");
        no(&[("world.json", &PLAIN.replace("\"length\":60", "\"length\":60,\"art\":{\"../x\":1}"))], "usable name");
        no(&[("world.json", &PLAIN.replace("\"length\":60", "\"length\":60,\"art\":{\"x\":9999}"))], "most");
        no(&[("world.json", &PLAIN.replace("\"length\":60", "\"length\":60,\"art\":{\"x\":1}")), ("x.png", "not a picture")], "usable PNG");
    }

    #[test]
    fn shaders_are_held_to_drawing() {
        let bad = |s: &str, why: &str| {
            let e = tame(s).err().unwrap_or_else(|| panic!("let through: {s}"));
            assert!(e.contains(why), "{e} / {why}");
        };
        bad("fn other() {}", "story_scene");
        bad(&format!("@group(0) @binding(9) var<storage, read_write> x: array<u32>; {SCENE} return uv.xyx; }}"), "attributes");
        bad(&format!("var<workgroup> x: u32; {SCENE} return uv.xyx; }}"), "workgroup");
        bad(&format!("{SCENE} ob_turns = 0u; return uv.xyx; }}"), "ob_turns");
        bad(&format!("{SCENE} return uv.xyx; }} /* never closed"), "never closed");
        // A comment that ends where a careless reader would not expect it.
        bad(&format!("// hidden \u{2028} @compute\n{SCENE} return uv.xyx; }}"), "plain English letters");
        bad(&format!("// hidden \r @compute\n{SCENE} return uv.xyx; }}"), "attributes");
        // Each function calling the last twice doubles the work every time.
        let mut tower = "fn f0() -> f32 { return 1.0; }".to_string();
        for i in 1..30 {
            tower += &format!("fn f{i}() -> f32 {{ return f{}() + f{}(); }}", i - 1, i - 1);
        }
        bad(&format!("{tower} {SCENE} return vec3<f32>(f29()); }}"), "too much");
        bad(&format!("fn a() {{ b(); }} fn b() {{ a(); }} {SCENE} a(); return uv.xyx; }}"), "too deeply");
    }

    #[test]
    fn endless_loops_are_cut_short_and_still_compile() {
        let src = format!("{SCENE} var x = 0.0; loop {{ x += 1.0; }} while true {{ x += 1.0; }} for (var i = 0; ; i++) {{ x += 1.0; }} return vec3<f32>(x); }}");
        let out = tame(&src).unwrap();
        assert_eq!(out.matches("if (ob_spent()) { break; }").count(), 3);
        check(&crate::gfx::quad_source(Some(&out))).unwrap();
    }

    #[test]
    fn sections_stretch_with_the_song_and_land_on_bars() {
        let worlds = repository_worlds();
        let get = |n: &str| &worlds.iter().find(|w| w.0 == n).unwrap().1;
        let frost = get("frostbound");
        for (len, bar) in [(230.0, 1.7), (300.0, 2.0), (150.0, 1.1)] {
            let song = song(len, bar);
            let plan = frost.plan(&song);
            assert_eq!(plan.len(), frost.cues.len());
            for (s, c) in plan.iter().zip(&frost.cues).skip(1) {
                assert!(song.bars.contains(&s.start));
                assert!((s.start - c.at * len / frost.length).abs() <= bar);
            }
        }
        // The copy the script was written for starts each section on its note.
        let mut own = song(192.0, 2.2);
        own.notes = vec![note(35.12, 60, 80), note(79.0, 60, 80)];
        let plan = frost.plan(&own);
        assert_eq!((plan[2].start, plan[3].start, plan[5].start), (35.12, 41.6, 79.0));
        // A scrap of a song still gets a plan.
        assert!(!get("drowning-love").plan(&song(3.0, 2.0)).is_empty());
    }

    #[test]
    fn a_heavy_chord_is_an_accent_and_a_steady_run_is_not() {
        let run: Vec<Note> = (0..80).map(|i| note(i as f64 * 0.125, 70, 60)).collect();
        assert!(accents(&run).is_empty());
        let mut v = run.clone();
        v.extend([30, 42, 66, 73].map(|p| note(5.01, p, 110)));
        v.sort_by(|a, b| a.start.total_cmp(&b.start));
        let a = accents(&v);
        assert_eq!(a.len(), 1);
        assert!((a[0].0 - 5.0).abs() < 0.05 && a[0].1 > 0.8);
        assert!(accents(&[]).is_empty());
    }
}
