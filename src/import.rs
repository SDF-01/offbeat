//! Turning a recording (a file, or a YouTube link via yt-dlp) into a playable song.
//! Runs on a background thread; the screen polls `Job::status`.

use crate::transcribe;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
/// Audiveris, the open-source score reader used for sheet music. A fixed release, so the
/// file that arrives is the one this was built against.
pub const AUDIVERIS_URL: &str = "https://github.com/Audiveris/audiveris/releases/download/5.11.0/Audiveris-5.11.0-windowsConsole-x86_64.msi";
pub const AUDIVERIS_MB: u32 = 81;

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub stage: String,
    /// 0..1 within the stage, or negative when it cannot be measured.
    pub progress: f32,
    /// Set when the job ends: the MIDI file to add, or what went wrong.
    pub done: Option<Result<PathBuf, String>>,
}

pub struct Job {
    status: Arc<Mutex<Status>>,
}

pub enum Source {
    YouTube(String),
    File(PathBuf),
    /// Printed sheet music: a PDF or a picture of the pages.
    Sheet(PathBuf),
}

/// True for files that hold pages of sheet music rather than sound.
pub fn is_sheet(path: &Path) -> bool {
    matches!(path.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref(), Some("pdf" | "png" | "jpg" | "jpeg" | "tif" | "tiff" | "bmp"))
}

fn find_named(dir: &Path, depth: usize, want: &dyn Fn(&Path) -> bool, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth > 0 {
                find_named(&p, depth - 1, want, out);
            }
        } else if want(&p) {
            out.push(p);
        }
    }
}

/// The Audiveris program, if it is here: the game's own copy first, then a normal install.
pub fn audiveris_path(app_name: &str) -> Option<PathBuf> {
    let mut found = Vec::new();
    find_named(&tools_dir(app_name).join("audiveris"), 4, &|p| p.file_name().map_or(false, |n| n.eq_ignore_ascii_case("Audiveris.exe")), &mut found);
    for base in ["ProgramFiles", "LOCALAPPDATA"] {
        if let Some(dir) = std::env::var_os(base) {
            found.push(PathBuf::from(dir).join("Audiveris").join("Audiveris.exe"));
        }
    }
    found.into_iter().find(|p| p.exists())
}

/// Accepts only YouTube watch, share and shorts links; returns the cleaned link.
pub fn clean_youtube_url(input: &str) -> Result<String, String> {
    let url = input.trim();
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).ok_or("Paste a full YouTube link starting with https://")?;
    let host = rest.split(['/', '?']).next().unwrap_or("").to_ascii_lowercase();
    let ok_host = matches!(host.as_str(), "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be");
    if !ok_host || rest.len() <= host.len() + 1 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("That does not look like a YouTube video link".into());
    }
    Ok(format!("https://{rest}"))
}

/// A file name that is safe on Windows and still reads like the title.
pub fn safe_name(title: &str) -> String {
    let cleaned: String = title.chars().map(|c| if c.is_control() || "<>:\"/\\|?*_".contains(c) { ' ' } else { c }).collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = cleaned.chars().take(80).collect();
    if short.trim().is_empty() { "Imported song".into() } else { short.trim().trim_end_matches('.').to_string() }
}

pub fn tools_dir(app_name: &str) -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join(app_name).join("tools")
}

pub fn ytdlp_path(app_name: &str) -> PathBuf {
    tools_dir(app_name).join("yt-dlp.exe")
}

/// Decodes any supported audio file to mono samples and its sample rate.
pub fn decode(path: &Path) -> Result<(Vec<f32>, u32), String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;
    let file = std::fs::File::open(path).map_err(|e| format!("Could not open the audio ({e})"))?;
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, MediaSourceStream::new(Box::new(file), Default::default()), &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|_| "That audio format is not supported (try m4a, mp3 or wav)".to_string())?;
    let mut format = probed.format;
    let track = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or("No audio was found in that file")?;
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).map_err(|_| "That audio format is not supported (try m4a, mp3 or wav)".to_string())?;
    let mut sr = track.codec_params.sample_rate.unwrap_or(44100);
    let mut mono: Vec<f32> = Vec::new();
    // Twenty minutes is plenty for a song and keeps memory in check.
    let limit = 20 * 60 * 48000usize;
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != id {
            continue;
        }
        let Ok(decoded) = decoder.decode(&packet) else { continue };
        let spec = *decoded.spec();
        sr = spec.rate;
        let ch = spec.channels.count().max(1);
        let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        mono.extend(buf.samples().chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32));
        if mono.len() > limit {
            break;
        }
    }
    if mono.is_empty() {
        return Err("No audio could be read from that file".into());
    }
    Ok((mono, sr))
}

fn set(status: &Arc<Mutex<Status>>, stage: &str, progress: f32) {
    let mut s = status.lock().unwrap();
    s.stage = stage.to_string();
    s.progress = progress;
}

fn download_tool(dest: &Path, status: &Arc<Mutex<Status>>) -> Result<(), String> {
    download(YTDLP_URL, dest, "yt-dlp", "Fetching the downloader (yt-dlp)", 1_000_000, status)
}

fn download(url: &str, dest: &Path, what: &str, stage: &str, least: usize, status: &Arc<Mutex<Status>>) -> Result<(), String> {
    set(status, stage, 0.0);
    std::fs::create_dir_all(dest.parent().unwrap_or(Path::new("."))).map_err(|e| format!("Could not make the tools folder ({e})"))?;
    let resp = ureq::get(url).call().map_err(|e| format!("Could not reach GitHub for {what} ({e})"))?;
    let total: f32 = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let mut reader = resp.into_reader();
    let part = dest.with_extension("part");
    let mut file = std::fs::File::create(&part).map_err(|e| format!("Could not save {what} ({e})"))?;
    let mut buf = vec![0u8; 1 << 16];
    let mut got = 0usize;
    loop {
        let n = std::io::Read::read(&mut reader, &mut buf).map_err(|e| format!("The {what} download broke off ({e})"))?;
        if n == 0 {
            break;
        }
        std::io::Write::write_all(&mut file, &buf[..n]).map_err(|e| format!("Could not save {what} ({e})"))?;
        got += n;
        set(status, stage, if total > 0.0 { got as f32 / total } else { -1.0 });
    }
    drop(file);
    if got < least {
        let _ = std::fs::remove_file(&part);
        return Err(format!("The {what} download came back incomplete"));
    }
    std::fs::rename(&part, dest).map_err(|e| format!("Could not save {what} ({e})"))
}

/// Copies the files out of a Windows installer package into `dest`, laid out as they would
/// be installed, without running the installer: no registry, no shortcuts, no admin rights.
fn unpack_msi(msi_path: &Path, dest: &Path, progress: &dyn Fn(f32)) -> Result<usize, String> {
    use std::collections::HashMap;
    let err = |e: std::io::Error| e.to_string();
    let mut pkg = msi::open(msi_path).map_err(err)?;
    let long = |s: &str| s.rsplit('|').next().unwrap_or(s).to_string();
    let text = |row: &msi::Row, col: &str| row[col].as_str().unwrap_or("").to_string();
    // Folder tree: id -> (parent id, folder name).
    let mut dirs: HashMap<String, (String, String)> = HashMap::new();
    for row in pkg.select_rows(msi::Select::table("Directory")).map_err(err)? {
        // "target:source" names differ only for administrative images; the target is wanted.
        let name = long(text(&row, "DefaultDir").split(':').next().unwrap_or(""));
        dirs.insert(text(&row, "Directory"), (text(&row, "Directory_Parent"), name));
    }
    let folder = |id: &str| -> PathBuf {
        let mut parts = Vec::new();
        let mut at = id.to_string();
        for _ in 0..32 {
            let Some((parent, name)) = dirs.get(&at) else { break };
            // System roots (Program Files and the like) are left out, as is ".", which
            // means "the same folder as the parent".
            let root = parent.is_empty() || parent == &at;
            let system = matches!(at.as_str(), "TARGETDIR" | "ProgramFiles64Folder" | "ProgramFilesFolder" | "ProgramMenuFolder" | "DesktopFolder" | "LocalAppDataFolder");
            if !root && !system && name != "." && !name.is_empty() {
                parts.push(name.clone());
            }
            if root {
                break;
            }
            at = parent.clone();
        }
        parts.iter().rev().collect()
    };
    let mut component_dir: HashMap<String, String> = HashMap::new();
    for row in pkg.select_rows(msi::Select::table("Component")).map_err(err)? {
        component_dir.insert(text(&row, "Component"), text(&row, "Directory_"));
    }
    // Key in the cabinet -> where the file goes.
    let mut files: HashMap<String, PathBuf> = HashMap::new();
    for row in pkg.select_rows(msi::Select::table("File")).map_err(err)? {
        let name = long(&text(&row, "FileName"));
        let ok = !name.is_empty() && !name.contains(['/', '\\', ':']) && name != "..";
        if let (true, Some(dir)) = (ok, component_dir.get(&text(&row, "Component_"))) {
            files.insert(text(&row, "File"), folder(dir).join(name));
        }
    }
    let mut cabs = Vec::new();
    for row in pkg.select_rows(msi::Select::table("Media")).map_err(err)? {
        let cab = text(&row, "Cabinet");
        if let Some(inside) = cab.strip_prefix('#') {
            cabs.push(inside.to_string());
        } else if !cab.is_empty() {
            return Err("its files are not inside the package".into());
        }
    }
    let (mut done, total) = (0usize, files.len().max(1));
    for name in cabs {
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut pkg.read_stream(&name).map_err(err)?, &mut bytes).map_err(err)?;
        let mut cab = cab::Cabinet::new(std::io::Cursor::new(bytes)).map_err(err)?;
        let inside: Vec<String> = cab.folder_entries().flat_map(|f| f.file_entries()).map(|f| f.name().to_string()).collect();
        for key in inside {
            let Some(rel) = files.get(&key) else { continue };
            let to = dest.join(rel);
            if !to.starts_with(dest) {
                continue;
            }
            std::fs::create_dir_all(to.parent().unwrap_or(dest)).map_err(err)?;
            let mut out = std::fs::File::create(&to).map_err(err)?;
            std::io::copy(&mut cab.read_file(&key).map_err(err)?, &mut out).map_err(err)?;
            done += 1;
            if done % 20 == 0 {
                progress(done as f32 / total as f32);
            }
        }
    }
    if done == 0 {
        return Err("it held no files".into());
    }
    Ok(done)
}

/// Fetches Audiveris and unpacks it into the game's tools folder. Nothing is installed
/// system-wide: the installer file is only opened up, the way a zip would be.
fn get_audiveris(app_name: &str, status: &Arc<Mutex<Status>>) -> Result<PathBuf, String> {
    let dir = tools_dir(app_name).join("audiveris");
    let msi = tools_dir(app_name).join("audiveris.msi");
    download(AUDIVERIS_URL, &msi, "Audiveris", "Fetching the score reader (Audiveris)", 40_000_000, status)?;
    set(status, "Unpacking the score reader", 0.0);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not make the tools folder ({e})"))?;
    let unpacked = unpack_msi(&msi, &dir, &|p| set(status, "Unpacking the score reader", p));
    let _ = std::fs::remove_file(&msi);
    let ok = match unpacked {
        Ok(n) => format!("{n} files"),
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!("Audiveris could not be unpacked ({e})"));
        }
    };
    audiveris_path(app_name).filter(|p| p.starts_with(&dir)).ok_or_else(|| format!("Audiveris could not be unpacked (its program was not among the {ok})"))
}

/// Reads the pages with Audiveris and returns the score as MIDI bytes.
fn read_sheet(app_name: &str, file: &Path, work: &Path, status: &Arc<Mutex<Status>>) -> Result<Vec<u8>, String> {
    use std::os::windows::process::CommandExt;
    if !file.exists() {
        return Err("That file could not be found".into());
    }
    let tool = match audiveris_path(app_name) {
        Some(t) => t,
        None => get_audiveris(app_name, status)?,
    };
    set(status, "Reading the sheet music (a minute or so per page)", -1.0);
    let out = std::process::Command::new(&tool)
        .args(["-batch", "-export", "-output"])
        .arg(work)
        .arg("--")
        .arg(file)
        .stdin(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| format!("Could not run Audiveris ({e})"))?;
    let mut scores = Vec::new();
    find_named(work, 3, &|p| crate::musicxml::is_score_file(p) && !p.extension().map_or(false, |x| x == "xml"), &mut scores);
    scores.sort();
    if scores.is_empty() {
        let log = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let _ = std::fs::write(tools_dir(app_name).join("last-sheet-log.txt"), &log);
        return Err("No music could be read from those pages. Clean, straight, printed pages work best.".into());
    }
    set(status, "Writing the song", -1.0);
    let mut docs = Vec::new();
    for s in &scores {
        let bytes = std::fs::read(s).map_err(|e| format!("Could not open what Audiveris wrote ({e})"))?;
        docs.push(crate::musicxml::unpack(&bytes)?);
    }
    crate::musicxml::to_midi(&docs)
}

/// Downloads the audio of `url` into `dir`; returns (audio file, video title).
fn fetch_audio(tool: &Path, url: &str, dir: &Path) -> Result<(PathBuf, String), String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new(tool)
        .args(["--no-playlist", "--no-progress", "--no-warnings", "--encoding", "utf-8", "-f", "bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio", "--max-filesize", "200M"])
        .args(["--no-simulate", "--print", "after_move:%(title)s", "--print", "after_move:%(filepath)s", "-o"])
        .arg(dir.join("audio.%(ext)s"))
        .arg("--")
        .arg(url)
        .stdin(std::process::Stdio::null())
        .creation_flags(0x0800_0000) // no console window
        .output()
        .map_err(|e| format!("Could not run yt-dlp ({e})"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if !out.status.success() || lines.len() < 2 {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no details").trim().to_string();
        return Err(format!("YouTube download failed: {}", last.trim_start_matches("ERROR: ")));
    }
    Ok((PathBuf::from(lines[lines.len() - 1]), lines[lines.len() - 2].to_string()))
}

fn run(app_name: &str, source: Source, exact: bool, status: &Arc<Mutex<Status>>) -> Result<PathBuf, String> {
    let work = std::env::temp_dir().join(format!("{}-import-{}", app_name.to_lowercase(), std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("Could not make a working folder ({e})"))?;
    let (audio, title) = match source {
        Source::Sheet(p) => {
            let title = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let bytes = read_sheet(app_name, &p, &work, status)?;
            let midi = work.join(format!("{}.mid", safe_name(&title)));
            std::fs::write(&midi, bytes).map_err(|e| format!("Could not write the song ({e})"))?;
            return Ok(midi);
        }
        Source::File(p) => {
            let title = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            (p, title)
        }
        Source::YouTube(url) => {
            let url = clean_youtube_url(&url)?;
            let tool = ytdlp_path(app_name);
            if !tool.exists() {
                download_tool(&tool, status)?;
            }
            set(status, "Downloading the audio from YouTube", -1.0);
            fetch_audio(&tool, &url, &work)?
        }
    };
    set(status, "Reading the audio", -1.0);
    let (mono, sr) = decode(&audio)?;
    set(status, "Listening for notes", 0.0);
    let progress = |p: f32| set(status, "Listening for notes", p);
    let heard = transcribe::listen(&mono, sr, &progress)?;
    let bytes = if exact {
        set(status, "Writing the song", -1.0);
        transcribe::to_midi(&heard.notes)
    } else {
        set(status, "Arranging it for two hands", -1.0);
        // If no tune can be found, the plain notes are still better than nothing.
        match crate::arrange::arrange(&heard) {
            Ok(arr) => crate::arrange::to_midi(&arr),
            Err(_) => transcribe::to_midi(&heard.notes),
        }
    };
    let midi = work.join(format!("{}.mid", safe_name(&title)));
    std::fs::write(&midi, bytes).map_err(|e| format!("Could not write the song ({e})"))?;
    Ok(midi)
}

/// For the MCP link: fetches and listens to a recording without arranging or saving it.
/// Returns the title and what was heard. Never downloads the yt-dlp tool by itself.
pub fn hear(app_name: &str, source: Source) -> Result<(String, transcribe::Heard), String> {
    let work = std::env::temp_dir().join(format!("{}-listen-{}", app_name.to_lowercase(), std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("Could not make a working folder ({e})"))?;
    let (audio, title) = match source {
        Source::Sheet(_) => return Err("Sheet music is read with the game's Import screen, not by listening".into()),
        Source::File(p) => {
            let title = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            (p, title)
        }
        Source::YouTube(url) => {
            let url = clean_youtube_url(&url)?;
            let tool = ytdlp_path(app_name);
            if !tool.exists() {
                return Err("The YouTube helper (yt-dlp) is not installed yet. Import any link once from the game's Import screen to fetch it.".into());
            }
            fetch_audio(&tool, &url, &work)?
        }
    };
    let (mono, sr) = decode(&audio)?;
    let heard = transcribe::listen(&mono, sr, &|_| {});
    let _ = std::fs::remove_dir_all(&work);
    Ok((safe_name(&title), heard?))
}

impl Job {
    pub fn start(app_name: &'static str, source: Source, exact: bool) -> Job {
        let status = Arc::new(Mutex::new(Status { stage: "Starting".into(), progress: -1.0, done: None }));
        let shared = status.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(app_name, source, exact, &shared))).unwrap_or_else(|_| Err("The import stopped unexpectedly".into()));
            if let Err(e) = &result {
                // Keep the full reason on disk: the screen only has room for one line.
                let _ = std::fs::write(tools_dir(app_name).join("last-import-error.txt"), e);
            }
            shared.lock().unwrap().done = Some(result);
        });
        Job { status }
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_youtube_links_pass() {
        assert_eq!(clean_youtube_url("  https://www.youtube.com/watch?v=abc123 ").unwrap(), "https://www.youtube.com/watch?v=abc123");
        assert!(clean_youtube_url("https://youtu.be/abc123").is_ok());
        assert!(clean_youtube_url("http://m.youtube.com/watch?v=abc").unwrap().starts_with("https://"));
        for bad in ["", "youtube.com/watch?v=abc", "https://example.com/watch?v=abc", "https://youtube.com.evil.io/x", "https://youtu.be/", "--exec calc https://youtu.be/x", "https://youtu.be/a b"] {
            assert!(clean_youtube_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn titles_become_safe_file_names() {
        assert_eq!(safe_name("Clair de Lune: Debussy / \"piano\"?"), "Clair de Lune Debussy piano");
        assert_eq!(safe_name("  ///  "), "Imported song");
        assert!(safe_name(&"x".repeat(300)).chars().count() <= 80);
    }

    #[test]
    fn decodes_a_wav_file_to_mono() {
        let sr = 22050u32;
        let samples: Vec<i16> = (0..sr).map(|i| ((i as f32 * 440.0 * std::f32::consts::TAU / sr as f32).sin() * 12000.0) as i16).collect();
        let mut bytes = Vec::new();
        let data_len = samples.len() as u32 * 4;
        bytes.extend(b"RIFF");
        bytes.extend((36 + data_len).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16u32.to_le_bytes());
        bytes.extend(1u16.to_le_bytes());
        bytes.extend(2u16.to_le_bytes());
        bytes.extend(sr.to_le_bytes());
        bytes.extend((sr * 4).to_le_bytes());
        bytes.extend(4u16.to_le_bytes());
        bytes.extend(16u16.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend(data_len.to_le_bytes());
        for s in &samples {
            bytes.extend(s.to_le_bytes());
            bytes.extend(s.to_le_bytes());
        }
        let path = std::env::temp_dir().join(format!("offbeat-test-{}.wav", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let (mono, rate) = decode(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(rate, sr);
        assert_eq!(mono.len(), sr as usize);
        assert!(mono.iter().fold(0.0f32, |m, s| m.max(s.abs())) > 0.3);
    }
}
