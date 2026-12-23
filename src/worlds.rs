//! Song worlds: the song is cut into sections (phrases of bars, and drops in the backing
//! track), and each section gets its own backdrop, colours and camera move. No drawing here.

/// One stretch of the song that shares a world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// Song time the section starts.
    pub start: f64,
    /// Backdrop to draw (an id the background shader knows).
    pub scene: u32,
    /// Index into `PALETTES`.
    pub palette: usize,
    /// How loud the section is, 0..1.
    pub energy: f32,
    /// The section opens on a drop: it arrives with a big camera move.
    pub drop: bool,
    /// Slow camera drift for the section: turn (radians per second) and zoom (per second).
    pub spin: f32,
    pub drift: f32,
}

/// Calm backdrops: moonlit night, sakura, aurora, orbits, tide lines.
pub const CALM: [u32; 5] = [1, 2, 4, 8, 9];
/// Loud backdrops: colour fields, ember, tunnel, kaleidoscope, skyline.
pub const LOUD: [u32; 5] = [0, 3, 5, 6, 7];

/// Backdrop colour sets (four lights each, as in a theme's `bg`).
pub const PALETTES: [[u32; 4]; 19] = [
    [0xff3d9a, 0x29d3ff, 0x5a2cff, 0xffb347], // neon
    [0x40ffb0, 0x3060ff, 0x08182a, 0xa0ffe0], // glacier
    [0xff7a30, 0xa02818, 0x200808, 0xffd070], // ember
    [0xffb0d0, 0x8a4a8a, 0x2a1030, 0xffd8c0], // blossom
    [0xffe14a, 0xff6a00, 0x3a1060, 0xfff0b0], // citrus
    [0x9b7bff, 0x00e0c0, 0x14083a, 0xff9ad8], // ultraviolet
    [0x3dd6ff, 0x0a4aa0, 0x020c24, 0xe0f8ff], // deep sea
    [0xff4060, 0xffc040, 0x2a0410, 0xffffff], // crimson
    [0x8aff5a, 0x16b0ff, 0x062018, 0xf0ff9a], // jungle
    [0xd0d8ff, 0x7080c0, 0x0c0c1c, 0xffc8a0], // silver
    // From here on: worlds that belong to one song (see `story`), never dealt to others.
    [0x8fb8ff, 0x3a6ea8, 0x061428, 0xfff0d0], // moonlit shore
    [0x4fe0ff, 0x1b7fd0, 0x031b3a, 0xe8ffff], // sinking
    [0x38ffd8, 0x7a5cff, 0x01060f, 0xff8ad0], // abyss
    [0xff5a2a, 0xffb03a, 0x0a0818, 0xfff0b0], // fire festival
    [0x2fb8ff, 0xff3d6e, 0x020a1c, 0xffffff], // maelstrom
    [0xa8d4ff, 0x5a86d8, 0x050b1e, 0xf4f8ff], // frozen lake
    [0x7fe8ff, 0x9a7bff, 0x060a24, 0xffffff], // ice cathedral
    [0xc8e4ff, 0x4a78c0, 0x0a1428, 0xffffff], // blizzard
    [0x50ffc0, 0xb070ff, 0x040a1c, 0xf0fbff], // aurora
];

/// How many of `PALETTES` any song can be given.
const SHARED: usize = 10;

/// Bars per phrase when nothing else marks a section.
const PHRASE: usize = 8;

fn mix(seed: u64, i: u64) -> u64 {
    let mut x = seed ^ i.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 29;
    x
}

/// A stable number from a song's title, so a song always gets the same worlds.
pub fn seed_of(title: &str) -> u64 {
    title.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// Plans the worlds of a song.
/// `bars` are bar start times, `drops` song times where the music suddenly gets bigger,
/// and `energy(a, b)` how loud the song is between two times (0..1).
pub fn plan(bars: &[f64], drops: &[f64], energy: impl Fn(f64, f64) -> f32, seed: u64) -> Vec<Section> {
    // Section starts: every phrase, with drops taking over any phrase line within two bars.
    let bar_len = if bars.len() > 1 { (bars[bars.len() - 1] - bars[0]) / (bars.len() - 1) as f64 } else { 2.0 };
    let mut starts: Vec<(f64, bool)> = vec![(f64::MIN, false)];
    for d in drops.iter().copied().filter(|d| *d > bar_len) {
        starts.push((d, true));
    }
    for &b in bars.iter().skip(PHRASE).step_by(PHRASE) {
        if !drops.iter().any(|d| (d - b).abs() < bar_len * 2.0) {
            starts.push((b, false));
        }
    }
    starts.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Nothing shorter than two bars.
    let mut kept: Vec<(f64, bool)> = Vec::new();
    for s in starts {
        match kept.last_mut() {
            Some(last) if s.0 - last.0 < bar_len * 2.0 - 1e-9 => {
                // A drop beats a plain phrase line (but never the opening section).
                if s.1 && !last.1 && last.0 > f64::MIN {
                    *last = s;
                }
            }
            _ => kept.push(s),
        }
    }
    let end = bars.last().copied().unwrap_or(0.0) + bar_len;
    let mut out: Vec<Section> = Vec::new();
    for (i, &(start, drop)) in kept.iter().enumerate() {
        let to = kept.get(i + 1).map_or(end, |n| n.0);
        let e = energy(start.max(0.0), to.max(start.max(0.0) + 0.01)).clamp(0.0, 1.0);
        let loud = drop || e > 0.6;
        let pool: &[u32] = if loud { &LOUD } else { &CALM };
        let r = mix(seed, i as u64);
        let prev = out.last().copied();
        // A new backdrop and new colours every time: never the same as the section before.
        let mut scene = pool[(r % pool.len() as u64) as usize];
        if prev.map_or(false, |p| p.scene == scene) {
            scene = pool[((r + 1) % pool.len() as u64) as usize];
        }
        let mut palette = ((r >> 8) % SHARED as u64) as usize;
        if prev.map_or(false, |p| p.palette == palette) {
            palette = (palette + 1) % SHARED;
        }
        let sign = if (r >> 16) & 1 == 0 { 1.0 } else { -1.0 };
        let spin = sign * (0.012 + 0.03 * ((r >> 20) % 100) as f32 / 100.0) * if loud { 2.0 } else { 1.0 };
        let drift = (((r >> 28) % 100) as f32 / 100.0 - 0.5) * 0.01;
        out.push(Section { start, scene, palette, energy: e, drop, spin, drift });
    }
    out
}

/// Index of the section playing at song time `t`.
pub fn at(sections: &[Section], t: f64) -> usize {
    sections.partition_point(|s| s.start <= t).saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bars(n: usize, len: f64) -> Vec<f64> {
        (0..n).map(|i| i as f64 * len).collect()
    }

    #[test]
    fn phrases_become_sections() {
        let s = plan(&bars(32, 2.0), &[], |_, _| 0.3, 7);
        let starts: Vec<f64> = s.iter().map(|x| x.start.max(0.0)).collect();
        assert_eq!(starts, vec![0.0, 16.0, 32.0, 48.0]);
        assert!(s.iter().all(|x| CALM.contains(&x.scene)));
    }

    #[test]
    fn drops_replace_nearby_phrase_lines_and_are_loud() {
        let s = plan(&bars(32, 2.0), &[17.0], |_, _| 0.3, 7);
        let starts: Vec<f64> = s.iter().map(|x| x.start.max(0.0)).collect();
        assert_eq!(starts, vec![0.0, 17.0, 32.0, 48.0]);
        assert!(s[1].drop && LOUD.contains(&s[1].scene));
        assert!(!s[2].drop);
    }

    #[test]
    fn neighbours_always_differ() {
        for seed in 0..50 {
            let s = plan(&bars(120, 1.6), &[20.0, 61.0, 90.0], |a, _| if (a as i64 / 30) % 2 == 0 { 0.2 } else { 0.9 }, seed);
            for p in s.windows(2) {
                assert_ne!(p[0].scene, p[1].scene);
                assert_ne!(p[0].palette, p[1].palette);
                assert!(p[1].start - p[0].start >= 3.2 - 1e-9);
            }
        }
    }

    #[test]
    fn same_song_same_worlds() {
        let a = plan(&bars(40, 2.0), &[30.0], |_, _| 0.5, seed_of("Danza Pantera"));
        let b = plan(&bars(40, 2.0), &[30.0], |_, _| 0.5, seed_of("Danza Pantera"));
        assert_eq!(a, b);
    }

    #[test]
    fn lookup() {
        let s = plan(&bars(32, 2.0), &[], |_, _| 0.3, 1);
        assert_eq!(at(&s, -3.0), 0);
        assert_eq!(at(&s, 15.9), 0);
        assert_eq!(at(&s, 16.0), 1);
        assert_eq!(at(&s, 500.0), s.len() - 1);
    }
}
