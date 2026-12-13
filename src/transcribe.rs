//! Audio to notes: runs the Basic Pitch model (Spotify, Apache-2.0) over a
//! recording and turns its note and onset probabilities into notes, then into
//! a two-track MIDI file the rest of the app already knows how to load.

use tract_onnx::prelude::*;

const MODEL: &[u8] = include_bytes!("../assets/nmp.onnx");
pub const SR: u32 = 22050;
const HOP: usize = 256;
const WINDOW: usize = 43844;
/// Frames the model returns for one window.
const FRAMES: usize = 172;
/// Frames shared by neighbouring windows; half is dropped from each side.
const OVERLAP_FRAMES: usize = 30;
const STEP: usize = WINDOW - OVERLAP_FRAMES * HOP;
pub const PITCHES: usize = 88;
/// Model frames per second.
pub const FPS: f64 = SR as f64 / HOP as f64;

/// Everything the model heard: per-frame note and onset probabilities, and the notes made from them.
pub struct Heard {
    pub frames: Vec<[f32; PITCHES]>,
    pub onsets: Vec<[f32; PITCHES]>,
    pub notes: Vec<RawNote>,
}
const ONSET_THRESH: f32 = 0.5;
const FRAME_THRESH: f32 = 0.3;
const MIN_FRAMES: usize = 11;
const ENERGY_TOL: usize = 11;
/// Onset confidence needed to split a continuous same-pitch sound into two notes.
const RESTRIKE_THRESH: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawNote {
    pub start: f64,
    pub dur: f64,
    pub pitch: u8,
    pub vel: u8,
}

/// Mixes to mono happens before this; `input` is mono at `sr`. Returns mono at 22.05 kHz.
pub fn resample(input: &[f32], sr: u32) -> Vec<f32> {
    if sr == SR {
        return input.to_vec();
    }
    let ratio = sr as f64 / SR as f64;
    // Box-filter before stepping down so high partials do not fold back as false notes.
    let width = ratio.max(1.0);
    let n = (input.len() as f64 / ratio) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let centre = i as f64 * ratio;
        let (a, b) = ((centre - width * 0.5).max(0.0), (centre + width * 0.5).min(input.len() as f64 - 1.0));
        if ratio <= 1.0 {
            let (i0, f) = (centre.floor() as usize, centre.fract() as f32);
            let s1 = input[(i0 + 1).min(input.len() - 1)];
            out.push(input[i0.min(input.len() - 1)] * (1.0 - f) + s1 * f);
        } else {
            let (i0, i1) = (a.round() as usize, (b.round() as usize).max(a.round() as usize));
            out.push(input[i0..=i1].iter().sum::<f32>() / (i1 - i0 + 1) as f32);
        }
    }
    out
}

type Plan = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

fn load_model() -> Result<Plan, String> {
    tract_onnx::onnx()
        .model_for_read(&mut std::io::Cursor::new(MODEL))
        .and_then(|m| m.with_input_fact(0, f32::fact([1, WINDOW, 1]).into()))
        .and_then(|m| m.into_optimized())
        .and_then(|m| m.into_runnable())
        .map_err(|e| format!("Could not load the listening model ({e})"))
}

/// Runs one window; returns (note, onset) probabilities, each `FRAMES * PITCHES`.
fn run_window(plan: &Plan, window: &[f32]) -> Result<(Vec<f32>, Vec<f32>), String> {
    let input = tract_ndarray::Array3::from_shape_vec((1, WINDOW, 1), window.to_vec()).map_err(|e| e.to_string())?;
    let out = plan.run(tvec!(Tensor::from(input).into())).map_err(|e| format!("The listening model failed ({e})"))?;
    // This model file lists its outputs as onset (88), note (88), contour (264 bins).
    let mut found: Vec<Vec<f32>> = Vec::new();
    for t in out.iter() {
        if t.shape().last() == Some(&PITCHES) {
            found.push(t.to_array_view::<f32>().map_err(|e| e.to_string())?.iter().copied().collect());
        }
    }
    if found.len() != 2 || found.iter().any(|v| v.len() != FRAMES * PITCHES) {
        return Err("The listening model returned an unexpected shape".into());
    }
    let note = found.pop().unwrap();
    Ok((note, found.pop().unwrap()))
}

/// Model probabilities for the whole recording: (note, onset), row per frame.
fn probabilities(audio: &[f32], progress: &(dyn Fn(f32) + Sync)) -> Result<(Vec<[f32; PITCHES]>, Vec<[f32; PITCHES]>), String> {
    let plan = load_model()?;
    let lead = OVERLAP_FRAMES / 2 * HOP;
    let mut padded = vec![0.0f32; lead];
    padded.extend_from_slice(audio);
    let count = padded.len().div_ceil(STEP).max(1);
    padded.resize((count - 1) * STEP + WINDOW, 0.0);
    let done = std::sync::atomic::AtomicUsize::new(0);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: std::sync::Mutex<Vec<Option<Result<(Vec<f32>, Vec<f32>), String>>>> = std::sync::Mutex::new((0..count).map(|_| None).collect());
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8).min(count);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= count {
                    break;
                }
                let r = run_window(&plan, &padded[i * STEP..i * STEP + WINDOW]);
                results.lock().unwrap()[i] = Some(r);
                let d = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                progress(d as f32 / count as f32);
            });
        }
    });
    let keep = OVERLAP_FRAMES / 2;
    let (mut notes, mut onsets) = (Vec::new(), Vec::new());
    for r in results.into_inner().unwrap() {
        let (n, o) = r.ok_or("A piece of the recording was skipped")??;
        for f in keep..FRAMES - keep {
            let mut row = [0.0f32; PITCHES];
            row.copy_from_slice(&n[f * PITCHES..(f + 1) * PITCHES]);
            notes.push(row);
            row.copy_from_slice(&o[f * PITCHES..(f + 1) * PITCHES]);
            onsets.push(row);
        }
    }
    let real = (audio.len() / HOP).min(notes.len());
    notes.truncate(real);
    onsets.truncate(real);
    Ok((notes, onsets))
}

/// Turns probabilities into notes (after Basic Pitch's own note-creation step).
pub fn notes_from(frames: &[[f32; PITCHES]], onsets: &[[f32; PITCHES]]) -> Vec<RawNote> {
    let n = frames.len();
    let mut energy: Vec<[f32; PITCHES]> = frames.to_vec();
    let secs = |f: usize| f as f64 * HOP as f64 / SR as f64;
    let mut out = Vec::new();
    let mut emit = |start: usize, end: usize, p: usize, amp: f32| {
        out.push(RawNote { start: secs(start), dur: secs(end) - secs(start), pitch: (p + 21) as u8, vel: (30.0 + amp * 97.0).clamp(1.0, 127.0) as u8 });
    };
    // Follows a note forward from `start` until its energy has been low for a while.
    let follow = |energy: &[[f32; PITCHES]], start: usize, p: usize| {
        let (mut i, mut low) = (start + 1, 0);
        while i < n.saturating_sub(1) && low < ENERGY_TOL {
            low = if energy[i][p] < FRAME_THRESH { low + 1 } else { 0 };
            i += 1;
        }
        i - low
    };
    // Onset peaks, latest first.
    let mut peaks: Vec<(usize, usize)> = Vec::new();
    for t in 1..n.saturating_sub(1) {
        for p in 0..PITCHES {
            let o = onsets[t][p];
            if o >= ONSET_THRESH && o > onsets[t - 1][p] && o >= onsets[t + 1][p] {
                peaks.push((t, p));
            }
        }
    }
    for &(t, p) in peaks.iter().rev() {
        if t >= n.saturating_sub(1) || energy[t][p] < FRAME_THRESH {
            continue;
        }
        let end = follow(&energy, t, p);
        if end.saturating_sub(t) <= MIN_FRAMES {
            continue;
        }
        let amp = frames[t..end].iter().map(|f| f[p]).sum::<f32>() / (end - t) as f32;
        for f in energy[t..end].iter_mut() {
            f[p] = 0.0;
            if p > 0 {
                f[p - 1] = 0.0;
            }
            if p + 1 < PITCHES {
                f[p + 1] = 0.0;
            }
        }
        emit(t, end, p, amp);
    }
    let mut leftovers: Vec<(usize, usize, usize, f32)> = Vec::new();
    // Notes with no clear attack: take the strongest leftover energy until none is left.
    loop {
        let mut best = (FRAME_THRESH, 0, 0);
        for (t, f) in energy.iter().enumerate() {
            for (p, v) in f.iter().enumerate() {
                if *v > best.0 {
                    best = (*v, t, p);
                }
            }
        }
        if best.0 <= FRAME_THRESH {
            break;
        }
        let (_, mid, p) = best;
        let end = follow(&energy, mid, p);
        let (mut start, mut low) = (mid, 0);
        while start > 0 && low < ENERGY_TOL {
            low = if energy[start - 1][p] < FRAME_THRESH { low + 1 } else { 0 };
            start -= 1;
        }
        start += low;
        let end = end.max(mid + 1).min(n);
        let amp = frames[start..end].iter().map(|f| f[p]).sum::<f32>() / (end - start) as f32;
        for f in energy[start..end].iter_mut() {
            f[p] = 0.0;
            if p > 0 {
                f[p - 1] = 0.0;
            }
            if p + 1 < PITCHES {
                f[p + 1] = 0.0;
            }
        }
        leftovers.push((start, end, p, amp));
    }
    drop(emit);
    for (start, end, p, amp) in leftovers {
        let (t0, t1, pitch) = (secs(start), secs(end), (p + 21) as u8);
        // The tail of a note already found: lengthen that note instead of adding one.
        if let Some(prev) = out.iter_mut().find(|n| n.pitch == pitch && (t0 - (n.start + n.dur)).abs() < 0.07) {
            prev.dur = t1 - prev.start;
            continue;
        }
        // Faint leftovers and overtones of a louder note sounding below are not real keys.
        let overtone = out.iter().any(|n| matches!(pitch.saturating_sub(n.pitch), 12 | 19 | 24 | 28) && n.start < t1 && n.start + n.dur > t0);
        if end - start > MIN_FRAMES && amp >= 0.45 && !overtone {
            out.push(RawNote { start: t0, dur: t1 - t0, pitch, vel: (30.0 + amp * 97.0).clamp(1.0, 127.0) as u8 });
        }
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    // A ringing note can look re-struck when a neighbour is hit. Unless the model is
    // sure of the new attack, fold it back into the note it continues.
    let frame_of = |t: f64| ((t * SR as f64 / HOP as f64).round() as usize).min(n.saturating_sub(1));
    let mut merged: Vec<RawNote> = Vec::with_capacity(out.len());
    for note in out {
        let p = (note.pitch - 21) as usize;
        let f = frame_of(note.start);
        let sure = (f.saturating_sub(1)..(f + 2).min(n)).map(|i| onsets[i][p]).fold(0.0f32, f32::max);
        match merged.iter_mut().rev().find(|m| m.pitch == note.pitch) {
            Some(prev) if sure < RESTRIKE_THRESH && note.start - (prev.start + prev.dur) < 0.07 => prev.dur = note.start + note.dur - prev.start,
            _ => merged.push(note),
        }
    }
    merged
}

/// Runs the model over a mono recording at `sr`. `progress` is called with 0..1 from worker threads.
pub fn listen(mono: &[f32], sr: u32, progress: &(dyn Fn(f32) + Sync)) -> Result<Heard, String> {
    if mono.len() < sr as usize {
        return Err("That recording is too short to learn from".into());
    }
    let audio = resample(mono, sr);
    let (frames, onsets) = probabilities(&audio, progress)?;
    let notes = notes_from(&frames, &onsets);
    if notes.is_empty() {
        return Err("No notes could be heard in that recording".into());
    }
    Ok(Heard { frames, onsets, notes })
}

/// Notes heard in a mono recording at `sr`.
pub fn transcribe(mono: &[f32], sr: u32, progress: &(dyn Fn(f32) + Sync)) -> Result<Vec<RawNote>, String> {
    listen(mono, sr, progress).map(|h| h.notes)
}

/// Writes notes as a two-track MIDI file (right hand, left hand) at 120 bpm.
pub fn to_midi(notes: &[RawNote]) -> Vec<u8> {
    use midly::{num::*, Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};
    const TPQ: u16 = 480;
    let ticks = |secs: f64| (secs * 2.0 * TPQ as f64).round().max(0.0) as u32;
    let mut smf = Smf::new(Header::new(Format::Parallel, Timing::Metrical(u15::new(TPQ))));
    for (name, right) in [(&b"Right"[..], true), (&b"Left"[..], false)] {
        let mut evs: Vec<(u32, bool, u8, u8)> = Vec::new();
        for n in notes.iter().filter(|n| (n.pitch >= 60) == right) {
            let (a, b) = (ticks(n.start), ticks(n.start + n.dur).max(ticks(n.start) + 1));
            evs.push((a, true, n.pitch, n.vel.max(1)));
            evs.push((b, false, n.pitch, 0));
        }
        // Offs before ons at the same tick, so a repeated note is not cut short.
        evs.sort_by_key(|e| (e.0, e.1));
        let mut track = vec![
            TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::TrackName(name)) },
            TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::Tempo(u24::new(500_000))) },
        ];
        let mut at = 0;
        for (t, on, pitch, vel) in evs {
            let message = if on { MidiMessage::NoteOn { key: u7::new(pitch), vel: u7::new(vel) } } else { MidiMessage::NoteOff { key: u7::new(pitch), vel: u7::new(0) } };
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
    use crate::audio::{Cmd, Synth};
    use crate::song::{Hand, Song};

    #[test]
    fn midi_round_trip_keeps_notes_and_hands() {
        let notes = vec![RawNote { start: 0.5, dur: 0.5, pitch: 48, vel: 70 }, RawNote { start: 0.5, dur: 1.0, pitch: 72, vel: 90 }, RawNote { start: 1.0, dur: 0.25, pitch: 48, vel: 70 }];
        let song = Song::from_midi_bytes("t", &to_midi(&notes)).unwrap();
        assert_eq!(song.notes.len(), 3);
        assert!(song.notes.iter().all(|n| (n.hand == Hand::Right) == (n.pitch >= 60)));
        let high = song.notes.iter().find(|n| n.pitch == 72).unwrap();
        assert!((high.start - 0.5).abs() < 0.005 && (high.dur - 1.0).abs() < 0.005);
    }

    #[test]
    fn resample_halves_length_from_44k() {
        let out = resample(&vec![0.25; 44100], 44100);
        assert!((out.len() as i64 - 22050).abs() <= 1);
        assert!(out.iter().all(|s| (s - 0.25).abs() < 1e-5));
    }

    /// Plays the warm-up through the built-in synth and checks the model hears it back.
    #[test]
    fn hears_back_the_demo_song() {
        let song = Song::demo();
        let sr = 44100u32;
        let mut synth = Synth::new(sr as f32);
        let mut events: Vec<(f64, Option<u8>, u8)> = Vec::new();
        for n in song.notes.iter().filter(|n| n.start < 12.0) {
            events.push((n.start, Some(n.vel), n.pitch));
            events.push((n.start + n.dur, None, n.pitch));
        }
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut mono = Vec::new();
        let mut next = 0;
        let mut buf = [0.0f32; 512];
        while mono.len() < 13 * sr as usize {
            let t = mono.len() as f64 / sr as f64;
            while next < events.len() && events[next].0 <= t {
                synth.handle(match events[next].1 {
                    Some(vel) => Cmd::On(events[next].2, vel),
                    None => Cmd::Off(events[next].2),
                });
                next += 1;
            }
            synth.render(&mut buf);
            mono.extend(buf.chunks_exact(2).map(|f| (f[0] + f[1]) * 0.5));
        }
        let started = std::time::Instant::now();
        let heard = transcribe(&mono, sr, &|_| {}).unwrap();
        let wanted: Vec<_> = song.notes.iter().filter(|n| n.start < 12.0).collect();
        let found = wanted.iter().filter(|w| heard.iter().any(|h| h.pitch == w.pitch && (h.start - w.start).abs() < 0.08)).count();
        let extra = heard.iter().filter(|h| !wanted.iter().any(|w| w.pitch == h.pitch && (h.start - w.start).abs() < 0.08)).count();
        println!("wanted {} found {} extra {} in {:?}", wanted.len(), found, extra, started.elapsed());
        assert!(found as f32 >= wanted.len() as f32 * 0.9, "only {found} of {}", wanted.len());
        // The synth is far from the real pianos the model learned on, so some ghosts are expected here.
        assert!((extra as f32) < wanted.len() as f32 * 0.4, "{extra} false notes");
    }
}
