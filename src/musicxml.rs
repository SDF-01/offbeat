//! MusicXML (as written by notation programs and by the Audiveris score reader) into a
//! two-hand MIDI file the game can load. Handles chords, voices, ties, pickups, tempo and
//! time-signature changes, and repeats with first and second endings.

use std::collections::HashMap;

const TPQ: u64 = 480;

struct Note {
    tick: u64,
    len: u64,
    pitch: u8,
    track: usize,
}

#[derive(Default)]
struct Score {
    notes: Vec<Note>,
    /// Track names; empty means "let the game decide the hand".
    tracks: Vec<&'static str>,
    tempos: Vec<(u64, f64)>,
    /// (tick, beats, beat type)
    times: Vec<(u64, u32, u32)>,
    end: u64,
}

fn child<'a>(n: roxmltree::Node<'a, 'a>, name: &str) -> Option<roxmltree::Node<'a, 'a>> {
    n.children().find(|c| c.has_tag_name(name))
}

fn text_of<'a>(n: roxmltree::Node<'a, 'a>, name: &str) -> Option<&'a str> {
    child(n, name).and_then(|c| c.text()).map(str::trim)
}

fn number(n: roxmltree::Node, name: &str) -> Option<f64> {
    text_of(n, name).and_then(|t| t.parse().ok())
}

/// The order measures are played in once repeats and endings are followed.
fn play_order(measures: &[roxmltree::Node]) -> Vec<usize> {
    let mut order = Vec::new();
    let (mut i, mut start, mut pass) = (0usize, 0usize, 1u32);
    while i < measures.len() && order.len() < 20_000 {
        let m = measures[i];
        let (mut forward, mut backward, mut times) = (false, false, 2u32);
        let mut endings: Vec<u32> = Vec::new();
        for bar in m.children().filter(|c| c.has_tag_name("barline")) {
            if let Some(r) = child(bar, "repeat") {
                match r.attribute("direction") {
                    Some("forward") => forward = true,
                    Some("backward") => {
                        backward = true;
                        times = r.attribute("times").and_then(|t| t.parse().ok()).unwrap_or(2).clamp(2, 8);
                    }
                    _ => {}
                }
            }
            if let Some(e) = child(bar, "ending") {
                if e.attribute("type") == Some("start") {
                    endings.extend(e.attribute("number").unwrap_or("").split(|c: char| !c.is_ascii_digit()).filter_map(|t| t.parse::<u32>().ok()));
                }
            }
        }
        if forward && start != i {
            start = i;
            pass = 1;
        }
        if !endings.is_empty() && !endings.contains(&pass) {
            i += 1;
            continue;
        }
        order.push(i);
        if backward && pass < times {
            pass += 1;
            i = start;
            continue;
        }
        if backward || (!endings.is_empty() && pass > 1) {
            start = i + 1;
            pass = 1;
        }
        i += 1;
    }
    order
}

fn read(xml: &str, offset: u64, score: &mut Score) -> Result<(), String> {
    let opts = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(xml, opts).map_err(|e| format!("That is not readable MusicXML ({e})"))?;
    let root = doc.root_element();
    if !root.has_tag_name("score-partwise") {
        return Err("Only part-wise MusicXML scores are supported".into());
    }
    let mut end = offset;
    for (pi, part) in root.children().filter(|c| c.has_tag_name("part")).enumerate() {
        let measures: Vec<_> = part.children().filter(|c| c.has_tag_name("measure")).collect();
        let two_staves = part.descendants().any(|n| n.has_tag_name("staff") && n.text().map_or(false, |t| t.trim() != "1"));
        let first_track = score.tracks.len();
        if two_staves {
            score.tracks.extend(["Right", "Left"]);
        } else {
            score.tracks.push("");
        }
        let mut divisions = 1.0f64;
        let (mut beats, mut beat_type) = (4u32, 4u32);
        let mut base = offset;
        // Notes whose tie is still open, by pitch.
        let mut tied: HashMap<u8, usize> = HashMap::new();
        for (n_played, &mi) in play_order(&measures).iter().enumerate() {
            let m = measures[mi];
            let to_ticks = |divs: f64, d: f64| (d * TPQ as f64 / divs).round().max(0.0) as u64;
            let (mut cursor, mut reach, mut last_start) = (0.0f64, 0.0f64, 0.0f64);
            let mut fresh: Vec<usize> = Vec::new();
            for el in m.children().filter(|c| c.is_element()) {
                match el.tag_name().name() {
                    "attributes" => {
                        if let Some(d) = number(el, "divisions").filter(|d| *d > 0.0) {
                            divisions = d;
                        }
                        if let Some(t) = child(el, "time") {
                            // "3+2" style signatures add up.
                            let b: u32 = text_of(t, "beats").map_or(0, |s| s.split('+').filter_map(|x| x.trim().parse::<u32>().ok()).sum());
                            let bt: u32 = text_of(t, "beat-type").and_then(|s| s.parse().ok()).unwrap_or(0);
                            if b > 0 && bt.is_power_of_two() && bt <= 64 {
                                beats = b.min(32);
                                beat_type = bt;
                                if pi == 0 {
                                    score.times.push((base, beats, beat_type));
                                }
                            }
                        }
                    }
                    "direction" | "sound" => {
                        let sound = if el.has_tag_name("sound") { Some(el) } else { child(el, "sound") };
                        let mut bpm = sound.and_then(|s| s.attribute("tempo")).and_then(|t| t.parse::<f64>().ok());
                        if bpm.is_none() {
                            // A printed metronome mark: note value = number.
                            if let Some(met) = el.descendants().find(|n| n.has_tag_name("metronome")) {
                                let per = text_of(met, "per-minute").and_then(|t| t.trim_start_matches(|c: char| !c.is_ascii_digit()).parse::<f64>().ok());
                                let unit = match text_of(met, "beat-unit") {
                                    Some("half") => 2.0,
                                    Some("eighth") => 0.5,
                                    Some("16th") => 0.25,
                                    Some("whole") => 4.0,
                                    _ => 1.0,
                                };
                                let dotted = if child(met, "beat-unit-dot").is_some() { 1.5 } else { 1.0 };
                                bpm = per.map(|p| p * unit * dotted);
                            }
                        }
                        if let (0, Some(b)) = (pi, bpm.filter(|b| (20.0..=400.0).contains(b))) {
                            score.tempos.push((base + to_ticks(divisions, cursor), b));
                        }
                    }
                    "backup" => cursor = (cursor - number(el, "duration").unwrap_or(0.0)).max(0.0),
                    "forward" => {
                        cursor += number(el, "duration").unwrap_or(0.0);
                        reach = reach.max(cursor);
                    }
                    "note" => {
                        if child(el, "grace").is_some() {
                            continue;
                        }
                        let dur = number(el, "duration").unwrap_or(0.0).max(0.0);
                        let chord = child(el, "chord").is_some();
                        let start = if chord { last_start } else { cursor };
                        if !chord {
                            cursor += dur;
                            last_start = start;
                        }
                        reach = reach.max(start + dur);
                        let Some(p) = child(el, "pitch") else { continue };
                        let step = match text_of(p, "step") {
                            Some("C") => 0,
                            Some("D") => 2,
                            Some("E") => 4,
                            Some("F") => 5,
                            Some("G") => 7,
                            Some("A") => 9,
                            Some("B") => 11,
                            _ => continue,
                        };
                        let midi = (number(p, "octave").unwrap_or(4.0) as i32 + 1) * 12 + step + number(p, "alter").unwrap_or(0.0).round() as i32;
                        if !(21..=108).contains(&midi) || dur <= 0.0 {
                            continue;
                        }
                        let pitch = midi as u8;
                        let staff = text_of(el, "staff").and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
                        let tick = base + to_ticks(divisions, start);
                        let len = to_ticks(divisions, dur).max(1);
                        let ties: Vec<&str> = el.children().filter(|c| c.has_tag_name("tie")).filter_map(|t| t.attribute("type")).collect();
                        let open = tied.get(&pitch).copied().filter(|_| ties.contains(&"stop"));
                        let idx = match open {
                            Some(i) => {
                                score.notes[i].len = (tick + len).saturating_sub(score.notes[i].tick).max(1);
                                i
                            }
                            None => {
                                score.notes.push(Note { tick, len, pitch, track: first_track + if two_staves && staff > 1 { 1 } else { 0 } });
                                fresh.push(score.notes.len() - 1);
                                score.notes.len() - 1
                            }
                        };
                        if ties.contains(&"start") {
                            tied.insert(pitch, idx);
                        } else {
                            tied.remove(&pitch);
                        }
                    }
                    _ => {}
                }
            }
            // A bar lasts what its time signature says, except a pickup, which is as long as
            // what is written in it.
            let nominal = TPQ * 4 * beats as u64 / beat_type as u64;
            let content = to_ticks(divisions, reach);
            let pickup = (n_played == 0 || m.attribute("implicit") == Some("yes")) && content > 0 && content < nominal;
            let len = if pickup { content } else { nominal };
            // Bars are counted from time signatures, so a pickup is written as a short bar
            // of its own followed by the real signature.
            if pickup && pi == 0 && content % (TPQ / 4) == 0 {
                score.times.push((base, (content / (TPQ / 4)) as u32, 16));
                score.times.push((base + len, beats, beat_type));
            }
            // A misread bar can overflow; whatever starts past the barline is dropped.
            let limit = base + len;
            for i in fresh.into_iter().rev() {
                if score.notes[i].tick >= limit {
                    tied.retain(|_, v| *v != i);
                    score.notes[i].len = 0;
                }
            }
            base = limit;
        }
        end = end.max(base);
    }
    score.notes.retain(|n| n.len > 0);
    score.end = end;
    Ok(())
}

/// Several scores (the movements of one book) played one after another, as MIDI bytes.
pub fn to_midi(docs: &[String]) -> Result<Vec<u8>, String> {
    use midly::{num::*, Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};
    let mut score = Score::default();
    for xml in docs {
        let offset = score.end;
        let first = score.tracks.len();
        read(xml, offset, &mut score)?;
        // Later movements reuse the first movement's tracks when they are laid out alike.
        if first > 0 {
            let added = score.tracks.split_off(first);
            let same = added.len() <= first && added.iter().zip(&score.tracks).all(|(a, b)| a == b);
            if same {
                for n in score.notes.iter_mut().filter(|n| n.track >= first) {
                    n.track -= first;
                }
            } else {
                score.tracks.extend(added);
            }
        }
    }
    if score.notes.is_empty() {
        return Err("No notes could be read from that sheet music".into());
    }
    let mut smf = Smf::new(Header::new(Format::Parallel, Timing::Metrical(u15::new(TPQ as u16))));
    for (ti, name) in score.tracks.iter().enumerate() {
        // (tick, order, event)
        let mut evs: Vec<(u64, u8, TrackEventKind)> = Vec::new();
        if !name.is_empty() {
            evs.push((0, 0, TrackEventKind::Meta(MetaMessage::TrackName(name.as_bytes()))));
        }
        if ti == 0 {
            for (tick, bpm) in &score.tempos {
                evs.push((*tick, 0, TrackEventKind::Meta(MetaMessage::Tempo(u24::new((60_000_000.0 / bpm).round() as u32)))));
            }
            for (tick, beats, beat_type) in &score.times {
                evs.push((*tick, 0, TrackEventKind::Meta(MetaMessage::TimeSignature(*beats as u8, beat_type.trailing_zeros() as u8, 24, 8))));
            }
        }
        for n in score.notes.iter().filter(|n| n.track == ti) {
            // Leave a sliver before the next strike of the same key.
            let off = (n.tick + n.len).saturating_sub(10).max(n.tick + 1);
            evs.push((n.tick, 2, TrackEventKind::Midi { channel: u4::new(0), message: MidiMessage::NoteOn { key: u7::new(n.pitch), vel: u7::new(80) } }));
            evs.push((off, 1, TrackEventKind::Midi { channel: u4::new(0), message: MidiMessage::NoteOff { key: u7::new(n.pitch), vel: u7::new(0) } }));
        }
        evs.sort_by_key(|e| (e.0, e.1));
        let mut track = Vec::new();
        let mut at = 0u64;
        for (tick, _, kind) in evs {
            track.push(TrackEvent { delta: u28::new((tick - at) as u32), kind });
            at = tick;
        }
        // The track runs to just short of the last barline, so the final bar is counted once.
        track.push(TrackEvent { delta: u28::new(score.end.saturating_sub(1).saturating_sub(at) as u32), kind: TrackEventKind::Meta(MetaMessage::EndOfTrack) });
        smf.tracks.push(track);
    }
    let mut bytes = Vec::new();
    smf.write(&mut bytes).map_err(|e| format!("Could not write the song ({e})"))?;
    Ok(bytes)
}

/// The score inside a file: plain MusicXML text, or a compressed `.mxl` archive.
pub fn unpack(bytes: &[u8]) -> Result<String, String> {
    if !bytes.starts_with(b"PK") {
        return String::from_utf8(bytes.to_vec()).map_err(|_| "That MusicXML file is not readable text".to_string());
    }
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("That .mxl file could not be opened ({e})"))?;
    let mut read_entry = |zip: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, name: &str| -> Option<String> {
        let mut f = zip.by_name(name).ok()?;
        if f.size() > 200_000_000 {
            return None;
        }
        let mut s = String::new();
        f.read_to_string(&mut s).ok()?;
        Some(s)
    };
    // The container file names the score; failing that, take the first score-looking entry.
    let named = read_entry(&mut zip, "META-INF/container.xml").and_then(|c| {
        let doc = roxmltree::Document::parse(&c).ok()?;
        doc.descendants().find(|n| n.has_tag_name("rootfile")).and_then(|n| n.attribute("full-path")).map(str::to_string)
    });
    let names: Vec<String> = zip.file_names().map(str::to_string).collect();
    let pick = named.or_else(|| names.iter().find(|n| !n.starts_with("META-INF") && (n.ends_with(".xml") || n.ends_with(".musicxml"))).cloned()).ok_or("That .mxl file has no score inside")?;
    read_entry(&mut zip, &pick).ok_or_else(|| "The score inside that .mxl file could not be read".to_string())
}

/// True for file names this module can turn into a song.
pub fn is_score_file(path: &std::path::Path) -> bool {
    matches!(path.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref(), Some("musicxml" | "mxl" | "xml"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::{Hand, Song};

    fn note(step: &str, octave: u8, dur: u32, extra: &str) -> String {
        format!("<note>{extra}<pitch><step>{step}</step><octave>{octave}</octave></pitch><duration>{dur}</duration></note>")
    }

    fn score(measures: &str) -> String {
        format!("<?xml version=\"1.0\"?><!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\"><score-partwise><part-list><score-part id=\"P1\"/></part-list><part id=\"P1\">{measures}</part></score-partwise>")
    }

    fn song(xml: String) -> Song {
        Song::from_midi_bytes("t", &to_midi(&[xml]).unwrap()).unwrap()
    }

    const ATTR: &str = "<attributes><divisions>2</divisions><time><beats>4</beats><beat-type>4</beat-type></time><staves>2</staves></attributes><direction><sound tempo=\"60\"/></direction>";

    #[test]
    fn two_staves_become_two_hands_with_chords_and_backup() {
        let m = format!(
            "<measure number=\"1\">{ATTR}{}{}{}<backup><duration>8</duration></backup>{}</measure>",
            note("C", 5, 4, "<staff>1</staff>"),
            note("E", 5, 4, "<chord/><staff>1</staff>"),
            note("D", 5, 4, "<staff>1</staff>"),
            "<note><pitch><step>C</step><octave>3</octave></pitch><duration>8</duration><staff>2</staff></note>"
        );
        let s = song(score(&m));
        assert_eq!(s.notes.len(), 4);
        let left: Vec<_> = s.notes.iter().filter(|n| n.hand == Hand::Left).collect();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].pitch, 48);
        assert!((left[0].start - 0.0).abs() < 1e-6 && (left[0].dur - 4.0).abs() < 0.05);
        // The chord shares a start; the next note follows two beats (two seconds at 60) later.
        let right: Vec<_> = s.notes.iter().filter(|n| n.hand == Hand::Right).collect();
        assert_eq!(right.iter().filter(|n| n.start.abs() < 1e-6).count(), 2);
        assert!((right[2].start - 2.0).abs() < 1e-6);
        assert_eq!(right[2].pitch, 74);
    }

    #[test]
    fn ties_join_and_accidentals_and_rests_count() {
        let m = format!(
            "<measure number=\"1\">{ATTR}{}<note><rest/><duration>2</duration></note>{}</measure><measure number=\"2\">{}</measure>",
            "<note><pitch><step>F</step><alter>1</alter><octave>4</octave></pitch><duration>2</duration></note>",
            note("G", 4, 4, "<tie type=\"start\"/>"),
            note("G", 4, 8, "<tie type=\"stop\"/>")
        );
        let s = song(score(&m));
        assert_eq!(s.notes.len(), 2);
        assert_eq!(s.notes[0].pitch, 66);
        // G starts on beat 3 and is held through the whole next bar: six beats.
        assert!((s.notes[1].start - 2.0).abs() < 1e-6);
        assert!((s.notes[1].dur - 6.0).abs() < 0.05, "{}", s.notes[1].dur);
        assert_eq!(s.bars.len(), 2);
    }

    #[test]
    fn repeats_with_first_and_second_endings_unfold() {
        let bar = |n: u32, step: &str, extra: &str| format!("<measure number=\"{n}\">{}{extra}{}</measure>", if n == 1 { ATTR } else { "" }, note(step, 4, 8, ""));
        let m = [
            bar(1, "C", "<barline location=\"left\"><repeat direction=\"forward\"/></barline>"),
            bar(2, "D", "<barline location=\"left\"><ending number=\"1\" type=\"start\"/></barline><barline location=\"right\"><ending number=\"1\" type=\"stop\"/><repeat direction=\"backward\"/></barline>"),
            bar(3, "E", "<barline location=\"left\"><ending number=\"2\" type=\"start\"/></barline>"),
            bar(4, "F", ""),
        ]
        .concat();
        let s = song(score(&m));
        let pitches: Vec<u8> = s.notes.iter().map(|n| n.pitch).collect();
        assert_eq!(pitches, [60, 62, 60, 64, 65]);
        assert_eq!(s.bars.len(), 5);
    }

    #[test]
    fn a_pickup_bar_is_short_and_three_four_is_kept() {
        let attr = "<attributes><divisions>1</divisions><time><beats>3</beats><beat-type>4</beat-type></time></attributes><direction><direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>120</per-minute></metronome></direction-type></direction>";
        let m = format!("<measure number=\"0\" implicit=\"yes\">{attr}{}</measure><measure number=\"1\">{}{}{}</measure>", note("G", 4, 1, ""), note("C", 5, 1, ""), note("C", 3, 1, ""), note("E", 5, 1, ""));
        let s = song(score(&m));
        // One beat of pickup at 120 is half a second; then a three-beat bar.
        assert!((s.bars[1] - 0.5).abs() < 1e-6, "{:?}", s.bars);
        assert!((s.notes[1].start - 0.5).abs() < 1e-6);
        assert!((s.duration - 2.0).abs() < 0.05);
        // One staff only: the hands split at middle C.
        assert_eq!(s.notes.iter().filter(|n| n.hand == Hand::Left).count(), 1);
    }

    #[test]
    fn notes_past_the_barline_are_dropped_and_junk_is_refused() {
        let m = format!("<measure number=\"1\">{ATTR}{}{}{}</measure><measure number=\"2\">{}</measure>", note("C", 4, 4, ""), note("D", 4, 4, ""), note("E", 4, 4, ""), note("F", 4, 8, ""));
        let s = song(score(&m));
        assert_eq!(s.notes.iter().map(|n| n.pitch).collect::<Vec<_>>(), [60, 62, 65]);
        assert!((s.notes[2].start - 4.0).abs() < 1e-6);
        assert!(to_midi(&["<html></html>".to_string()]).is_err());
        assert!(to_midi(&[score("<measure number=\"1\"><note><rest/><duration>4</duration></note></measure>")]).is_err());
    }

    #[test]
    fn compressed_scores_unpack() {
        use std::io::Write;
        let xml = score(&format!("<measure number=\"1\">{ATTR}{}</measure>", note("A", 4, 8, "")));
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("META-INF/container.xml", o).unwrap();
            z.write_all(b"<container><rootfiles><rootfile full-path=\"music/score.xml\"/></rootfiles></container>").unwrap();
            z.start_file("music/score.xml", o).unwrap();
            z.write_all(xml.as_bytes()).unwrap();
            z.finish().unwrap();
        }
        let out = unpack(buf.get_ref()).unwrap();
        assert_eq!(song(out).notes[0].pitch, 69);
        assert_eq!(unpack(xml.as_bytes()).unwrap(), xml);
    }
}
