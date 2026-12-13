//! Suggested fingering (1 = thumb .. 5 = little finger) for each hand.
//!
//! A dynamic programme over chord groups: every group tries each ordered finger
//! set, scored for stretch inside the chord and for the move from the previous
//! group (steps, thumb-under crossings, hops). Left-hand pitches are mirrored so
//! one cost model serves both hands.

use crate::song::{is_black, Hand, Note};

/// Largest comfortable stretch in semitones between two fingers.
fn span(a: u8, b: u8) -> f32 {
    match (a.min(b), a.max(b)) {
        (1, 2) => 5.0,
        (1, 3) => 7.0,
        (1, 4) => 9.0,
        (1, 5) => 12.0,
        (2, 3) => 3.0,
        (2, 4) => 5.0,
        (2, 5) => 7.0,
        (3, 4) => 3.0,
        (3, 5) => 5.0,
        (4, 5) => 3.0,
        _ => 0.0,
    }
}

fn key_cost(real_pitch: u8, finger: u8) -> f32 {
    let black = is_black(real_pitch);
    match finger {
        1 if black => 1.5,
        5 if black => 0.7,
        4 => 0.2,
        _ => 0.0,
    }
}

/// Cost of playing pitch `pb` with `fb` after `pa` with `fa` (mirrored pitches).
fn move_cost(pa: i32, fa: u8, pb: i32, fb: u8) -> f32 {
    let d = pb - pa;
    let f = fb as i32 - fa as i32;
    let ad = d.abs() as f32;
    if d == 0 {
        return if f == 0 { 0.0 } else { 1.5 };
    }
    if f == 0 {
        return 4.0 + ad * 0.6; // the same finger has to hop
    }
    if (d > 0) == (f > 0) {
        let mut c = (ad - span(fa, fb)).max(0.0) * 3.0;
        c += (f.abs() as f32 - ad).max(0.0) * 1.5; // more fingers than keys: cramped
        return c;
    }
    // Crossing: thumb passes under, or a finger passes over the thumb.
    let pivot = if d > 0 && fb == 1 { Some(fa) } else if d < 0 && fa == 1 { Some(fb) } else { None };
    match pivot {
        Some(p) if (2..=4).contains(&p) && d.abs() <= 4 => 2.0 + (p as f32 - 3.0).abs() * 0.3 + if d.abs() > 2 { 1.0 } else { 0.0 } + if p == 4 { 0.3 } else { 0.0 },
        _ => 14.0 + ad,
    }
}

struct Group {
    start: f64,
    /// (index into the song's notes, mirrored pitch), ascending by mirrored pitch.
    notes: Vec<(usize, i32)>,
}

/// Every strictly increasing choice of `k` fingers from 1..=5.
fn finger_sets(k: usize) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for mask in 0u8..32 {
        if mask.count_ones() as usize == k {
            out.push((0..5).filter(|b| mask & (1 << b) != 0).map(|b| b + 1).collect());
        }
    }
    out
}

fn chord_cost(g: &Group, fingers: &[u8], notes: &[Note]) -> f32 {
    let mut c = 0.0;
    for (i, (idx, _)) in g.notes.iter().enumerate().take(fingers.len()) {
        c += key_cost(notes[*idx].pitch, fingers[i]);
    }
    for i in 1..fingers.len() {
        let d = (g.notes[i].1 - g.notes[i - 1].1) as f32;
        let f = (fingers[i] - fingers[i - 1]) as f32;
        c += (d - span(fingers[i - 1], fingers[i])).max(0.0) * 5.0;
        c += (f - d).max(0.0) * 2.0;
        c += (d / 2.0 - f).abs() * 0.4;
    }
    c
}

fn assign_hand(notes: &mut [Note], hand: Hand) {
    let sign = if hand == Hand::Right { 1 } else { -1 };
    let mut groups: Vec<Group> = Vec::new();
    for (i, n) in notes.iter().enumerate().filter(|(_, n)| n.hand == hand) {
        match groups.last_mut() {
            Some(g) if n.start - g.start < 0.03 => g.notes.push((i, sign * n.pitch as i32)),
            _ => groups.push(Group { start: n.start, notes: vec![(i, sign * n.pitch as i32)] }),
        }
    }
    if groups.is_empty() {
        return;
    }
    for g in groups.iter_mut() {
        g.notes.sort_by_key(|n| n.1);
    }
    let options: Vec<Vec<Vec<u8>>> = groups.iter().map(|g| finger_sets(g.notes.len().min(5))).collect();
    // best[g][o] = (cost so far, option chosen in the previous group)
    let mut best: Vec<Vec<(f32, usize)>> = Vec::with_capacity(groups.len());
    best.push(options[0].iter().map(|o| (chord_cost(&groups[0], o, notes), 0)).collect());
    for gi in 1..groups.len() {
        let (prev, cur) = (&groups[gi - 1], &groups[gi]);
        // A pause lets the hand reposition, so the move matters less.
        let ease = 1.0 / (1.0 + ((cur.start - prev.start - 0.25).max(0.0) as f32) * 2.5);
        let mut row = Vec::with_capacity(options[gi].len());
        for o in &options[gi] {
            let own = chord_cost(cur, o, notes);
            let mut pick = (f32::MAX, 0);
            for (pi, po) in options[gi - 1].iter().enumerate() {
                let low = move_cost(prev.notes[0].1, po[0], cur.notes[0].1, o[0]);
                let (pl, cl) = (po.len() - 1, o.len() - 1);
                let high = move_cost(prev.notes[pl].1, po[pl], cur.notes[cl].1, o[cl]);
                let total = best[gi - 1][pi].0 + own + ease * (low + high) * 0.5;
                if total < pick.0 {
                    pick = (total, pi);
                }
            }
            row.push(pick);
        }
        best.push(row);
    }
    let mut choice = (0..best[groups.len() - 1].len()).min_by(|a, b| best[groups.len() - 1][*a].0.total_cmp(&best[groups.len() - 1][*b].0)).unwrap_or(0);
    for gi in (0..groups.len()).rev() {
        let fingers = &options[gi][choice];
        for (k, (idx, _)) in groups[gi].notes.iter().enumerate() {
            notes[*idx].finger = fingers.get(k).copied().unwrap_or(0);
        }
        choice = best[gi][choice].1;
    }
}

/// Fills in `finger` for every note. `notes` must be sorted by start time.
pub fn assign(notes: &mut [Note]) {
    assign_hand(notes, Hand::Right);
    assign_hand(notes, Hand::Left);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(pitches: &[u8], hand: Hand) -> Vec<u8> {
        let mut notes: Vec<Note> = pitches.iter().enumerate().map(|(i, p)| Note { start: i as f64 * 0.25, dur: 0.2, pitch: *p, vel: 80, hand, finger: 0 }).collect();
        assign(&mut notes);
        notes.iter().map(|n| n.finger).collect()
    }

    #[test]
    fn right_hand_scale_passes_the_thumb_under() {
        assert_eq!(line(&[60, 62, 64, 65, 67, 69, 71, 72], Hand::Right), vec![1, 2, 3, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn left_hand_scale_crosses_over_the_thumb() {
        assert_eq!(line(&[48, 50, 52, 53, 55, 57, 59, 60], Hand::Left), vec![5, 4, 3, 2, 1, 3, 2, 1]);
    }

    #[test]
    fn triads_use_one_three_five() {
        let mk = |hand| {
            let mut notes: Vec<Note> = [60u8, 64, 67].iter().map(|p| Note { start: 0.0, dur: 1.0, pitch: *p, vel: 80, hand, finger: 0 }).collect();
            assign(&mut notes);
            notes.iter().map(|n| n.finger).collect::<Vec<u8>>()
        };
        assert_eq!(mk(Hand::Right), vec![1, 3, 5]);
        assert_eq!(mk(Hand::Left), vec![5, 3, 1]);
    }

    #[test]
    fn every_note_gets_a_finger_and_big_chords_do_not_panic() {
        let mut notes: Vec<Note> = (0..7u8).map(|i| Note { start: 0.0, dur: 1.0, pitch: 60 + i * 2, vel: 80, hand: Hand::Right, finger: 0 }).collect();
        assign(&mut notes);
        assert_eq!(notes.iter().filter(|n| n.finger > 0).count(), 5);
        let demo = crate::song::Song::demo();
        assert!(demo.notes.iter().all(|n| (1..=5).contains(&n.finger)));
    }
}
