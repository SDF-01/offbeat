//! Built-in piano-like synth and the audio output stream.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::mpsc::{channel, Receiver, Sender};

pub enum Cmd {
    On(u8, u8),
    Off(u8),
    Pedal(bool),
    AllOff,
    Volume(f32),
    /// Room echo amount, 0..1.
    Reverb(f32),
    /// Switch to a built-in voice (index into `VOICES`).
    Voice(usize),
    /// Switch to a sampled soundbank that has been loaded off the audio thread.
    Bank(Box<rustysynth::Synthesizer>),
    /// A recording of the other instruments to play along, or none.
    Backing(Option<std::sync::Arc<crate::backing::Track>>),
    /// Where the song is in the backing track (seconds), its tempo, and whether it runs.
    BackingAt(f64, f32, bool),
    BackingVolume(f32),
}

/// The built-in piano voices, in the order `Cmd::Voice` counts them.
pub const VOICES: [&str; 7] = ["Concert Grand", "Soft Felt", "Bright Stage", "Warm Upright", "Electric", "Jazz Grand", "Honky-Tonk"];

const MAX_PARTIALS: usize = 14;
const MAX_VOICES: usize = 48;

/// What makes one built-in voice sound different from another.
#[derive(Clone, Copy)]
struct Timbre {
    partials: usize,
    /// Above 1 is darker (upper partials fall away sooner), below 1 brighter.
    dark: f32,
    /// How far apart the two strings of a note are tuned, in cents.
    detune: f32,
    /// Scales how long notes ring.
    ring: f32,
    attack: f32,
    /// Level of the hammer knock at the start of a note.
    thump: f32,
    /// Electric piano: a struck tine modelled with FM instead of strings.
    electric: bool,
}

const TIMBRES: [Timbre; 7] = [
    Timbre { partials: 14, dark: 1.0, detune: 1.1, ring: 1.0, attack: 0.002, thump: 0.5, electric: false },
    Timbre { partials: 9, dark: 2.3, detune: 0.8, ring: 0.8, attack: 0.012, thump: 0.25, electric: false },
    Timbre { partials: 14, dark: 0.55, detune: 0.9, ring: 0.9, attack: 0.0015, thump: 0.7, electric: false },
    Timbre { partials: 11, dark: 1.35, detune: 3.2, ring: 0.55, attack: 0.003, thump: 0.8, electric: false },
    Timbre { partials: 1, dark: 1.0, detune: 0.0, ring: 1.0, attack: 0.002, thump: 0.0, electric: true },
    // Jazz Grand: bright but round, long ringing, a little chorus between the strings.
    Timbre { partials: 13, dark: 0.75, detune: 1.8, ring: 1.25, attack: 0.0022, thump: 0.6, electric: false },
    // Honky-Tonk: strings tuned well apart for that bar-room wobble, short and percussive.
    Timbre { partials: 12, dark: 0.7, detune: 11.0, ring: 0.65, attack: 0.0015, thump: 0.95, electric: false },
];

/// A decaying sine kept as a rotating pair, so each sample costs four multiplies and no `sin`.
/// The length of the pair is the loudness; the rotation shrinks it a little every sample.
#[derive(Clone, Copy, Default)]
struct Osc {
    c: f32,
    s: f32,
    a: f32,
    b: f32,
}

impl Osc {
    fn new(freq: f32, amp: f32, seconds: f32, sr: f32) -> Osc {
        if freq >= sr * 0.45 || amp <= 0.0 {
            return Osc::default();
        }
        let w = std::f32::consts::TAU * freq / sr;
        let d = (-1.0 / (seconds.max(0.01) * sr)).exp();
        Osc { c: amp, s: 0.0, a: d * w.cos(), b: d * w.sin() }
    }

    #[inline]
    fn tick(&mut self) -> f32 {
        let c = self.c * self.a - self.s * self.b;
        self.s = self.c * self.b + self.s * self.a;
        self.c = c;
        self.s
    }
}

struct Voice {
    pitch: u8,
    /// Each partial is two strings: one loud that dies quickly, one quiet that sings on,
    /// tuned a hair apart. Together they give a piano's two-stage decay and slow shimmer.
    fast: [Osc; MAX_PARTIALS],
    slow: [Osc; MAX_PARTIALS],
    partials: usize,
    /// Electric voice: carrier phase, step, level, level decay, FM depth, depth decay.
    fm: Option<[f32; 6]>,
    /// Hammer knock: level, decay per sample, filter memory, filter amount.
    thump: [f32; 4],
    noise: u32,
    age: f32,
    attack_step: f32,
    /// Samples until the note has rung out.
    life: f32,
    gain: f32,
    released: bool,
    held_by_pedal: bool,
    pan: f32,
}

impl Voice {
    fn new(pitch: u8, vel: u8, t: &Timbre, sr: f32) -> Voice {
        let freq = 440.0 * 2f32.powf((pitch as f32 - 69.0) / 12.0);
        let vel = (vel as f32 / 127.0).clamp(0.05, 1.0);
        let key = ((pitch as f32 - 21.0) / 87.0).clamp(0.0, 1.0);
        let loud = vel.powf(1.5);
        // Low strings ring for many seconds, the top octave for well under one.
        let ring = 9.0 * 2f32.powf(-key * 4.2) * t.ring;
        let mut v = Voice {
            pitch,
            fast: [Osc::default(); MAX_PARTIALS],
            slow: [Osc::default(); MAX_PARTIALS],
            partials: 0,
            fm: None,
            thump: [0.0; 4],
            noise: 0x9e37_79b9 ^ ((pitch as u32) << 8) ^ (vel * 65535.0) as u32,
            age: 0.0,
            attack_step: 1.0 / (t.attack * sr),
            life: ring * 7.0 * sr,
            gain: 1.0,
            released: false,
            held_by_pedal: false,
            pan: 0.25 + key * 0.5,
        };
        if t.electric {
            let ring = 5.0 * 2f32.powf(-key * 2.5);
            v.fm = Some([0.0, freq / sr, loud * 0.9, (-1.0 / (ring * sr)).exp(), 0.4 + 2.6 * vel * (1.0 - key * 0.6), (-1.0 / (0.35 * sr)).exp()]);
            v.life = ring * 7.0 * sr;
            return v;
        }
        // Stiff strings push the upper partials sharp, more so toward the top of the keyboard.
        let stiff = 0.00012 * 2f32.powf(key * 6.5);
        // A harder strike is brighter; the bass carries far more overtones than the treble.
        let slope = (0.30 - 0.22 * vel) * (0.35 + 1.9 * key) * t.dark;
        let apart = 1.0 + t.detune * (0.6 + key) * 0.000_578;
        v.partials = t.partials.min(MAX_PARTIALS);
        for k in 0..v.partials {
            let n = (k + 1) as f32;
            let f = freq * n * (1.0 + stiff * n * n).sqrt();
            // The hammer strikes an eighth of the way along, which thins every eighth partial.
            let strike = 0.25 + 0.75 * (std::f32::consts::PI * n * 0.125).sin().abs();
            let amp = loud * strike * (-(n - 1.0) * slope).exp() / n.powf(0.9);
            let secs = ring / (1.0 + 0.28 * (n - 1.0));
            v.fast[k] = Osc::new(f, amp * 0.72, secs * 0.2, sr);
            v.slow[k] = Osc::new(f * apart, amp * 0.28, secs, sr);
        }
        v.thump = [loud * t.thump * (0.5 + 0.5 * key), (-1.0 / (0.012 * sr)).exp(), 0.0, (0.04 + 0.3 * key).min(0.5)];
        v
    }

    /// One sample, as (near string, far string) so they can sit slightly apart in the stereo field.
    #[inline]
    fn tick(&mut self) -> (f32, f32) {
        self.age += 1.0;
        let env = (self.age * self.attack_step).min(1.0) * self.gain;
        if let Some(fm) = self.fm.as_mut() {
            fm[0] = (fm[0] + fm[1]).fract();
            let ph = fm[0] * std::f32::consts::TAU;
            // A tine: the bell-like bite fades fast, leaving a nearly pure tone.
            let s = (ph + fm[4] * (ph * 14.0).sin() * 0.25 + fm[4] * ph.sin()).sin() * fm[2];
            fm[2] *= fm[3];
            fm[4] *= fm[5];
            return (s * env, s * env);
        }
        let (mut a, mut b) = (0.0, 0.0);
        for k in 0..self.partials {
            a += self.fast[k].tick();
            b += self.slow[k].tick();
        }
        if self.thump[0] > 1e-4 {
            self.noise = self.noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let white = (self.noise >> 9) as f32 / 4_194_304.0 - 1.0;
            self.thump[2] += (white - self.thump[2]) * self.thump[3];
            a += self.thump[2] * self.thump[0];
            self.thump[0] *= self.thump[1];
        }
        (a * env, b * env)
    }
}

struct Reverb {
    combs: Vec<(Vec<f32>, usize, f32)>,
    allpass: Vec<(Vec<f32>, usize)>,
}

impl Reverb {
    fn new(sr: f32) -> Self {
        let k = sr / 44100.0;
        let combs = [1557.0, 1617.0, 1491.0, 1422.0, 1277.0].iter().map(|d| (vec![0.0; (d * k) as usize + 1], 0, 0.0)).collect();
        let allpass = [225.0, 556.0, 441.0].iter().map(|d| (vec![0.0; (d * k) as usize + 1], 0)).collect();
        Self { combs, allpass }
    }

    fn process(&mut self, x: f32) -> f32 {
        let mut out = 0.0;
        for (buf, pos, lp) in self.combs.iter_mut() {
            let y = buf[*pos];
            *lp = y * 0.75 + *lp * 0.25;
            buf[*pos] = x + *lp * 0.82;
            *pos = (*pos + 1) % buf.len();
            out += y;
        }
        out *= 0.2;
        for (buf, pos) in self.allpass.iter_mut() {
            let y = buf[*pos];
            let v = out + y * 0.5;
            buf[*pos] = v;
            *pos = (*pos + 1) % buf.len();
            out = y - v * 0.5;
        }
        out
    }
}

pub struct Synth {
    sr: f32,
    voices: Vec<Voice>,
    pedal: bool,
    volume: f32,
    wet: f32,
    timbre: usize,
    reverb: Reverb,
    bank: Option<Box<rustysynth::Synthesizer>>,
    bank_l: Vec<f32>,
    bank_r: Vec<f32>,
    backing: crate::backing::Player,
}

impl Synth {
    pub fn new(sr: f32) -> Self {
        Self { sr, voices: Vec::with_capacity(MAX_VOICES), pedal: false, volume: 0.8, wet: 0.35, timbre: 0, reverb: Reverb::new(sr), bank: None, bank_l: Vec::new(), bank_r: Vec::new(), backing: crate::backing::Player::new(sr) }
    }

    fn bank_reverb(&mut self) {
        let send = (self.wet * 127.0) as i32;
        if let Some(b) = self.bank.as_mut() {
            b.process_midi_message(0, 0xB0, 91, send.clamp(0, 127));
        }
    }

    pub fn handle(&mut self, cmd: Cmd) {
        let cmd = match cmd {
            Cmd::Backing(t) => return self.backing.set_track(t),
            Cmd::BackingAt(at, rate, run) => return self.backing.sync(at, rate, run),
            Cmd::BackingVolume(v) => return self.backing.gain = v.clamp(0.0, 1.5),
            c => c,
        };
        if let Some(bank) = self.bank.as_mut() {
            match cmd {
                Cmd::On(pitch, vel) => return bank.note_on(0, pitch as i32, vel.max(1) as i32),
                Cmd::Off(pitch) => return bank.note_off(0, pitch as i32),
                Cmd::Pedal(down) => return bank.process_midi_message(0, 0xB0, 64, if down { 127 } else { 0 }),
                Cmd::AllOff => {
                    bank.process_midi_message(0, 0xB0, 64, 0);
                    return bank.note_off_all(false);
                }
                _ => {}
            }
        }
        match cmd {
            Cmd::On(pitch, vel) => {
                for v in self.voices.iter_mut().filter(|v| v.pitch == pitch) {
                    v.released = true;
                    v.held_by_pedal = false;
                }
                if self.voices.len() >= MAX_VOICES {
                    self.voices.remove(0);
                }
                self.voices.push(Voice::new(pitch, vel, &TIMBRES[self.timbre], self.sr));
            }
            Cmd::Off(pitch) => {
                for v in self.voices.iter_mut().filter(|v| v.pitch == pitch && !v.released) {
                    if self.pedal {
                        v.held_by_pedal = true;
                    } else {
                        v.released = true;
                    }
                }
            }
            Cmd::Pedal(down) => {
                self.pedal = down;
                if !down {
                    for v in self.voices.iter_mut().filter(|v| v.held_by_pedal) {
                        v.held_by_pedal = false;
                        v.released = true;
                    }
                }
            }
            Cmd::AllOff => {
                self.pedal = false;
                for v in self.voices.iter_mut() {
                    v.released = true;
                    v.held_by_pedal = false;
                }
            }
            Cmd::Volume(x) => self.volume = x.clamp(0.0, 1.5),
            Cmd::Reverb(x) => {
                self.wet = x.clamp(0.0, 1.0);
                self.bank_reverb();
            }
            Cmd::Voice(i) => {
                self.bank = None;
                self.timbre = i.min(TIMBRES.len() - 1);
                self.handle(Cmd::AllOff);
            }
            Cmd::Bank(b) => {
                self.voices.clear();
                self.pedal = false;
                self.bank = Some(b);
                self.bank_reverb();
            }
            Cmd::Backing(_) | Cmd::BackingAt(..) | Cmd::BackingVolume(_) => {}
        }
    }

    /// Fills an interleaved stereo buffer: the piano, then the backing track under it.
    pub fn render(&mut self, out: &mut [f32]) {
        self.render_piano(out);
        if self.backing.track.is_some() {
            self.backing.mix(out);
            for x in out.iter_mut() {
                *x = x.clamp(-1.0, 1.0);
            }
        }
    }

    fn render_piano(&mut self, out: &mut [f32]) {
        if let Some(bank) = self.bank.as_mut() {
            let frames = out.len() / 2;
            self.bank_l.resize(frames, 0.0);
            self.bank_r.resize(frames, 0.0);
            bank.render(&mut self.bank_l, &mut self.bank_r);
            // Soundbanks are mastered quiet next to the built-in voices.
            let g = 2.2 * self.volume;
            for (i, frame) in out.chunks_exact_mut(2).enumerate() {
                frame[0] = (self.bank_l[i] * g).tanh();
                frame[1] = (self.bank_r[i] * g).tanh();
            }
            return;
        }
        let release = (-1.0 / (0.11 * self.sr)).exp();
        for frame in out.chunks_exact_mut(2) {
            let (mut l, mut r) = (0.0f32, 0.0f32);
            for v in self.voices.iter_mut() {
                let (a, b) = v.tick();
                if v.released {
                    v.gain *= release;
                }
                // The second string sits a little further out, which widens the sound.
                let far = (v.pan + 0.12).min(1.0);
                l += a * (1.0 - v.pan) + b * (1.0 - far);
                r += a * v.pan + b * far;
            }
            let wet = self.reverb.process((l + r) * 0.5) * self.wet;
            let g = 0.6 * self.volume;
            frame[0] = ((l + wet) * g).tanh();
            frame[1] = ((r + wet) * g).tanh();
        }
        self.voices.retain(|v| v.gain > 0.001 && v.age < v.life);
    }
}

/// Soundbank (`.sf2`) file names in `dir`, sorted.
pub fn banks(dir: &std::path::Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.to_lowercase().ends_with(".sf2")).collect()).unwrap_or_default();
    out.sort_by_key(|n| n.to_lowercase());
    out
}

pub struct Audio {
    tx: Sender<Cmd>,
    _stream: Option<cpal::Stream>,
    pub device_name: Option<String>,
    sample_rate: f32,
    /// Set while a soundbank is being read from disk.
    pub loading: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Why the last soundbank could not be used, until someone takes it.
    pub failed: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

fn build(device: &cpal::Device, rx: Receiver<Cmd>) -> Option<cpal::Stream> {
    let supported = device.default_output_config().ok()?;
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let channels = config.channels as usize;
    let mut synth = Synth::new(config.sample_rate as f32);
    let mut scratch: Vec<f32> = Vec::new();
    let mut fill = move |frames: usize| -> Vec<f32> {
        while let Ok(cmd) = rx.try_recv() {
            synth.handle(cmd);
        }
        scratch.resize(frames * 2, 0.0);
        synth.render(&mut scratch);
        std::mem::take(&mut scratch)
    };
    let err = |e: cpal::Error| eprintln!("audio error: {e}");
    let stream = match format {
        cpal::SampleFormat::F32 => device.build_output_stream(
            config.clone(),
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let buf = fill(data.len() / channels);
                for (i, frame) in data.chunks_mut(channels).enumerate() {
                    for (c, s) in frame.iter_mut().enumerate() {
                        *s = if c < 2 { buf[i * 2 + c] } else { 0.0 };
                    }
                    if channels == 1 {
                        frame[0] = (buf[i * 2] + buf[i * 2 + 1]) * 0.5;
                    }
                }
            },
            err,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_output_stream(
            config.clone(),
            move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                let buf = fill(data.len() / channels);
                for (i, frame) in data.chunks_mut(channels).enumerate() {
                    for (c, s) in frame.iter_mut().enumerate() {
                        *s = if c < 2 { (buf[i * 2 + c] * 32767.0) as i16 } else { 0 };
                    }
                }
            },
            err,
            None,
        ),
        _ => return None,
    }
    .ok()?;
    stream.play().ok()?;
    Some(stream)
}

impl Audio {
    /// Never fails: with no output device the app simply runs silent.
    pub fn new() -> Audio {
        let (tx, rx) = channel();
        let device = cpal::default_host().default_output_device();
        let device_name = device.as_ref().and_then(|d| d.description().ok().map(|x| x.name().to_string()));
        let sample_rate = device.as_ref().and_then(|d| d.default_output_config().ok()).map_or(48000.0, |c| { let c: cpal::StreamConfig = c.into(); c.sample_rate as f32 });
        let stream = device.and_then(|d| build(&d, rx));
        let device_name = if stream.is_some() { device_name } else { None };
        Audio { tx, _stream: stream, device_name, sample_rate, loading: Default::default(), failed: Default::default() }
    }

    /// Switches the piano sound: a name from `VOICES`, or the file name of a soundbank in
    /// `dir`. Soundbanks load on their own thread; the old sound keeps playing until ready.
    pub fn set_voice(&self, name: &str, dir: &std::path::Path) {
        use std::sync::atomic::Ordering;
        if let Some(i) = VOICES.iter().position(|v| *v == name) {
            self.send(Cmd::Voice(i));
            return;
        }
        let (path, tx, sr) = (dir.join(name), self.tx.clone(), self.sample_rate as i32);
        let (loading, failed) = (self.loading.clone(), self.failed.clone());
        loading.store(true, Ordering::Relaxed);
        std::thread::spawn(move || {
            let made = std::fs::File::open(&path)
                .map_err(|e| format!("Could not open that soundbank ({e})"))
                .and_then(|f| rustysynth::SoundFont::new(&mut std::io::BufReader::new(f)).map_err(|e| format!("That soundbank could not be read ({e})")))
                .and_then(|sf| {
                    let mut settings = rustysynth::SynthesizerSettings::new(sr);
                    settings.maximum_polyphony = 96;
                    rustysynth::Synthesizer::new(&std::sync::Arc::new(sf), &settings).map_err(|e| format!("That soundbank could not be used ({e})"))
                });
            match made {
                Ok(synth) => {
                    let _ = tx.send(Cmd::Bank(Box::new(synth)));
                }
                Err(e) => {
                    *failed.lock().unwrap() = Some(e);
                    let _ = tx.send(Cmd::Voice(0));
                }
            }
            loading.store(false, Ordering::Relaxed);
        });
    }

    /// Decodes a backing track on its own thread and hands it to the player when ready.
    /// `done` is set once it has loaded (with its beat cues) or failed.
    pub fn load_backing(&self, path: std::path::PathBuf, done: std::sync::Arc<std::sync::Mutex<Option<Result<std::sync::Arc<crate::backing::Beats>, String>>>>) {
        let (tx, sr) = (self.tx.clone(), self.sample_rate);
        std::thread::spawn(move || {
            let r = crate::backing::decode(&path, sr).map(|t| {
                let t = std::sync::Arc::new(t);
                let _ = tx.send(Cmd::Backing(Some(t.clone())));
                std::sync::Arc::new(crate::backing::analyze(&t))
            });
            *done.lock().unwrap() = Some(r);
        });
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_renders_audible_bounded_sound_then_dies() {
        let mut s = Synth::new(48000.0);
        s.handle(Cmd::On(60, 100));
        let mut buf = vec![0.0f32; 48000 * 2 / 10];
        s.render(&mut buf);
        assert!(buf.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        assert!(buf.iter().map(|x| x.abs()).fold(0.0, f32::max) > 0.05);
        s.handle(Cmd::Off(60));
        let mut tail = vec![0.0f32; 48000 * 2 * 2];
        s.render(&mut tail);
        assert!(s.voices.is_empty());
    }

    #[test]
    fn every_voice_sounds_stays_in_range_and_rings_out() {
        for i in 0..VOICES.len() {
            for pitch in [21u8, 60, 108] {
                let mut s = Synth::new(44100.0);
                s.handle(Cmd::Voice(i));
                s.handle(Cmd::On(pitch, 127));
                let mut buf = vec![0.0f32; 44100 / 5 * 2];
                s.render(&mut buf);
                assert!(buf.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{} {pitch}", VOICES[i]);
                assert!(buf.iter().map(|x| x.abs()).fold(0.0, f32::max) > 0.02, "{} {pitch} is silent", VOICES[i]);
                // Held without release, a note still ends on its own.
                let mut long = vec![0.0f32; 44100 * 2];
                for _ in 0..80 {
                    s.render(&mut long);
                }
                assert!(s.voices.is_empty(), "{} {pitch} never ends", VOICES[i]);
            }
        }
    }

    #[test]
    fn a_struck_string_decays_fast_then_slowly() {
        let mut s = Synth::new(44100.0);
        s.handle(Cmd::Reverb(0.0));
        s.handle(Cmd::On(60, 100));
        let peak = |s: &mut Synth| {
            let mut buf = vec![0.0f32; 4410 * 2];
            s.render(&mut buf);
            buf.iter().map(|x| x.abs()).fold(0.0, f32::max)
        };
        let levels: Vec<f32> = (0..30).map(|_| peak(&mut s)).collect();
        // The drop over the first half second is steeper than over the next two seconds.
        let early = levels[1] / levels[5];
        let late = levels[10] / levels[14];
        assert!(early > late * 1.15, "early {early} late {late}");
        assert!(levels[29] > 0.002, "a held middle C should still be sounding after 3 s");
    }

    #[test]
    fn pedal_holds_released_notes() {
        let mut s = Synth::new(48000.0);
        s.handle(Cmd::Pedal(true));
        s.handle(Cmd::On(60, 100));
        s.handle(Cmd::Off(60));
        let mut buf = vec![0.0f32; 48000];
        s.render(&mut buf);
        assert_eq!(s.voices.len(), 1);
        s.handle(Cmd::Pedal(false));
        let mut tail = vec![0.0f32; 48000 * 4];
        s.render(&mut tail);
        assert!(s.voices.is_empty());
    }
}
