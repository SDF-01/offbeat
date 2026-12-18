//! Backing tracks: a recording of the other instruments that plays along with a song.
//! Decoding, resampling and a tempo-follower that slows the recording without changing its pitch.

use std::sync::Arc;

/// A decoded recording as interleaved stereo at the output's sample rate.
pub struct Track {
    pub sr: f32,
    pub data: Vec<f32>,
}

impl Track {
    pub fn frames(&self) -> usize {
        self.data.len() / 2
    }

    #[inline]
    fn frame(&self, i: i64) -> (f32, f32) {
        if i < 0 || i as usize >= self.frames() {
            return (0.0, 0.0);
        }
        let i = i as usize * 2;
        (self.data[i], self.data[i + 1])
    }
}

/// Audio file extensions a backing track may use.
pub const EXTENSIONS: [&str; 5] = ["mp3", "wav", "m4a", "aac", "mp4"];

/// Decodes an audio file to stereo at `out_sr`.
pub fn decode(path: &std::path::Path, out_sr: f32) -> Result<Track, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = std::fs::File::open(path).map_err(|e| format!("Could not open the backing track ({e})"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("The backing track is not a readable audio file ({e})"))?;
    let mut format = probed.format;
    let track = format.default_track().ok_or("The backing track has no audio in it")?;
    let track_id = track.id;
    let in_sr = track.codec_params.sample_rate.unwrap_or(44100) as f32;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("The backing track's format is not supported ({e})"))?;
    let mut raw: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        let Ok(buf) = decoder.decode(&packet) else { continue };
        let spec = *buf.spec();
        let ch = spec.channels.count().max(1);
        let mut sb = SampleBuffer::<f32>::new(buf.capacity() as u64, spec);
        sb.copy_interleaved_ref(buf);
        for f in sb.samples().chunks_exact(ch) {
            let l = f[0];
            let r = if ch > 1 { f[1] } else { l };
            raw.push(l);
            raw.push(r);
        }
    }
    if raw.is_empty() {
        return Err("The backing track has no audio in it".into());
    }
    Ok(Track { sr: out_sr, data: resample(&raw, in_sr, out_sr) })
}

/// Linear resampling of interleaved stereo.
pub fn resample(data: &[f32], from: f32, to: f32) -> Vec<f32> {
    if (from - to).abs() < 0.5 {
        return data.to_vec();
    }
    let n = data.len() / 2;
    let out_n = ((n as f64) * to as f64 / from as f64) as usize;
    let step = from as f64 / to as f64;
    let mut out = Vec::with_capacity(out_n * 2);
    for i in 0..out_n {
        let p = i as f64 * step;
        let a = p as usize;
        let f = (p - a as f64) as f32;
        let b = (a + 1).min(n - 1);
        for c in 0..2 {
            out.push(data[a * 2 + c] * (1.0 - f) + data[b * 2 + c] * f);
        }
    }
    out
}

/// Grain length for the time stretch, in seconds.
const GRAIN: f32 = 0.046;
/// How far a grain may slide to line up with the last one, in seconds.
const SEARCH: f32 = 0.012;
/// Drift (track seconds) beyond which the player jumps instead of easing back in time.
const JUMP: f64 = 0.08;

/// Plays a track along with the song clock. The game says where the song is and how fast it
/// runs; the player keeps the recording there, stretching it in time (WSOLA) when the tempo
/// is not 100% so the instruments stay at their own pitch.
pub struct Player {
    pub track: Option<Arc<Track>>,
    /// Read position in track frames.
    pos: f64,
    rate: f64,
    /// Rate after easing back toward the clock.
    eff_rate: f64,
    playing: bool,
    pub gain: f32,
    /// Fades the output in and out so starts, stops and jumps never click.
    level: f32,
    grain: usize,
    hop: usize,
    window: Vec<f32>,
    /// Start of the grain fading out and of the grain fading in.
    g_out: i64,
    g_in: i64,
    k: usize,
}

impl Player {
    pub fn new(sr: f32) -> Player {
        let grain = ((GRAIN * sr) as usize / 2 * 2).max(64);
        let hop = grain / 2;
        let window = (0..grain).map(|i| (std::f32::consts::PI * i as f32 / grain as f32).sin().powi(2)).collect();
        Player { track: None, pos: 0.0, rate: 1.0, eff_rate: 1.0, playing: false, gain: 0.8, level: 0.0, grain, hop, window, g_out: 0, g_in: 0, k: 0 }
    }

    pub fn set_track(&mut self, t: Option<Arc<Track>>) {
        self.track = t;
        self.playing = false;
        self.level = 0.0;
    }

    /// Where the song is in the track (seconds), its tempo, and whether the clock is running.
    pub fn sync(&mut self, at: f64, rate: f32, playing: bool) {
        let Some(t) = self.track.as_ref() else { return };
        let target = at * t.sr as f64;
        self.rate = rate.clamp(0.1, 2.0) as f64;
        let drift = (target - self.pos) / t.sr as f64;
        if !self.playing || !playing || drift.abs() > JUMP {
            if (target - self.pos).abs() > 1.0 {
                self.jump(target);
            }
            self.eff_rate = self.rate;
        } else {
            // Ease back over about half a second instead of jumping.
            self.eff_rate = self.rate * (1.0 + (drift * 2.0).clamp(-0.03, 0.03));
        }
        self.playing = playing;
    }

    fn jump(&mut self, target: f64) {
        self.pos = target;
        self.level = 0.0;
        self.g_in = target as i64;
        self.g_out = self.g_in - self.hop as i64;
        self.k = 0;
    }

    /// Mono sum of the track around frame `i`, for lining grains up.
    #[inline]
    fn mono(t: &Track, i: i64) -> f32 {
        let (l, r) = t.frame(i);
        l + r
    }

    /// Picks where the next grain starts: near `want`, where it best continues the grain fading out.
    fn place(&self, t: &Track, want: i64) -> i64 {
        if (self.eff_rate - 1.0).abs() < 1e-3 {
            return want;
        }
        // The fading-out grain's natural continuation starts here.
        let cont = self.g_out + self.grain as i64;
        let search = (SEARCH * t.sr) as i64;
        let len = self.hop as i64;
        let mut best = (want, f32::MIN);
        let mut off = -search;
        while off <= search {
            let s = want + off;
            let (mut dot, mut e) = (0.0f32, 1e-9f32);
            let mut j = 0;
            while j < len {
                let a = Self::mono(t, s + j);
                dot += a * Self::mono(t, cont - self.hop as i64 + j);
                e += a * a;
                j += 4;
            }
            let score = dot / e.sqrt();
            if score > best.1 {
                best = (s, score);
            }
            off += 4;
        }
        best.0
    }

    /// Adds the track into an interleaved stereo buffer.
    pub fn mix(&mut self, out: &mut [f32]) {
        let Some(t) = self.track.clone() else { return };
        let fade = 1.0 / (0.03 * t.sr);
        for frame in out.chunks_exact_mut(2) {
            let want = if self.playing && self.pos >= 0.0 && (self.pos as usize) < t.frames() { 1.0 } else { 0.0 };
            if want == 0.0 && self.level <= 0.0 {
                if self.playing {
                    self.pos += self.eff_rate;
                    if self.pos >= 0.0 && self.level <= 0.0 && (self.pos as usize) < t.frames() {
                        self.jump(self.pos);
                    }
                }
                continue;
            }
            if want > self.level {
                self.level = (self.level + fade).min(1.0);
            } else if want < self.level {
                self.level = (self.level - fade).max(0.0);
            }
            if self.k >= self.hop {
                self.k = 0;
                self.g_out = self.g_in;
                self.g_in = self.place(&t, self.pos as i64);
            }
            let k = self.k;
            let (a, b) = t.frame(self.g_out + (self.hop + k) as i64);
            let (c, d) = t.frame(self.g_in + k as i64);
            let (wo, wi) = (self.window[self.hop + k], self.window[k]);
            let g = self.gain * self.level;
            frame[0] += (a * wo + c * wi) * g;
            frame[1] += (b * wo + d * wi) * g;
            self.k += 1;
            if self.playing {
                self.pos += self.eff_rate;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(sr: f32, secs: f32, freq: f32) -> Arc<Track> {
        let n = (sr * secs) as usize;
        let mut data = Vec::with_capacity(n * 2);
        for i in 0..n {
            let s = (std::f32::consts::TAU * freq * i as f32 / sr).sin() * 0.5;
            data.push(s);
            data.push(s);
        }
        Arc::new(Track { sr, data })
    }

    fn run(p: &mut Player, secs: f32, sr: f32) -> Vec<f32> {
        let mut out = vec![0.0f32; (secs * sr) as usize * 2];
        for chunk in out.chunks_mut(512) {
            p.mix(chunk);
        }
        out
    }

    /// Zero crossings per second of the left channel: a stand-in for pitch.
    fn crossings(buf: &[f32], sr: f32) -> f32 {
        let l: Vec<f32> = buf.iter().step_by(2).copied().collect();
        let n = l.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count();
        n as f32 / (l.len() as f32 / sr) / 2.0
    }

    #[test]
    fn plays_the_track_at_full_tempo_unchanged() {
        let sr = 8000.0;
        let t = sine(sr, 3.0, 220.0);
        let mut p = Player::new(sr);
        p.gain = 1.0;
        p.set_track(Some(t.clone()));
        p.sync(0.5, 1.0, true);
        let out = run(&mut p, 1.0, sr);
        // After the fade-in, the output is the track from 0.5 s on.
        let start = (0.5 * sr) as usize;
        for i in 400..2000 {
            assert!((out[i * 2] - t.data[(start + i) * 2]).abs() < 1e-3, "frame {i}");
        }
    }

    #[test]
    fn slower_tempo_keeps_the_pitch_and_follows_the_clock() {
        let sr = 8000.0;
        let mut p = Player::new(sr);
        p.gain = 1.0;
        p.set_track(Some(sine(sr, 6.0, 300.0)));
        p.sync(0.0, 0.5, true);
        let out = run(&mut p, 2.0, sr);
        let f = crossings(&out[(0.2 * sr) as usize * 2..], sr);
        assert!((f - 300.0).abs() < 15.0, "pitch {f}");
        // Two real seconds at half tempo is one second of track.
        assert!((p.pos / sr as f64 - 1.0).abs() < 0.01, "pos {}", p.pos / sr as f64);
    }

    #[test]
    fn silent_before_the_track_and_when_stopped_and_jumps_on_seek() {
        let sr = 8000.0;
        let mut p = Player::new(sr);
        p.set_track(Some(sine(sr, 2.0, 200.0)));
        p.sync(-0.5, 1.0, true);
        let out = run(&mut p, 0.4, sr);
        assert!(out.iter().all(|x| *x == 0.0), "lead-in is silent");
        let out = run(&mut p, 0.3, sr);
        assert!(out.iter().any(|x| x.abs() > 0.1), "starts when the clock reaches the track");
        p.sync(0.0, 1.0, false);
        run(&mut p, 0.1, sr);
        let out = run(&mut p, 0.2, sr);
        assert!(out.iter().all(|x| *x == 0.0), "paused is silent");
        p.sync(1.5, 1.0, true);
        assert!((p.pos / sr as f64 - 1.5).abs() < 1e-6);
    }

    #[test]
    fn resample_keeps_length_ratio() {
        let d = vec![0.0f32; 44100 * 2];
        assert_eq!(resample(&d, 44100.0, 48000.0).len(), 48000 * 2);
    }
}
