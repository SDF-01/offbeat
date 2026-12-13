//! Song model and MIDI file import. All times are seconds at 100% tempo.

use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use std::collections::HashMap;

pub const PITCH_MIN: u8 = 21; // A0
pub const PITCH_MAX: u8 = 108; // C8

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hand {
    Left,
    Right,
}

#[derive(Clone, Debug)]
pub struct Note {
    pub start: f64,
    pub dur: f64,
    pub pitch: u8,
    pub vel: u8,
    pub hand: Hand,
    /// Suggested finger, 1 (thumb) to 5; 0 when there is none.
    pub finger: u8,
}

#[derive(Clone, Debug)]
pub struct Song {
    pub title: String,
    /// Sorted by start time, then pitch.
    pub notes: Vec<Note>,
    pub duration: f64,
    /// Start time of each bar.
    pub bars: Vec<f64>,
}

/// Converts absolute ticks to seconds through a tempo map.
struct TempoMap {
    tpq: f64,
    /// (tick, seconds at tick, microseconds per quarter from here on)
    segs: Vec<(u64, f64, f64)>,
}

impl TempoMap {
    fn new(tpq: f64, mut changes: Vec<(u64, u32)>) -> Self {
        changes.sort_by_key(|c| c.0);
        let mut segs: Vec<(u64, f64, f64)> = vec![(0, 0.0, 500_000.0)];
        for (tick, uspq) in changes {
            let (lt, ls, lu) = *segs.last().unwrap();
            let secs = ls + (tick - lt) as f64 * lu / 1e6 / tpq;
            if tick == lt {
                segs.last_mut().unwrap().2 = uspq as f64;
            } else {
                segs.push((tick, secs, uspq as f64));
            }
        }
        Self { tpq, segs }
    }

    fn secs(&self, tick: u64) -> f64 {
        let i = self.segs.partition_point(|s| s.0 <= tick).saturating_sub(1);
        let (t, s, u) = self.segs[i];
        s + (tick - t) as f64 * u / 1e6 / self.tpq
    }
}

struct RawNote {
    track: usize,
    start: u64,
    end: u64,
    pitch: u8,
    vel: u8,
}

impl Song {
    pub fn from_midi_bytes(title: &str, bytes: &[u8]) -> Result<Song, String> {
        let smf = Smf::parse(bytes).map_err(|e| format!("Not a readable MIDI file ({e})"))?;
        let mut tempo_changes: Vec<(u64, u32)> = Vec::new();
        let tpq = match smf.header.timing {
            Timing::Metrical(t) => t.as_int() as f64,
            // Fixed-rate files: express ticks/second as ticks/quarter at 120 bpm.
            Timing::Timecode(fps, sub) => fps.as_f32() as f64 * sub as f64 / 2.0,
        };
        if tpq <= 0.0 {
            return Err("MIDI file has an invalid time base".into());
        }

        let mut raw: Vec<RawNote> = Vec::new();
        let mut time_sigs: Vec<(u64, u32, u32)> = Vec::new();
        let mut hints: HashMap<usize, Hand> = HashMap::new();
        let mut last_tick = 0u64;

        for (ti, track) in smf.tracks.iter().enumerate() {
            let mut tick = 0u64;
            let mut open: HashMap<(u8, u8), Vec<(u64, u8)>> = HashMap::new();
            for ev in track {
                tick += ev.delta.as_int() as u64;
                match ev.kind {
                    TrackEventKind::Meta(MetaMessage::Tempo(t)) => {
                        tempo_changes.push((tick, t.as_int()))
                    }
                    TrackEventKind::Meta(MetaMessage::TimeSignature(n, d, _, _)) => {
                        time_sigs.push((tick, n as u32, d as u32))
                    }
                    TrackEventKind::Meta(MetaMessage::TrackName(name)) => {
                        let n = String::from_utf8_lossy(name).to_lowercase();
                        if n.contains("left") || n.contains("lh") || n.contains("l.h") || n.contains("bass") {
                            hints.insert(ti, Hand::Left);
                        } else if n.contains("right") || n.contains("rh") || n.contains("r.h") || n.contains("treble") {
                            hints.insert(ti, Hand::Right);
                        }
                    }
                    TrackEventKind::Midi { channel, message } => {
                        let ch = channel.as_int();
                        if ch == 9 {
                            continue; // drums
                        }
                        let (key, vel, on) = match message {
                            MidiMessage::NoteOn { key, vel } => (key.as_int(), vel.as_int(), vel.as_int() > 0),
                            MidiMessage::NoteOff { key, .. } => (key.as_int(), 0, false),
                            _ => continue,
                        };
                        if on {
                            open.entry((ch, key)).or_default().push((tick, vel));
                        } else if let Some((start, v)) = open.get_mut(&(ch, key)).and_then(|s| s.pop()) {
                            raw.push(RawNote { track: ti, start, end: tick, pitch: key, vel: v });
                        }
                    }
                    _ => {}
                }
            }
            // Notes never released end with the track.
            for ((_, key), stack) in open {
                for (start, v) in stack {
                    raw.push(RawNote { track: ti, start, end: tick.max(start + 1), pitch: key, vel: v });
                }
            }
            last_tick = last_tick.max(tick);
        }

        raw.retain(|n| (PITCH_MIN..=PITCH_MAX).contains(&n.pitch));
        if raw.is_empty() {
            return Err("This MIDI file has no piano notes in it".into());
        }

        // Hand assignment.
        let mut sums: HashMap<usize, (f64, f64)> = HashMap::new();
        for n in &raw {
            let e = sums.entry(n.track).or_insert((0.0, 0.0));
            e.0 += n.pitch as f64;
            e.1 += 1.0;
        }
        let means: HashMap<usize, f64> = sums.iter().map(|(k, v)| (*k, v.0 / v.1)).collect();
        let lo = means.values().cloned().fold(f64::MAX, f64::min);
        let hi = means.values().cloned().fold(f64::MIN, f64::max);
        let mid = (lo + hi) / 2.0;
        let by_track = |t: usize| -> Hand {
            if let Some(h) = hints.get(&t) {
                return *h;
            }
            if means[&t] >= mid { Hand::Right } else { Hand::Left }
        };
        let mut hands: Vec<Hand> = raw.iter().map(|n| by_track(n.track)).collect();
        let one_sided = hands.iter().all(|h| *h == hands[0]);
        if means.len() == 1 || (one_sided && hints.is_empty()) {
            hands = raw.iter().map(|n| if n.pitch >= 60 { Hand::Right } else { Hand::Left }).collect();
        }

        let map = TempoMap::new(tpq, tempo_changes);
        let mut notes: Vec<Note> = raw
            .iter()
            .zip(hands)
            .map(|(n, hand)| {
                let start = map.secs(n.start);
                Note { start, dur: (map.secs(n.end) - start).max(0.05), pitch: n.pitch, vel: n.vel.max(1), hand, finger: 0 }
            })
            .collect();
        notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
        crate::fingering::assign(&mut notes);
        let duration = notes.iter().map(|n| n.start + n.dur).fold(0.0, f64::max);

        // Bars from the time-signature map (4/4 until told otherwise).
        time_sigs.sort_by_key(|t| t.0);
        let mut bars = Vec::new();
        let mut tick = 0u64;
        let mut si = 0usize;
        let (mut num, mut den) = (4u32, 2u32);
        while tick <= last_tick && bars.len() < 100_000 {
            while si < time_sigs.len() && time_sigs[si].0 <= tick {
                num = time_sigs[si].1.max(1);
                den = time_sigs[si].2.min(6);
                si += 1;
            }
            bars.push(map.secs(tick));
            let len = (tpq * 4.0 * num as f64 / (1u32 << den) as f64).round().max(1.0) as u64;
            tick += len;
        }
        if bars.is_empty() {
            bars.push(0.0);
        }

        Ok(Song { title: title.to_string(), notes, duration, bars })
    }

    /// Index of the bar containing time `t`.
    pub fn bar_of(&self, t: f64) -> usize {
        self.bars.partition_point(|b| *b <= t + 1e-9).saturating_sub(1)
    }

    /// A short built-in warm-up piece so the library is never empty.
    pub fn demo() -> Song {
        let beat = 0.5; // 120 bpm
        let mut notes = Vec::new();
        // Root of each bar's chord (left hand), two passes of an 8-bar phrase.
        let roots: [u8; 8] = [45, 41, 36, 43, 45, 41, 43, 45];
        let third_minor = [true, false, false, false, true, false, false, true];
        // Right-hand melody as (beat within bar, semitones above chord root + 24, length in beats).
        let phrases: [&[(f64, i32, f64)]; 4] = [
            &[(0.0, 12, 1.0), (1.0, 7, 0.5), (1.5, 12, 0.5), (2.0, 14, 1.0), (3.0, 15, 1.0)],
            &[(0.0, 16, 1.5), (1.5, 12, 0.5), (2.0, 7, 1.0), (3.0, 12, 1.0)],
            &[(0.0, 19, 0.5), (0.5, 16, 0.5), (1.0, 12, 0.5), (1.5, 16, 0.5), (2.0, 19, 2.0)],
            &[(0.0, 14, 1.0), (1.0, 11, 1.0), (2.0, 7, 2.0)],
        ];
        for pass in 0..2 {
            for (b, root) in roots.iter().enumerate() {
                let bar = (pass * 8 + b) as f64 * 4.0 * beat;
                let third = if third_minor[b] { 3 } else { 4 };
                let arp = [0, 7, 12, 7 + 12, 12, 7, 12 + third as i32, 7];
                for (i, off) in arp.iter().enumerate() {
                    notes.push(Note {
                        start: bar + i as f64 * beat * 0.5,
                        dur: beat * 0.5,
                        pitch: (*root as i32 + off) as u8,
                        vel: if i == 0 { 80 } else { 58 },
                        hand: Hand::Left,
                        finger: 0,
                    });
                }
                for (at, off, len) in phrases[(b + pass) % 4] {
                    // Keep melody tones inside the bar's chord colour.
                    let mut semis = *off;
                    if third_minor[b] && (semis == 16 || semis == 4) {
                        semis -= 1;
                    }
                    if !third_minor[b] && semis == 15 {
                        semis = 16;
                    }
                    notes.push(Note {
                        start: bar + at * beat,
                        dur: len * beat * 0.95,
                        pitch: (*root as i32 + 24 + semis - 12) as u8,
                        vel: 92,
                        hand: Hand::Right, finger: 0,
                    });
                }
            }
        }
        let end = 16.0 * 4.0 * beat;
        for p in [45u8, 52, 57] {
            notes.push(Note { start: end, dur: 2.0, pitch: p, vel: 70, hand: Hand::Left , finger: 0});
        }
        for p in [60u8, 64, 69] {
            notes.push(Note { start: end, dur: 2.0, pitch: p, vel: 85, hand: Hand::Right , finger: 0});
        }
        notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
        crate::fingering::assign(&mut notes);
        let bars = (0..=16).map(|b| b as f64 * 4.0 * beat).collect();
        Song { title: "Warm-up in A minor".into(), notes, duration: end + 2.0, bars }
    }
}

pub fn note_name(pitch: u8) -> &'static str {
    ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][(pitch % 12) as usize]
}

pub fn is_black(pitch: u8) -> bool {
    matches!(pitch % 12, 1 | 3 | 6 | 8 | 10)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use midly::num::{u15, u24, u28, u4, u7};
    use midly::{Format, Header, TrackEvent};

    fn ev(delta: u32, kind: TrackEventKind<'static>) -> TrackEvent<'static> {
        TrackEvent { delta: u28::new(delta), kind }
    }
    fn on(delta: u32, ch: u8, key: u8) -> TrackEvent<'static> {
        ev(delta, TrackEventKind::Midi { channel: u4::new(ch), message: MidiMessage::NoteOn { key: u7::new(key), vel: u7::new(90) } })
    }
    fn off(delta: u32, ch: u8, key: u8) -> TrackEvent<'static> {
        ev(delta, TrackEventKind::Midi { channel: u4::new(ch), message: MidiMessage::NoteOff { key: u7::new(key), vel: u7::new(0) } })
    }
    fn tempo(delta: u32, us: u32) -> TrackEvent<'static> {
        ev(delta, TrackEventKind::Meta(MetaMessage::Tempo(u24::new(us))))
    }
    pub fn bytes(tracks: Vec<Vec<TrackEvent<'static>>>) -> Vec<u8> {
        let mut smf = Smf::new(Header::new(Format::Parallel, Timing::Metrical(u15::new(480))));
        for mut t in tracks {
            t.push(ev(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)));
            smf.tracks.push(t);
        }
        let mut out = Vec::new();
        smf.write(&mut out).unwrap();
        out
    }

    #[test]
    fn tempo_change_mid_file() {
        // One quarter at 120 bpm (0.5 s), then tempo 60 bpm; note starts a quarter later (1.0 s more).
        let b = bytes(vec![vec![tempo(0, 500_000), on(0, 0, 60), off(480, 0, 60), tempo(0, 1_000_000), on(480, 0, 62), off(480, 0, 62)]]);
        let s = Song::from_midi_bytes("t", &b).unwrap();
        assert!((s.notes[0].start - 0.0).abs() < 1e-9);
        assert!((s.notes[0].dur - 0.5).abs() < 1e-9);
        assert!((s.notes[1].start - 1.5).abs() < 1e-9);
        assert!((s.notes[1].dur - 1.0).abs() < 1e-9);
    }

    #[test]
    fn default_tempo_is_120() {
        let b = bytes(vec![vec![on(480, 0, 60), off(480, 0, 60)]]);
        let s = Song::from_midi_bytes("t", &b).unwrap();
        assert!((s.notes[0].start - 0.5).abs() < 1e-9);
    }

    #[test]
    fn two_tracks_split_by_mean_pitch() {
        let b = bytes(vec![vec![on(0, 0, 40), off(480, 0, 40)], vec![on(0, 0, 55), off(480, 0, 55)]]);
        let s = Song::from_midi_bytes("t", &b).unwrap();
        let low = s.notes.iter().find(|n| n.pitch == 40).unwrap();
        let high = s.notes.iter().find(|n| n.pitch == 55).unwrap();
        assert_eq!(low.hand, Hand::Left);
        assert_eq!(high.hand, Hand::Right);
    }

    #[test]
    fn single_track_splits_at_middle_c() {
        let b = bytes(vec![vec![on(0, 0, 59), on(0, 0, 60), off(480, 0, 59), off(0, 0, 60)]]);
        let s = Song::from_midi_bytes("t", &b).unwrap();
        assert_eq!(s.notes.iter().find(|n| n.pitch == 59).unwrap().hand, Hand::Left);
        assert_eq!(s.notes.iter().find(|n| n.pitch == 60).unwrap().hand, Hand::Right);
    }

    #[test]
    fn corrupt_and_empty_are_errors() {
        assert!(Song::from_midi_bytes("t", b"not midi at all").is_err());
        assert!(Song::from_midi_bytes("t", &bytes(vec![vec![tempo(0, 500_000)]])).is_err());
    }

    #[test]
    fn drums_are_skipped() {
        let b = bytes(vec![vec![on(0, 9, 40), off(480, 9, 40), on(0, 0, 64), off(480, 0, 64)]]);
        let s = Song::from_midi_bytes("t", &b).unwrap();
        assert_eq!(s.notes.len(), 1);
        assert_eq!(s.notes[0].pitch, 64);
    }

    #[test]
    fn bar_lookup() {
        let s = Song::demo();
        assert_eq!(s.bar_of(-1.0), 0);
        assert_eq!(s.bar_of(0.0), 0);
        assert_eq!(s.bar_of(1.99), 0);
        assert_eq!(s.bar_of(2.0), 1);
        assert!(s.notes.iter().all(|n| (PITCH_MIN..=PITCH_MAX).contains(&n.pitch)));
    }
}
