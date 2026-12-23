#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arrange;
mod audio;
mod backing;
mod exercises;
mod fingering;
mod fx;
mod game;
mod gfx;
mod import;
mod mcp;
mod package;
mod midi_in;
mod musicxml;
mod screens;
mod song;
mod store;
mod story;
mod theme;
mod transcribe;
mod worlds;
mod decor;
mod ui;

use audio::{Audio, Cmd};
use game::{Hands, Mode};
use gfx::text::Font;
use gfx::{Canvas, FrameParams, Gfx, Layer, Rect, TextStyle};
use midi_in::{MidiEvent, MidiIn};
use screens::home::Home;
use screens::import::Import;
use screens::library::Library;
use screens::options::Options;
use screens::play::Play;
use std::sync::Arc;
use std::time::Instant;
use store::Store;
use ui::{Input, Ui};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

pub const APP_NAME: &str = "Offbeat";

#[derive(Clone, Copy, Debug)]
pub struct StartOpts {
    pub song: usize,
    pub mode: Mode,
    pub hands: Hands,
    pub speed: f32,
    /// First and last bar (inclusive) to loop.
    pub loop_bars: Option<(usize, usize)>,
}

pub enum Nav {
    None,
    Home,
    Library,
    Options,
    YouTube,
    /// Read this sheet music (a PDF or picture) on the Import screen.
    Sheet(std::path::PathBuf),
    Quit,
    Start(StartOpts),
}

/// Everything a screen needs for one frame.
pub struct Ctx {
    pub cv: Canvas,
    pub inp: Input,
    pub ui: Ui,
    pub store: Store,
    pub audio: Audio,
    pub midi: MidiIn,
    pub time: f32,
    pub dt: f32,
    pub fp: FrameParams,
    /// Piano keys the player is holding.
    pub held: [bool; 128],
    /// This frame's key events with their age in seconds.
    pub events: Vec<(MidiEvent, f64)>,
    /// A text field has focus: letter keys type instead of playing notes.
    pub typing: bool,
    toast: Option<(String, f32)>,
    /// Seconds until the inbox folder is looked at again.
    inbox_in: f32,
}

/// Where soundbank (`.sf2`) files are kept.
pub fn banks_dir() -> std::path::PathBuf {
    store::data_dir(APP_NAME).join("soundbanks")
}

impl Ctx {
    /// Applies the saved piano sound and room echo to the audio engine.
    pub fn apply_sound(&self) {
        self.audio.send(Cmd::Reverb(self.store.settings.reverb));
        self.audio.set_voice(&self.store.settings.voice, &banks_dir());
    }

    /// Every piano sound on offer: the built-in voices, then any soundbanks.
    pub fn sounds(&self) -> Vec<String> {
        let mut v: Vec<String> = audio::VOICES.iter().map(|s| s.to_string()).collect();
        v.extend(audio::banks(&banks_dir()));
        v
    }

    /// The piano sound a song plays with: its own choice when it has one that still exists,
    /// otherwise the one in Options.
    pub fn song_sound(&self, song: usize) -> String {
        let own = self.store.songs.get(song).map(|e| e.voice.clone()).unwrap_or_default();
        if !own.is_empty() && self.sounds().contains(&own) {
            own
        } else {
            self.store.settings.voice.clone()
        }
    }

    /// Steps one song's piano sound and plays it from now on.
    pub fn step_song_sound(&mut self, song: usize, by: i32) {
        let all = self.sounds();
        let cur = self.song_sound(song);
        let at = all.iter().position(|n| *n == cur).unwrap_or(0) as i32;
        let next = all[(at + by).rem_euclid(all.len() as i32) as usize].clone();
        if let Some(e) = self.store.songs.get_mut(song) {
            e.voice = if next == self.store.settings.voice { String::new() } else { next.clone() };
            self.store.save();
        }
        self.audio.set_voice(&next, &banks_dir());
    }

    /// Steps the piano sound forward or back through `sounds()` and saves the choice.
    pub fn step_sound(&mut self, by: i32) {
        let all = self.sounds();
        let at = all.iter().position(|n| *n == self.store.settings.voice).unwrap_or(0) as i32;
        self.store.settings.voice = all[(at + by).rem_euclid(all.len() as i32) as usize].clone();
        self.store.save();
        self.apply_sound();
    }

    pub fn toast(&mut self, msg: String) {
        self.toast = Some((msg, 0.0));
    }
}

/// Shortens `s` with an ellipsis until it fits `max_w`.
pub fn fit(cv: &mut Canvas, s: &str, size: f32, font: Font, max_w: f32) -> String {
    if cv.text_width(s, size, font) <= max_w {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>().trim_end().to_string() + "…";
        if cv.text_width(&t, size, font) <= max_w {
            return t;
        }
    }
    String::new()
}

enum Screen {
    Home(Home),
    Import(Import),
    Library(Library),
    Options(Options),
    Play(Box<Play>),
}

struct Running {
    window: Arc<Window>,
    gfx: Gfx,
    ctx: Ctx,
    screen: Screen,
    ctrl: bool,
    quit: bool,
    last: Instant,
    fade: f32,
    octave: i32,
    /// Wheel movement not yet amounting to a whole notch.
    wheel: f32,
}

/// Computer-keyboard piano: the home row is white keys from C, the row above is black keys.
fn key_to_semitone(k: KeyCode) -> Option<i32> {
    Some(match k {
        KeyCode::KeyA => 0,
        KeyCode::KeyW => 1,
        KeyCode::KeyS => 2,
        KeyCode::KeyE => 3,
        KeyCode::KeyD => 4,
        KeyCode::KeyF => 5,
        KeyCode::KeyT => 6,
        KeyCode::KeyG => 7,
        KeyCode::KeyY => 8,
        KeyCode::KeyH => 9,
        KeyCode::KeyU => 10,
        KeyCode::KeyJ => 11,
        KeyCode::KeyK => 12,
        KeyCode::KeyO => 13,
        KeyCode::KeyL => 14,
        KeyCode::KeyP => 15,
        KeyCode::Semicolon => 16,
        KeyCode::Quote => 17,
        _ => return None,
    })
}

impl Running {
    fn start(&mut self, opts: StartOpts) {
        match self.ctx.store.load_song(opts.song) {
            Ok(song) => {
                self.screen = Screen::Play(Box::new(Play::new(&mut self.ctx, song, opts)));
                self.fade = 1.0;
            }
            Err(e) => self.ctx.toast(e),
        }
    }

    fn frame(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(0.05);
        self.last = now;
        let ctx = &mut self.ctx;
        ctx.dt = dt;
        ctx.time += dt;

        // Songs handed over by the MCP link, and soundbanks that would not load.
        ctx.inbox_in -= dt;
        if ctx.inbox_in <= 0.0 {
            ctx.inbox_in = 1.5;
            let added = ctx.store.take_inbox();
            if let Some(i) = added.last().copied() {
                let title = ctx.store.songs[i].title.clone();
                ctx.toast(if added.len() == 1 { format!("New song: \"{title}\"") } else { format!("{} new songs added", added.len()) });
                if let Screen::Library(l) = &mut self.screen {
                    l.select(i);
                }
            }
            let failed = ctx.audio.failed.lock().unwrap().take();
            if let Some(why) = failed {
                ctx.store.settings.voice = audio::VOICES[0].to_string();
                ctx.toast(why);
            }
        }

        // Piano input.
        let preferred = ctx.store.settings.midi_device.clone();
        ctx.midi.tick(preferred.as_deref());
        for (ev, at) in ctx.midi.poll() {
            ctx.events.push((ev, at.elapsed().as_secs_f64()));
        }
        let echo = ctx.store.settings.echo;
        for (ev, _) in ctx.events.iter() {
            match *ev {
                MidiEvent::On(p, v) => {
                    ctx.held[(p & 127) as usize] = true;
                    if echo {
                        ctx.audio.send(Cmd::On(p, v));
                    }
                }
                MidiEvent::Off(p) => {
                    ctx.held[(p & 127) as usize] = false;
                    ctx.audio.send(Cmd::Off(p));
                }
                MidiEvent::Pedal(d) => ctx.audio.send(Cmd::Pedal(d)),
            }
        }

        let scale = self.window.scale_factor() as f32;
        let size = self.window.inner_size();
        ctx.cv.scale = scale;
        ctx.cv.w = size.width as f32 / scale;
        ctx.cv.h = size.height as f32 / scale;
        ctx.cv.layer = Layer::Ui;
        ctx.cv.shake = (0.0, 0.0);
        ctx.cv.text.poll();
        ctx.ui.begin(dt);
        ctx.fp = FrameParams { time: ctx.time, energy: 0.1, pulse: 0.0, bloom: 0.9 * ctx.store.settings.bloom, horizon: 0.0, progress: 0.97, ..Default::default() };
        ctx.cv.ornate = ctx.store.settings.note_style == 1;
        theme::set(ctx.store.settings.theme);

        ctx.typing = false;
        let nav = match &mut self.screen {
            Screen::Home(s) => s.frame(ctx),
            Screen::Import(i) => i.frame(ctx),
            Screen::Library(l) => l.frame(ctx),
            Screen::Options(o) => o.frame(ctx),
            Screen::Play(p) => p.frame(ctx),
        };

        // Toast.
        if let Some((msg, age)) = ctx.toast.as_mut() {
            *age += dt;
            let a = (*age * 6.0).min(1.0) * (1.0 - ((*age - 3.2) / 0.5).clamp(0.0, 1.0));
            let msg = msg.clone();
            let tw = ctx.cv.text_width(&msg, 14.0, Font::Bold).min(ctx.cv.w - 120.0);
            let r = Rect::new(ctx.cv.w * 0.5 - tw * 0.5 - 24.0, ctx.cv.h - 84.0 + (1.0 - a) * 16.0, tw + 48.0, 44.0);
            ctx.cv.glass_a(r, 22.0, [0.14, 0.10, 0.30, 0.6], 1.1, a);
            let shown = fit(&mut ctx.cv, &msg, 14.0, Font::Bold, tw);
            ctx.cv.text(&shown, r.cx(), r.cy(), TextStyle::new(14.0, Font::Bold, gfx::alpha(ui::TEXT, a)).center());
            if ctx.toast.as_ref().map_or(false, |t| t.1 > 3.7) {
                ctx.toast = None;
            }
        }
        if self.fade > 0.01 {
            ctx.cv.rect(Rect::new(0.0, 0.0, ctx.cv.w, ctx.cv.h), 0.0, [0.02, 0.01, 0.06, self.fade]);
            self.fade *= (-dt * 7.0).exp();
        }

        let fp = ctx.fp;
        self.gfx.render(&mut ctx.cv, fp);
        ctx.inp.end_frame();
        ctx.events.clear();

        if !matches!(nav, Nav::None | Nav::Quit) {
            self.ctx.audio.send(Cmd::Backing(None));
            // A song may have played with its own piano sound; go back to the usual one.
            self.ctx.apply_sound();
        }
        if !matches!(nav, Nav::None | Nav::Start(_) | Nav::Quit) {
            self.ctx.audio.send(Cmd::AllOff);
            self.fade = 1.0;
        }
        match nav {
            Nav::None => {}
            Nav::Home => self.screen = Screen::Home(Home::new()),
            Nav::Library => self.screen = Screen::Library(Library::new(None)),
            Nav::Options => self.screen = Screen::Options(Options::new()),
            Nav::YouTube => self.screen = Screen::Import(Import::new()),
            Nav::Sheet(path) => self.screen = Screen::Import(Import::with_sheet(path)),
            Nav::Quit => self.quit = true,
            Nav::Start(opts) => self.start(opts),
        }
    }

    fn event(&mut self, el: &ActiveEventLoop, event: WindowEvent) {
        let scale = self.window.scale_factor() as f32;
        if self.quit {
            self.ctx.store.save();
            el.exit();
            return;
        }
        let ctx = &mut self.ctx;
        match event {
            WindowEvent::ModifiersChanged(m) => self.ctrl = m.state().control_key(),
            WindowEvent::CloseRequested => {
                ctx.store.save();
                el.exit();
            }
            WindowEvent::Resized(s) => self.gfx.resize(s.width, s.height),
            WindowEvent::CursorMoved { position, .. } => ctx.inp.mouse = (position.x as f32 / scale, position.y as f32 / scale),
            WindowEvent::CursorLeft { .. } => ctx.inp.mouse = (-1e5, -1e5),
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                ctx.inp.down = state == ElementState::Pressed;
                if ctx.inp.down {
                    ctx.inp.pressed = true;
                } else {
                    ctx.inp.released = true;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // One wheel notch is one step. Smooth wheels and touchpads send many small
                // moves, which add up here until they amount to a whole notch.
                self.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / scale / 80.0,
                };
                let steps = self.wheel.trunc();
                self.wheel -= steps;
                ctx.inp.scroll += steps;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else { return };
                let pressed = event.state == ElementState::Pressed;
                if ctx.typing {
                    if pressed {
                        if code == KeyCode::Backspace {
                            ctx.inp.backspace = true;
                        } else if self.ctrl && code == KeyCode::KeyV {
                            if let Ok(t) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                                ctx.inp.text.extend(t.chars().filter(|c| !c.is_control()).take(400));
                            }
                        } else if matches!(code, KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter) {
                            ctx.inp.keys.push(code);
                        } else if !self.ctrl {
                            if let Some(t) = &event.text {
                                ctx.inp.text.extend(t.chars().filter(|c| !c.is_control()));
                            }
                        }
                    }
                    return;
                }
                if event.repeat {
                    return;
                }
                if pressed {
                    ctx.inp.keys.push(code);
                    match code {
                        KeyCode::KeyZ => self.octave = (self.octave - 1).max(-3),
                        KeyCode::KeyX => self.octave = (self.octave + 1).min(3),
                        _ => {}
                    }
                }
                if let Some(semi) = key_to_semitone(code) {
                    let pitch = (60 + self.octave * 12 + semi).clamp(21, 108) as u8;
                    ctx.events.push((if pressed { MidiEvent::On(pitch, 96) } else { MidiEvent::Off(pitch) }, 0.0));
                }
            }
            // Sheet music dropped on the window goes to the reader, unless something is mid-import.
            WindowEvent::DroppedFile(path) if import::is_sheet(&path) => match &self.screen {
                Screen::Import(i) if i.busy() => ctx.toast("Import is still running".to_string()),
                _ => {
                    ctx.audio.send(Cmd::AllOff);
                    self.screen = Screen::Import(Import::with_sheet(path));
                    self.fade = 1.0;
                }
            },
            WindowEvent::DroppedFile(path) => match ctx.store.add_song(&path) {
                Ok(i) => {
                    ctx.toast(ctx.store.added_message(i));
                    if let Screen::Library(l) = &mut self.screen {
                        l.select(i);
                    }
                }
                Err(e) => ctx.toast(e),
            },
            WindowEvent::RedrawRequested => {
                self.frame();
                self.window.request_redraw();
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct App {
    running: Option<Running>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        // Developer aid: `--background` opens without taking keyboard focus.
        let quiet = std::env::args().any(|a| a == "--background");
        let attrs = Window::default_attributes().with_active(!quiet).with_title(APP_NAME).with_window_icon(winit::window::Icon::from_rgba(include_bytes!("../assets/icon64.rgba").to_vec(), 64, 64).ok()).with_inner_size(LogicalSize::new(1440.0, 860.0)).with_min_inner_size(LogicalSize::new(1280.0, 700.0));
        let window = Arc::new(el.create_window(attrs).expect("could not create the window"));
        let gfx = match Gfx::new(window.clone()) {
            Ok(g) => g,
            Err(e) => {
                rfd::MessageDialog::new().set_title(APP_NAME).set_description(format!("{APP_NAME} could not start its graphics.\n\n{e}")).show();
                el.exit();
                return;
            }
        };
        let store = Store::load(APP_NAME);
        let audio = Audio::new();
        audio.send(Cmd::Volume(store.settings.volume));
        let ctx = Ctx {
            cv: Canvas::new(),
            inp: Input::default(),
            ui: Ui::default(),
            store,
            audio,
            midi: MidiIn::new(),
            time: 0.0,
            dt: 0.0,
            fp: FrameParams::default(),
            held: [false; 128],
            events: Vec::new(),
            typing: false,
            toast: None,
            inbox_in: 0.0,
        };
        ctx.apply_sound();
        let mut running = Running { window: window.clone(), gfx, ctx, screen: Screen::Home(Home::new()), ctrl: false, quit: false, last: Instant::now(), fade: 1.0, octave: 0, wheel: 0.0 };
        // Developer aid: `offbeat --demo [play|practice|watch]` opens straight into the warm-up.
        let args: Vec<String> = std::env::args().collect();
        if let Some(i) = args.iter().position(|a| a == "--demo") {
            let mode = match args.get(i + 1).map(String::as_str) {
                Some("play") => Mode::Play,
                Some("practice") => Mode::Practice,
                _ => Mode::Watch,
            };
            let song = args.iter().position(|a| a == "--song").and_then(|i| args.get(i + 1)).and_then(|n| n.parse().ok()).unwrap_or(0);
            running.start(StartOpts { song, mode, hands: Hands::Both, speed: 1.0, loop_bars: None });
            // Developer aid: `--at <seconds>` jumps into the song.
            let at = args.iter().position(|a| a == "--at").and_then(|i| args.get(i + 1)).and_then(|n| n.parse().ok());
            if let (Some(t), Screen::Play(p)) = (at, &mut running.screen) {
                p.jump(t);
            }
            // Developer aid: `--menu` opens the song with its menu showing.
            if let (true, Screen::Play(p)) = (args.iter().any(|a| a == "--menu"), &mut running.screen) {
                p.session.paused = true;
            }
        }
        // Opening a song file with Offbeat (double-clicking a `.ob`, say) adds it and shows it.
        if let Some(path) = args.get(1).map(std::path::PathBuf::from).filter(|p| p.is_file()) {
            match running.ctx.store.add_song(&path) {
                Ok(i) => {
                    running.ctx.toast(running.ctx.store.added_message(i));
                    let mut l = Library::new(None);
                    l.select(i);
                    running.screen = Screen::Library(l);
                }
                Err(e) => running.ctx.toast(e),
            }
        }
        // Developer aid: `--screen songs|options [tab]` opens on that screen.
        if let Some(i) = args.iter().position(|a| a == "--screen") {
            match args.get(i + 1).map(String::as_str) {
                Some("import") => {
                    running.screen = Screen::Import(match args.get(i + 2) {
                        Some(url) if url.starts_with("http") => Import::with_url(url),
                        _ => Import::new(),
                    })
                }
                Some("songs") => running.screen = Screen::Library(Library::new(args.get(i + 2).and_then(|n| n.parse().ok()))),
                Some("options") => {
                    let mut o = Options::new();
                    o.tab = args.get(i + 2).and_then(|t| t.parse().ok()).unwrap_or(0);
                    running.screen = Screen::Options(o);
                }
                _ => {}
            }
        }
        window.request_redraw();
        self.running = Some(running);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let Some(r) = self.running.as_mut() {
            r.event(el, event);
        }
    }
}

/// Developer aid: `offbeat --import <youtube link or audio file> <log file>` imports without
/// opening a window, adds the song to the library and writes what happened to the log.
fn headless_import(target: &str, log: &str, exact: bool) {
    let source = if target.starts_with("http") {
        import::Source::YouTube(target.to_string())
    } else if import::is_sheet(std::path::Path::new(target)) {
        import::Source::Sheet(target.into())
    } else {
        import::Source::File(target.into())
    };
    let job = import::Job::start(APP_NAME, source, exact);
    let started = Instant::now();
    let mut lines = Vec::new();
    let mut stage = String::new();
    let result = loop {
        let st = job.status();
        if st.stage != stage {
            stage = st.stage.clone();
            lines.push(format!("{:6.1}s  {stage}", started.elapsed().as_secs_f32()));
        }
        if let Some(done) = st.done {
            break done;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    let mut store = Store::load(APP_NAME);
    match result.and_then(|path| store.add_song(&path)) {
        Ok(i) => {
            let e = &store.songs[i];
            lines.push(format!("{:6.1}s  ADDED \"{}\"  {} notes  {:.0} seconds", started.elapsed().as_secs_f32(), e.title, e.note_count, e.duration));
        }
        Err(e) => lines.push(format!("{:6.1}s  FAILED {e}", started.elapsed().as_secs_f32())),
    }
    let _ = std::fs::write(log, lines.join("\n"));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Developer aid: arrange an audio file to a MIDI file without touching the library.
    if let Some(i) = args.iter().position(|a| a == "--arrange") {
        if let (Some(audio), Some(out)) = (args.get(i + 1), args.get(i + 2)) {
            let report = import::decode(std::path::Path::new(audio))
                .and_then(|(mono, sr)| transcribe::listen(&mono, sr, &|_| {}))
                .and_then(|heard| arrange::arrange(&heard).map(|arr| (heard.notes.len(), arr)))
                .map(|(heard, arr)| {
                    let _ = std::fs::write(out, arrange::to_midi(&arr));
                    let chords: Vec<String> = arr.chords.iter().map(|c| c.name()).collect();
                    format!("heard {heard} notes\nbpm {:.2}\nnotes {} (right {})\nchords {}", arr.bpm, arr.notes.len(), arr.notes.iter().filter(|n| n.right).count(), chords.join(" "))
                })
                .unwrap_or_else(|e| format!("FAILED {e}"));
            let _ = std::fs::write(format!("{out}.txt"), report);
        }
        return;
    }
    // Developer aid: `--sheet <pdf> <out.mid>` reads sheet music to a MIDI file and lists the
    // notes in `<out>.txt`, without touching the library.
    if let Some(i) = args.iter().position(|a| a == "--sheet") {
        if let (Some(pdf), Some(out)) = (args.get(i + 1), args.get(i + 2)) {
            let job = import::Job::start(APP_NAME, import::Source::Sheet(pdf.into()), true);
            let started = Instant::now();
            let (mut lines, mut stage) = (Vec::new(), String::new());
            let done = loop {
                let st = job.status();
                if st.stage != stage {
                    stage = st.stage.clone();
                    lines.push(format!("# {:6.1}s  {stage}", started.elapsed().as_secs_f32()));
                }
                if let Some(d) = st.done {
                    break d;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            };
            match done.and_then(|p| std::fs::read(p).map_err(|e| e.to_string())).and_then(|b| song::Song::from_midi_bytes("sheet", &b).map(|s| (b, s))) {
                Ok((bytes, s)) => {
                    let _ = std::fs::write(out, bytes);
                    lines.push(format!("# {:6.1}s  OK {} notes, {} bars, {:.1} s", started.elapsed().as_secs_f32(), s.notes.len(), s.bars.len(), s.duration));
                    lines.extend(s.notes.iter().map(|n| format!("{:.3} {:.3} {} {}", n.start, n.dur, n.pitch, if n.hand == song::Hand::Right { "R" } else { "L" })));
                }
                Err(e) => lines.push(format!("# FAILED {e}")),
            }
            let _ = std::fs::write(format!("{out}.txt"), lines.join("\n"));
        }
        return;
    }
    // `offbeat --pack-world <folder> <song.ob> <out.ob>` puts a folder of world files (see
    // docs/worlds.md) into a song package. If something is wrong with them, nothing is written
    // but the reason, in `<out.ob>.txt`.
    if let Some(i) = args.iter().position(|a| a == "--pack-world") {
        let (Some(folder), Some(from), Some(out)) = (args.get(i + 1), args.get(i + 2), args.get(i + 3)) else { std::process::exit(2) };
        let done = story::World::pack_folder(std::path::Path::new(folder)).and_then(|world| {
            let mut pkg = package::Package::read(&std::fs::read(from).map_err(|e| format!("Could not open {from} ({e})"))?)?;
            pkg.world = Some(world);
            std::fs::write(out, pkg.write()?).map_err(|e| format!("Could not write {out} ({e})"))
        });
        let log = format!("{out}.txt");
        if let Err(e) = done {
            let _ = std::fs::write(log, e);
            std::process::exit(1);
        }
        let _ = std::fs::remove_file(log);
        return;
    }
    // `offbeat --mcp`: serve the Model Context Protocol on stdin/stdout instead of opening a window.
    if args.iter().any(|a| a == "--mcp") {
        mcp::serve(APP_NAME);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--import") {
        if let (Some(target), Some(log)) = (args.get(i + 1), args.get(i + 2)) {
            headless_import(target, log, args.iter().any(|a| a == "--exact"));
        }
        return;
    }
    let el = EventLoop::new().expect("could not start the event loop");
    let mut app = App::default();
    let _ = el.run_app(&mut app);
}
