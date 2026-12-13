//! Turns what the listening model heard in any recording (band, vocals, anything) into a
//! piano arrangement: the tune in the right hand over a flowing left hand built from the
//! song's own chords, on a steady beat with real bars.
//!
//! Steps: find the tempo and the downbeat, read the chord under every half bar, pull out
//! the melody line, then write the two hands.

use crate::transcribe::{Heard, RawNote, FPS, PITCHES};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrNote {
    /// In beats from the first bar line.
    pub start: f64,
    pub dur: f64,
    pub pitch: u8,
    pub vel: u8,
    pub right: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chord {
    /// Pitch class of the root, 0 = C.
    pub root: u8,
    pub minor: bool,
}

pub struct Arrangement {
    pub bpm: f64,
    pub notes: Vec<ArrNote>,
    /// One chord per half bar.
    pub chords: Vec<Chord>,
}

/// How strongly something new starts at each frame.
fn onset_envelope(heard: &Heard) -> Vec<f32> {
    let raw: Vec<f32> = heard.onsets.iter().map(|f| f.iter().map(|v| (v - 0.15).max(0.0)).sum()).collect();
    // Remove the slow-moving level so loud passages do not swamp the pulse.
    let n = raw.len();
    let half = 40usize;
    let mut prefix = vec![0.0f64; n + 1];
    for i in 0..n {
        prefix[i + 1] = prefix[i] + raw[i] as f64;
    }
    (0..n)
        .map(|i| {
            let (a, b) = (i.saturating_sub(half), (i + half + 1).min(n));
            (raw[i] - ((prefix[b] - prefix[a]) / (b - a) as f64) as f32).max(0.0)
        })
        .collect()
}

fn at(env: &[f32], pos: f64) -> f32 {
    let i = pos.round() as isize;
    if i < 0 { 0.0 } else { (i - 1..=i + 1).filter_map(|k| env.get(k as usize)).fold(0.0f32, |m, v| m.max(*v)) }
}

/// Beats per minute and the frame of the first beat.
pub fn find_beat(env: &[f32]) -> (f64, f64) {
    let n = env.len();
    if n < 200 {
        return (120.0, 0.0);
    }
    // Coarse: autocorrelation at one and two beats, with a gentle preference for mid tempos.
    let mut best = (0.0f64, 120.0f64);
    let mut bpm = 60.0;
    while bpm <= 180.0 {
        let lag = FPS * 60.0 / bpm;
        let mut s = 0.0f64;
        for t in 0..n {
            let e = env[t] as f64;
            if e > 0.0 {
                s += e * (at(env, t as f64 + lag) as f64 + 0.5 * at(env, t as f64 + 2.0 * lag) as f64 + 0.25 * at(env, t as f64 + 4.0 * lag) as f64);
            }
        }
        let prior = (-0.5 * ((bpm / 112.0f64).log2() / 0.75).powi(2)).exp();
        if s * prior > best.0 {
            best = (s * prior, bpm);
        }
        bpm += 0.5;
    }
    // Fine: slide a comb of beats over the whole track for the exact tempo and phase.
    let mut fine = (f64::MIN, best.1, 0.0f64);
    for step in -40..=40 {
        let bpm = best.1 * (1.0 + step as f64 * 0.0004);
        let period = FPS * 60.0 / bpm;
        let mut phase = 0.0;
        while phase < period {
            let mut s = 0.0f64;
            let mut pos = phase;
            while pos < n as f64 {
                s += at(env, pos) as f64;
                pos += period;
            }
            if s > fine.0 {
                fine = (s, bpm, phase);
            }
            phase += 1.0;
        }
    }
    (fine.1, fine.2)
}

const NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

impl Chord {
    pub fn name(&self) -> String {
        format!("{}{}", NAMES[self.root as usize], if self.minor { "m" } else { "" })
    }
    fn third(&self) -> i32 {
        if self.minor { 3 } else { 4 }
    }
    fn index(&self) -> usize {
        self.root as usize + if self.minor { 12 } else { 0 }
    }
    fn from_index(i: usize) -> Chord {
        Chord { root: (i % 12) as u8, minor: i >= 12 }
    }
}

/// The best chord for each segment, smoothed so it does not flicker.
/// Each segment gives (all-notes chroma, bass chroma).
pub fn read_chords(segments: &[([f32; 12], [f32; 12])]) -> Vec<Chord> {
    if segments.is_empty() {
        return Vec::new();
    }
    let score = |seg: &([f32; 12], [f32; 12]), c: Chord| -> f32 {
        let (all, bass) = seg;
        let total: f32 = all.iter().sum::<f32>().max(1e-6);
        let bass_total: f32 = bass.iter().sum::<f32>().max(1e-6);
        let tone = |o: i32| all[((c.root as i32 + o) % 12) as usize] / total;
        let low = |o: i32| bass[((c.root as i32 + o) % 12) as usize] / bass_total;
        let inside = tone(0) + tone(c.third()) + tone(7);
        // The other third is the note that most contradicts this chord.
        let clash = tone(if c.minor { 4 } else { 3 });
        inside * 1.0 + tone(0) * 0.25 - clash * 0.6 - (1.0 - inside) * 0.35 + low(0) * 0.8 + low(7) * 0.1
    };
    let scores: Vec<[f32; 24]> = segments.iter().map(|s| std::array::from_fn(|i| score(s, Chord::from_index(i)))).collect();
    let stay = 0.07f32;
    let mut best = vec![scores[0]];
    let mut from: Vec<[usize; 24]> = vec![[0; 24]];
    for s in 1..scores.len() {
        let prev = best[s - 1];
        let top = (0..24).max_by(|a, b| prev[*a].total_cmp(&prev[*b])).unwrap_or(0);
        let mut row = [0.0f32; 24];
        let mut back = [0usize; 24];
        for c in 0..24 {
            let (v, f) = if prev[c] + stay >= prev[top] { (prev[c] + stay, c) } else { (prev[top], top) };
            row[c] = v + scores[s][c];
            back[c] = f;
        }
        best.push(row);
        from.push(back);
    }
    let last = best.last().unwrap();
    let mut c = (0..24).max_by(|a, b| last[*a].total_cmp(&last[*b])).unwrap_or(0);
    let mut out = vec![Chord::from_index(c); scores.len()];
    for s in (1..scores.len()).rev() {
        c = from[s][c];
        out[s - 1] = Chord::from_index(c);
    }
    out
}

/// The tune: at every moment the highest confident note, with strays removed.
/// Input and output times are in beats.
pub fn pick_melody(notes: &[(f64, f64, u8, u8)]) -> Vec<(f64, f64, u8, u8)> {
    let mut cand: Vec<(f64, f64, u8, u8)> = notes.iter().copied().filter(|n| (55..=96).contains(&n.2) && n.1 >= 0.2).collect();
    cand.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.2.cmp(&a.2)));
    let mut vels: Vec<u8> = cand.iter().map(|n| n.3).collect();
    vels.sort();
    let floor = vels.get(vels.len() / 4).copied().unwrap_or(0);
    // Skyline: snap to sixteenths, keep the top note of each slot, and let a new higher or
    // later note cut the previous one off.
    let mut line: Vec<(f64, f64, u8, u8)> = Vec::new();
    for n in cand.into_iter().filter(|n| n.3 >= floor) {
        let start = (n.0 * 4.0).round() / 4.0;
        if let Some(last) = line.last_mut() {
            if (last.0 - start).abs() < 1e-9 {
                continue; // a higher note already owns this slot
            }
            // A lower note under one still ringing is accompaniment, not tune.
            if n.2 + 2 < last.2 && start < last.0 + last.1.min(1.0) - 1e-9 {
                continue;
            }
            last.1 = last.1.min(start - last.0);
        }
        line.push((start, n.1, n.2, n.3));
    }
    // Strays: a note far from the notes around it is usually an overtone or another part.
    let pitches: Vec<i32> = line.iter().map(|n| n.2 as i32).collect();
    let mut keep = vec![true; line.len()];
    for i in 0..line.len() {
        let (a, b) = (i.saturating_sub(4), (i + 5).min(line.len()));
        let mut near: Vec<i32> = (a..b).filter(|j| *j != i).map(|j| pitches[j]).collect();
        if near.len() < 3 {
            continue;
        }
        near.sort();
        if (pitches[i] - near[near.len() / 2]).abs() > 12 {
            keep[i] = false;
        }
    }
    let mut out: Vec<(f64, f64, u8, u8)> = Vec::new();
    for (i, n) in line.into_iter().enumerate() {
        if keep[i] {
            out.push(n);
        }
    }
    // Tidy lengths: hold each note until the next unless there is a real gap.
    for i in 0..out.len() {
        let next = out.get(i + 1).map_or(out[i].0 + out[i].1.max(1.0), |n| n.0);
        let gap = next - out[i].0;
        let natural = (out[i].1 * 4.0).ceil() / 4.0;
        out[i].1 = if gap <= natural + 0.5 { gap } else { natural }.clamp(0.25, 4.0);
    }
    out
}

fn chroma_segments(heard: &Heard, period: f64, origin: f64, count: usize) -> Vec<([f32; 12], [f32; 12])> {
    (0..count)
        .map(|s| {
            let a = (origin + s as f64 * 2.0 * period).max(0.0) as usize;
            let b = ((origin + (s + 1) as f64 * 2.0 * period) as usize).min(heard.frames.len());
            let (mut all, mut bass) = ([0.0f32; 12], [0.0f32; 12]);
            let opening = a + ((b.saturating_sub(a)) as f64 * 0.15) as usize;
            for (i, f) in heard.frames.get(a..b).unwrap_or(&[]).iter().enumerate() {
                for p in 0..PITCHES {
                    if f[p] > 0.15 {
                        // Pitch 21 is A0, pitch class 9.
                        all[(p + 9) % 12] += f[p];
                    }
                }
                // The bass is the lowest note sounding; what it plays as the chord arrives
                // is nearly always the root, so that counts for much more.
                if let Some(p) = (0..44).find(|p| f[*p] > 0.3) {
                    bass[(p + 9) % 12] += if a + i <= opening { 6.0 } else { 1.0 };
                }
            }
            (all, bass)
        })
        .collect()
}

/// The beat grid and harmony found in a recording.
pub struct Grid {
    pub bpm: f64,
    /// Frames per beat.
    pub period: f64,
    /// Frame where bar 1 starts.
    pub origin: f64,
    pub bars: usize,
    /// One chord per half bar.
    pub chords: Vec<Chord>,
    env: Vec<f32>,
}

impl Grid {
    pub fn to_beats(&self, secs: f64) -> f64 {
        (secs * FPS - self.origin) / self.period
    }
}

pub fn grid(heard: &Heard) -> Result<Grid, String> {
    if heard.notes.is_empty() || heard.frames.len() < 400 {
        return Err("There was not enough music in that recording to arrange".into());
    }
    let env = onset_envelope(heard);
    let (bpm, phase) = find_beat(&env);
    let period = FPS * 60.0 / bpm;
    let beat_count = ((heard.frames.len() as f64 - phase) / period).floor().max(8.0) as usize;

    // Downbeat: of the four possible bar positions, the one where the bass lands hardest.
    let mut bar_score = [0.0f32; 4];
    for b in 0..beat_count {
        let f = (phase + b as f64 * period).round() as usize;
        let mut low = 0.0;
        for t in f.saturating_sub(2)..(f + 3).min(heard.onsets.len()) {
            low += heard.onsets[t][..28].iter().sum::<f32>() + 0.25 * heard.onsets[t][28..].iter().sum::<f32>();
        }
        bar_score[b % 4] += low;
    }
    let down = (0..4).max_by(|a, b| bar_score[*a].total_cmp(&bar_score[*b])).unwrap_or(0);

    // Start the piece at the bar where the music begins.
    let first_note = heard.notes.iter().map(|n| n.start).fold(f64::MAX, f64::min) * FPS;
    let mut origin = phase + down as f64 * period;
    while origin > first_note {
        origin -= 4.0 * period;
    }
    while origin + 4.0 * period <= first_note {
        origin += 4.0 * period;
    }
    let to_beats = |secs: f64| (secs * FPS - origin) / period;
    let end_beats = heard.notes.iter().map(|n| to_beats(n.start + n.dur)).fold(0.0, f64::max);
    let bars = ((end_beats / 4.0).ceil() as usize).max(1);

    let chords = read_chords(&chroma_segments(heard, period, origin, bars * 2));
    Ok(Grid { bpm, period, origin, bars, chords, env })
}

pub fn arrange(heard: &Heard) -> Result<Arrangement, String> {
    let g = grid(heard)?;
    let Grid { bpm, period, origin, bars, .. } = g;
    let chords = g.chords.clone();
    let env = &g.env;
    let to_beats = |secs: f64| g.to_beats(secs);
    let heard_beats: Vec<(f64, f64, u8, u8)> = heard.notes.iter().map(|n| (to_beats(n.start), n.dur * FPS / period, n.pitch, n.vel)).collect();
    let mut melody = pick_melody(&heard_beats);
    if melody.len() < 8 {
        return Err("No clear tune could be found in that recording".into());
    }
    // Sit the tune where it sings on a piano.
    let mut sorted: Vec<u8> = melody.iter().map(|n| n.2).collect();
    sorted.sort();
    let median = sorted[sorted.len() / 2] as i32;
    let shift = if median < 64 { ((64 - median + 11) / 12) * 12 } else if median > 79 { -(((median - 79 + 11) / 12) * 12) } else { 0 };
    for n in melody.iter_mut() {
        let mut p = n.2 as i32 + shift;
        while p < 57 {
            p += 12;
        }
        while p > 96 {
            p -= 12;
        }
        n.2 = p as u8;
    }

    // How busy each bar is, to choose between a calm and a flowing left hand.
    let mut density = vec![0.0f32; bars];
    for (i, e) in env.iter().enumerate() {
        let b = ((i as f64 - origin) / (4.0 * period)).floor();
        if b >= 0.0 && (b as usize) < bars {
            density[b as usize] += e;
        }
    }
    let mut ranked = density.clone();
    ranked.sort_by(|a, b| a.total_cmp(b));
    let typical = ranked[ranked.len() / 2].max(1e-6);

    let mut notes: Vec<ArrNote> = Vec::new();
    let melody_at = |t: f64| melody.iter().find(|n| n.0 <= t + 1e-9 && n.0 + n.1 > t + 1e-9).copied();
    let lowest_melody = |a: f64, b: f64| melody.iter().filter(|n| n.0 < b && n.0 + n.1 > a).map(|n| n.2).min();

    for n in &melody {
        notes.push(ArrNote { start: n.0, dur: n.1, pitch: n.2, vel: (78 + n.3 / 4).min(112), right: true });
    }
    for bar in 0..bars {
        let last_bar = bar + 1 == bars;
        let calm = density[bar] < typical * 0.55;
        for half in 0..2 {
            let seg = bar * 2 + half;
            let chord = chords[seg];
            let t0 = seg as f64 * 2.0;
            let whole_bar = half == 0 && chords.get(seg + 1) == Some(&chord);
            if half == 1 && chords[seg - 1] == chord {
                // Already covered by the bar-long figure.
            } else {
                // ---- Left hand ----
                // Bass roots from A1 up to Ab2.
                let root = 36 + chord.root as i32 - if chord.root >= 9 { 12 } else { 0 };
                let (fifth, octave, tenth) = (root + 7, root + 12, root + 12 + chord.third());
                let ceiling = lowest_melody(t0, t0 + if whole_bar { 4.0 } else { 2.0 }).map_or(59, |m| (m as i32 - 3).min(59));
                let fit = |mut p: i32| {
                    while p > ceiling {
                        p -= 12;
                    }
                    p
                };
                let fifth = fit(fifth);
                let figure: Vec<(f64, f64, i32, u8)> = if last_bar {
                    vec![(0.0, 4.0, root, 70), (0.0, 4.0, fifth, 60), (0.0, 4.0, octave, 64)]
                } else if whole_bar && calm {
                    vec![(0.0, 2.0, root, 66), (1.0, 2.0, fifth, 54), (2.0, 2.0, fit(octave), 58), (3.0, 1.0, fifth, 52)]
                } else if whole_bar {
                    vec![(0.0, 1.5, root, 70), (0.5, 1.0, fifth, 54), (1.0, 1.0, fit(octave), 58), (1.5, 1.0, fit(tenth), 60), (2.0, 1.0, fit(octave + 7), 56), (2.5, 1.0, fit(tenth), 58), (3.0, 1.0, fit(octave), 56), (3.5, 0.5, fifth, 52)]
                } else if calm {
                    vec![(0.0, 2.0, root, 66), (1.0, 1.0, fifth, 54)]
                } else {
                    vec![(0.0, 1.0, root, 70), (0.5, 1.0, fifth, 54), (1.0, 1.0, fit(octave), 58), (1.5, 0.5, fit(tenth), 58)]
                };
                for (at, dur, p, vel) in figure {
                    notes.push(ArrNote { start: t0 + at, dur, pitch: p.clamp(24, 72) as u8, vel, right: false });
                }
            }
            // ---- Right hand harmony under long tune notes, or on its own when the tune rests ----
            let tones = |below: i32, count: usize| -> Vec<i32> {
                let mut out = Vec::new();
                let mut p = below - 1;
                while out.len() < count && p >= 60 && p > below - 10 {
                    let rel = (p - chord.root as i32).rem_euclid(12);
                    if rel == 0 || rel == chord.third() || rel == 7 {
                        out.push(p);
                    }
                    p -= 1;
                }
                out
            };
            match melody_at(t0) {
                Some(m) if m.0 + m.1 - t0 >= 1.0 => {
                    let room = (m.0 + m.1 - t0).min(2.0);
                    for p in tones(m.2 as i32, 2) {
                        notes.push(ArrNote { start: t0, dur: room, pitch: p as u8, vel: 56, right: true });
                    }
                }
                None if lowest_melody(t0, t0 + 2.0).is_none() => {
                    for p in tones(77, 3) {
                        notes.push(ArrNote { start: t0, dur: 2.0, pitch: p as u8, vel: 54, right: true });
                    }
                }
                _ => {}
            }
        }
    }
    notes.retain(|n| n.start >= 0.0 && n.dur > 0.0);
    notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    notes.dedup_by(|b, a| (a.start - b.start).abs() < 1e-9 && a.pitch == b.pitch);
    Ok(Arrangement { bpm, notes, chords })
}

/// Two-track MIDI (right hand, left hand) at the arrangement's own tempo.
pub fn to_midi(arr: &Arrangement) -> Vec<u8> {
    to_midi_in(arr, 4)
}

/// The same, with `beats_per_bar` quarter-note beats to the bar.
pub fn to_midi_in(arr: &Arrangement, beats_per_bar: u8) -> Vec<u8> {
    use midly::{num::*, Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};
    const TPQ: u16 = 480;
    let ticks = |beats: f64| (beats * TPQ as f64).round().max(0.0) as u32;
    let mut smf = Smf::new(Header::new(Format::Parallel, Timing::Metrical(u15::new(TPQ))));
    let tempo = (60_000_000.0 / arr.bpm).round() as u32;
    for (name, right) in [(&b"Right"[..], true), (&b"Left"[..], false)] {
        let mut evs: Vec<(u32, bool, u8, u8)> = Vec::new();
        for n in arr.notes.iter().filter(|n| n.right == right) {
            let a = ticks(n.start);
            // Leave a sliver before the next strike of the same key.
            let b = (ticks(n.start + n.dur).saturating_sub(12)).max(a + 1);
            evs.push((a, true, n.pitch, n.vel.max(1)));
            evs.push((b, false, n.pitch, 0));
        }
        evs.sort_by_key(|e| (e.0, e.1));
        let mut track = vec![
            TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::TrackName(name)) },
            TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::Tempo(u24::new(tempo))) },
            TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::TimeSignature(beats_per_bar.clamp(1, 12), 2, 24, 8)) },
        ];
        let mut at = 0;
        for (t, on, pitch, vel) in evs {
            let message = if on { MidiMessage::NoteOn { key: u7::new(pitch.min(127)), vel: u7::new(vel.min(127)) } } else { MidiMessage::NoteOff { key: u7::new(pitch.min(127)), vel: u7::new(0) } };
            track.push(TrackEvent { delta: u28::new(t - at), kind: TrackEventKind::Midi { channel: u4::new(0), message } });
            at = t;
        }
        track.push(TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::EndOfTrack) });
        smf.tracks.push(track);
    }
    let mut bytes = Vec::new();
    let _ = smf.write(&mut bytes);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::{Hand, Song};

    /// What the model would report for a perfectly clean performance of `notes` (seconds).
    fn fake_heard(notes: &[RawNote]) -> Heard {
        let len = notes.iter().map(|n| n.start + n.dur).fold(0.0, f64::max);
        let frames_n = (len * FPS) as usize + 40;
        let (mut frames, mut onsets) = (vec![[0.0f32; PITCHES]; frames_n], vec![[0.0f32; PITCHES]; frames_n]);
        for n in notes {
            let (a, b, p) = ((n.start * FPS) as usize, ((n.start + n.dur) * FPS) as usize, (n.pitch - 21) as usize);
            for f in frames[a..b.min(frames_n)].iter_mut() {
                f[p] = 0.8;
            }
            onsets[a][p] = 0.9;
        }
        Heard { frames, onsets, notes: notes.to_vec() }
    }

    fn click_track(bpm: f64, offset: f64) -> Vec<f32> {
        let mut env = vec![0.0f32; (FPS * 40.0) as usize];
        let mut t = offset;
        while (t * FPS) as usize + 1 < env.len() {
            env[(t * FPS).round() as usize] = 1.0;
            t += 60.0 / bpm;
        }
        env
    }

    #[test]
    fn finds_tempo_and_phase_of_a_click_track() {
        for (bpm, offset) in [(100.0, 0.2), (128.0, 0.05), (84.0, 0.4)] {
            let (found, phase) = find_beat(&click_track(bpm, offset));
            assert!((found - bpm).abs() < 0.6, "wanted {bpm}, found {found}");
            let period = FPS * 60.0 / found;
            let err = ((phase - offset * FPS + period / 2.0).rem_euclid(period) - period / 2.0).abs();
            assert!(err < 3.0, "{bpm}: phase off by {err} frames");
        }
    }

    #[test]
    fn reads_plain_triads_and_does_not_flicker() {
        let seg = |pcs: &[usize], bass: usize| {
            let (mut all, mut low) = ([0.02f32; 12], [0.0f32; 12]);
            for p in pcs {
                all[*p] = 1.0;
            }
            low[bass] = 1.0;
            (all, low)
        };
        let mut noisy = seg(&[0, 4, 7], 0);
        noisy.0[9] = 0.5; // a passing A over C major must not flip it to A minor
        let chords = read_chords(&[seg(&[0, 4, 7], 0), noisy, seg(&[5, 9, 0], 5), seg(&[7, 11, 2], 7), seg(&[9, 0, 4], 9)]);
        let names: Vec<String> = chords.iter().map(Chord::name).collect();
        assert_eq!(names, vec!["C", "C", "F", "G", "Am"]);
    }

    #[test]
    fn melody_is_the_top_line_without_strays() {
        // Tune on top (72..79), chords underneath, one absurd stray two octaves up.
        let mut notes = Vec::new();
        for (i, p) in [72u8, 74, 76, 77, 79, 77, 76, 74].iter().enumerate() {
            notes.push((i as f64, 1.0, *p, 90));
            notes.push((i as f64, 1.0, 60, 80));
            notes.push((i as f64, 1.0, 64, 80));
        }
        notes.push((3.5, 0.3, 101, 90));
        notes.push((4.5, 0.3, 96, 90));
        let tune: Vec<u8> = pick_melody(&notes).iter().map(|n| n.2).collect();
        assert_eq!(tune, vec![72, 74, 76, 77, 79, 77, 76, 74]);
    }

    #[test]
    fn arranges_the_warm_up_into_two_tidy_hands() {
        let song = Song::demo();
        let raw: Vec<RawNote> = song.notes.iter().map(|n| RawNote { start: n.start + 0.3, dur: n.dur, pitch: n.pitch, vel: n.vel }).collect();
        let arr = arrange(&fake_heard(&raw)).unwrap();
        assert!((arr.bpm - 120.0).abs() < 1.5 || (arr.bpm - 60.0).abs() < 1.0, "bpm {}", arr.bpm);
        // The warm-up's first four bars are A minor, F, C, G.
        if (arr.bpm - 120.0).abs() < 1.5 {
            let names: Vec<String> = arr.chords.iter().step_by(2).take(4).map(Chord::name).collect();
            assert_eq!(names, vec!["Am", "F", "C", "G"]);
        }
        assert!(arr.notes.iter().any(|n| n.right) && arr.notes.iter().any(|n| !n.right));
        // Everything sits on the sixteenth grid, and the hands do not cross.
        assert!(arr.notes.iter().all(|n| ((n.start * 4.0).round() - n.start * 4.0).abs() < 1e-6));
        for l in arr.notes.iter().filter(|n| !n.right) {
            let over = arr.notes.iter().filter(|r| r.right && r.start < l.start + l.dur && r.start + r.dur > l.start).map(|r| r.pitch).min();
            assert!(over.map_or(true, |r| l.pitch < r), "left {} crosses right {:?} at {}", l.pitch, over, l.start);
        }
        // And it loads as a song with both hands and real bars.
        let loaded = Song::from_midi_bytes("t", &to_midi(&arr)).unwrap();
        assert!(loaded.notes.iter().any(|n| n.hand == Hand::Left) && loaded.notes.iter().any(|n| n.hand == Hand::Right));
        let bar = loaded.bars[1] - loaded.bars[0];
        assert!((bar - 240.0 / arr.bpm).abs() < 0.01, "bar {bar}");
    }
}
