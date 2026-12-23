//! Songs with worlds of their own. A few songs have a written script instead of dealt worlds:
//! which place each part of the music happens in, how hard it blows, and where it breaks.
//! They have no backing track to listen to, so the piano part itself sets off the effects.
//! No drawing here.

use crate::song::{Note, Song};
use crate::worlds::Section;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tale {
    /// "Drowning Love": a night sea, a shrine gate in the water, the deep, and a fire festival.
    Drown,
    /// Ballade in F♯ Minor, No. 1 "Frostbound": a frozen lake, an ice cathedral, a blizzard.
    Frost,
}

/// The first of the backdrops only these songs use (ids in `gfx/story.wgsl`), each with the palette of the same place.
#[cfg(test)]
const FIRST_SCENE: u32 = 10;
pub const SHORE: u32 = 10;
pub const SINK: u32 = 11;
pub const ABYSS: u32 = 12;
pub const FIRE: u32 = 13;
pub const MAEL: u32 = 14;
const LAKE: u32 = 15;
const CATHEDRAL: u32 = 16;
pub const BLIZZARD: u32 = 17;
const AURORA: u32 = 18;

/// One line of a script: when it starts (seconds, on the script's own clock), where it is,
/// how strong it is (0..1), and whether it breaks in as a drop.
type Cue = (f64, u32, f32, bool);

struct Script {
    /// Length of the song the times were written against.
    length: f64,
    cues: &'static [Cue],
}

const DROWN: Script = Script {
    length: 103.2,
    cues: &[
        (0.0, SHORE, 0.20, false),    // ripples, then the same an octave up
        (12.0, SINK, 0.40, false),    // the theme comes back and builds
        (24.0, ABYSS, 0.45, false),   // chords over the rocking bass
        (36.0, SINK, 0.65, false),    // the same an octave higher, brighter
        (48.0, SHORE, 0.35, false),   // the ripples return
        (54.0, SINK, 0.50, false),    // high bells
        (58.5, ABYSS, 0.25, false),   // one deep G flat, then the slow, tender part
        (79.2, FIRE, 0.85, true),     // into E major
        (88.2, MAEL, 1.0, true),      // the peak
        (91.2, SINK, 0.45, false),    // falling away
        (97.2, SHORE, 0.20, false),   // last ripples
    ],
};

const FROST: Script = Script {
    length: 192.0,
    cues: &[
        (0.0, LAKE, 0.20, false),       // one F sharp, over and over, then the theme
        (15.4, CATHEDRAL, 0.35, false), // high arpeggios
        (35.0, BLIZZARD, 0.50, false),  // cascades
        (41.6, LAKE, 0.30, false),      // the theme, quieter
        (46.3, CATHEDRAL, 0.45, false), // rolling arpeggios
        (79.0, BLIZZARD, 0.70, false),  // scale sweeps
        (87.9, AURORA, 0.50, false),    // the theme, heavier
        (99.1, BLIZZARD, 0.75, false),  // sextuplets, tension
        (112.1, CATHEDRAL, 0.80, false), // octaves
        (123.7, BLIZZARD, 0.90, true),  // the E minor sweep
        (128.8, LAKE, 0.15, false),     // near silence
        (133.9, BLIZZARD, 1.0, true),   // thunderous octaves, the loudest point
        (139.0, AURORA, 0.85, true),    // the held low F sharp: the ice breaks
        (154.5, CATHEDRAL, 0.50, false), // the theme goes on
        (170.8, LAKE, 0.08, false),     // near silence
        (173.7, CATHEDRAL, 0.25, false), // frozen bells
        (178.3, BLIZZARD, 0.90, true),  // last surge
        (180.9, AURORA, 0.50, false),   // slow descent
        (185.9, LAKE, 0.10, false),     // down to a single high B
    ],
};

/// The name of a place, for the big letters on screen. The aurora has another name when it
/// arrives with the ice breaking.
pub fn word(scene: u32, broken: bool) -> &'static str {
    match scene {
        SHORE => "泡沫",
        SINK => "溺愛",
        ABYSS => "深海",
        FIRE => "火祭",
        MAEL => "渦潮",
        LAKE => "氷結",
        CATHEDRAL => "絶対零度",
        BLIZZARD => "吹雪",
        _ if broken => "砕氷",
        _ => "極光",
    }
}

impl Tale {
    /// The script a song plays to, by its title.
    pub fn of(title: &str) -> Option<Tale> {
        let t = title.to_lowercase();
        if t.contains("drowning love") {
            Some(Tale::Drown)
        } else if t.contains("frostbound") {
            Some(Tale::Frost)
        } else {
            None
        }
    }

    fn script(self) -> &'static Script {
        match self {
            Tale::Drown => &DROWN,
            Tale::Frost => &FROST,
        }
    }

    /// The song's sections. In the copy the script was written for, each starts on the note
    /// it was written against. In a longer or shorter one the times stretch to fit, and each
    /// lands on the nearest bar line.
    pub fn plan(self, song: &Song) -> Vec<Section> {
        let script = self.script();
        let ratio = song.duration / script.length;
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
        for (i, &(at, scene, power, drop)) in script.cues.iter().enumerate() {
            let start = if i == 0 { f64::MIN } else { snap(at) };
            if out.last().map_or(false, |p| start <= p.start.max(0.0)) {
                continue; // a very short copy of the song can lose a line
            }
            // Places with a horizon stay level; the closed-in ones may turn.
            let spin = match scene {
                ABYSS => 0.006,
                MAEL => -0.02,
                CATHEDRAL => 0.004,
                _ => 0.0,
            };
            out.push(Section { start, scene, palette: scene as usize, energy: power, drop, spin, drift: if scene == CATHEDRAL { 0.004 } else { 0.0 } });
        }
        out
    }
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
mod tests {
    use super::*;
    use crate::song::Hand;

    fn note(start: f64, pitch: u8, vel: u8) -> Note {
        Note { start, dur: 0.2, pitch, vel, hand: Hand::Right, finger: 0 }
    }

    fn song(duration: f64, bar: f64) -> Song {
        Song { title: "x".into(), notes: Vec::new(), duration, bars: (0..(duration / bar) as usize).map(|i| i as f64 * bar).collect() }
    }

    #[test]
    fn songs_are_known_by_title() {
        assert_eq!(Tale::of("Drowning Love"), Some(Tale::Drown));
        assert_eq!(Tale::of("Ballade in F♯ Minor, No. 1 “Frostbound”"), Some(Tale::Frost));
        assert_eq!(Tale::of("Danza Pantera"), None);
    }

    #[test]
    fn scripts_are_in_order_and_change_place_every_time() {
        for tale in [Tale::Drown, Tale::Frost] {
            let s = tale.script();
            assert_eq!(s.cues[0].0, 0.0);
            for p in s.cues.windows(2) {
                assert!(p[0].0 < p[1].0 && p[0].1 != p[1].1, "{tale:?} at {}", p[1].0);
            }
            assert!(s.cues.last().unwrap().0 < s.length);
            assert!(s.cues.iter().all(|c| c.1 >= FIRST_SCENE && (c.1 as usize) < crate::worlds::PALETTES.len()));
        }
    }

    #[test]
    fn sections_stretch_with_the_song_and_land_on_bars() {
        for (len, bar) in [(230.0, 1.7), (300.0, 2.0), (150.0, 1.1)] {
            let song = song(len, bar);
            let plan = Tale::Frost.plan(&song);
            assert_eq!(plan.len(), FROST.cues.len());
            for (s, c) in plan.iter().zip(FROST.cues).skip(1) {
                assert!(song.bars.contains(&s.start));
                assert!((s.start - c.0 * len / FROST.length).abs() <= bar);
            }
        }
        // The copy the script was written for starts each section on its note.
        let mut own = song(192.0, 2.2);
        own.notes = vec![note(35.12, 60, 80), note(79.0, 60, 80)];
        let plan = Tale::Frost.plan(&own);
        assert_eq!((plan[2].start, plan[3].start, plan[5].start), (35.12, 41.6, 79.0));
        // A scrap of a song still gets a plan.
        assert!(!Tale::Drown.plan(&song(3.0, 2.0)).is_empty());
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
