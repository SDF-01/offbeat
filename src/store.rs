//! Saved library, per-song progress and settings (JSON in the user's app data folder).

use crate::song::Song;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub midi_device: Option<String>,
    pub volume: f32,
    /// Sound the player's own key presses through the computer.
    pub echo: bool,
    /// Added to key-press timing, milliseconds. Positive = judge presses as earlier.
    pub latency_ms: f32,
    /// Fall speed multiplier for the note highway.
    pub note_speed: f32,
    /// Visual effects intensity, 0..1.5.
    pub fx: f32,
    pub note_names: bool,
    /// Index into `theme::THEMES`.
    pub theme: usize,
    pub bloom: f32,
    pub shake: bool,
    pub bolts: bool,
    pub slashes: bool,
    pub fever: bool,
    pub kana: bool,
    pub grid: bool,
    pub glitch: bool,
    /// Giant combo number behind the notes.
    pub combo_ghost: bool,
    /// Combo milestone banners and flashes.
    pub combo_banners: bool,
    /// 0 sparks and rings, 1 sparks, 2 rings, 3 minimal.
    pub hit_style: usize,
    /// 0 blazing solid colour, 1 ornate glass.
    pub note_style: usize,
    /// Show suggested finger numbers.
    pub fingers: bool,
    /// Notes fall straight down instead of along the angled 3D highway.
    pub flat_highway: bool,
    /// Piano sound: a built-in voice name, or the file name of a soundbank.
    pub voice: String,
    /// Room echo, 0..1.
    pub reverb: f32,
    /// Play a song's backing track (the other instruments) when it has one.
    pub backing: bool,
    pub backing_volume: f32,
    /// Flicker, shake and quakes in time with a song's backing track.
    pub beat_fx: bool,
    /// Each part of a song gets its own backdrop, colours and camera move.
    pub worlds: bool,
    /// How far the 3D highway leans back: 0 gentle, 1 steep.
    pub highway_tilt: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { midi_device: None, volume: 0.8, echo: true, latency_ms: 0.0, note_speed: 1.0, fx: 1.0, note_names: true, theme: 0, bloom: 1.0, shake: true, bolts: true, slashes: true, fever: true, kana: true, grid: true, glitch: true, combo_ghost: true, combo_banners: true, hit_style: 0, note_style: 0, fingers: true, flat_highway: false, voice: "Concert Grand".into(), reverb: 0.35, backing: true, backing_volume: 0.7, beat_fx: true, worlds: true, highway_tilt: 0.75 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SongEntry {
    pub id: u64,
    pub title: String,
    /// File name inside the songs folder. Empty for the built-in warm-up.
    pub file: String,
    pub duration: f64,
    pub note_count: usize,
    pub best_score: u64,
    pub best_acc: f32,
    pub plays: u32,
    pub bar_misses: Vec<u32>,
    /// Id of a built-in exercise; empty for the user's own songs.
    pub builtin: String,
    /// Library shelf; empty means the user's own songs.
    pub category: String,
    pub subtitle: String,
    /// Difficulty 1..9; 0 when unknown.
    pub level: u8,
    /// Backing track file (the other instruments) inside the songs folder; empty for none.
    pub backing: String,
    /// Where song time zero falls in the backing track, in seconds.
    pub backing_offset: f64,
    /// Cover art file inside the songs folder; empty for none.
    pub cover: String,
    /// The song's own world (its effects and animations) inside the songs folder; empty for none.
    pub world: String,
    /// Piano sound for this song (a built-in voice or soundbank name); empty uses the one in Options.
    pub voice: String,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Saved {
    settings: Settings,
    songs: Vec<SongEntry>,
}

pub struct Store {
    dir: PathBuf,
    pub settings: Settings,
    pub songs: Vec<SongEntry>,
}

fn entry_for(song: &Song, id: u64, file: String) -> SongEntry {
    SongEntry { id, title: song.title.clone(), file, duration: song.duration, note_count: song.notes.len(), ..Default::default() }
}

/// Where the library, settings and soundbanks live.
pub fn data_dir(app_name: &str) -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join(app_name)
}

impl Store {
    pub fn load(app_name: &str) -> Store {
        Self::load_from(data_dir(app_name))
    }

    pub fn load_from(dir: PathBuf) -> Store {
        let _ = std::fs::create_dir_all(dir.join("songs"));
        let saved: Option<Saved> = std::fs::read_to_string(dir.join("state.json")).ok().and_then(|s| serde_json::from_str(&s).ok());
        let fresh = saved.is_none();
        let mut store = match saved {
            Some(s) => Store { dir, settings: s.settings, songs: s.songs },
            None => Store { dir, settings: Settings::default(), songs: vec![entry_for(&Song::demo(), 1, String::new())] },
        };
        // An older build saving this file strips what marks an exercise; drop those husks
        // so they are added again properly rather than showing up as copies of the warm-up.
        store.songs.retain(|e| !e.builtin.is_empty() || !e.file.is_empty() || e.id == 1);
        if store.sync_exercises() || fresh {
            store.save();
        }
        store
    }

    /// Makes sure every built-in exercise has a library entry. Returns true if any were added.
    fn sync_exercises(&mut self) -> bool {
        let known: std::collections::HashSet<String> = self.songs.iter().map(|e| e.builtin.clone()).collect();
        let mut added = false;
        for (i, ex) in crate::exercises::catalogue().into_iter().enumerate() {
            if known.contains(&ex.id) {
                continue;
            }
            let song = ex.build();
            let mut e = entry_for(&song, 1000 + i as u64, String::new());
            e.builtin = ex.id;
            e.category = ex.category.to_string();
            e.subtitle = ex.subtitle;
            e.level = ex.level;
            self.songs.push(e);
            added = true;
        }
        added
    }

    pub fn save(&self) {
        let saved = Saved { settings: self.settings.clone(), songs: self.songs.clone() };
        if let Ok(json) = serde_json::to_string_pretty(&saved) {
            let _ = std::fs::write(self.dir.join("state.json"), json);
        }
    }

    pub fn load_song(&self, i: usize) -> Result<Song, String> {
        let e = self.songs.get(i).ok_or("No such song")?;
        if !e.builtin.is_empty() {
            return crate::exercises::find(&e.builtin).map(|ex| ex.build()).ok_or_else(|| "That exercise is no longer available".to_string());
        }
        if e.file.is_empty() {
            return Ok(Song::demo());
        }
        let bytes = std::fs::read(self.dir.join("songs").join(&e.file)).map_err(|e| format!("Could not open the song file ({e})"))?;
        Song::from_midi_bytes(&e.title, &bytes)
    }

    /// Imports a MIDI, MusicXML or Offbeat package (`.ob`) file into the library and returns its index.
    pub fn add_song(&mut self, path: &Path) -> Result<usize, String> {
        let mut bytes = std::fs::read(path).map_err(|e| format!("Could not read that file ({e})"))?;
        if crate::package::is_package(path) {
            return self.add_package(&bytes);
        }
        if crate::musicxml::is_score_file(path) {
            bytes = crate::musicxml::to_midi(&[crate::musicxml::unpack(&bytes)?])?;
        }
        let title = path.file_stem().map(|s| s.to_string_lossy().replace('_', " ")).unwrap_or_else(|| "Untitled".into());
        self.add_bytes(title.trim(), &bytes, false)
    }

    /// Adds a song from MIDI bytes. With `replace`, a song of the user's with the same
    /// title is overwritten in place and its old results are cleared.
    pub fn add_bytes(&mut self, title: &str, bytes: &[u8], replace: bool) -> Result<usize, String> {
        let song = Song::from_midi_bytes(title, bytes)?;
        let existing = if replace { self.songs.iter().position(|e| e.builtin.is_empty() && !e.file.is_empty() && e.title == title) } else { None };
        if let Some(i) = existing {
            std::fs::write(self.dir.join("songs").join(&self.songs[i].file), bytes).map_err(|e| format!("Could not save the song ({e})"))?;
            let e = &mut self.songs[i];
            *e = SongEntry { plays: e.plays, backing: std::mem::take(&mut e.backing), backing_offset: e.backing_offset, cover: std::mem::take(&mut e.cover), world: std::mem::take(&mut e.world), voice: std::mem::take(&mut e.voice), ..entry_for(&song, e.id, e.file.clone()) };
            self.save();
            return Ok(i);
        }
        let mut id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(2);
        while self.songs.iter().any(|e| e.id == id) {
            id += 1;
        }
        let file = format!("{id}.mid");
        std::fs::write(self.dir.join("songs").join(&file), bytes).map_err(|e| format!("Could not save the song ({e})"))?;
        self.songs.push(entry_for(&song, id, file));
        self.save();
        Ok(self.songs.len() - 1)
    }

    /// Takes in songs that another program left in the inbox folder (a `.mid` file, with an
    /// optional `.json` beside it giving `title` and `replace`, and optionally `backing`, an
    /// audio file of the other instruments (a path, or a name in the inbox), with
    /// `backing_offset`, where song time zero falls in it, and `world`, a packed world). Returns the indexes added.
    pub fn take_inbox(&mut self) -> Vec<usize> {
        let inbox = self.dir.join("inbox");
        let Ok(rd) = std::fs::read_dir(&inbox) else { return Vec::new() };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "mid")).collect();
        files.sort();
        let mut added = Vec::new();
        for mid in files {
            let side = mid.with_extension("json");
            let meta: serde_json::Value = std::fs::read_to_string(&side).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            let title = meta["title"].as_str().map(str::to_string).unwrap_or_else(|| mid.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
            let title: String = title.chars().filter(|c| !c.is_control()).take(120).collect();
            let title = if title.trim().is_empty() { "Untitled" } else { title.trim() };
            if let Ok(bytes) = std::fs::read(&mid) {
                if let Ok(i) = self.add_bytes(title, &bytes, meta["replace"].as_bool().unwrap_or(false)) {
                    if let Some(b) = meta["backing"].as_str() {
                        let p = inbox.join(b);
                        if self.set_backing(i, Some(&p), meta["backing_offset"].as_f64().unwrap_or(0.0)).is_ok() && p.starts_with(&inbox) {
                            let _ = std::fs::remove_file(&p);
                        }
                    }
                    if let Some(w) = meta["world"].as_str() {
                        let p = inbox.join(w);
                        let small = std::fs::metadata(&p).map_or(false, |m| m.len() <= crate::story::MAX_WORLD);
                        if small && std::fs::read(&p).map_or(false, |b| self.set_world(i, Some(&b)).is_ok()) && p.starts_with(&inbox) {
                            let _ = std::fs::remove_file(&p);
                        }
                    }
                    added.push(i);
                }
            }
            let _ = std::fs::remove_file(&mid);
            let _ = std::fs::remove_file(&side);
        }
        added
    }

    /// Installs a song package: its piano part, and its backing track when it has one. A song
    /// of the user's with the same title is updated in place.
    pub fn add_package(&mut self, bytes: &[u8]) -> Result<usize, String> {
        let pkg = crate::package::Package::read(bytes)?;
        let i = self.add_bytes(&pkg.title, &pkg.midi, true)?;
        match &pkg.backing {
            Some((ext, audio)) => self.set_backing_bytes(i, ext, audio, pkg.backing_offset)?,
            None => self.set_backing(i, None, 0.0)?,
        }
        self.set_cover(i, pkg.cover.as_ref().map(|(e, b)| (e.as_str(), b.as_slice())))?;
        self.set_world(i, pkg.world.as_deref())?;
        Ok(i)
    }

    /// Song `i` as a package, for sharing.
    pub fn export_package(&self, i: usize) -> Result<Vec<u8>, String> {
        let e = self.songs.get(i).ok_or("No such song")?;
        if !e.builtin.is_empty() || e.file.is_empty() {
            return Err("Only your own songs can be saved as a package".into());
        }
        let midi = std::fs::read(self.dir.join("songs").join(&e.file)).map_err(|e| format!("Could not open the song file ({e})"))?;
        let backing = match self.backing(i) {
            Some((p, _)) => {
                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("mp3").to_lowercase();
                Some((ext, std::fs::read(&p).map_err(|e| format!("Could not open the backing track ({e})"))?))
            }
            None => None,
        };
        let cover = match self.cover(i) {
            Some(p) => {
                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("png").to_lowercase();
                Some((ext, std::fs::read(&p).map_err(|e| format!("Could not open the cover picture ({e})"))?))
            }
            None => None,
        };
        crate::package::Package { title: e.title.clone(), midi, backing, backing_offset: e.backing_offset, cover, world: self.world(i).map(|w| w.map_err(|e| format!("Could not open the song's effects ({e})"))).transpose()? }.write()
    }

    /// The cover art of song `i`, when it has one.
    pub fn cover(&self, i: usize) -> Option<PathBuf> {
        let e = self.songs.get(i)?;
        if e.cover.is_empty() {
            return None;
        }
        let p = self.dir.join("songs").join(&e.cover);
        p.exists().then_some(p)
    }

    /// Saves a picture (extension and bytes) as song `i`'s cover; `None` removes it.
    pub fn set_cover(&mut self, i: usize, pic: Option<(&str, &[u8])>) -> Result<(), String> {
        let songs = self.dir.join("songs");
        let e = self.songs.get(i).ok_or("No such song")?;
        if !e.builtin.is_empty() || e.file.is_empty() {
            return Err("Covers can only go on your own songs".into());
        }
        let old = e.cover.clone();
        let mut name = String::new();
        if let Some((ext, bytes)) = pic {
            let ext = ext.to_lowercase();
            if !crate::package::COVER_EXTENSIONS.contains(&ext.as_str()) {
                return Err("A cover must be a PNG or JPEG picture".into());
            }
            name = format!("{}.cover.{ext}", e.id);
            std::fs::write(songs.join(&name), bytes).map_err(|e| format!("Could not save the cover ({e})"))?;
        }
        if !old.is_empty() && old != name {
            let _ = std::fs::remove_file(songs.join(&old));
        }
        self.songs[i].cover = name;
        self.save();
        Ok(())
    }

    /// The packed world of song `i`, when it brought one.
    pub fn world(&self, i: usize) -> Option<std::io::Result<Vec<u8>>> {
        let e = self.songs.get(i).filter(|e| !e.world.is_empty())?;
        Some(std::fs::read(self.dir.join("songs").join(&e.world)))
    }

    /// Saves a packed world as song `i`'s own; `None` removes it. It is only checked when the
    /// song is played, so a song whose world this version cannot show still comes in.
    pub fn set_world(&mut self, i: usize, world: Option<&[u8]>) -> Result<(), String> {
        let e = self.songs.get(i).ok_or("No such song")?;
        if !e.builtin.is_empty() || e.file.is_empty() {
            return Err("Effects can only go on your own songs".into());
        }
        let name = format!("{}.world.zip", e.id);
        let path = self.dir.join("songs").join(&name);
        match world {
            Some(bytes) => std::fs::write(&path, bytes).map_err(|e| format!("Could not save the song's effects ({e})"))?,
            None => drop(std::fs::remove_file(&path)),
        }
        self.songs[i].world = if world.is_some() { name } else { String::new() };
        self.save();
        Ok(())
    }

    /// Leaves a note in the data folder.
    pub fn note(&self, file: &str, text: &str) {
        let _ = std::fs::write(self.dir.join(file), text);
    }

    /// What to tell the player when song `i` has just come in.
    pub fn added_message(&self, i: usize) -> String {
        let e = &self.songs[i];
        format!("Added \"{}\"{}", e.title, if e.world.is_empty() { "" } else { " with its own effects" })
    }

    /// Saves audio bytes as song `i`'s backing track.
    pub fn set_backing_bytes(&mut self, i: usize, ext: &str, audio: &[u8], offset: f64) -> Result<(), String> {
        let tmp = self.dir.join("songs").join(format!("incoming.{ext}"));
        std::fs::write(&tmp, audio).map_err(|e| format!("Could not save the backing track ({e})"))?;
        let r = self.set_backing(i, Some(&tmp), offset);
        let _ = std::fs::remove_file(&tmp);
        r
    }

    /// The backing track of song `i` and where song time zero falls in it.
    pub fn backing(&self, i: usize) -> Option<(PathBuf, f64)> {
        let e = self.songs.get(i)?;
        if e.backing.is_empty() {
            return None;
        }
        let p = self.dir.join("songs").join(&e.backing);
        p.exists().then_some((p, e.backing_offset))
    }

    /// Copies an audio file into the library as song `i`'s backing track; `None` removes it.
    pub fn set_backing(&mut self, i: usize, audio: Option<&Path>, offset: f64) -> Result<(), String> {
        let songs = self.dir.join("songs");
        let e = self.songs.get(i).ok_or("No such song")?;
        if !e.builtin.is_empty() || e.file.is_empty() {
            return Err("Backing tracks can only go on your own songs".into());
        }
        let old = e.backing.clone();
        let mut name = String::new();
        if let Some(src) = audio {
            let ext = src.extension().and_then(|x| x.to_str()).map(str::to_lowercase).unwrap_or_default();
            if !crate::backing::EXTENSIONS.contains(&ext.as_str()) {
                return Err("A backing track must be an MP3, WAV or M4A file".into());
            }
            name = format!("{}.backing.{ext}", e.id);
            if name != old {
                std::fs::copy(src, songs.join(&name)).map_err(|e| format!("Could not save the backing track ({e})"))?;
            } else {
                let tmp = songs.join(format!("{name}.new"));
                std::fs::copy(src, &tmp).and_then(|_| std::fs::rename(&tmp, songs.join(&name))).map_err(|e| format!("Could not save the backing track ({e})"))?;
            }
        }
        if !old.is_empty() && old != name {
            let _ = std::fs::remove_file(songs.join(&old));
        }
        let e = &mut self.songs[i];
        e.backing = name;
        e.backing_offset = if e.backing.is_empty() { 0.0 } else { offset };
        self.save();
        Ok(())
    }

    pub fn remove_song(&mut self, i: usize) {
        if i < self.songs.len() && self.songs[i].builtin.is_empty() {
            let e = self.songs.remove(i);
            if !e.file.is_empty() {
                let _ = std::fs::remove_file(self.dir.join("songs").join(e.file));
            }
            if !e.backing.is_empty() {
                let _ = std::fs::remove_file(self.dir.join("songs").join(e.backing));
            }
            if !e.world.is_empty() {
                let _ = std::fs::remove_file(self.dir.join("songs").join(&e.world));
            }
            if !e.cover.is_empty() {
                let _ = std::fs::remove_file(self.dir.join("songs").join(e.cover));
            }
            self.save();
        }
    }

    /// Adds this session's per-bar misses; with `scored`, also counts a play and keeps the best result.
    pub fn record_result(&mut self, i: usize, scored: bool, score: u64, acc: f32, bar_misses: &[u32]) {
        let Some(e) = self.songs.get_mut(i) else { return };
        if e.bar_misses.len() < bar_misses.len() {
            e.bar_misses.resize(bar_misses.len(), 0);
        }
        for (a, b) in e.bar_misses.iter_mut().zip(bar_misses) {
            *a += b;
        }
        if scored {
            e.plays += 1;
            if score > e.best_score {
                e.best_score = score;
                e.best_acc = acc;
            }
        }
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("offbeat-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn first_run_has_the_warm_up_and_round_trips() {
        let d = temp("rt");
        let mut s = Store::load_from(d.clone());
        let built_in = crate::exercises::catalogue().len();
        assert_eq!(s.songs.len(), 1 + built_in);
        assert!(s.load_song(0).is_ok());
        assert!(s.load_song(1).is_ok() && s.load_song(built_in).is_ok());
        s.remove_song(1);
        assert_eq!(s.songs.len(), 1 + built_in, "exercises cannot be removed");
        s.settings.volume = 0.3;
        s.save();
        let s2 = Store::load_from(d.clone());
        assert_eq!(s2.settings.volume, 0.3);
        assert_eq!(s2.songs.len(), 1 + built_in);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn inbox_songs_are_taken_in_and_replace_by_title() {
        use crate::arrange::{to_midi, ArrNote, Arrangement};
        let midi = |pitches: &[u8]| to_midi(&Arrangement { bpm: 120.0, notes: pitches.iter().enumerate().map(|(i, p)| ArrNote { start: i as f64, dur: 1.0, pitch: *p, vel: 80, right: *p >= 60 }).collect(), chords: Vec::new() });
        let d = temp("inbox");
        let mut s = Store::load_from(d.clone());
        let before = s.songs.len();
        let inbox = d.join("inbox");
        std::fs::create_dir_all(&inbox).unwrap();
        std::fs::write(inbox.join("1.mid"), midi(&[60, 62, 48])).unwrap();
        std::fs::write(inbox.join("1.json"), r#"{"title":"My Tune","replace":false}"#).unwrap();
        std::fs::write(inbox.join("2.mid"), b"not midi").unwrap();
        let added = s.take_inbox();
        assert_eq!(added.len(), 1);
        assert_eq!(s.songs.len(), before + 1);
        assert_eq!((s.songs[added[0]].title.as_str(), s.songs[added[0]].note_count), ("My Tune", 3));
        assert_eq!(std::fs::read_dir(&inbox).unwrap().count(), 0, "the inbox is emptied, bad files included");
        // A revision with the same title overwrites instead of piling up.
        s.record_result(added[0], true, 500, 0.9, &[1]);
        std::fs::write(inbox.join("3.mid"), midi(&[60, 62, 64, 65, 48])).unwrap();
        std::fs::write(inbox.join("3.json"), r#"{"title":"My Tune","replace":true}"#).unwrap();
        let again = s.take_inbox();
        assert_eq!(again, added);
        assert_eq!(s.songs.len(), before + 1);
        assert_eq!((s.songs[again[0]].note_count, s.songs[again[0]].best_score), (5, 0));
        assert_eq!(s.load_song(again[0]).unwrap().notes.len(), 5);
        assert!(s.take_inbox().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn backing_tracks_come_in_through_the_inbox_and_go_with_the_song() {
        use crate::arrange::{to_midi, ArrNote, Arrangement};
        let midi = to_midi(&Arrangement { bpm: 120.0, notes: vec![ArrNote { start: 0.0, dur: 1.0, pitch: 60, vel: 80, right: true }], chords: Vec::new() });
        let d = temp("backing");
        let mut s = Store::load_from(d.clone());
        let inbox = d.join("inbox");
        std::fs::create_dir_all(&inbox).unwrap();
        std::fs::write(inbox.join("1.mid"), &midi).unwrap();
        std::fs::write(inbox.join("band.mp3"), b"fake audio").unwrap();
        std::fs::write(inbox.join("1.json"), r#"{"title":"With Band","backing":"band.mp3","backing_offset":0.75}"#).unwrap();
        let i = s.take_inbox()[0];
        let (path, off) = s.backing(i).expect("backing kept");
        assert_eq!((std::fs::read(&path).unwrap(), off), (b"fake audio".to_vec(), 0.75));
        assert!(!inbox.join("band.mp3").exists());
        // Survives a reload and a replacing revision of the notes.
        let mut s = Store::load_from(d.clone());
        std::fs::write(inbox.join("2.mid"), &midi).unwrap();
        std::fs::write(inbox.join("2.json"), r#"{"title":"With Band","replace":true}"#).unwrap();
        assert_eq!(s.take_inbox(), vec![i]);
        assert!(s.backing(i).is_some());
        // Not for exercises, not for odd files; removed with the song.
        assert!(s.set_backing(1, Some(&path), 0.0).is_err());
        assert!(s.set_backing(i, Some(&d.join("state.json")), 0.0).is_err());
        s.remove_song(i);
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn packages_install_export_and_reinstall_in_place() {
        use crate::arrange::{to_midi, ArrNote, Arrangement};
        let midi = to_midi(&Arrangement { bpm: 120.0, notes: vec![ArrNote { start: 0.0, dur: 1.0, pitch: 60, vel: 80, right: true }, ArrNote { start: 1.0, dur: 1.0, pitch: 48, vel: 80, right: false }], chords: Vec::new() });
        let d = temp("pkg");
        let mut s = Store::load_from(d.clone());
        let before = s.songs.len();
        let pkg = crate::package::Package { title: "Groovy Duel".into(), midi, backing: Some(("mp3".into(), b"band".to_vec())), backing_offset: 0.835, cover: Some(("jpg".into(), b"art".to_vec())), world: Some(b"effects".to_vec()) };
        let file = d.join("Groovy Duel.ob");
        std::fs::write(&file, pkg.write().unwrap()).unwrap();
        let i = s.add_song(&file).unwrap();
        assert_eq!((s.songs[i].title.as_str(), s.songs[i].note_count), ("Groovy Duel", 2));
        let (bp, off) = s.backing(i).unwrap();
        assert_eq!((std::fs::read(&bp).unwrap(), off), (b"band".to_vec(), 0.835));
        // Installing it again updates the song rather than adding a copy.
        assert_eq!(s.add_song(&file).unwrap(), i);
        assert_eq!(s.songs.len(), before + 1);
        // Exported, it reads back the same.
        let back = crate::package::Package::read(&s.export_package(i).unwrap()).unwrap();
        assert_eq!((back.title.as_str(), back.backing.unwrap().1, back.backing_offset), ("Groovy Duel", b"band".to_vec(), 0.835));
        assert_eq!(std::fs::read(s.cover(i).unwrap()).unwrap(), b"art".to_vec());
        assert!(back.cover.is_some());
        // The effects come in, go out again, and outlive a new version of the notes alone.
        assert_eq!(back.world.as_deref(), Some(&b"effects"[..]));
        assert_eq!(s.added_message(i), "Added \"Groovy Duel\" with its own effects");
        assert_eq!(s.add_bytes("Groovy Duel", &pkg.midi, true).unwrap(), i);
        assert_eq!(s.world(i).unwrap().unwrap(), b"effects".to_vec());
        // A package from before there were worlds still installs, and takes the old one away.
        let plain = crate::package::Package { world: None, ..pkg };
        assert_eq!(s.add_package(&plain.write().unwrap()).unwrap(), i);
        assert!(s.world(i).is_none());
        assert!(!std::fs::read_dir(d.join("songs")).unwrap().flatten().any(|f| f.file_name().to_string_lossy().contains("world")));
        assert!(s.export_package(1).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn results_keep_best_and_sum_bar_misses() {
        let d = temp("res");
        let mut s = Store::load_from(d.clone());
        s.record_result(0, true, 5000, 0.9, &[1, 0, 2]);
        s.record_result(0, true, 3000, 0.99, &[0, 1, 1]);
        s.record_result(0, false, 9999, 1.0, &[1]);
        let e = &s.songs[0];
        assert_eq!((e.best_score, e.best_acc, e.plays), (5000, 0.9, 2));
        assert_eq!(e.bar_misses, vec![2, 1, 3]);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn bad_file_is_rejected_and_good_file_imports() {
        let d = temp("imp");
        let mut s = Store::load_from(d.clone());
        let bad = d.join("bad.mid");
        std::fs::write(&bad, b"nope").unwrap();
        let before = s.songs.len();
        assert!(s.add_song(&bad).is_err());
        assert_eq!(s.songs.len(), before);
        let _ = std::fs::remove_dir_all(d);
    }
}
