//! Play-session rules: clock, judgments, combo, wait mode, loops. No rendering.

use crate::song::{Hand, Song};
use std::sync::Arc;

/// Judgment windows in real seconds either side of the note.
pub const W_PERFECT: f64 = 0.045;
pub const W_GREAT: f64 = 0.090;
pub const W_GOOD: f64 = 0.140;
/// How early (song seconds) a key may be pressed in Practice mode.
const PRACTICE_EARLY: f64 = 0.35;
pub const LEAD_IN: f64 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Judgment {
    Perfect,
    Great,
    Good,
    Miss,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hands {
    Both,
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Rhythm game: the clock never waits.
    Play,
    /// Wait mode: the clock stops until the right keys are pressed.
    Practice,
    /// The app plays everything.
    Watch,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoteState {
    Pending,
    Hit(Judgment),
    Missed,
    /// Played by the app: not started, sounding, finished.
    Auto,
    AutoOn,
    AutoDone,
    /// Before a seek point.
    Skipped,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GameEvent {
    Hit { idx: usize, j: Judgment },
    Miss { idx: usize },
    Wrong { pitch: u8 },
    AutoOn { pitch: u8, vel: u8 },
    AutoOff { pitch: u8 },
    LoopRestart,
    Finished,
}

pub struct Session {
    /// How far off the last hit was, in real seconds: negative is early, positive late.
    pub last_offset: f64,
    pub song: Arc<Song>,
    pub mode: Mode,
    pub hands: Hands,
    /// Tempo multiplier, 1.0 = written tempo.
    pub speed: f32,
    pub time: f64,
    pub states: Vec<NoteState>,
    pub score: u64,
    pub combo: u32,
    pub max_combo: u32,
    /// Perfect, Great, Good, Miss.
    pub counts: [u32; 4],
    pub bar_misses: Vec<u32>,
    pub loop_region: Option<(f64, f64)>,
    pub paused: bool,
    pub finished: bool,
    /// True while Practice mode is holding the clock for the player.
    pub waiting: bool,
    cursor: usize,
}

pub fn rank_for(acc: f32) -> char {
    match acc {
        a if a >= 0.95 => 'S',
        a if a >= 0.90 => 'A',
        a if a >= 0.80 => 'B',
        a if a >= 0.70 => 'C',
        _ => 'D',
    }
}

impl Session {
    pub fn new(song: Arc<Song>, mode: Mode, hands: Hands, speed: f32) -> Self {
        let n = song.notes.len();
        let bars = song.bars.len().max(1);
        let mut s = Self {
            song, last_offset: 0.0,
            mode,
            hands,
            speed: speed.clamp(0.1, 2.0),
            time: -LEAD_IN,
            states: vec![NoteState::Pending; n],
            score: 0,
            combo: 0,
            max_combo: 0,
            counts: [0; 4],
            bar_misses: vec![0; bars],
            loop_region: None,
            paused: false,
            finished: false,
            waiting: false,
            cursor: 0,
        };
        s.reset_from(0, false);
        s
    }

    pub fn judged(&self, idx: usize) -> bool {
        if self.mode == Mode::Watch {
            return false;
        }
        match self.hands {
            Hands::Both => true,
            Hands::Left => self.song.notes[idx].hand == Hand::Left,
            Hands::Right => self.song.notes[idx].hand == Hand::Right,
        }
    }

    fn initial(&self, idx: usize) -> NoteState {
        if self.judged(idx) { NoteState::Pending } else { NoteState::Auto }
    }

    /// Re-arms notes from `from` onward. With `only_open`, resolved notes keep their result.
    fn reset_from(&mut self, from: usize, only_open: bool) {
        for i in from..self.states.len() {
            let open = matches!(self.states[i], NoteState::Pending | NoteState::Auto);
            if !only_open || open {
                self.states[i] = self.initial(i);
            }
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.reset_from(0, true);
    }

    pub fn set_hands(&mut self, hands: Hands) {
        self.hands = hands;
        self.reset_from(0, true);
    }

    pub fn set_speed(&mut self, speed: f32) {
        self.speed = speed.clamp(0.1, 2.0);
    }

    fn clear_stats(&mut self) {
        self.score = 0;
        self.combo = 0;
        self.max_combo = 0;
        self.counts = [0; 4];
    }

    /// Jumps to `t`. Stats restart; notes before `t` are skipped. Caller silences audio.
    pub fn seek(&mut self, t: f64) {
        let t = t.clamp(-LEAD_IN, self.song.duration);
        self.time = t;
        self.finished = false;
        self.waiting = false;
        self.clear_stats();
        let first = self.song.notes.partition_point(|n| n.start < t);
        for i in 0..first {
            self.states[i] = NoteState::Skipped;
        }
        self.reset_from(first, false);
        self.cursor = first;
    }

    pub fn restart(&mut self) {
        let t = self.loop_region.map(|(a, _)| a - 1.0).unwrap_or(-LEAD_IN);
        self.seek(t.max(-LEAD_IN));
        if let Some((a, _)) = self.loop_region {
            // seek() skipped notes between t and a; re-arm them.
            let first = self.song.notes.partition_point(|n| n.start < a - 1e-6);
            self.reset_from(first, false);
            self.cursor = first.min(self.cursor);
        }
    }

    fn terminal(s: NoteState) -> bool {
        matches!(s, NoteState::Hit(_) | NoteState::Missed | NoteState::AutoDone | NoteState::Skipped)
    }

    fn register_miss(&mut self, at: f64) {
        self.combo = 0;
        self.counts[3] += 1;
        let b = self.song.bar_of(at).min(self.bar_misses.len() - 1);
        self.bar_misses[b] += 1;
    }

    pub fn update(&mut self, dt: f64) -> Vec<GameEvent> {
        let mut out = Vec::new();
        if self.paused || self.finished {
            return out;
        }
        let mut t = self.time + dt.max(0.0) * self.speed as f64;
        let n = self.song.notes.len();
        while self.cursor < n && Self::terminal(self.states[self.cursor]) {
            self.cursor += 1;
        }

        // Practice: never run past a note the player still owes.
        self.waiting = false;
        if self.mode == Mode::Practice {
            let owed = (self.cursor..n).find(|&i| self.states[i] == NoteState::Pending);
            if let Some(i) = owed {
                let gate = self.song.notes[i].start;
                if t >= gate {
                    t = gate.max(self.time.min(gate));
                    self.waiting = true;
                }
            }
        }

        if let Some((a, b)) = self.loop_region {
            if t >= b {
                for i in 0..n {
                    if self.states[i] == NoteState::AutoOn {
                        out.push(GameEvent::AutoOff { pitch: self.song.notes[i].pitch });
                    }
                }
                let first = self.song.notes.partition_point(|x| x.start < a - 1e-6);
                self.reset_from(first, false);
                self.cursor = first;
                self.time = a - 1.0;
                self.waiting = false;
                out.push(GameEvent::LoopRestart);
                return out;
            }
        }

        let mut i = self.cursor;
        while i < n && self.song.notes[i].start <= t {
            let note = &self.song.notes[i];
            match self.states[i] {
                NoteState::Auto => {
                    self.states[i] = NoteState::AutoOn;
                    out.push(GameEvent::AutoOn { pitch: note.pitch, vel: note.vel });
                }
                NoteState::AutoOn if note.start + note.dur <= t => {
                    self.states[i] = NoteState::AutoDone;
                    out.push(GameEvent::AutoOff { pitch: note.pitch });
                }
                NoteState::Pending if self.mode == Mode::Play && (t - note.start) / self.speed as f64 > W_GOOD => {
                    self.states[i] = NoteState::Missed;
                    let at = note.start;
                    self.register_miss(at);
                    out.push(GameEvent::Miss { idx: i });
                }
                _ => {}
            }
            i += 1;
        }

        self.time = t;
        if t > self.song.duration + 1.0 {
            self.finished = true;
            out.push(GameEvent::Finished);
        }
        out
    }

    /// The player pressed a key.
    pub fn note_on(&mut self, pitch: u8) -> Vec<GameEvent> {
        self.note_on_aged(pitch, 0.0)
    }

    /// The player pressed a key `age` real seconds ago (input and display latency).
    pub fn note_on_aged(&mut self, pitch: u8, age: f64) -> Vec<GameEvent> {
        let mut out = Vec::new();
        let now = if self.mode == Mode::Practice { self.time } else { self.time - age * self.speed as f64 };
        if self.mode == Mode::Watch || self.finished {
            return out;
        }
        let speed = self.speed as f64;
        let reach = if self.mode == Mode::Practice { PRACTICE_EARLY } else { W_GOOD * speed };
        let mut best: Option<(usize, f64)> = None;
        for i in self.cursor..self.song.notes.len() {
            let note = &self.song.notes[i];
            if note.start > now + reach {
                break;
            }
            if self.states[i] == NoteState::Pending && note.pitch == pitch {
                let d = (now - note.start).abs();
                if best.map_or(true, |(_, bd)| d < bd) {
                    best = Some((i, d));
                }
            }
        }
        match best {
            Some((idx, d)) => {
                let real = d / speed;
                let j = if self.mode == Mode::Practice || real <= W_PERFECT {
                    Judgment::Perfect
                } else if real <= W_GREAT {
                    Judgment::Great
                } else {
                    Judgment::Good
                };
                self.states[idx] = NoteState::Hit(j);
                self.combo += 1;
                self.max_combo = self.max_combo.max(self.combo);
                let (slot, base) = match j {
                    Judgment::Perfect => (0, 1000u64),
                    Judgment::Great => (1, 700),
                    _ => (2, 400),
                };
                self.counts[slot] += 1;
                self.score += base * (100 + self.combo.min(100) as u64) / 100;
                self.last_offset = (now - self.song.notes[idx].start) / speed;
                out.push(GameEvent::Hit { idx, j });
            }
            None => {
                if self.mode == Mode::Practice && self.time > -0.5 {
                    self.register_miss(self.time.max(0.0));
                }
                out.push(GameEvent::Wrong { pitch });
            }
        }
        out
    }

    pub fn accuracy(&self) -> f32 {
        let total: u32 = self.counts.iter().sum();
        if total == 0 {
            return 1.0;
        }
        (self.counts[0] as f32 + 0.7 * self.counts[1] as f32 + 0.4 * self.counts[2] as f32) / total as f32
    }

    pub fn rank(&self) -> char {
        rank_for(self.accuracy())
    }

    pub fn progress(&self) -> f32 {
        (self.time / self.song.duration.max(0.001)).clamp(0.0, 1.0) as f32
    }

    /// Worst bars as (bar index, misses), most misses first.
    pub fn weak_bars(misses: &[u32], top: usize) -> Vec<(usize, u32)> {
        let mut v: Vec<(usize, u32)> = misses.iter().cloned().enumerate().filter(|(_, m)| *m > 0).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(top);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::Note;

    fn song(notes: &[(f64, u8, Hand)]) -> Arc<Song> {
        let notes: Vec<Note> = notes.iter().map(|(s, p, h)| Note { start: *s, dur: 0.4, pitch: *p, vel: 80, hand: *h , finger: 0}).collect();
        let duration = notes.iter().map(|n| n.start + n.dur).fold(0.0, f64::max);
        Arc::new(Song { title: "t".into(), notes, duration, bars: vec![0.0, 2.0, 4.0, 6.0] })
    }

    fn judge_at(offset: f64) -> Option<Judgment> {
        let mut s = Session::new(song(&[(1.0, 60, Hand::Right)]), Mode::Play, Hands::Both, 1.0);
        s.time = 1.0 + offset;
        match s.note_on(60).first() {
            Some(GameEvent::Hit { j, .. }) => Some(*j),
            _ => None,
        }
    }

    #[test]
    fn last_offset_is_signed_real_time() {
        let song = Song { title: "t".into(), notes: vec![Note { start: 1.0, dur: 0.5, pitch: 60, vel: 80, hand: Hand::Right, finger: 0 }], duration: 2.0, bars: vec![0.0, 2.0] };
        let mut s = Session::new(std::sync::Arc::new(song.clone()), Mode::Play, Hands::Both, 1.0);
        s.seek(0.94);
        s.note_on(60);
        assert!((s.last_offset + 0.06).abs() < 1e-6, "{}", s.last_offset);
        let mut s = Session::new(std::sync::Arc::new(song), Mode::Play, Hands::Both, 1.0);
        s.seek(0.95);
        s.update(0.1);
        s.note_on(60);
        assert!((s.last_offset - 0.05).abs() < 1e-6, "{}", s.last_offset);
    }

    #[test]
    fn window_edges() {
        assert_eq!(judge_at(0.044), Some(Judgment::Perfect));
        assert_eq!(judge_at(-0.044), Some(Judgment::Perfect));
        assert_eq!(judge_at(0.046), Some(Judgment::Great));
        assert_eq!(judge_at(0.089), Some(Judgment::Great));
        assert_eq!(judge_at(-0.091), Some(Judgment::Good));
        assert_eq!(judge_at(0.139), Some(Judgment::Good));
        assert_eq!(judge_at(-0.141), None);
    }

    #[test]
    fn windows_are_real_time_at_slow_tempo() {
        // At half speed, 0.04 song seconds is 0.08 real seconds: Great, not Perfect.
        let mut s = Session::new(song(&[(1.0, 60, Hand::Right)]), Mode::Play, Hands::Both, 0.5);
        s.time = 1.04;
        assert_eq!(s.note_on(60), vec![GameEvent::Hit { idx: 0, j: Judgment::Great }]);
    }

    #[test]
    fn unhit_note_misses_and_breaks_combo() {
        let mut s = Session::new(song(&[(0.5, 60, Hand::Right), (1.0, 62, Hand::Right)]), Mode::Play, Hands::Both, 1.0);
        s.time = 0.5;
        s.note_on(60);
        assert_eq!(s.combo, 1);
        s.time = 1.0;
        assert!(s.update(0.13).is_empty());
        let ev = s.update(0.02);
        assert_eq!(ev, vec![GameEvent::Miss { idx: 1 }]);
        assert_eq!(s.combo, 0);
        assert_eq!(s.counts, [1, 0, 0, 1]);
        assert_eq!(s.bar_misses[0], 1);
    }

    #[test]
    fn practice_waits_for_whole_chord() {
        let mut s = Session::new(song(&[(1.0, 60, Hand::Right), (1.0, 64, Hand::Right), (2.0, 67, Hand::Right)]), Mode::Practice, Hands::Both, 1.0);
        s.time = 0.9;
        s.update(0.5);
        assert!((s.time - 1.0).abs() < 1e-9);
        assert!(s.waiting);
        s.note_on(60);
        s.update(0.5);
        assert!((s.time - 1.0).abs() < 1e-9, "still owes the E");
        s.note_on(64);
        s.update(0.5);
        assert!((s.time - 1.5).abs() < 1e-9);
        assert!(!s.waiting);
        assert_eq!(s.counts[0], 2);
    }

    #[test]
    fn practice_wrong_key_counts_against_the_bar() {
        let mut s = Session::new(song(&[(1.0, 60, Hand::Right)]), Mode::Practice, Hands::Both, 1.0);
        s.time = 1.0;
        assert_eq!(s.note_on(61), vec![GameEvent::Wrong { pitch: 61 }]);
        assert_eq!(s.bar_misses[0], 1);
        assert_eq!(s.states[0], NoteState::Pending);
    }

    #[test]
    fn other_hand_is_auto_played_and_never_judged() {
        let mut s = Session::new(song(&[(1.0, 40, Hand::Left), (1.0, 60, Hand::Right)]), Mode::Play, Hands::Right, 1.0);
        s.time = 0.99;
        let ev = s.update(0.02);
        assert!(ev.contains(&GameEvent::AutoOn { pitch: 40, vel: 80 }));
        let ev = s.update(1.0);
        assert!(ev.contains(&GameEvent::AutoOff { pitch: 40 }));
        assert!(ev.contains(&GameEvent::Miss { idx: 1 }));
        assert_eq!(s.counts[3], 1, "only the right-hand note is judged");
    }

    #[test]
    fn watch_plays_everything() {
        let mut s = Session::new(song(&[(1.0, 40, Hand::Left), (1.0, 60, Hand::Right)]), Mode::Watch, Hands::Both, 1.0);
        s.time = 0.99;
        assert_eq!(s.update(0.02).len(), 2);
        assert!(s.note_on(60).is_empty());
        assert_eq!(s.counts, [0; 4]);
    }

    #[test]
    fn stray_key_leaves_later_notes_alone() {
        let mut s = Session::new(song(&[(3.0, 60, Hand::Right)]), Mode::Play, Hands::Both, 1.0);
        s.time = 1.0;
        assert_eq!(s.note_on(60), vec![GameEvent::Wrong { pitch: 60 }]);
        assert_eq!(s.states[0], NoteState::Pending);
        assert_eq!(s.counts, [0; 4]);
    }

    #[test]
    fn loop_wraps_and_rearms() {
        let mut s = Session::new(song(&[(1.0, 60, Hand::Right), (3.0, 62, Hand::Right), (5.0, 64, Hand::Right)]), Mode::Play, Hands::Both, 1.0);
        s.loop_region = Some((2.0, 4.0));
        s.time = 3.0;
        s.note_on(62);
        assert_eq!(s.states[1], NoteState::Hit(Judgment::Perfect));
        s.time = 3.99;
        let ev = s.update(0.05);
        assert!(ev.contains(&GameEvent::LoopRestart));
        assert!((s.time - 1.0).abs() < 1e-9);
        assert_eq!(s.states[1], NoteState::Pending);
    }

    #[test]
    fn finishes_after_the_end() {
        let mut s = Session::new(song(&[(0.0, 60, Hand::Right)]), Mode::Watch, Hands::Both, 1.0);
        s.time = 1.3;
        assert!(s.update(0.2).contains(&GameEvent::Finished));
        assert!(s.finished);
    }

    #[test]
    fn ranks() {
        assert_eq!(rank_for(0.95), 'S');
        assert_eq!(rank_for(0.949), 'A');
        assert_eq!(rank_for(0.90), 'A');
        assert_eq!(rank_for(0.80), 'B');
        assert_eq!(rank_for(0.70), 'C');
        assert_eq!(rank_for(0.699), 'D');
    }

    #[test]
    fn weak_bars_sorted() {
        assert_eq!(Session::weak_bars(&[0, 3, 1, 5], 2), vec![(3, 5), (1, 3)]);
    }
}
