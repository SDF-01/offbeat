//! Import: paste a YouTube link (or pick an audio file) and get a playable song.

use super::{menubar, BAR_H};
use crate::gfx::text::Font;
use crate::gfx::{alpha, hex, Rect, TextStyle, WHITE};
use crate::import::{audiveris_path, clean_youtube_url, ytdlp_path, Job, Source, AUDIVERIS_MB};
use crate::ui::{self, Style, DIM, TEXT};
use crate::{fit, Ctx, Nav, APP_NAME};
use winit::keyboard::KeyCode;

pub struct Import {
    url: String,
    focus: bool,
    job: Option<Job>,
    error: Option<String>,
    /// 0 piano arrangement, 1 exact notes.
    style: usize,
}

impl Import {
    pub fn new() -> Self {
        Self { url: String::new(), focus: true, job: None, error: None, style: 0 }
    }

    /// Developer aid: open with a link filled in and the import already running.
    pub fn with_url(url: &str) -> Self {
        Self { url: url.to_string(), focus: false, job: Some(Job::start(APP_NAME, Source::YouTube(url.to_string()), false)), error: None, style: 0 }
    }

    /// Open with this sheet music already being read.
    pub fn with_sheet(path: std::path::PathBuf) -> Self {
        Self { url: String::new(), focus: false, job: Some(Job::start(APP_NAME, Source::Sheet(path), true)), error: None, style: 0 }
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn frame(&mut self, ctx: &mut Ctx) -> Nav {
        let (w, h) = (ctx.cv.w, ctx.cv.h);
        ctx.fp.energy = 0.2;
        let mut nav = menubar(ctx, 2);
        let busy = self.job.is_some();
        ctx.cv.text("IMPORT", 44.0, BAR_H + 46.0, ui::display(40.0, WHITE, crate::theme::a()));
        ctx.cv.text("Turn a recording or printed sheet music into falling notes you can learn.", 46.0, BAR_H + 80.0, ui::label(14.0));

        let p = Rect::new(44.0, BAR_H + 108.0, (w - 88.0).min(980.0), 372.0);
        ctx.ui.panel(&mut ctx.cv, p, 28.0);
        let (x, iw) = (p.x + 34.0, p.w - 68.0);
        ctx.cv.text("YOUTUBE LINK", x, p.y + 38.0, TextStyle::new(12.0, Font::Bold, crate::theme::b()));

        // ---- Link field ----
        let field = Rect::new(x, p.y + 56.0, iw - 112.0, 48.0);
        if ctx.inp.pressed {
            self.focus = field.contains(ctx.inp.mouse) && !busy;
        }
        if self.focus && !busy {
            ctx.typing = true;
            if !ctx.inp.text.is_empty() {
                self.url.push_str(&ctx.inp.text);
                self.url.truncate(self.url.char_indices().nth(400).map_or(self.url.len(), |(i, _)| i));
                self.error = None;
            }
            if ctx.inp.backspace {
                self.url.pop();
            }
        }
        ctx.cv.glass(field, 14.0, [0.0, 0.01, 0.06, 0.6], if self.focus { 1.3 } else { 0.7 });
        if self.focus {
            ctx.cv.stroke(field, 14.0, 1.5, alpha(crate::theme::a(), 0.8));
        }
        if self.url.is_empty() {
            ctx.cv.text("https://www.youtube.com/watch?v=…   (Ctrl+V to paste)", field.x + 18.0, field.cy(), TextStyle::new(15.0, Font::Regular, alpha(DIM, 0.6)));
        }
        // Show the end of a long link so typing stays visible.
        let mut shown: String = self.url.clone();
        while ctx.cv.text_width(&shown, 15.0, Font::Bold) > field.w - 40.0 && !shown.is_empty() {
            shown.remove(0);
        }
        let tw = ctx.cv.text(&shown, field.x + 18.0, field.cy(), TextStyle::new(15.0, Font::Bold, TEXT));
        if self.focus && !busy && (ctx.time * 2.0).fract() < 0.55 {
            ctx.cv.rect(Rect::new(field.x + 20.0 + tw, field.cy() - 10.0, 2.0, 20.0), 1.0, WHITE);
        }
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "ipaste", Rect::new(field.x + field.w + 12.0, field.y, 100.0, 48.0), "Paste", Style::Glass) && !busy {
            if let Ok(t) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                self.url = t.chars().filter(|c| !c.is_control()).take(400).collect::<String>().trim().to_string();
                self.error = None;
            }
        }

        let have_tool = ytdlp_path(APP_NAME).exists();
        let mut y = field.y + 72.0;
        if !have_tool {
            ctx.cv.text("First time only: this downloads yt-dlp, a free open-source tool (about 18 MB), from github.com/yt-dlp.", x, y, ui::label(12.5));
            y += 20.0;
        }
        ctx.cv.text("TURN IT INTO", x, y + 4.0, ui::label(11.0));
        let mut style = self.style;
        ctx.ui.segmented(&mut ctx.cv, &ctx.inp, "istyle", Rect::new(x, y + 16.0, 420.0, 40.0), &["Piano arrangement", "Exact notes"], &mut style);
        if !busy {
            self.style = style;
        }
        let about = if self.style == 0 {
            "Any song, band or vocals: finds the beat, chords and tune, then writes the tune over a flowing left hand."
        } else {
            "For solo piano recordings: every note as it was played, split between the hands at middle C."
        };
        ctx.cv.text(about, x, y + 76.0, ui::label(12.5));

        // ---- Actions / progress ----
        let ay = p.y + p.h - 150.0;
        if let Some(job) = &self.job {
            let st = job.status();
            ctx.cv.text(&st.stage, x, ay + 6.0, TextStyle::new(17.0, Font::Bold, TEXT));
            let track = Rect::new(x, ay + 30.0, iw, 12.0);
            ctx.cv.rect(track, 6.0, [0.0, 0.0, 0.08, 0.6]);
            let (fx, fw) = if st.progress >= 0.0 { (track.x, track.w * st.progress.clamp(0.02, 1.0)) } else { (track.x + (track.w - 160.0) * (0.5 + 0.5 * (ctx.time * 2.2).sin()), 160.0) };
            ctx.cv.halo(Rect::new(fx, track.y, fw, track.h), 6.0, 12.0, alpha(crate::theme::a(), 0.4));
            ctx.cv.grad(Rect::new(fx, track.y, fw, track.h), 6.0, crate::theme::b(), crate::theme::a());
            ctx.fp.energy = 0.6;
            if let Some(done) = st.done {
                self.job = None;
                match done.and_then(|path| ctx.store.add_song(&path)) {
                    Ok(i) => {
                        ctx.toast(format!("Added \"{}\"", ctx.store.songs[i].title));
                        nav = Nav::Library;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        } else {
            let label = if have_tool { "Make it playable" } else { "Download yt-dlp and import" };
            let go = ctx.ui.button(&mut ctx.cv, &ctx.inp, "igo", Rect::new(x, ay, 300.0, 52.0), label, Style::Primary) || (self.focus && ctx.inp.key(KeyCode::Enter));
            if go {
                match clean_youtube_url(&self.url) {
                    Ok(url) => {
                        self.error = None;
                        self.job = Some(Job::start(APP_NAME, Source::YouTube(url), self.style == 1));
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            if self.error.is_none() {
                ctx.cv.text("Only import music you have the right to use.", x + 320.0, ay + 26.0, ui::label(12.5));
            }
            if let Some(e) = &self.error {
                let e = fit(&mut ctx.cv, e, 13.5, Font::Bold, iw - 330.0);
                ctx.cv.text(&e, x + 320.0, ay + 26.0, TextStyle::new(13.5, Font::Bold, hex(0xffb84d)));
            }
        }
        ctx.cv.rect(Rect::new(x, p.y + p.h - 78.0, iw, 1.0), 0.0, alpha(WHITE, 0.08));
        ctx.cv.text("Already have the audio?", x, p.y + p.h - 40.0, TextStyle::new(14.0, Font::Bold, TEXT));
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "ifile", Rect::new(x + 200.0, p.y + p.h - 60.0, 220.0, 40.0), "Choose an audio file", Style::Glass) && !busy {
            let picked = rfd::FileDialog::new()
                .set_title("Choose a piano recording or a song")
                .add_filter("Audio and songs", &["m4a", "mp3", "wav", "mp4", "ob", "mid", "midi", "musicxml", "mxl", "xml"])
                .add_filter("Audio", &["m4a", "mp3", "wav", "mp4"])
                .add_filter("Offbeat song packages", &["ob"])
                .pick_file();
            if let Some(path) = picked {
                self.error = None;
                if let Some(n) = install_song(ctx, &path) {
                    nav = n;
                } else {
                    self.job = Some(Job::start(APP_NAME, Source::File(path), self.style == 1));
                }
            }
        }
        // ---- Sheet music ----
        let sp = Rect::new(p.x, p.y + p.h + 14.0, p.w, (h - p.y - p.h - 26.0).clamp(96.0, 124.0));
        ctx.ui.panel(&mut ctx.cv, sp, 28.0);
        ctx.cv.text("SHEET MUSIC", x, sp.y + 30.0, TextStyle::new(12.0, Font::Bold, crate::theme::b()));
        ctx.cv.text("Have the score as a PDF or a picture? Choose it here, or drop it on the window.", x, sp.y + 54.0, TextStyle::new(14.0, Font::Bold, TEXT));
        let have_reader = audiveris_path(APP_NAME).is_some();
        let note = if have_reader { "Clean printed scores read best. Check the result against the page: a misread bar can happen.".to_string() } else { format!("First time: downloads Audiveris, a free open-source score reader ({AUDIVERIS_MB} MB), from GitHub.") };
        let note = fit(&mut ctx.cv, &note, 12.5, Font::Regular, iw - 270.0);
        ctx.cv.text(&note, x, sp.y + 76.0, ui::label(12.5));
        let label = if have_reader { "Choose sheet music" } else { "Get Audiveris and choose" };
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "isheet", Rect::new(sp.x + sp.w - 34.0 - 240.0, sp.cy() - 22.0, 240.0, 44.0), label, Style::Glass) && !busy {
            let picked = rfd::FileDialog::new()
                .set_title("Choose sheet music or a song")
                .add_filter("Sheet music and songs", &["pdf", "png", "jpg", "jpeg", "tif", "tiff", "ob", "mid", "midi", "musicxml", "mxl", "xml"])
                .add_filter("Sheet music", &["pdf", "png", "jpg", "jpeg", "tif", "tiff"])
                .add_filter("Offbeat song packages", &["ob"])
                .pick_file();
            if let Some(path) = picked {
                self.error = None;
                if let Some(n) = install_song(ctx, &path) {
                    nav = n;
                } else {
                    self.job = Some(Job::start(APP_NAME, Source::Sheet(path), true));
                }
            }
        }
        if ctx.inp.key(KeyCode::Escape) && !busy {
            nav = Nav::Home;
        }
        let _ = h;
        if busy && !matches!(nav, Nav::None | Nav::Library) {
            // Leaving would orphan the import; stay until it ends.
            ctx.toast("Import is still running".to_string());
            return Nav::None;
        }
        nav
    }
}

/// A ready-made song (an .ob package, MIDI or MusicXML) picked here needs no reading:
/// it goes straight into the library, which then opens on it.
fn install_song(ctx: &mut Ctx, path: &std::path::Path) -> Option<Nav> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if !["ob", "mid", "midi", "musicxml", "mxl", "xml"].contains(&ext.as_str()) {
        return None;
    }
    match ctx.store.add_song(path) {
        Ok(i) => {
            ctx.toast(format!("Added \"{}\"", ctx.store.songs[i].title));
            crate::screens::library::remember(i);
            Some(Nav::Library)
        }
        Err(e) => {
            ctx.toast(e);
            Some(Nav::None)
        }
    }
}
