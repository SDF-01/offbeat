//! `offbeat --mcp`: a Model Context Protocol server on stdin/stdout, so an AI assistant can
//! listen to a recording, write a proper piano arrangement of it, and put it in the library.
//! Songs are handed over through the inbox folder; the game itself is the only writer of
//! its saved state.

use crate::arrange::{self, ArrNote, Arrangement};
use crate::import::{self, Source};
use crate::song::{Hand, Song};
use crate::transcribe::Heard;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;

const NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

pub fn pitch_name(p: u8) -> String {
    format!("{}{}", NAMES[(p % 12) as usize], p as i32 / 12 - 1)
}

/// `C4`, `F#3`, `Bb5`, or a plain MIDI number. Middle C is C4 = 60.
pub fn parse_pitch(s: &str) -> Option<u8> {
    if let Ok(n) = s.parse::<i32>() {
        return (21..=108).contains(&n).then_some(n as u8);
    }
    let mut ch = s.chars();
    let base = match ch.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = ch.collect();
    let (acc, oct) = match rest.chars().next()? {
        '#' => (1, &rest[1..]),
        'b' => (-1, &rest[1..]),
        _ => (0, &rest[..]),
    };
    let n = (oct.parse::<i32>().ok()? + 1) * 12 + base + acc;
    (21..=108).contains(&n).then_some(n as u8)
}

/// One note per line (or `;`): `start_beat length_beats pitch hand [velocity]`.
/// Hand is R or L. `#` starts a comment.
pub fn parse_notes(text: &str) -> Result<Vec<ArrNote>, String> {
    let mut out = Vec::new();
    for (i, raw) in text.split(['\n', ';']).enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split_whitespace().collect();
        let bad = |why: &str| format!("Note {} (\"{line}\"): {why}", i + 1);
        if f.len() < 4 {
            return Err(bad("expected: start length pitch hand [velocity]"));
        }
        let start: f64 = f[0].parse().map_err(|_| bad("start is not a number"))?;
        let dur: f64 = f[1].parse().map_err(|_| bad("length is not a number"))?;
        let pitch = parse_pitch(f[2]).ok_or_else(|| bad("pitch must be A0..C8, like C4, F#3 or Bb5"))?;
        let right = match f[3].to_ascii_uppercase().as_str() {
            "R" | "RH" | "RIGHT" => true,
            "L" | "LH" | "LEFT" => false,
            _ => return Err(bad("hand must be R or L")),
        };
        let vel: u8 = match f.get(4) {
            Some(v) => v.trim_start_matches('v').parse().map_err(|_| bad("velocity must be 1..127"))?,
            None => 72,
        };
        if !(0.0..100_000.0).contains(&start) || !(0.01..=64.0).contains(&dur) {
            return Err(bad("start must be 0 or more and length between 0.01 and 64 beats"));
        }
        out.push(ArrNote { start, dur, pitch, vel: vel.clamp(1, 127), right });
    }
    if out.is_empty() {
        return Err("No notes were given".into());
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    Ok(out)
}

/// Things a pianist could not comfortably play, so the arranger can fix them.
pub fn playability(notes: &[ArrNote]) -> Vec<String> {
    let mut warn = Vec::new();
    let mut i = 0;
    let (mut stretches, mut crowded, mut crossed) = (0, 0, 0);
    while i < notes.len() {
        let t = notes[i].start;
        let mut j = i;
        while j < notes.len() && notes[j].start - t < 0.02 {
            j += 1;
        }
        let mut range: [Option<(u8, u8, usize)>; 2] = [None, None];
        for n in &notes[i..j] {
            let r = &mut range[n.right as usize];
            *r = Some(match *r {
                None => (n.pitch, n.pitch, 1),
                Some((lo, hi, c)) => (lo.min(n.pitch), hi.max(n.pitch), c + 1),
            });
        }
        for (hand, r) in range.iter().enumerate() {
            if let Some((lo, hi, count)) = r {
                let name = if hand == 1 { "right" } else { "left" };
                if hi - lo > 14 {
                    stretches += 1;
                    if stretches <= 6 {
                        warn.push(format!("beat {t:.2}: {name} hand must reach {} to {} at once ({} semitones)", pitch_name(*lo), pitch_name(*hi), hi - lo));
                    }
                }
                if *count > 5 {
                    crowded += 1;
                    if crowded <= 4 {
                        warn.push(format!("beat {t:.2}: {name} hand has {count} notes at once"));
                    }
                }
            }
        }
        if let (Some((_, lhi, _)), Some((rlo, _, _))) = (range[0], range[1]) {
            if lhi > rlo {
                crossed += 1;
                if crossed <= 4 {
                    warn.push(format!("beat {t:.2}: hands cross (left {} above right {})", pitch_name(lhi), pitch_name(rlo)));
                }
            }
        }
        i = j;
    }
    for (n, what) in [(stretches, "wide reaches"), (crowded, "crowded chords"), (crossed, "hand crossings")] {
        if n > 6 {
            warn.push(format!("{n} {what} in total"));
        }
    }
    warn
}

fn notes_text(notes: &[(f64, f64, u8, Option<bool>, u8)], bars: std::ops::Range<usize>, per_bar: f64, chords: &[arrange::Chord]) -> String {
    let mut out = String::new();
    for bar in bars {
        let (a, b) = (bar as f64 * per_bar, (bar + 1) as f64 * per_bar);
        let mut head = format!("# bar {} (beats {:.0}-{:.0})", bar + 1, a, b);
        if let (Some(c1), Some(c2)) = (chords.get(bar * 2), chords.get(bar * 2 + 1)) {
            head += &if c1 == c2 { format!("  chord {}", c1.name()) } else { format!("  chords {} {}", c1.name(), c2.name()) };
        }
        out += &head;
        out.push('\n');
        for n in notes.iter().filter(|n| n.0 >= a - 1e-6 && n.0 < b - 1e-6) {
            let hand = match n.3 {
                Some(true) => " R",
                Some(false) => " L",
                None => "",
            };
            out += &format!("{:.2} {:.2} {}{} {}\n", n.0, n.1, pitch_name(n.2), hand, n.4);
        }
    }
    out
}

struct Listened {
    title: String,
    secs: f64,
    /// (start beat, beats, pitch, velocity)
    notes: Vec<(f64, f64, u8, u8)>,
    grid: arrange::Grid,
    draft: Option<Arrangement>,
}

struct Server {
    app: &'static str,
    heard: HashMap<String, Listened>,
}

fn tools() -> Value {
    let notes_format = "One note per line: `start_beat length_beats pitch hand [velocity]`. Beats are quarter notes counted from 0 at the start of bar 1. Pitch is a name like C4 (middle C), F#3, Bb5, or a MIDI number 21-108. Hand is R or L. Velocity 1-127 (default 72). Lines starting with # are comments.";
    json!([
        {
            "name": "listen",
            "description": "Listen to a recording (a YouTube link or a local audio file: m4a, mp3, wav) and return what was heard: tempo, bar grid, the chord for each half bar, and every detected note as `start_beat length_beats pitch velocity`, grouped by bar. These are raw detected notes from the whole mix (vocals, bass, everything), not a playable piece: use them as the reference for writing a real two-hand arrangement, then save it with add_song. Long songs come back in pages; pass from_bar/to_bar for the rest. The first call for a source takes up to a minute.",
            "inputSchema": { "type": "object", "properties": {
                "source": { "type": "string", "description": "YouTube link or absolute path to an audio file" },
                "from_bar": { "type": "integer", "description": "First bar to return, counted from 1" },
                "to_bar": { "type": "integer", "description": "Last bar to return (inclusive)" }
            }, "required": ["source"] }
        },
        {
            "name": "draft_arrangement",
            "description": "The game's own automatic two-hand arrangement of a recording, in add_song's note format. A starting point to improve on: it has a plain melody line and a simple broken-chord left hand.",
            "inputSchema": { "type": "object", "properties": {
                "source": { "type": "string" },
                "from_bar": { "type": "integer" },
                "to_bar": { "type": "integer" }
            }, "required": ["source"] }
        },
        {
            "name": "add_song",
            "description": format!("Put a piano arrangement into the game's song library (it appears under MY SONGS within a couple of seconds if the game is open, otherwise next time it starts). {notes_format} The reply reports anything a pianist could not comfortably play (reaches over a ninth, more than five notes in a hand, crossed hands) so it can be fixed and saved again with replace=true."),
            "inputSchema": { "type": "object", "properties": {
                "title": { "type": "string" },
                "bpm": { "type": "number", "description": "Tempo in quarter-note beats per minute" },
                "beats_per_bar": { "type": "integer", "description": "Quarter-note beats in a bar (default 4)" },
                "notes": { "type": "string", "description": notes_format },
                "replace": { "type": "boolean", "description": "Overwrite the user's existing song with the same title" }
            }, "required": ["title", "bpm", "notes"] }
        },
        {
            "name": "list_songs",
            "description": "The user's own songs in the game library (title, length, note count, best result), plus anything still waiting in the inbox.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "get_song",
            "description": "Read one of the user's songs back as notes in add_song's format, to revise it.",
            "inputSchema": { "type": "object", "properties": {
                "title": { "type": "string", "description": "Exact title, or part of it" },
                "from_bar": { "type": "integer" },
                "to_bar": { "type": "integer" }
            }, "required": ["title"] }
        }
    ])
}

fn bar_range(args: &Value, bars: usize, default_len: usize) -> std::ops::Range<usize> {
    let from = args["from_bar"].as_u64().map_or(0, |b| (b as usize).saturating_sub(1)).min(bars);
    let to = args["to_bar"].as_u64().map_or(from + default_len, |b| b as usize).clamp(from, bars);
    from..to
}

impl Server {
    fn dir(&self) -> PathBuf {
        crate::store::data_dir(self.app)
    }

    fn listened(&mut self, source: &str) -> Result<&mut Listened, String> {
        if !self.heard.contains_key(source) {
            let src = if source.starts_with("http") { Source::YouTube(source.to_string()) } else { Source::File(source.into()) };
            let (title, heard): (String, Heard) = import::hear(self.app, src)?;
            let grid = arrange::grid(&heard)?;
            let notes = heard.notes.iter().map(|n| (grid.to_beats(n.start).max(0.0), n.dur * crate::transcribe::FPS / grid.period, n.pitch, n.vel)).collect();
            let secs = heard.notes.iter().map(|n| n.start + n.dur).fold(0.0, f64::max);
            let draft = arrange::arrange(&heard).ok();
            self.heard.insert(source.to_string(), Listened { title, secs, notes, grid, draft });
        }
        Ok(self.heard.get_mut(source).unwrap())
    }

    fn listen(&mut self, args: &Value) -> Result<String, String> {
        let source = args["source"].as_str().ok_or("source is required")?.trim().to_string();
        let l = self.listened(&source)?;
        let bars = l.grid.bars;
        // Keep a page to roughly a thousand notes.
        let mut range = bar_range(args, bars, bars);
        if args["to_bar"].is_null() {
            let mut count = 0;
            for bar in range.clone() {
                count += l.notes.iter().filter(|n| (n.0 / 4.0).floor() as usize == bar).count();
                if count > 1000 && bar > range.start {
                    range.end = bar;
                    break;
                }
            }
        }
        let rows: Vec<_> = l.notes.iter().map(|n| (n.0, n.1, n.2, None, n.3)).collect();
        let mut out = format!("title: {}\nlength: {:.0} seconds\ntempo: {:.1} bpm (if this feels half or double the real pulse, say so and halve or double it)\nbars: {} in 4/4\nnotes heard: {}\nshowing bars {}-{}{}\nformat: start_beat length_beats pitch velocity\n\n", l.title, l.secs, l.grid.bpm, bars, l.notes.len(), range.start + 1, range.end, if range.end < bars { format!("  (more: call again with from_bar={})", range.end + 1) } else { String::new() });
        out += &notes_text(&rows, range, 4.0, &l.grid.chords);
        Ok(out)
    }

    fn draft(&mut self, args: &Value) -> Result<String, String> {
        let source = args["source"].as_str().ok_or("source is required")?.trim().to_string();
        let l = self.listened(&source)?;
        let arr = l.draft.as_ref().ok_or("No clear tune could be found in that recording, so there is no automatic draft")?;
        let bars = l.grid.bars;
        let range = bar_range(args, bars, 48);
        let rows: Vec<_> = arr.notes.iter().map(|n| (n.start, n.dur, n.pitch, Some(n.right), n.vel)).collect();
        let mut out = format!("title: {}\nbpm: {:.2}\nbars: {}\nshowing bars {}-{}{}\nformat: start_beat length_beats pitch hand velocity\n\n", l.title, arr.bpm, bars, range.start + 1, range.end, if range.end < bars { format!("  (more: call again with from_bar={})", range.end + 1) } else { String::new() });
        out += &notes_text(&rows, range, 4.0, &arr.chords);
        Ok(out)
    }

    fn add_song(&mut self, args: &Value) -> Result<String, String> {
        let title: String = args["title"].as_str().ok_or("title is required")?.chars().filter(|c| !c.is_control()).take(120).collect();
        let title = title.trim().to_string();
        if title.is_empty() {
            return Err("title is empty".into());
        }
        let bpm = args["bpm"].as_f64().filter(|b| (20.0..=400.0).contains(b)).ok_or("bpm must be between 20 and 400")?;
        let per_bar = args["beats_per_bar"].as_u64().unwrap_or(4).clamp(1, 12) as u8;
        let notes = parse_notes(args["notes"].as_str().ok_or("notes is required")?)?;
        let warnings = playability(&notes);
        let arr = Arrangement { bpm, notes, chords: Vec::new() };
        let bytes = arrange::to_midi_in(&arr, per_bar);
        let song = Song::from_midi_bytes(&title, &bytes)?;
        let inbox = self.dir().join("inbox");
        std::fs::create_dir_all(&inbox).map_err(|e| format!("Could not make the inbox folder ({e})"))?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let replace = args["replace"].as_bool().unwrap_or(false);
        let side = json!({ "title": title, "replace": replace });
        std::fs::write(inbox.join(format!("{stamp}.json")), side.to_string()).map_err(|e| format!("Could not write to the inbox ({e})"))?;
        // Written under another name first so the game never picks up half a file.
        let part = inbox.join(format!("{stamp}.part"));
        std::fs::write(&part, &bytes).and_then(|_| std::fs::rename(&part, inbox.join(format!("{stamp}.mid")))).map_err(|e| format!("Could not write to the inbox ({e})"))?;
        let right = song.notes.iter().filter(|n| n.hand == Hand::Right).count();
        let mut out = format!("Saved \"{title}\": {} notes ({} right hand, {} left hand), {} bars, {:.0} seconds at {bpm:.1} bpm.\nIt shows up under MY SONGS within a couple of seconds if the game is open, otherwise the next time it starts.{}\n", song.notes.len(), right, song.notes.len() - right, song.bars.len(), song.duration, if replace { " An existing song with this title is overwritten." } else { "" });
        if warnings.is_empty() {
            out += "Playability check: nothing out of reach.";
        } else {
            out += &format!("Playability check found problems:\n- {}", warnings.join("\n- "));
        }
        Ok(out)
    }

    fn user_songs(&self) -> Vec<Value> {
        let state: Value = std::fs::read_to_string(self.dir().join("state.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        state["songs"].as_array().map(|a| a.iter().filter(|e| e["builtin"].as_str().unwrap_or("").is_empty() && !e["file"].as_str().unwrap_or("").is_empty()).cloned().collect()).unwrap_or_default()
    }

    fn list_songs(&self) -> Result<String, String> {
        let songs = self.user_songs();
        let mut out = format!("{} songs of the user's own:\n", songs.len());
        for e in &songs {
            let best = e["best_acc"].as_f64().unwrap_or(0.0);
            out += &format!("- \"{}\"  {} notes  {:.0} s  played {} times{}\n", e["title"].as_str().unwrap_or("?"), e["note_count"], e["duration"].as_f64().unwrap_or(0.0), e["plays"], if best > 0.0 { format!("  best {:.1}%", best * 100.0) } else { String::new() });
        }
        let waiting = std::fs::read_dir(self.dir().join("inbox")).map(|rd| rd.flatten().filter(|e| e.path().extension().map_or(false, |x| x == "mid")).count()).unwrap_or(0);
        if waiting > 0 {
            out += &format!("{waiting} more waiting in the inbox for the game to pick up.\n");
        }
        Ok(out)
    }

    fn get_song(&self, args: &Value) -> Result<String, String> {
        let want = args["title"].as_str().ok_or("title is required")?.trim().to_lowercase();
        let songs = self.user_songs();
        let e = songs.iter().find(|e| e["title"].as_str().unwrap_or("").to_lowercase() == want).or_else(|| songs.iter().find(|e| e["title"].as_str().unwrap_or("").to_lowercase().contains(&want))).ok_or("No song of the user's has that title (see list_songs)")?;
        let title = e["title"].as_str().unwrap_or("");
        let bytes = std::fs::read(self.dir().join("songs").join(e["file"].as_str().unwrap_or(""))).map_err(|e| format!("Could not open the song file ({e})"))?;
        let song = Song::from_midi_bytes(title, &bytes)?;
        // The first tempo in the file sets the beat; our own files only ever have one.
        let smf = midly::Smf::parse(&bytes).map_err(|e| e.to_string())?;
        let us = smf.tracks.iter().flatten().find_map(|ev| match ev.kind {
            midly::TrackEventKind::Meta(midly::MetaMessage::Tempo(t)) => Some(t.as_int()),
            _ => None,
        });
        let bpm = 60_000_000.0 / us.unwrap_or(500_000) as f64;
        let per_bar = if song.bars.len() > 1 { ((song.bars[1] - song.bars[0]) * bpm / 60.0).round().max(1.0) } else { 4.0 };
        let rows: Vec<_> = song.notes.iter().map(|n| (n.start * bpm / 60.0, n.dur * bpm / 60.0, n.pitch, Some(n.hand == Hand::Right), n.vel)).collect();
        let bars = song.bars.len();
        let range = bar_range(args, bars, 48);
        let mut out = format!("title: {title}\nbpm: {bpm:.2}\nbeats_per_bar: {per_bar:.0}\nbars: {bars}\nshowing bars {}-{}{}\nformat: start_beat length_beats pitch hand velocity\n\n", range.start + 1, range.end, if range.end < bars { format!("  (more: call again with from_bar={})", range.end + 1) } else { String::new() });
        out += &notes_text(&rows, range, per_bar, &[]);
        Ok(out)
    }

    fn call(&mut self, name: &str, args: &Value) -> Result<String, String> {
        match name {
            "listen" => self.listen(args),
            "draft_arrangement" => self.draft(args),
            "add_song" => self.add_song(args),
            "list_songs" => self.list_songs(),
            "get_song" => self.get_song(args),
            _ => Err(format!("Unknown tool {name}")),
        }
    }

    fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned()?;
        let reply = |result: Value| Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }));
        match msg["method"].as_str().unwrap_or("") {
            "initialize" => {
                let version = msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18");
                reply(json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": self.app.to_lowercase(), "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Offbeat is a piano-learning game. To turn a recording into a song for it: call listen, write a musical two-hand piano arrangement from what was heard (melody in the right hand, a left hand that suits the style, playable by one person), then call add_song. Fix anything the playability check reports and save again with replace=true."
                }))
            }
            "ping" => reply(json!({})),
            "tools/list" => reply(json!({ "tools": tools() })),
            "tools/call" => {
                let p = &msg["params"];
                let name = p["name"].as_str().unwrap_or("").to_string();
                let args = p["arguments"].clone();
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.call(&name, &args))).unwrap_or_else(|_| Err("That stopped unexpectedly".into()));
                let (text, is_error) = match result {
                    Ok(t) => (t, false),
                    Err(e) => (e, true),
                };
                reply(json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }))
            }
            other => Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("Method not found: {other}") } })),
        }
    }
}

/// Serves until stdin closes. One JSON-RPC message per line, as the stdio transport requires.
pub fn serve(app: &'static str) {
    let mut server = Server { app, heard: HashMap::new() };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<Value>(line.trim()) else { continue };
        if let Some(resp) = server.handle(&msg) {
            if writeln!(out, "{resp}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_names_round_trip() {
        assert_eq!(parse_pitch("C4"), Some(60));
        assert_eq!(parse_pitch("A0"), Some(21));
        assert_eq!(parse_pitch("C8"), Some(108));
        assert_eq!(parse_pitch("Bb3"), Some(58));
        assert_eq!(parse_pitch("f#5"), Some(78));
        assert_eq!(parse_pitch("64"), Some(64));
        for bad in ["H4", "C9", "C", "", "200", "C#"] {
            assert_eq!(parse_pitch(bad), None, "{bad}");
        }
        for p in 21..=108u8 {
            assert_eq!(parse_pitch(&pitch_name(p)), Some(p));
        }
    }

    #[test]
    fn notes_parse_with_comments_and_defaults() {
        let n = parse_notes("# bar 1\n0 1 C4 R 90; 0 4 C2 L\n1 0.5 Eb4 r # passing\n").unwrap();
        assert_eq!(n.len(), 3);
        assert_eq!((n[0].pitch, n[0].right, n[0].vel), (36, false, 72));
        assert_eq!((n[1].pitch, n[1].right, n[1].vel), (60, true, 90));
        assert_eq!(n[2].pitch, 63);
        assert!(parse_notes("0 1 C4").unwrap_err().contains("expected"));
        assert!(parse_notes("0 1 C4 X").unwrap_err().contains("hand"));
        assert!(parse_notes("# nothing").is_err());
    }

    #[test]
    fn playability_flags_reaches_and_crossings() {
        let ok = parse_notes("0 1 C4 R; 0 1 E4 R; 0 1 G4 R; 0 1 C3 L; 0 1 G3 L").unwrap();
        assert!(playability(&ok).is_empty());
        let wide = parse_notes("0 1 C4 R; 0 1 E5 R").unwrap();
        assert!(playability(&wide)[0].contains("reach"));
        let crossed = parse_notes("0 1 C4 R; 0 1 E4 L").unwrap();
        assert!(playability(&crossed)[0].contains("cross"));
    }

    #[test]
    fn a_saved_arrangement_reads_back_with_its_hands_and_bars() {
        let notes = parse_notes("0 1 E4 R; 1 1 G4 R; 2 1 C5 R; 0 3 C3 L; 3 3 F4 R; 3 3 F2 L").unwrap();
        let bytes = arrange::to_midi_in(&Arrangement { bpm: 90.0, notes, chords: Vec::new() }, 3);
        let song = Song::from_midi_bytes("t", &bytes).unwrap();
        assert_eq!(song.notes.len(), 6);
        assert_eq!(song.notes.iter().filter(|n| n.hand == Hand::Left).count(), 2);
        // Three beats to the bar at 90 bpm: bars are two seconds long.
        assert!((song.bars[1] - 2.0).abs() < 1e-3);
        assert!((song.notes.last().unwrap().start - 2.0).abs() < 1e-3);
    }

    #[test]
    fn server_answers_the_handshake_and_lists_tools() {
        let mut s = Server { app: "OffbeatTest", heard: HashMap::new() };
        let init = s.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } })).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert!(s.handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
        let list = s.handle(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
        let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["listen", "draft_arrangement", "add_song", "list_songs", "get_song"]);
        let bad = s.handle(&json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "add_song", "arguments": { "title": "x", "bpm": 100, "notes": "0 1 Q4 R" } } })).unwrap();
        assert_eq!(bad["result"]["isError"], true);
    }
}
