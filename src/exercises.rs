//! Built-in practice pieces: every scale, arpeggios, and technique studies built on the scales.
//! Pure data: each exercise is generated on demand from its id.

use crate::fingering;
use crate::song::{is_black, Hand, Note, Song};

pub const KEYS: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
const MINOR_KEYS: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B"];
/// Keys in the order they are usually learned: round the circle of fifths.
const ORDER: [u8; 12] = [0, 7, 2, 9, 4, 11, 5, 10, 3, 8, 1, 6];

pub const CATEGORIES: [&str; 7] = ["SCALE BASICS", "FULL SCALES", "ARPEGGIOS", "TECHNIQUE", "VIRTUOSO", "POWER", "JAZZ & RHYTHM"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Major,
    Natural,
    Harmonic,
    Melodic,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    OneOctave,
    TwoOctaves,
    Chromatic,
    Arpeggio,
    BrokenChords,
    Cadence,
    Contrary,
    Tenths,
    Sixths,
    BrokenThirds,
    Dotted,
    WithChords,
    Formula,
    // Finger virtuosity.
    WideArp,
    ChromaticWeak,
    DoubleThirds,
    DoubleSixths,
    Octaves,
    Poly32,
    Poly43,
    Trills,
    Repeated,
    Interlock,
    Subdivisions,
    // Weight, reach and leaps.
    GrandChords,
    Leaps,
    WideLeft,
    Voicing,
    Martellato,
    // Jazz language and colour scales.
    Stride,
    TwoFiveOne,
    Blues,
    Diminished,
    WholeTone,
}

impl Kind {
    fn advanced(self) -> bool {
        !matches!(self, Kind::OneOctave | Kind::TwoOctaves | Kind::Chromatic | Kind::Arpeggio | Kind::BrokenChords | Kind::Cadence | Kind::Contrary | Kind::Tenths | Kind::Sixths | Kind::BrokenThirds | Kind::Dotted | Kind::WithChords | Kind::Formula)
    }
    fn colour_scale(self) -> bool {
        matches!(self, Kind::Blues | Kind::Diminished | Kind::WholeTone)
    }
}

/// Start time of swung eighth `k` within a bar.
fn swing(k: usize) -> f64 {
    (k / 2) as f64 + if k % 2 == 1 { 2.0 / 3.0 } else { 0.0 }
}

/// The same note in the lowest octave that still sounds clear.
fn low_root(mut p: i32) -> i32 {
    while p - 12 >= 24 {
        p -= 12;
    }
    p
}

#[derive(Clone, Debug)]
pub struct Exercise {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub category: &'static str,
    /// 1 (first week) to 9.
    pub level: u8,
    /// Short key label for the cover, such as "F#m".
    pub key_label: String,
    /// Bit per pitch class that the exercise uses.
    pub pcs: u16,
    kind: Kind,
    mode: Mode,
    tonic: u8,
}

fn intervals(mode: Mode, ascending: bool) -> [i32; 7] {
    match mode {
        Mode::Major => [0, 2, 4, 5, 7, 9, 11],
        Mode::Natural => [0, 2, 3, 5, 7, 8, 10],
        Mode::Harmonic => [0, 2, 3, 5, 7, 8, 11],
        Mode::Melodic if ascending => [0, 2, 3, 5, 7, 9, 11],
        Mode::Melodic => [0, 2, 3, 5, 7, 8, 10],
    }
}

/// Pitch of scale step `n` (0 = tonic at `base`, negative goes below).
fn pitch(base: i32, mode: Mode, n: i32, ascending: bool) -> u8 {
    (base + 12 * n.div_euclid(7) + intervals(mode, ascending)[n.rem_euclid(7) as usize]) as u8
}

/// The two scale degrees (0..7) each hand's thumb plays, chosen so thumbs stay on white keys.
pub fn thumb_degrees(tonic: u8, mode: Mode, hand: Hand) -> (usize, usize) {
    let iv = intervals(mode, true);
    let pc = |d: usize| ((tonic as i32 + iv[d % 7]) % 12) as u8;
    let white = |d: usize| !is_black(pc(d));
    let right = hand == Hand::Right;
    if white(0) {
        // Right hand: 123 1234, or 1234 123 when the fourth degree is black. Left hand mirrors it.
        let (first, second) = if right { ((0, 3), (0, 4)) } else { ((0, 4), (0, 3)) };
        return if white(first.1) { first } else { second };
    }
    // Black tonic: thumbs go on white keys; where there is a choice, the fourth finger takes
    // the conventional black key.
    let prefer: Vec<u8> = if right { vec![10, 3, 6, 8, 1] } else { vec![if is_black(pc(3)) { pc(3) } else { pc(0) }, pc(0), 6, 1, 8, 3, 10] };
    let mut best: Option<((usize, usize), usize)> = None;
    for t1 in 0..7 {
        for gap in [3, 4] {
            let t2 = t1 + gap;
            if t2 >= 7 || !white(t1) || !white(t2) {
                continue;
            }
            let fourth = match (right, gap) {
                (true, 3) => t2 + 3,
                (true, _) => t1 + 3,
                (false, 4) => t1 + 1,
                (false, _) => t2 + 1,
            };
            let score = prefer.iter().position(|p| *p == pc(fourth)).unwrap_or(99);
            if best.map_or(true, |(_, s)| score < s) {
                best = Some(((t1, t2), score));
            }
        }
    }
    best.map_or((0, 3), |(t, _)| t)
}

/// Finger for scale step `n` in the standard scale fingering.
fn scale_finger(thumbs: (usize, usize), hand: Hand, n: i32) -> u8 {
    let d = n.rem_euclid(7);
    let dist = |t: usize| if hand == Hand::Right { (d - t as i32).rem_euclid(7) } else { (t as i32 - d).rem_euclid(7) };
    dist(thumbs.0).min(dist(thumbs.1)) as u8 + 1
}

/// Fingering for a run of scale steps, fixing the turn-around notes so the thumb does not
/// land on the outermost note where the little finger should.
fn finger_run(thumbs: (usize, usize), hand: Hand, steps: &[i32]) -> Vec<u8> {
    let (lo, hi) = (steps.iter().copied().min().unwrap_or(0), steps.iter().copied().max().unwrap_or(0));
    steps
        .iter()
        .map(|&n| {
            let f = scale_finger(thumbs, hand, n);
            let outer = if hand == Hand::Right { n == hi } else { n == lo };
            if f == 1 && outer && hi != lo {
                let inner = if hand == Hand::Right { n - 1 } else { n + 1 };
                (scale_finger(thumbs, hand, inner) + 1).min(5)
            } else {
                f
            }
        })
        .collect()
}

struct Builder {
    notes: Vec<Note>,
    beat: f64,
    at: f64,
}

impl Builder {
    fn new(bpm: f64) -> Self {
        Self { notes: Vec::new(), beat: 60.0 / bpm, at: 0.0 }
    }
    fn note(&mut self, at_beats: f64, beats: f64, pitch: u8, hand: Hand, finger: u8) {
        self.notes.push(Note { start: at_beats * self.beat, dur: beats * self.beat * 0.94, pitch, vel: 82, hand, finger });
        self.at = self.at.max(at_beats + beats);
    }
    fn finish(mut self, title: &str) -> Song {
        self.notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
        if self.notes.iter().all(|n| n.finger == 0) {
            fingering::assign(&mut self.notes);
        }
        let bars_n = (self.at / 4.0).ceil().max(1.0) as usize;
        let bars: Vec<f64> = (0..=bars_n).map(|b| b as f64 * 4.0 * self.beat).collect();
        Song { title: title.to_string(), notes: self.notes, duration: bars_n as f64 * 4.0 * self.beat, bars }
    }
}

/// Where the right hand's tonic sits so two octaves stay in a comfortable range.
fn rh_base(tonic: u8) -> i32 {
    if tonic <= 7 { 60 + tonic as i32 } else { 48 + tonic as i32 }
}

fn up_down(top: i32) -> Vec<i32> {
    (0..=top).chain((0..top).rev()).collect()
}

/// Both hands play their own list of scale steps in step with each other.
fn two_hand_run(b: &mut Builder, ex: &Exercise, rh: &[i32], lh: &[i32], rh_b: i32, lh_b: i32, lengths: &dyn Fn(usize) -> f64) {
    let (rt, lt) = (thumb_degrees(ex.tonic, ex.mode, Hand::Right), thumb_degrees(ex.tonic, ex.mode, Hand::Left));
    let (rf, lf) = (finger_run(rt, Hand::Right, rh), finger_run(lt, Hand::Left, lh));
    let mut t = b.at;
    for i in 0..rh.len() {
        let len = if i + 1 == rh.len() { lengths(i).max(2.0) } else { lengths(i) };
        // Melodic minor comes down with the natural form.
        let rising = |steps: &[i32]| i == 0 || steps[i] >= steps[i - 1];
        b.note(t, len, pitch(rh_b, ex.mode, rh[i], rising(rh)), Hand::Right, rf[i]);
        b.note(t, len, pitch(lh_b, ex.mode, lh[i], rising(lh)), Hand::Left, lf[i]);
        t += len;
    }
}

fn triad(ex: &Exercise) -> [i32; 3] {
    [0, if ex.mode == Mode::Major { 4 } else { 3 }, 7]
}

/// Arpeggio fingering for chord tone `k` (0 = root, counting up through the octaves).
fn arp_fingers(ex: &Exercise, hand: Hand, count: i32) -> Vec<u8> {
    let tones = triad(ex);
    let pc = |k: i32| ((ex.tonic as i32 + tones[k.rem_euclid(3) as usize]) % 12) as u8;
    let all_same = (0..3).all(|k| is_black(pc(k))) || (0..3).all(|k| !is_black(pc(k)));
    let gap = |k: i32| (pc(k + 1) as i32 - pc(k) as i32).rem_euclid(12);
    let mut out = Vec::new();
    if hand == Hand::Right {
        let thumb = if !is_black(pc(0)) || all_same { 0 } else { (1..3).find(|k| !is_black(pc(*k))).unwrap_or(0) };
        for k in 0..count {
            let pos = (k - thumb).rem_euclid(3);
            let f = match pos {
                0 => 1,
                1 => 2,
                _ => if gap(thumb + 1) >= 5 { 4 } else { 3 },
            };
            out.push(if f == 1 && k == count - 1 { 5 } else { f });
        }
    } else {
        let thumb = if !is_black(pc(0)) || all_same { 0 } else { (1..3).rev().find(|k| !is_black(pc(*k))).unwrap_or(0) };
        for k in 0..count {
            let pos = (k - thumb).rem_euclid(3);
            let first = thumb + 1;
            let f = match pos {
                0 => 1,
                1 => if is_black(pc(first)) && gap(first) <= 4 { 3 } else { 4 },
                _ => 2,
            };
            out.push(if f == 1 && k == 0 { 5 } else { f });
        }
    }
    out
}

fn chromatic_finger(p: u8, hand: Hand) -> u8 {
    if is_black(p) {
        3
    } else {
        match (hand, p % 12) {
            (Hand::Right, 0) | (Hand::Right, 5) | (Hand::Left, 4) | (Hand::Left, 11) => 2,
            _ => 1,
        }
    }
}

impl Exercise {
    /// Pitch class of the key note, 0 = C.
    pub fn tonic(&self) -> u8 {
        self.tonic
    }

    pub fn build(&self) -> Song {
        let (rb, lb) = (rh_base(self.tonic), rh_base(self.tonic) - 12);
        let mut b = Builder::new(match self.kind {
            Kind::OneOctave | Kind::Cadence | Kind::BrokenChords => 80.0,
            Kind::TwoOctaves | Kind::Arpeggio | Kind::WithChords | Kind::Chromatic => 84.0,
            Kind::GrandChords | Kind::Leaps | Kind::Voicing => 66.0,
            Kind::ChromaticWeak | Kind::DoubleThirds | Kind::DoubleSixths | Kind::WideLeft | Kind::Poly43 | Kind::Martellato => 72.0,
            Kind::WideArp | Kind::Octaves | Kind::Poly32 | Kind::Trills | Kind::Repeated | Kind::Subdivisions => 80.0,
            Kind::Stride | Kind::TwoFiveOne => 108.0,
            _ => 92.0,
        });
        match self.kind {
            Kind::OneOctave => {
                // Each hand alone, then together.
                let steps = up_down(7);
                let (rt, lt) = (thumb_degrees(self.tonic, self.mode, Hand::Right), thumb_degrees(self.tonic, self.mode, Hand::Left));
                for (hand, base, thumbs) in [(Hand::Right, rb, rt), (Hand::Left, lb, lt)] {
                    let f = finger_run(thumbs, hand, &steps);
                    let start = b.at;
                    for (i, n) in steps.iter().enumerate() {
                        b.note(start + i as f64, if i + 1 == steps.len() { 2.0 } else { 1.0 }, pitch(base, self.mode, *n, i <= 7), hand, f[i]);
                    }
                }
                two_hand_run(&mut b, self, &steps, &steps, rb, lb, &|_| 1.0);
            }
            Kind::TwoOctaves => {
                let steps = up_down(14);
                two_hand_run(&mut b, self, &steps, &steps, rb, lb, &|_| 0.5);
                two_hand_run(&mut b, self, &steps, &steps, rb, lb, &|_| 0.5);
            }
            Kind::Dotted => {
                let steps = up_down(14);
                two_hand_run(&mut b, self, &steps, &steps, rb, lb, &|i| if i % 2 == 0 { 0.75 } else { 0.25 });
                two_hand_run(&mut b, self, &steps, &steps, rb, lb, &|i| if i % 2 == 0 { 0.25 } else { 0.75 });
            }
            Kind::Contrary => {
                let out: Vec<i32> = up_down(14);
                let mirrored: Vec<i32> = out.iter().map(|n| -n).collect();
                two_hand_run(&mut b, self, &out, &mirrored, rb, rb, &|_| 0.5);
                two_hand_run(&mut b, self, &out, &mirrored, rb, rb, &|_| 0.5);
            }
            Kind::Tenths => {
                let lh = up_down(14);
                let rh: Vec<i32> = lh.iter().map(|n| n + 2).collect();
                two_hand_run(&mut b, self, &rh, &lh, rb, lb, &|_| 0.5);
                two_hand_run(&mut b, self, &rh, &lh, rb, lb, &|_| 0.5);
            }
            Kind::Sixths => {
                let lh = up_down(14);
                let rh: Vec<i32> = lh.iter().map(|n| n - 2).collect();
                two_hand_run(&mut b, self, &rh, &lh, rb, lb, &|_| 0.5);
                two_hand_run(&mut b, self, &rh, &lh, rb, lb, &|_| 0.5);
            }
            Kind::Formula => {
                // Up together, apart and back, up again, down, apart and back, down.
                let (mut rh, mut lh) = (Vec::new(), Vec::new());
                let mut leg = |r: (i32, i32), l: (i32, i32)| {
                    let n = (r.1 - r.0).abs();
                    for k in 1..=n {
                        rh.push(r.0 + k * (r.1 - r.0).signum());
                        lh.push(l.0 + k * (l.1 - l.0).signum());
                    }
                };
                leg((-1, 14), (-1, 14));
                leg((14, 28), (14, 0));
                leg((28, 14), (0, 14));
                leg((14, 28), (14, 28));
                leg((28, 14), (28, 14));
                leg((14, 28), (14, 0));
                leg((28, 14), (0, 14));
                leg((14, 0), (14, 0));
                two_hand_run(&mut b, self, &rh, &lh, rb - 12, lb - 12, &|_| 0.5);
            }
            Kind::BrokenThirds => {
                let mut steps = Vec::new();
                for n in 0..8 {
                    steps.extend([n, n + 2]);
                }
                for n in (0..8).rev() {
                    steps.extend([n + 2, n]);
                }
                for (i, n) in steps.iter().enumerate() {
                    let rising = i < 16;
                    let len = if i + 1 == steps.len() { 2.0 } else { 0.5 };
                    b.note(i as f64 * 0.5, len, pitch(rb, self.mode, *n, rising), Hand::Right, 0);
                    b.note(i as f64 * 0.5, len, pitch(lb, self.mode, *n, rising), Hand::Left, 0);
                }
            }
            Kind::WithChords => {
                let steps = up_down(14);
                let rt = thumb_degrees(self.tonic, self.mode, Hand::Right);
                let f = finger_run(rt, Hand::Right, &steps);
                for (i, n) in steps.iter().enumerate() {
                    b.note(i as f64 * 0.5, if i + 1 == steps.len() { 2.0 } else { 0.5 }, pitch(rb, self.mode, *n, i <= 14), Hand::Right, f[i]);
                }
                // Left hand: I, IV, V, I block chords, one per bar.
                let total_bars = ((steps.len() as f64 * 0.5 + 1.5) / 4.0).ceil() as usize;
                let roots = [0, 3, 4, 0];
                for bar in 0..total_bars {
                    let root = roots[bar % 4];
                    for (k, finger) in [(0, 5), (2, 3), (4, 1)] {
                        let base = if root == 0 { lb } else { lb - 12 };
                        b.note(bar as f64 * 4.0, 4.0, pitch(base, self.mode, root + k, true), Hand::Left, finger);
                    }
                }
            }
            Kind::Arpeggio => {
                let tones = triad(self);
                let seq: Vec<i32> = (0..=6).chain((0..6).rev()).collect();
                let (rf, lf) = (arp_fingers(self, Hand::Right, 7), arp_fingers(self, Hand::Left, 7));
                for rep in 0..2 {
                    let start = b.at;
                    for (i, k) in seq.iter().enumerate() {
                        let off = 12 * (k / 3) + tones[(*k % 3) as usize];
                        let len = if i + 1 == seq.len() { if rep == 1 { 2.0 } else { 1.0 } } else { 0.5 };
                        b.note(start + i as f64 * 0.5, len, (rb + off) as u8, Hand::Right, rf[*k as usize]);
                        b.note(start + i as f64 * 0.5, len, (lb + off) as u8, Hand::Left, lf[*k as usize]);
                    }
                    let _ = rep;
                }
            }
            Kind::BrokenChords => {
                let tones = triad(self);
                let tone = |k: i32| 12 * k.div_euclid(3) + tones[k.rem_euclid(3) as usize];
                let mut seq = Vec::new();
                for inv in (0..=3).chain((0..3).rev()) {
                    seq.extend([inv, inv + 1, inv + 2, inv + 1]);
                }
                for (i, k) in seq.iter().enumerate() {
                    b.note(i as f64 * 0.5, 0.5, (rb + tone(*k)) as u8, Hand::Right, 0);
                    b.note(i as f64 * 0.5, 0.5, (lb + tone(*k)) as u8, Hand::Left, 0);
                }
                let end = seq.len() as f64 * 0.5;
                b.note(end, 2.0, rb as u8, Hand::Right, 0);
                b.note(end, 2.0, lb as u8, Hand::Left, 0);
            }
            Kind::Cadence => {
                // I  IV  I  V7  I, right hand in close position over a single bass note.
                let third = triad(self)[1];
                let sub_third = if self.mode == Mode::Major { 9 } else { 8 };
                let chords: [(&[i32], i32); 5] = [(&[0, third, 7], 0), (&[0, 5, sub_third], 5), (&[0, third, 7], 0), (&[-1, 5, 7], -5), (&[0, third, 7], 0)];
                for rep in 0..2 {
                    for (i, (rh, bass)) in chords.iter().enumerate() {
                        let at = (rep * 5 + i) as f64 * 2.0;
                        for off in rh.iter() {
                            b.note(at, 2.0, (rb + off) as u8, Hand::Right, 0);
                        }
                        b.note(at, 2.0, (lb + bass) as u8, Hand::Left, 0);
                    }
                }
            }
            k if k.advanced() => self.build_advanced(&mut b, rb, lb),
            Kind::Chromatic => {
                let seq: Vec<i32> = (0..=24).chain((0..24).rev()).collect();
                for (i, s) in seq.iter().enumerate() {
                    let len = if i + 1 == seq.len() { 2.0 } else { 0.5 };
                    let (r, l) = ((60 + s) as u8, (48 + s) as u8);
                    b.note(i as f64 * 0.5, len, r, Hand::Right, chromatic_finger(r, Hand::Right));
                    b.note(i as f64 * 0.5, len, l, Hand::Left, chromatic_finger(l, Hand::Left));
                }
            }
            _ => {}
        }
        b.finish(&self.title)
    }

    /// Root (semitones from the tonic) and third of a chord in the key: 0 I, 1 IV, 2 V, 3 VI.
    fn chord(&self, which: usize) -> (i32, i32) {
        let minor = self.mode != Mode::Major;
        let th = triad(self)[1];
        match which {
            0 => (0, th),
            1 => (5, th),
            2 => (7, 4),
            _ => if minor { (8, 4) } else { (-3, 3) },
        }
    }

    fn build_advanced(&self, b: &mut Builder, rb: i32, lb: i32) {
        use Hand::{Left as L, Right as R};
        let th = triad(self)[1];
        let m = self.mode;
        let closing = |b: &mut Builder| {
            let at = (b.at / 4.0).ceil() * 4.0;
            for o in [0, th, 7, 12] {
                b.note(at, 4.0, (rb + o) as u8, R, 0);
            }
            for o in [-12, 0] {
                b.note(at, 4.0, (lb + o) as u8, L, 0);
            }
        };
        match self.kind {
            Kind::WideArp => {
                for (i, w) in [0usize, 1, 2, 0, 3, 1, 2, 0].iter().enumerate() {
                    let (r, t) = self.chord(*w);
                    let t0 = i as f64 * 4.0;
                    let up = [0, 7, 12, 12 + t, 12, 19, 24, 24 + t];
                    for (k, o) in up.iter().chain(up.iter().rev()).enumerate() {
                        b.note(t0 + k as f64 * 0.25, 0.25, (rb + r + o) as u8, R, 0);
                    }
                    b.note(t0, 4.0, (lb - 12 + r) as u8, L, 0);
                    b.note(t0, 4.0, (lb + r) as u8, L, 0);
                }
                closing(b);
            }
            Kind::ChromaticWeak => {
                let seq: Vec<i32> = (0..=24).chain((0..24).rev()).collect();
                for (i, s) in seq.iter().enumerate() {
                    let p = rb + 12 + s;
                    let prev_white = i > 0 && !is_black((rb + 12 + seq[i - 1]) as u8);
                    let f = if is_black(p as u8) { 4 } else if prev_white { 5 } else { 3 };
                    b.note(i as f64 * 0.25, if i + 1 == seq.len() { 1.0 } else { 0.25 }, p as u8, R, f);
                    if i % 4 == 0 {
                        // Thumb and second finger tap the harmony underneath.
                        let under: Vec<i32> = (p - 12..=p - 3).rev().filter(|q| [0, th, 7].contains(&(q - self.tonic as i32).rem_euclid(12))).take(2).collect();
                        for (j, q) in under.iter().enumerate() {
                            b.note(i as f64 * 0.25, 0.25, *q as u8, R, 2 - j as u8);
                        }
                    }
                }
                for beat in 0..12 {
                    b.note(beat as f64, 0.5, (lb - 12) as u8, L, 5);
                    for (o, f) in [(0, 5), (th, 3), (7, 1)] {
                        b.note(beat as f64 + 0.5, 0.5, (lb + o) as u8, L, f);
                    }
                }
            }
            Kind::DoubleThirds | Kind::DoubleSixths => {
                let gap = if self.kind == Kind::DoubleThirds { 2 } else { 5 };
                let steps = up_down(14);
                for (hand, base, at) in [(R, rb, 0.0), (L, lb - 12, 8.0)] {
                    for (i, n) in steps.iter().enumerate() {
                        let len = if i + 1 == steps.len() { 0.75 } else { 0.25 };
                        for d in [0, gap] {
                            b.note(at + i as f64 * 0.25, len, pitch(base, m, n + d, i <= 14), hand, 0);
                        }
                    }
                }
                for bar in 0..2 {
                    for o in [-12, 0] {
                        b.note(bar as f64 * 4.0, 4.0, (lb + o) as u8, L, 0);
                    }
                    for o in [0, th, 7] {
                        b.note(8.0 + bar as f64 * 4.0, 4.0, (rb + 24 + o) as u8, R, 0);
                    }
                }
            }
            Kind::Octaves => {
                let steps = up_down(14);
                for (i, n) in steps.iter().enumerate() {
                    let len = if i + 1 == steps.len() { 1.5 } else { 0.5 };
                    let (p, q) = (pitch(rb, m, *n, i <= 14), pitch(lb - 12, m, *n, i <= 14));
                    b.note(i as f64 * 0.5, len, p, R, 1);
                    b.note(i as f64 * 0.5, len, p + 12, R, if is_black(p) { 4 } else { 5 });
                    b.note(i as f64 * 0.5, len, q, L, if is_black(q) { 4 } else { 5 });
                    b.note(i as f64 * 0.5, len, q + 12, L, 1);
                }
                // Broken octaves: the hand rocks instead of striking.
                for (i, n) in up_down(7).iter().enumerate() {
                    let p = pitch(rb, m, *n, i <= 7);
                    b.note(16.0 + i as f64 * 0.5, 0.25, p, R, 1);
                    b.note(16.25 + i as f64 * 0.5, 0.25, p + 12, R, if is_black(p) { 4 } else { 5 });
                }
                for beat in 0..8 {
                    b.note(16.0 + beat as f64, 1.0, (lb - 12) as u8, L, 5);
                    b.note(16.0 + beat as f64, 1.0, lb as u8, L, 1);
                }
            }
            Kind::Poly32 | Kind::Poly43 => {
                let three_two = self.kind == Kind::Poly32;
                for (i, w) in [0usize, 3, 1, 2, 0, 3, 1, 2].iter().enumerate() {
                    let (r, t) = self.chord(*w);
                    let t0 = i as f64 * 4.0;
                    let tones = [0, t, 7, 12, 12 + t, 19];
                    let (rh_idx, rh_step): (&[usize], f64) = if three_two { (&[0, 1, 2, 3, 4, 5, 4, 3, 2, 1, 0, 1], 1.0 / 3.0) } else { (&[0, 1, 2, 3, 4, 5, 4, 3, 2, 1, 0, 1, 2, 3, 2, 1], 0.25) };
                    for (k, ix) in rh_idx.iter().enumerate() {
                        b.note(t0 + k as f64 * rh_step, rh_step, (rb + 12 + r + tones[*ix]) as u8, R, 0);
                    }
                    let (lh, lh_step): (Vec<i32>, f64) = if three_two { (vec![0, 7, 12, 12 + t, 19, 12 + t, 12, 7], 0.5) } else { ([0, 7, 12, 12 + t, 12, 7].repeat(2), 1.0 / 3.0) };
                    for (k, o) in lh.iter().enumerate() {
                        b.note(t0 + k as f64 * lh_step, lh_step, (lb - 12 + r + o) as u8, L, 0);
                    }
                }
                closing(b);
            }
            Kind::Trills => {
                for (bar, (lo_f, hi_f)) in [(2u8, 3u8), (3, 4), (4, 5), (1, 2), (2, 3), (3, 4), (4, 5), (1, 3)].iter().enumerate() {
                    for k in 0..16 {
                        let n = bar as i32 + (k % 2);
                        let t = bar as f64 * 4.0 + k as f64 * 0.25;
                        b.note(t, 0.25, pitch(rb, m, n, true), R, if k % 2 == 0 { *lo_f } else { *hi_f });
                        b.note(t, 0.25, pitch(lb, m, n, true), L, if k % 2 == 0 { *hi_f } else { *lo_f });
                    }
                }
                b.note(32.0, 4.0, (rb + 12) as u8, R, 5);
                b.note(32.0, 4.0, (lb + 12) as u8, L, 1);
            }
            Kind::Repeated => {
                let steps = up_down(7);
                for (i, n) in steps.iter().enumerate() {
                    for k in 0..4 {
                        b.note(i as f64 + k as f64 * 0.25, 0.25, pitch(rb + 12, m, *n, i <= 7), R, 4 - k as u8);
                    }
                    b.note(i as f64, 0.5, pitch(lb - 12, m, *n, true), L, 5);
                    b.note(i as f64 + 0.5, 0.5, pitch(lb - 12, m, n + 4, true), L, 1);
                }
                b.note(15.0, 1.0, (rb + 12) as u8, R, 1);
                b.note(15.0, 1.0, (lb - 12) as u8, L, 5);
            }
            Kind::Interlock => {
                let steps: Vec<i32> = up_down(14).into_iter().chain(up_down(14).into_iter().skip(1)).collect();
                for (i, n) in steps.iter().enumerate() {
                    b.note(i as f64 * 0.25, 0.25, pitch(rb, m, *n, true), if i % 2 == 0 { L } else { R }, 0);
                }
                closing(b);
            }
            Kind::Subdivisions => {
                // Three, four, five, six, seven, then eight notes to the beat, without stopping.
                let mut lens = Vec::new();
                for sub in 3..=8 {
                    lens.extend(std::iter::repeat(1.0 / sub as f64).take(sub * 4));
                }
                let steps: Vec<i32> = (0..lens.len() as i32).map(|i| 14 - (i % 28 - 14).abs()).collect();
                let ex = self.clone();
                two_hand_run(b, &ex, &steps, &steps, rb, lb, &|i| lens[i]);
            }
            Kind::GrandChords => {
                for pass in 0..2 {
                    for (i, w) in [0usize, 1, 0, 2, 3, 1, 2, 0].iter().enumerate() {
                        let (r, t) = self.chord(*w);
                        let at = (pass * 8 + i) as f64 * 2.0;
                        let rh = if pass == 0 { [0, t, 7, 12] } else { [t, 7, 12, 12 + t] };
                        for o in rh {
                            b.note(at, 2.0, (rb + r + o) as u8, R, 0);
                        }
                        let low = if pass == 0 { lb - 12 + r } else { low_root(lb + r) };
                        for o in [0, 7, 12] {
                            b.note(at, 2.0, (low + o) as u8, L, 0);
                        }
                    }
                }
            }
            Kind::Leaps => {
                for (i, w) in [0usize, 3, 1, 2, 0, 3, 1, 2].iter().enumerate() {
                    let (r, t) = self.chord(*w);
                    for beat in 0..4 {
                        let at = i as f64 * 4.0 + beat as f64;
                        if beat % 2 == 0 {
                            let lo = low_root(lb + r);
                            b.note(at, 1.0, lo as u8, L, 0);
                            b.note(at, 1.0, (lo + 12) as u8, L, 0);
                        } else {
                            for o in [0, t, 7] {
                                b.note(at, 1.0, (lb + r + o) as u8, L, 0);
                            }
                        }
                        let up = if beat % 2 == 0 { 0 } else { 12 };
                        for o in [0, t, 7] {
                            b.note(at, 1.0, (rb + up + r + o) as u8, R, 0);
                        }
                    }
                }
                closing(b);
            }
            Kind::WideLeft => {
                for (i, w) in [0usize, 3, 1, 2, 0, 3, 1, 2].iter().enumerate() {
                    let (r, t) = self.chord(*w);
                    let t0 = i as f64 * 4.0;
                    let lo = low_root(lb + r);
                    let tones = [0, 7, 12, 12 + t, 19, 24];
                    for (k, ix) in [0usize, 1, 2, 3, 4, 5, 4, 3, 2, 1, 0, 1, 2, 3, 2, 1].iter().enumerate() {
                        b.note(t0 + k as f64 * 0.25, 0.25, (lo + tones[*ix]) as u8, L, 0);
                    }
                    for (h, o) in [t, 7].iter().enumerate() {
                        let p = rb + 12 + r + o;
                        b.note(t0 + h as f64 * 2.0, 2.0, p as u8, R, 0);
                        b.note(t0 + h as f64 * 2.0, 2.0, (p + 12) as u8, R, 0);
                    }
                }
                closing(b);
            }
            Kind::Voicing => {
                for (i, w) in [0usize, 1, 2, 0, 3, 1, 2, 0].iter().enumerate() {
                    let (r, t) = self.chord(*w);
                    let t0 = i as f64 * 4.0;
                    for (beat, o) in [12, 12 + t, 19, 12 + t].iter().enumerate() {
                        b.note(t0 + beat as f64, 1.0, (rb + r + o) as u8, R, 0);
                        for inner in [t, 7] {
                            b.note(t0 + beat as f64 + 0.5, 0.5, (rb + r + inner) as u8, R, 0);
                        }
                    }
                    let lo = low_root(lb + r);
                    b.note(t0, 2.0, lo as u8, L, 0);
                    b.note(t0, 2.0, (lo + 12) as u8, L, 0);
                    b.note(t0 + 2.0, 2.0, (lb + r) as u8, L, 0);
                    b.note(t0 + 2.0, 2.0, (lb + r - 5) as u8, L, 0);
                }
                closing(b);
            }
            Kind::Martellato => {
                let tones = [0, th, 7];
                let inv = |k: usize, j: usize| 12 * ((k + j) / 3) as i32 + tones[(k + j) % 3];
                for (beat, k) in (0..=6).chain((0..6).rev()).enumerate() {
                    for s in 0..4 {
                        let (hand, base) = if s % 2 == 0 { (L, lb - 12) } else { (R, rb) };
                        for j in 0..3 {
                            b.note(beat as f64 + s as f64 * 0.25, 0.25, (base + inv(k, j)) as u8, hand, 0);
                        }
                    }
                }
                closing(b);
            }
            Kind::Stride => {
                // I6, VI7, ii7, V7: the turnaround every stride player lives on.
                let bars: [(i32, [i32; 3], [i32; 8]); 4] = [(0, [4, 7, 9], [4, 7, 9, 12, 9, 7, 4, 7]), (9, [4, 10, 7], [4, 7, 10, 12, 10, 7, 4, 2]), (2, [3, 7, 10], [3, 7, 10, 12, 10, 7, 3, 5]), (7, [4, 10, 14], [4, 7, 10, 14, 12, 10, 7, 4])];
                for i in 0..8 {
                    let (root, chord, line) = bars[i % 4];
                    let t0 = i as f64 * 4.0;
                    let lo = low_root(lb + root);
                    for beat in 0..4 {
                        if beat % 2 == 0 {
                            b.note(t0 + beat as f64, 1.0, (lo + if beat == 2 { 7 } else { 0 }) as u8, L, 0);
                        } else {
                            for o in chord {
                                b.note(t0 + beat as f64, 1.0, (50 + (self.tonic as i32 + root + o - 50).rem_euclid(12)) as u8, L, 0);
                            }
                        }
                    }
                    let mut base = rb + root;
                    while base < 62 {
                        base += 12;
                    }
                    while base > 73 {
                        base -= 12;
                    }
                    for (k, o) in line.iter().enumerate() {
                        b.note(t0 + swing(k), if k % 2 == 0 { 0.66 } else { 0.33 }, (base + o) as u8, R, 0);
                    }
                }
                closing(b);
            }
            Kind::TwoFiveOne => {
                let voicings = [[5, 9, 12, 16], [5, 9, 11, 16], [4, 7, 11, 14], [4, 7, 11, 14]];
                let lines: [&[i32]; 4] = [&[2, 5, 9, 12, 16, 12, 9, 5], &[7, 11, 14, 17, 20, 17, 14, 11], &[16, 14, 12, 11, 9, 7, 4, 2], &[0]];
                for i in 0..8 {
                    let t0 = i as f64 * 4.0;
                    for o in voicings[i % 4] {
                        b.note(t0, 4.0, (lb + o) as u8, L, 0);
                    }
                    for (k, o) in lines[i % 4].iter().enumerate() {
                        let whole = lines[i % 4].len() == 1;
                        b.note(t0 + swing(k), if whole { 4.0 } else if k % 2 == 0 { 0.66 } else { 0.33 }, (rb + 12 + o) as u8, R, 0);
                    }
                }
            }
            Kind::Blues | Kind::Diminished | Kind::WholeTone => {
                let iv: &[i32] = match self.kind {
                    Kind::Blues => &[0, 3, 5, 6, 7, 10],
                    Kind::Diminished => &[0, 2, 3, 5, 6, 8, 9, 11],
                    _ => &[0, 2, 4, 6, 8, 10],
                };
                let n = iv.len() as i32;
                let run: Vec<i32> = (0..=2 * n).chain((0..2 * n).rev()).collect();
                let seq: Vec<i32> = run.iter().chain(run.iter().skip(1)).copied().collect();
                for (i, k) in seq.iter().enumerate() {
                    let o = 12 * (k / n) + iv[(k % n) as usize];
                    let len = if i + 1 == seq.len() { 1.0 } else { 0.25 };
                    b.note(i as f64 * 0.25, len, (rb + o) as u8, R, 0);
                    b.note(i as f64 * 0.25, len, (lb + o) as u8, L, 0);
                }
            }
            _ => {}
        }
    }
}

fn mask(tonic: u8, offsets: &[i32]) -> u16 {
    offsets.iter().fold(0, |m, o| m | 1 << ((tonic as i32 + o).rem_euclid(12)))
}

/// Accidentals in the key signature: a rough measure of how awkward the key is.
fn key_weight(tonic: u8, minor: bool) -> u8 {
    let major = if minor { (tonic + 3) % 12 } else { tonic };
    [0, 5, 2, 3, 4, 1, 6, 1, 4, 3, 2, 5][major as usize]
}

/// Every built-in exercise, in the order the library shows them.
pub fn catalogue() -> Vec<Exercise> {
    let mut out = Vec::new();
    let mut add = |kind: Kind, mode: Mode, tonic: u8, category: &'static str, level: u8, name: &str, subtitle: &str| {
        let minor = mode != Mode::Major;
        let key = if minor { MINOR_KEYS[tonic as usize] } else { KEYS[tonic as usize] };
        let quality = match mode {
            Mode::Major => "major",
            Mode::Natural => "minor",
            Mode::Harmonic => "harmonic minor",
            Mode::Melodic => "melodic minor",
        };
        let (title, key_label) = if kind.colour_scale() {
            (format!("{key} · {name}"), key.to_string())
        } else if kind == Kind::Chromatic { ("Chromatic scale".to_string(), "ALL".to_string()) } else { (format!("{key} {quality} · {name}"), format!("{key}{}", if minor { "m" } else { "" })) };
        let pcs = match kind {
            Kind::Chromatic => 0xfff,
            Kind::Arpeggio | Kind::BrokenChords => mask(tonic, &[0, if minor { 3 } else { 4 }, 7]),
            _ => mask(tonic, &intervals(mode, true)) | mask(tonic, &intervals(mode, false)),
        };
        let bump = key_weight(tonic, minor) / 3;
        let mut ex = Exercise { id: format!("{kind:?}-{mode:?}-{tonic}"), title, subtitle: subtitle.to_string(), category, level: (level + bump).min(12), key_label, pcs, kind, mode, tonic };
        if kind.advanced() {
            // The cover shows exactly the keys the study touches.
            ex.pcs = ex.build().notes.iter().fold(0, |m, n| m | 1 << (n.pitch % 12));
        }
        out.push(ex);
    };
    for t in ORDER {
        add(Kind::OneOctave, Mode::Major, t, CATEGORIES[0], 1, "one octave", "Each hand alone, then together");
    }
    for t in ORDER {
        add(Kind::OneOctave, Mode::Natural, (t + 9) % 12, CATEGORIES[0], 1, "one octave", "Each hand alone, then together");
    }
    for (mode, level) in [(Mode::Major, 3), (Mode::Harmonic, 4), (Mode::Melodic, 4)] {
        for t in ORDER {
            let tonic = if mode == Mode::Major { t } else { (t + 9) % 12 };
            add(Kind::TwoOctaves, mode, tonic, CATEGORIES[1], level, "two octaves", "Hands together, standard fingering");
        }
    }
    add(Kind::Chromatic, Mode::Major, 0, CATEGORIES[1], 4, "", "Every key, two octaves, hands together");
    for t in ORDER {
        add(Kind::BrokenChords, Mode::Major, t, CATEGORIES[2], 2, "broken chords", "Root position and both inversions");
    }
    for t in ORDER {
        add(Kind::Arpeggio, Mode::Major, t, CATEGORIES[2], 4, "arpeggio", "Two octaves, hands together");
    }
    for t in ORDER {
        add(Kind::Arpeggio, Mode::Natural, (t + 9) % 12, CATEGORIES[2], 4, "arpeggio", "Two octaves, hands together");
    }
    for t in ORDER {
        add(Kind::Cadence, Mode::Major, t, CATEGORIES[2], 3, "cadence", "I  IV  I  V7  I in block chords");
    }
    let studies: [(Kind, u8, &str, &str); 7] = [
        (Kind::WithChords, 4, "scale over chords", "Right hand runs, left hand holds I IV V I"),
        (Kind::BrokenThirds, 5, "broken thirds", "Step, skip, step back: evenness and finger independence"),
        (Kind::Dotted, 5, "dotted rhythms", "Long-short, then short-long: builds speed and control"),
        (Kind::Contrary, 5, "contrary motion", "Hands mirror each other, out and back"),
        (Kind::Tenths, 6, "in tenths", "Right hand a third above the left"),
        (Kind::Sixths, 6, "in sixths", "Right hand a sixth above the left"),
        (Kind::Formula, 7, "grand pattern", "Together, apart, together: four octaves without stopping"),
    ];
    for (kind, level, name, subtitle) in studies {
        for t in ORDER {
            add(kind, Mode::Major, t, CATEGORIES[3], level, name, subtitle);
        }
    }
    let virtuoso: [(Kind, u8, &str, &str); 11] = [
        (Kind::Trills, 6, "trills", "Every finger pair, both hands: keep the wrist loose and the fingers close"),
        (Kind::Repeated, 6, "repeated notes", "Change fingers 4-3-2-1 on one key: the hand stays still, the fingers flick"),
        (Kind::Interlock, 7, "interlocked run", "One scale shared between the hands, note by note: it must sound like one hand"),
        (Kind::Octaves, 7, "octaves", "Scale in octaves, then broken octaves: fourth finger on black keys, loose wrist"),
        (Kind::Poly32, 7, "three against two", "Right hand in triplets over a left hand in twos"),
        (Kind::WideArp, 8, "extended arpeggios", "Tenths that roll up and down the keyboard: open the hand, rotate the forearm"),
        (Kind::DoubleThirds, 8, "double thirds", "Scale in thirds, each hand in turn: both notes exactly together"),
        (Kind::Poly43, 8, "four against three", "Right hand in sixteenths over left-hand triplets"),
        (Kind::Subdivisions, 9, "subdivision ladder", "3, 4, 5, 6, 7, then 8 notes to the beat without stopping"),
        (Kind::DoubleSixths, 9, "double sixths", "Scale in sixths, each hand in turn: outer fingers lead"),
        (Kind::ChromaticWeak, 10, "weak-finger chromatic", "Chromatic run on fingers 3-4-5 while thumb and second tap the harmony"),
    ];
    for (kind, level, name, subtitle) in virtuoso {
        for t in ORDER {
            add(kind, Mode::Major, t, CATEGORIES[4], level, name, subtitle);
        }
    }
    let power: [(Kind, u8, &str, &str); 5] = [
        (Kind::GrandChords, 6, "grand chords", "Four notes in each hand: drop arm weight, voice the top note"),
        (Kind::Voicing, 7, "singing top voice", "Melody in the little finger over soft inner chords in the same hand"),
        (Kind::Leaps, 8, "bass leaps", "Low octave, then a chord in the middle: move early, land without looking"),
        (Kind::Martellato, 8, "alternating chords", "Hands hammer in turn up through the inversions"),
        (Kind::WideLeft, 9, "sweeping left hand", "Left hand rolls across two octaves under a right-hand melody in octaves"),
    ];
    for (kind, level, name, subtitle) in power {
        for t in ORDER {
            add(kind, Mode::Natural, (t + 9) % 12, CATEGORIES[5], level, name, subtitle);
        }
    }
    let jazz: [(Kind, u8, &str, &str); 5] = [
        (Kind::Blues, 5, "blues scale", "Six notes, two octaves, hands together"),
        (Kind::WholeTone, 6, "whole-tone scale", "All whole steps: an even, floating colour"),
        (Kind::Diminished, 7, "diminished scale", "Whole step, half step: the scale behind dominant runs"),
        (Kind::TwoFiveOne, 7, "ii-V-I voicings", "Rootless left-hand voicings under a swung bebop line"),
        (Kind::Stride, 9, "stride", "Left hand jumps bass to chord while the right hand swings"),
    ];
    for (kind, level, name, subtitle) in jazz {
        for t in ORDER {
            add(kind, Mode::Major, t, CATEGORIES[6], level, name, subtitle);
        }
    }
    out
}

pub fn find(id: &str) -> Option<Exercise> {
    catalogue().into_iter().find(|e| e.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(tonic: u8, mode: Mode, hand: Hand) -> Vec<u8> {
        finger_run(thumb_degrees(tonic, mode, hand), hand, &(0..=7).collect::<Vec<i32>>())
    }

    #[test]
    fn white_key_majors_use_the_textbook_fingering() {
        for tonic in [0, 7, 2, 9, 4] {
            assert_eq!(run(tonic, Mode::Major, Hand::Right), vec![1, 2, 3, 1, 2, 3, 4, 5], "RH {tonic}");
            assert_eq!(run(tonic, Mode::Major, Hand::Left), vec![5, 4, 3, 2, 1, 3, 2, 1], "LH {tonic}");
        }
        assert_eq!(run(5, Mode::Major, Hand::Right), vec![1, 2, 3, 4, 1, 2, 3, 4]);
        assert_eq!(run(5, Mode::Major, Hand::Left), vec![5, 4, 3, 2, 1, 3, 2, 1]);
        assert_eq!(run(11, Mode::Major, Hand::Right), vec![1, 2, 3, 1, 2, 3, 4, 5]);
        assert_eq!(run(11, Mode::Major, Hand::Left), vec![4, 3, 2, 1, 4, 3, 2, 1]);
    }

    #[test]
    fn black_key_majors_keep_thumbs_on_the_standard_white_keys() {
        // (tonic, right-hand thumb degrees, left-hand thumb degrees)
        for (tonic, rh, lh) in [(10, (1, 4), (2, 6)), (3, (1, 5), (2, 6)), (8, (2, 5), (2, 6)), (1, (2, 6), (2, 6)), (6, (3, 6), (3, 6))] {
            assert_eq!(thumb_degrees(tonic, Mode::Major, Hand::Right), rh, "RH {tonic}");
            assert_eq!(thumb_degrees(tonic, Mode::Major, Hand::Left), lh, "LH {tonic}");
        }
        assert_eq!(run(10, Mode::Major, Hand::Left), vec![3, 2, 1, 4, 3, 2, 1, 3]);
        assert_eq!(run(6, Mode::Major, Hand::Left), vec![4, 3, 2, 1, 3, 2, 1, 4]);
        assert_eq!(run(1, Mode::Major, Hand::Right), vec![2, 3, 1, 2, 3, 4, 1, 2]);
    }

    #[test]
    fn no_scale_puts_a_thumb_on_a_black_key() {
        for mode in [Mode::Major, Mode::Natural, Mode::Harmonic, Mode::Melodic] {
            for tonic in 0..12u8 {
                for hand in [Hand::Right, Hand::Left] {
                    let (a, b) = thumb_degrees(tonic, mode, hand);
                    for d in [a, b] {
                        let pc = (tonic as i32 + intervals(mode, true)[d]) % 12;
                        assert!(!is_black(pc as u8), "{mode:?} {tonic} {hand:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn arpeggio_fingering_matches_the_common_patterns() {
        let ex = |tonic, mode| catalogue().into_iter().find(|e| e.kind == Kind::Arpeggio && e.tonic == tonic && e.mode == mode).unwrap();
        let c = ex(0, Mode::Major);
        assert_eq!(arp_fingers(&c, Hand::Right, 7), vec![1, 2, 3, 1, 2, 3, 5]);
        assert_eq!(arp_fingers(&c, Hand::Left, 7), vec![5, 4, 2, 1, 4, 2, 1]);
        assert_eq!(arp_fingers(&ex(2, Mode::Major), Hand::Left, 4), vec![5, 3, 2, 1]);
        assert_eq!(arp_fingers(&ex(10, Mode::Major), Hand::Right, 4), vec![4, 1, 2, 4]);
        assert_eq!(arp_fingers(&ex(10, Mode::Major), Hand::Left, 4), vec![3, 2, 1, 3]);
        assert_eq!(arp_fingers(&ex(3, Mode::Major), Hand::Left, 4), vec![2, 1, 4, 2]);
    }

    #[test]
    fn every_exercise_builds_a_playable_song() {
        let all = catalogue();
        assert!(all.len() > 150);
        let mut ids = std::collections::HashSet::new();
        for ex in &all {
            assert!(ids.insert(ex.id.clone()), "duplicate id {}", ex.id);
            let song = ex.build();
            assert!(song.notes.len() >= 10, "{}", ex.id);
            assert!(song.notes.iter().all(|n| (21..=108).contains(&n.pitch) && (1..=5).contains(&n.finger) && n.dur > 0.0), "{}", ex.id);
            assert!(song.notes.windows(2).all(|w| w[0].start <= w[1].start), "{}", ex.id);
            assert!(song.notes.iter().any(|n| n.hand == Hand::Left) && song.notes.iter().any(|n| n.hand == Hand::Right), "{}", ex.id);
            assert!(song.duration >= song.notes.last().unwrap().start && song.bars.len() >= 2, "{}", ex.id);
            // Every note belongs to the key the cover shows.
            assert!(song.notes.iter().all(|n| ex.pcs & (1 << (n.pitch % 12)) != 0 || ex.kind == Kind::Cadence), "{}", ex.id);
        }
    }

    #[test]
    fn c_major_two_octaves_is_the_scale_everyone_knows() {
        let song = find("TwoOctaves-Major-0").unwrap().build();
        let rh: Vec<u8> = song.notes.iter().filter(|n| n.hand == Hand::Right).take(15).map(|n| n.pitch).collect();
        assert_eq!(rh, vec![60, 62, 64, 65, 67, 69, 71, 72, 74, 76, 77, 79, 81, 83, 84]);
        let fingers: Vec<u8> = song.notes.iter().filter(|n| n.hand == Hand::Right).take(15).map(|n| n.finger).collect();
        assert_eq!(fingers, vec![1, 2, 3, 1, 2, 3, 4, 1, 2, 3, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn melodic_minor_comes_down_natural() {
        let song = find("TwoOctaves-Melodic-9").unwrap().build();
        let rh: Vec<u8> = song.notes.iter().filter(|n| n.hand == Hand::Right).map(|n| n.pitch % 12).collect();
        assert_eq!(&rh[5..8], &[6, 8, 9]); // F# G# A going up
        assert_eq!(&rh[15..17], &[7, 5]); // G F coming down
    }
}
