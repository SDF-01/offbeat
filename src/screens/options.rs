//! Options: piano and timing, look, effects, combo. Everything saves as it changes.

use super::{menubar, BAR_H};
use crate::audio::Cmd;
use crate::gfx::text::Font;
use crate::gfx::{alpha, glow, hex, mix, Rect, TextStyle, WHITE};
use crate::midi_in::MidiEvent;
use crate::theme::THEMES;
use crate::ui::{self, Style, DIM, TEXT};
use crate::{fit, Ctx, Nav};
use std::time::Instant;
use winit::keyboard::KeyCode;

const TABS: [&str; 4] = ["PIANO & TIMING", "LOOK", "EFFECTS", "COMBO"];
const BEAT: f64 = 0.6;
const BEATS: usize = 10;
const WARMUP: usize = 2;

/// Tap-along latency measurement: clicks every `BEAT` seconds, the player taps with them.
struct Cal {
    start: Instant,
    /// When each click was actually sent.
    clicks: Vec<f64>,
    /// (beat index, tap minus click) in seconds.
    taps: Vec<(usize, f64)>,
    click_off: Option<f64>,
}

/// Mean of the taps after the warm-up beats, in milliseconds. `None` with fewer than four.
pub fn measured_ms(taps: &[(usize, f64)]) -> Option<f32> {
    let mut v: Vec<f64> = taps.iter().filter(|(b, _)| *b >= WARMUP).map(|(_, o)| *o).collect();
    if v.len() < 4 {
        return None;
    }
    // Drop the single wildest tap so one fumble does not skew the result.
    v.sort_by(|a, b| a.total_cmp(b));
    let mid = v[v.len() / 2];
    let worst = (0..v.len()).max_by(|a, b| (v[*a] - mid).abs().total_cmp(&(v[*b] - mid).abs())).unwrap_or(0);
    v.remove(worst);
    Some((v.iter().sum::<f64>() / v.len() as f64 * 1000.0) as f32)
}

pub struct Options {
    pub tab: usize,
    cal: Option<Cal>,
    result: Option<Result<f32, &'static str>>,
    dirty: bool,
    /// When the sound preview started, so its notes can be let go.
    preview: Option<Instant>,
    /// The piano sound changed and should be previewed once it has loaded.
    preview_due: bool,
}

struct Rows {
    x: f32,
    y: f32,
    w: f32,
}

impl Rows {
    /// Draws the label for the next row and returns the rectangle for its control.
    fn next(&mut self, ctx: &mut Ctx, title: &str, hint: &str) -> Rect {
        let y = self.y;
        ctx.cv.rect(Rect::new(self.x, y + 57.0, self.w, 1.0), 0.0, alpha(WHITE, 0.06));
        ctx.cv.text(title, self.x, y + 20.0, TextStyle::new(15.0, Font::Bold, TEXT));
        ctx.cv.text(hint, self.x, y + 40.0, TextStyle::new(12.0, Font::Regular, DIM));
        self.y += 58.0;
        Rect::new(self.x + self.w - 330.0, y + 11.0, 330.0, 36.0)
    }
}

impl Options {
    pub fn new() -> Self {
        Self { tab: 0, cal: None, result: None, dirty: false, preview: None, preview_due: false }
    }

    fn switch(&mut self, ctx: &mut Ctx, rows: &mut Rows, key: &str, title: &str, hint: &str, value: &mut bool) {
        let r = rows.next(ctx, title, hint);
        let mut v = if *value { 0 } else { 1 };
        if ctx.ui.segmented(&mut ctx.cv, &ctx.inp, key, Rect::new(r.x + r.w - 150.0, r.y, 150.0, r.h), &["On", "Off"], &mut v) {
            *value = v == 0;
            self.dirty = true;
        }
    }

    fn slider(&mut self, ctx: &mut Ctx, rows: &mut Rows, key: &str, title: &str, hint: &str, value: &mut f32, min: f32, max: f32, shown: String) {
        let r = rows.next(ctx, title, hint);
        ctx.cv.text(&shown, r.x + r.w, r.cy(), TextStyle::new(14.0, Font::Bold, TEXT).right());
        if ctx.ui.slider(&mut ctx.cv, &ctx.inp, key, Rect::new(r.x, r.y + 8.0, r.w - 86.0, 20.0), value, min, max) {
            self.dirty = true;
        }
    }

    pub fn frame(&mut self, ctx: &mut Ctx) -> Nav {
        let (w, h) = (ctx.cv.w, ctx.cv.h);
        ctx.fp.energy = 0.2;
        ctx.fp.pulse = 0.0;
        let mut nav = menubar(ctx, 3);
        if ctx.inp.key(KeyCode::Escape) {
            nav = Nav::Home;
        }

        // ---- Tab rail ----
        ctx.cv.text("OPTIONS", 44.0, BAR_H + 46.0, ui::display(40.0, WHITE, crate::theme::a()));
        ctx.cv.text("Tune the game to your piano and your taste.", 48.0, BAR_H + 80.0, ui::label(13.0));
        for (i, label) in TABS.iter().enumerate() {
            let r = Rect::new(44.0, BAR_H + 112.0 + i as f32 * 62.0, 250.0, 52.0);
            let on = self.tab == i;
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, &format!("otab{i}"), r, "", if on { Style::Primary } else { Style::Glass }) && !on {
                self.tab = i;
                self.cal = None;
            }
            ctx.cv.text(label, r.x + 20.0, r.cy(), TextStyle::new(14.0, Font::Bold, TEXT));
            ctx.cv.text(&format!("{:02}", i + 1), r.x + r.w - 18.0, r.cy(), TextStyle::new(12.0, Font::Bold, alpha(TEXT, 0.45)).right());
        }
        ctx.cv.text("Changes save on their own.", 46.0, h - 40.0, ui::label(12.0));

        // ---- Panel ----
        let p = Rect::new(330.0, BAR_H + 20.0, w - 330.0 - 44.0, h - BAR_H - 52.0);
        ctx.ui.panel(&mut ctx.cv, p, 28.0);
        let mut rows = Rows { x: p.x + 34.0, y: p.y + 22.0, w: p.w - 68.0 };
        let mut s = ctx.store.settings.clone();
        match self.tab {
            0 => self.piano(ctx, &mut rows, &mut s, p),
            1 => self.look(ctx, &mut rows, &mut s),
            2 => {
                let shown = format!("{:.0}%", s.fx * 100.0);
                self.slider(ctx, &mut rows, "ofx", "Effects amount", "How big sparks, bolts and shake get", &mut s.fx, 0.0, 1.5, shown);
                let r = rows.next(ctx, "Hit style", "What a struck note throws off");
                if ctx.ui.segmented(&mut ctx.cv, &ctx.inp, "ohit", r, &["Full", "Sparks", "Rings", "Minimal"], &mut s.hit_style) {
                    self.dirty = true;
                }
                self.switch(ctx, &mut rows, "oshake", "Screen shake", "The highway kicks on chords and misses", &mut s.shake);
                self.switch(ctx, &mut rows, "obeatfx", "Beat effects", "Flicker, shake and quakes in time with the backing track", &mut s.beat_fx);
                self.switch(ctx, &mut rows, "oworlds", "Song worlds", "A new backdrop, colours and camera move for each part of a song", &mut s.worlds);
                self.switch(ctx, &mut rows, "obolts", "Chord lightning", "Bolts jump between the notes of a chord", &mut s.bolts);
                self.switch(ctx, &mut rows, "oslash", "Slashes", "A blade of light crosses on every Perfect", &mut s.slashes);
                self.switch(ctx, &mut rows, "oglitch", "Miss glitch", "The picture tears for a moment when you miss", &mut s.glitch);
            }
            _ => {
                self.switch(ctx, &mut rows, "oghost", "Giant combo counter", "Your combo, huge, behind the falling notes", &mut s.combo_ghost);
                self.switch(ctx, &mut rows, "obanner", "Milestone banners", "A banner and flash at 10, 25, 50, 100 …", &mut s.combo_banners);
                self.switch(ctx, &mut rows, "ofever", "Fever", "Past a 20 combo the whole screen heats up", &mut s.fever);
            }
        }
        if self.dirty {
            s.volume = (s.volume * 100.0).round() / 100.0;
            s.latency_ms = s.latency_ms.round();
            ctx.audio.send(Cmd::Volume(s.volume));
            ctx.audio.send(Cmd::Reverb(s.reverb));
            ctx.store.settings = s;
            if !ctx.inp.down {
                ctx.store.save();
                self.dirty = false;
            }
        }
        nav
    }

    fn piano(&mut self, ctx: &mut Ctx, rows: &mut Rows, s: &mut crate::store::Settings, p: Rect) {
        // Piano picker.
        let r = rows.next(ctx, "Piano", "Which MIDI device to listen to");
        let ports = ctx.midi.port_names.clone();
        let current = s.midi_device.clone();
        let mut names: Vec<Option<String>> = vec![None];
        names.extend(ports.iter().cloned().map(Some));
        let bw = (r.w / names.len().min(3) as f32 - 6.0).max(90.0);
        for (i, name) in names.iter().take(3).enumerate() {
            let label = match name {
                None => "Automatic".to_string(),
                Some(n) => fit(&mut ctx.cv, n, 13.0, Font::Bold, bw - 20.0),
            };
            let br = Rect::new(r.x + r.w - (names.len().min(3) - i) as f32 * (bw + 6.0) + 6.0, r.y, bw, r.h);
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, &format!("oport{i}"), br, &label, if *name == current { Style::On } else { Style::Glass }) {
                s.midi_device = name.clone();
                self.dirty = true;
            }
        }
        // Piano sound: step through the built-in voices and any soundbanks.
        let r = rows.next(ctx, "Piano sound", "Built-in voices, plus any .sf2 soundbank you add");
        let loading = ctx.audio.loading.load(std::sync::atomic::Ordering::Relaxed);
        let mut step = 0;
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "osndl", Rect::new(r.x - 130.0, r.y, 36.0, r.h), "‹", Style::Glass) {
            step = -1;
        }
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "osndr", Rect::new(r.x + 130.0, r.y, 36.0, r.h), "›", Style::Glass) {
            step = 1;
        }
        let name = if loading { "Loading…".to_string() } else { s.voice.trim_end_matches(".sf2").trim_end_matches(".SF2").to_string() };
        let name = fit(&mut ctx.cv, &name, 14.0, Font::Bold, 210.0);
        ctx.cv.text(&name, r.x + 18.0, r.cy(), TextStyle::new(14.0, Font::Bold, TEXT).center());
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, "osndadd", Rect::new(r.x + r.w - 150.0, r.y, 150.0, r.h), "+ Add soundbank", Style::Glass) {
            if let Some(file) = rfd::FileDialog::new().add_filter("SoundFont", &["sf2"]).set_title("Choose a piano soundbank (.sf2)").pick_file() {
                let dir = crate::banks_dir();
                let _ = std::fs::create_dir_all(&dir);
                match file.file_name().map(|n| n.to_string_lossy().to_string()) {
                    Some(n) if std::fs::copy(&file, dir.join(&n)).is_ok() => {
                        ctx.store.settings.voice = n.clone();
                        s.voice = n;
                        step = 0;
                        ctx.store.save();
                        ctx.apply_sound();
                        self.preview_due = true;
                    }
                    _ => ctx.toast("That soundbank could not be copied in".into()),
                }
            }
        }
        if step != 0 && !loading {
            ctx.step_sound(step);
            s.voice = ctx.store.settings.voice.clone();
            self.preview_due = true;
        }
        // Let the new sound be heard: a short rising chord once it is ready.
        if self.preview_due && !ctx.audio.loading.load(std::sync::atomic::Ordering::Relaxed) && self.cal.is_none() {
            self.preview_due = false;
            self.preview = Some(Instant::now());
            for (p, v) in [(48, 70), (60, 84), (64, 78), (67, 80), (72, 92)] {
                ctx.audio.send(Cmd::On(p, v));
            }
        }
        if self.preview.map_or(false, |t| t.elapsed().as_secs_f32() > 1.3) {
            self.preview = None;
            for p in [48, 60, 64, 67, 72] {
                ctx.audio.send(Cmd::Off(p));
            }
        }
        let shown = format!("{:.0}%", s.volume * 100.0);
        self.slider(ctx, rows, "ovol", "Volume", "How loud the piano sound is", &mut s.volume, 0.0, 1.0, shown);
        let shown = format!("{:.0}%", s.reverb * 100.0);
        self.slider(ctx, rows, "orev", "Room", "How much hall echo surrounds the piano", &mut s.reverb, 0.0, 1.0, shown);
        self.switch(ctx, rows, "oecho", "Hear my playing", "Turn off if your piano makes its own sound", &mut s.echo);
        let shown = format!("{:+.0} ms", s.latency_ms);
        self.slider(ctx, rows, "olat", "Timing offset", "Raise it if perfect-feeling notes are judged late", &mut s.latency_ms, -100.0, 300.0, shown);

        // ---- Calibration ----
        let c = Rect::new(rows.x, rows.y + 14.0, rows.w, (p.y + p.h - rows.y - 36.0).max(150.0));
        ctx.cv.holo(c, 14.0, alpha(crate::theme::b(), 0.45), alpha(crate::theme::a(), 0.3), 0.6);
        ctx.cv.text("CALIBRATE", c.x + 24.0, c.y + 30.0, TextStyle::new(13.0, Font::Bold, crate::theme::b()));
        let (rx, ry) = (c.x + c.w - 110.0, c.cy());
        let mut pulse = 0.0f32;
        let mut finished = false;
        if let Some(cal) = self.cal.as_mut() {
            let t = cal.start.elapsed().as_secs_f64();
            let due = ((t - 1.0) / BEAT).floor() as i64 + 1;
            if t >= 1.0 && (cal.clicks.len() as i64) < due.min(BEATS as i64) {
                cal.clicks.push(t);
                ctx.audio.send(Cmd::On(if cal.clicks.len() <= WARMUP { 84 } else { 96 }, 118));
                cal.click_off = Some(t + 0.07);
            }
            if cal.click_off.map_or(false, |o| t >= o) {
                ctx.audio.send(Cmd::Off(84));
                ctx.audio.send(Cmd::Off(96));
                cal.click_off = None;
            }
            for (ev, age) in ctx.events.iter() {
                if let MidiEvent::On(..) = ev {
                    let tap = t - age;
                    let nearest = cal.clicks.iter().enumerate().min_by(|a, b| (a.1 - tap).abs().total_cmp(&(b.1 - tap).abs()));
                    if let Some((i, click)) = nearest {
                        if (tap - click).abs() < BEAT * 0.5 && !cal.taps.iter().any(|(b, _)| *b == i) {
                            cal.taps.push((i, tap - click));
                        }
                    }
                }
            }
            if let Some(last) = cal.clicks.last() {
                pulse = (1.0 - ((t - last) / 0.35) as f32).clamp(0.0, 1.0);
            }
            let n = cal.clicks.len();
            let msg = if n == 0 { "Get ready…".to_string() } else if n <= WARMUP { "Listen…  then tap any key with each click".to_string() } else { "Tap any key with each click".to_string() };
            ctx.cv.text(&msg, c.x + 24.0, c.y + 66.0, TextStyle::new(19.0, Font::Bold, TEXT));
            for i in 0..BEATS {
                let (dx, dy) = (c.x + 34.0 + i as f32 * 30.0, c.y + 108.0);
                let tapped = cal.taps.iter().any(|(b, _)| *b == i);
                let col = if tapped { hex(0x4dffa0) } else if i < n { alpha(WHITE, 0.7) } else { alpha(WHITE, 0.18) };
                ctx.cv.circle(dx, dy, if i < WARMUP { 5.0 } else { 8.0 }, col);
            }
            finished = cal.clicks.len() >= BEATS && t > cal.clicks[BEATS - 1] + 0.5;
            if finished {
                self.result = Some(match measured_ms(&cal.taps) {
                    Some(ms) => {
                        s.latency_ms = ms.clamp(-100.0, 300.0);
                        self.dirty = true;
                        Ok(s.latency_ms)
                    }
                    None => Err("Not enough taps landed near the clicks. Try again and tap on each one."),
                });
            }
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, "ocalstop", Rect::new(c.x + 24.0, c.y + c.h - 54.0, 120.0, 36.0), "Cancel", Style::Glass) {
                finished = true;
            }
        } else {
            ctx.cv.text("Measure the delay between your piano and the game.", c.x + 24.0, c.y + 62.0, TextStyle::new(15.0, Font::Bold, TEXT));
            ctx.cv.text("You will hear ten clicks. Tap any piano key (or A–L on the keyboard) in time with them.", c.x + 24.0, c.y + 86.0, ui::label(12.5));
            match self.result {
                Some(Ok(ms)) => {
                    ctx.cv.text(&format!("Measured {ms:+.0} ms and set it as your timing offset."), c.x + 24.0, c.y + 114.0, TextStyle::new(13.5, Font::Bold, hex(0x4dffa0)));
                }
                Some(Err(e)) => {
                    ctx.cv.text(e, c.x + 24.0, c.y + 114.0, TextStyle::new(13.5, Font::Bold, hex(0xffb84d)));
                }
                None => {}
            }
            let label = if self.result.is_some() { "Calibrate again" } else { "Start calibration" };
            if ctx.ui.button(&mut ctx.cv, &ctx.inp, "ocal", Rect::new(c.x + 24.0, c.y + c.h - 60.0, 200.0, 42.0), label, Style::Primary) {
                self.cal = Some(Cal { start: Instant::now(), clicks: Vec::new(), taps: Vec::new(), click_off: None });
                self.result = None;
            }
        }
        if finished {
            ctx.audio.send(Cmd::Off(84));
            ctx.audio.send(Cmd::Off(96));
            self.cal = None;
        }
        // The pulse target.
        let col = mix(crate::theme::b(), WHITE, pulse);
        ctx.cv.ring(rx, ry, 44.0 + 16.0 * pulse, 2.0 + 4.0 * pulse, alpha(glow(col, 1.0 + 2.0 * pulse), 0.5 + 0.5 * pulse), true);
        ctx.cv.ring(rx, ry, 26.0, 1.5, alpha(col, 0.5), true);
        ctx.cv.circle(rx, ry, 7.0 + 9.0 * pulse, alpha(glow(col, 1.0 + 2.0 * pulse), 0.9));
        ctx.fp.pulse = pulse * 0.5;
    }

    fn look(&mut self, ctx: &mut Ctx, rows: &mut Rows, s: &mut crate::store::Settings) {
        ctx.cv.text("Colour scheme", rows.x, rows.y + 20.0, TextStyle::new(15.0, Font::Bold, TEXT));
        ctx.cv.text("Each one brings its own sky, note colours and glow", rows.x, rows.y + 40.0, TextStyle::new(12.0, Font::Regular, DIM));
        let gap = 12.0;
        let cw = (rows.w - gap * 5.0) / 6.0;
        for (i, th) in THEMES.iter().enumerate() {
            let r = Rect::new(rows.x + i as f32 * (cw + gap), rows.y + 58.0, cw, 96.0);
            let over = r.contains(ctx.inp.mouse);
            let on = s.theme == i;
            let r = if over { r.scaled(1.03) } else { r };
            if on {
                ctx.cv.halo(r, 14.0, 20.0, alpha(hex(th.a), 0.35));
            }
            ctx.cv.grad(r, 14.0, alpha(mix(hex(th.bg[2]), hex(0x05060f), 0.35), 0.96), alpha(mix(hex(th.bg[1]), hex(0x05060f), 0.55), 0.96));
            ctx.cv.stroke(r, 14.0, if on { 2.0 } else { 1.0 }, if on { hex(th.a) } else { alpha(WHITE, 0.18) });
            for (k, c) in [th.rh.1, th.lh.1, th.a, th.b].into_iter().enumerate() {
                ctx.cv.grad(Rect::new(r.x + 14.0 + k as f32 * 15.0, r.y + 14.0, 9.0, 34.0 - 5.0 * ((k * 2) % 3) as f32), 3.0, mix(WHITE, hex(c), 0.5), hex(c));
            }
            let name = fit(&mut ctx.cv, th.name, 12.5, Font::Bold, r.w - 20.0);
            ctx.cv.text(&name, r.x + 14.0, r.y + r.h - 20.0, TextStyle::new(12.5, Font::Bold, TEXT));
            if over {
                ctx.ui.hot = true;
                if ctx.inp.released && !on {
                    s.theme = i;
                    self.dirty = true;
                }
            }
        }
        rows.y += 166.0;
        let r = rows.next(ctx, "Note style", "Solid hand-coloured bars wrapped in sparks, or ornate glass");
        if ctx.ui.segmented(&mut ctx.cv, &ctx.inp, "onote", Rect::new(r.x + r.w - 220.0, r.y, 220.0, r.h), &["Blaze", "Ornate"], &mut s.note_style) {
            self.dirty = true;
        }
        let r = rows.next(ctx, "Highway", "Angled 3D track, or notes falling straight down");
        let mut hw = if s.flat_highway { 1 } else { 0 };
        if ctx.ui.segmented(&mut ctx.cv, &ctx.inp, "ohw", Rect::new(r.x + r.w - 220.0, r.y, 220.0, r.h), &["3D", "Flat"], &mut hw) {
            s.flat_highway = hw == 1;
            self.dirty = true;
        }
        let shown = format!("{:.0}°", 30.0 + 40.0 * s.highway_tilt);
        self.slider(ctx, rows, "otilt", "Highway angle", "How far the 3D track leans back: steeper rushes the notes in from the distance", &mut s.highway_tilt, 0.0, 1.0, shown);
        let shown = format!("{:.0}%", s.note_speed * 100.0);
        self.slider(ctx, rows, "ospeed", "Note fall speed", "Faster spreads the notes out; the music stays the same", &mut s.note_speed, 0.5, 2.0, shown);
        let shown = format!("{:.0}%", s.bloom * 100.0);
        self.slider(ctx, rows, "obloom", "Glow", "How much bright things bleed light", &mut s.bloom, 0.0, 1.6, shown);
        self.switch(ctx, rows, "onames", "Note names", "Letter on every falling note", &mut s.note_names);
        self.switch(ctx, rows, "ofing", "Finger numbers", "Which finger to use: 1 is the thumb", &mut s.fingers);
    }
}

#[cfg(test)]
mod tests {
    use super::measured_ms;

    #[test]
    fn calibration_ignores_warmup_and_one_stray_tap() {
        let taps = vec![(0, 0.30), (1, -0.25), (2, 0.040), (3, 0.042), (4, 0.038), (5, 0.040), (6, 0.200)];
        let ms = measured_ms(&taps).unwrap();
        assert!((ms - 40.0).abs() < 1.5, "{ms}");
    }

    #[test]
    fn calibration_needs_four_real_taps() {
        assert!(measured_ms(&[(0, 0.0), (1, 0.0), (2, 0.05), (3, 0.05), (4, 0.05)]).is_none());
    }
}
