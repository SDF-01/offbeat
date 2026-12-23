//! Offbeat song packages (`.ob`): one file holding a song's piano part and its backing track.
//!
//! An `.ob` file is a zip archive with:
//! - `song.json`: `{"format": "offbeat-song", "version": 1, "title": "…", "midi": "piano.mid",
//!   "backing": "backing.mp3", "backing_offset": 0.77}`. `backing` and `backing_offset` are
//!   optional; the offset is where song time zero falls in the recording, in seconds.
//! - the piano part as a MIDI file (`piano.mid`): the notes the game shows and plays,
//! - optionally the backing track (the other instruments) as MP3, WAV or M4A,
//! - optionally cover art (`"cover": "cover.png"`) as PNG or JPEG, shown before the song starts,
//! - optionally the song's own world (`"world": "world.zip"`): its places, artwork, effects and
//!   animations. See `story` and `docs/worlds.md`. Versions of Offbeat before 0.7 pass over it.

use std::io::{Read, Write};

pub const EXTENSION: &str = "ob";
const FORMAT: &str = "offbeat-song";
const VERSION: u64 = 1;
/// Refuse members bigger than this, so a broken or hostile file cannot fill memory.
const MAX_MEMBER: u64 = 200 * 1024 * 1024;

pub struct Package {
    pub title: String,
    pub midi: Vec<u8>,
    /// File extension (lower case, e.g. "mp3") and bytes of the backing track.
    pub backing: Option<(String, Vec<u8>)>,
    pub backing_offset: f64,
    /// File extension ("png" or "jpg") and bytes of the cover art.
    pub cover: Option<(String, Vec<u8>)>,
    /// The song's own world, packed (see `story::World::read`).
    pub world: Option<Vec<u8>>,
}

/// Picture formats cover art may use.
pub const COVER_EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];

pub fn is_package(path: &std::path::Path) -> bool {
    path.extension().and_then(|e| e.to_str()).map_or(false, |e| e.eq_ignore_ascii_case(EXTENSION))
}

/// One file out of a zip, refused when it is bigger than `most`.
pub fn member(zip: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, name: &str, most: u64) -> Result<Vec<u8>, String> {
    let mut f = zip.by_name(name).map_err(|_| format!("This song package is missing {name}"))?;
    if f.size() > most {
        return Err("This song package is too large".into());
    }
    let mut out = Vec::with_capacity(f.size() as usize);
    f.by_ref().take(most).read_to_end(&mut out).map_err(|e| format!("This song package is damaged ({e})"))?;
    Ok(out)
}

/// A member name from the manifest: a plain file name, nothing that climbs out of the archive.
fn plain(name: &str) -> Option<&str> {
    (!name.is_empty() && !name.contains(['/', '\\', ':']) && name != "." && name != "..").then_some(name)
}

impl Package {
    pub fn read(bytes: &[u8]) -> Result<Package, String> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| "Not an Offbeat song package".to_string())?;
        let manifest: serde_json::Value = serde_json::from_slice(&member(&mut zip, "song.json", MAX_MEMBER)?).map_err(|e| format!("This song package has a broken song.json ({e})"))?;
        if manifest["format"].as_str() != Some(FORMAT) {
            return Err("Not an Offbeat song package".into());
        }
        if manifest["version"].as_u64().unwrap_or(0) > VERSION {
            return Err("This song package needs a newer version of Offbeat".into());
        }
        let title: String = manifest["title"].as_str().unwrap_or("Untitled").chars().filter(|c| !c.is_control()).take(120).collect();
        let title = if title.trim().is_empty() { "Untitled".to_string() } else { title.trim().to_string() };
        let midi_name = plain(manifest["midi"].as_str().unwrap_or("piano.mid")).ok_or("This song package names a bad MIDI file")?;
        let midi = member(&mut zip, midi_name, MAX_MEMBER)?;
        let backing = match manifest["backing"].as_str() {
            Some(name) => {
                let name = plain(name).ok_or("This song package names a bad backing track")?;
                let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
                if !crate::backing::EXTENSIONS.contains(&ext.as_str()) {
                    return Err("This song package's backing track is not MP3, WAV or M4A".into());
                }
                Some((ext, member(&mut zip, name, MAX_MEMBER)?))
            }
            None => None,
        };
        let cover = match manifest["cover"].as_str() {
            Some(name) => {
                let name = plain(name).ok_or("This song package names a bad cover picture")?;
                let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
                if !COVER_EXTENSIONS.contains(&ext.as_str()) {
                    return Err("This song package's cover is not PNG or JPEG".into());
                }
                Some((ext, member(&mut zip, name, MAX_MEMBER)?))
            }
            None => None,
        };
        let world = match manifest["world"].as_str() {
            Some(name) => Some(member(&mut zip, plain(name).ok_or("This song package names a bad world")?, crate::story::MAX_WORLD)?),
            None => None,
        };
        let backing_offset = manifest["backing_offset"].as_f64().filter(|o| o.is_finite()).unwrap_or(0.0);
        Ok(Package { title, midi, backing, backing_offset, cover, world })
    }

    pub fn write(&self) -> Result<Vec<u8>, String> {
        use zip::write::SimpleFileOptions;
        let err = |e: zip::result::ZipError| format!("Could not write the song package ({e})");
        let ioerr = |e: std::io::Error| format!("Could not write the song package ({e})");
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let deflate = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let mut manifest = serde_json::json!({ "format": FORMAT, "version": VERSION, "title": self.title, "midi": "piano.mid" });
        if let Some((ext, _)) = &self.backing {
            manifest["backing"] = format!("backing.{ext}").into();
            manifest["backing_offset"] = self.backing_offset.into();
        }
        if let Some((ext, _)) = &self.cover {
            manifest["cover"] = format!("cover.{ext}").into();
        }
        if self.world.is_some() {
            manifest["world"] = "world.zip".into();
        }
        zip.start_file("song.json", deflate).map_err(err)?;
        zip.write_all(serde_json::to_string_pretty(&manifest).unwrap_or_default().as_bytes()).map_err(ioerr)?;
        zip.start_file("piano.mid", deflate).map_err(err)?;
        zip.write_all(&self.midi).map_err(ioerr)?;
        if let Some((ext, bytes)) = &self.backing {
            // Compressed audio gains nothing from deflate; WAV does.
            zip.start_file(format!("backing.{ext}"), if ext == "wav" { deflate } else { stored }).map_err(err)?;
            zip.write_all(bytes).map_err(ioerr)?;
        }
        if let Some((ext, bytes)) = &self.cover {
            zip.start_file(format!("cover.{ext}"), stored).map_err(err)?;
            zip.write_all(bytes).map_err(ioerr)?;
        }
        if let Some(bytes) = &self.world {
            zip.start_file("world.zip", stored).map_err(err)?;
            zip.write_all(bytes).map_err(ioerr)?;
        }
        Ok(zip.finish().map_err(err)?.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_with_and_without_backing() {
        let p = Package { title: "Danza".into(), midi: vec![1, 2, 3], backing: Some(("mp3".into(), vec![9; 1000])), backing_offset: 0.77, cover: Some(("png".into(), vec![7; 50])), world: Some(vec![5; 40]) };
        let q = Package::read(&p.write().unwrap()).unwrap();
        assert_eq!(q.world.as_ref().unwrap(), &vec![5; 40]);
        assert_eq!(q.cover.as_ref().unwrap(), &("png".to_string(), vec![7; 50]));
        assert_eq!((q.title.as_str(), q.midi.as_slice(), q.backing_offset), ("Danza", &[1u8, 2, 3][..], 0.77));
        assert_eq!(q.backing.unwrap(), ("mp3".to_string(), vec![9; 1000]));
        let p = Package { title: "Solo".into(), midi: vec![4], backing: None, backing_offset: 0.0, cover: None, world: None };
        let q = Package::read(&p.write().unwrap()).unwrap();
        assert!(q.backing.is_none() && q.cover.is_none() && q.world.is_none());
    }

    #[test]
    fn rejects_junk_and_paths_out_of_the_archive() {
        assert!(Package::read(b"not a zip").is_err());
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("song.json", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"{"format":"offbeat-song","version":1,"title":"x","midi":"../evil.mid"}"#).unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        assert!(Package::read(&bytes).is_err());
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("song.json", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"{"format":"something-else"}"#).unwrap();
        assert!(Package::read(&zip.finish().unwrap().into_inner()).is_err());
    }

    #[test]
    fn package_extension_is_recognised() {
        assert!(is_package(std::path::Path::new("C:/songs/Danza.OB")));
        assert!(!is_package(std::path::Path::new("song.mid")));
    }
}
