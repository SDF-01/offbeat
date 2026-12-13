//! Glyph atlas built with fontdue from the system's fonts.

use std::collections::HashMap;

pub const ATLAS: usize = 2048;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Font {
    Regular = 0,
    Bold = 1,
    /// Heavy display face for scores, combos and titles.
    Display = 2,
    /// Japanese face for katakana call-outs.
    Jp = 3,
}

#[derive(Clone, Copy)]
pub struct Glyph {
    pub uv: [f32; 4],
    pub w: f32,
    pub h: f32,
    pub xmin: f32,
    pub ymin: f32,
    pub advance: f32,
}

pub struct TextAtlas {
    fonts: Vec<fontdue::Font>,
    pub pixels: Vec<u8>,
    pub dirty: bool,
    map: HashMap<(u8, char, u16), Glyph>,
    pen: (usize, usize),
    row_h: usize,
    pub has_jp: bool,
    /// Fonts for scripts the main faces lack (song titles in Korean, Japanese, Chinese).
    /// They are large, so they load off the main thread.
    fallbacks: Vec<fontdue::Font>,
    loading: Option<std::sync::mpsc::Receiver<Vec<fontdue::Font>>>,
}

fn load_first(names: &[&str]) -> Option<fontdue::Font> {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    for n in names {
        let path = std::path::Path::new(&dir).join("Fonts").join(n);
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(f) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) {
                return Some(f);
            }
        }
    }
    None
}

impl TextAtlas {
    pub fn new() -> Self {
        let regular = load_first(&["segoeui.ttf", "arial.ttf", "tahoma.ttf"]).expect("no usable system font found in the Windows Fonts folder");
        let bold = load_first(&["seguisb.ttf", "segoeuib.ttf", "arialbd.ttf"]).unwrap_or_else(|| regular.clone());
        let display = load_first(&["seguibl.ttf", "segoeuib.ttf", "ariblk.ttf", "arialbd.ttf"]).unwrap_or_else(|| bold.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let sets: [&[&str]; 3] = [&["malgunbd.ttf", "malgun.ttf"], &["YuGothB.ttc", "meiryob.ttc", "msgothic.ttc"], &["msyhbd.ttc", "msyh.ttc", "simsun.ttc"]];
            let _ = tx.send(sets.iter().filter_map(|names| load_first(names)).collect());
        });
        let jp = bold.clone();
        Self { has_jp: false, fallbacks: Vec::new(), loading: Some(rx), fonts: vec![regular, bold, display, jp], pixels: vec![0; ATLAS * ATLAS], dirty: true, map: HashMap::new(), pen: (1, 1), row_h: 0 }
    }

    /// Call once a frame: takes the fallback fonts when they have finished loading.
    pub fn poll(&mut self) {
        let Some(rx) = &self.loading else { return };
        match rx.try_recv() {
            Ok(fonts) => {
                self.fallbacks = fonts;
                // Anything outside Latin may have been drawn as a missing-glyph box.
                self.map.retain(|k, _| (k.1 as u32) < 0x250);
                self.loading = None;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.loading = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    /// Glyph for `ch` at `px` pixels, rasterising on first use.
    pub fn glyph(&mut self, font: Font, ch: char, px: f32) -> Glyph {
        let size = px.round().clamp(6.0, 400.0) as u16;
        let key = (font as u8, ch, size);
        if let Some(g) = self.map.get(&key) {
            return *g;
        }
        let main = &self.fonts[font as usize];
        let face = if main.lookup_glyph_index(ch) != 0 { main } else { self.fallbacks.iter().find(|f| f.lookup_glyph_index(ch) != 0).unwrap_or(main) };
        let (m, bitmap) = face.rasterize(ch, size as f32);
        let (w, h) = (m.width, m.height);
        if self.pen.0 + w + 1 >= ATLAS {
            self.pen = (1, self.pen.1 + self.row_h + 1);
            self.row_h = 0;
        }
        if self.pen.1 + h + 1 >= ATLAS {
            // Atlas full: start over. Everything re-rasterises on demand.
            self.map.clear();
            self.pixels.iter_mut().for_each(|p| *p = 0);
            self.pen = (1, 1);
            self.row_h = 0;
        }
        let (x, y) = self.pen;
        for row in 0..h {
            let dst = (y + row) * ATLAS + x;
            self.pixels[dst..dst + w].copy_from_slice(&bitmap[row * w..(row + 1) * w]);
        }
        self.pen.0 += w + 1;
        self.row_h = self.row_h.max(h);
        self.dirty = true;
        let a = ATLAS as f32;
        let g = Glyph {
            uv: [x as f32 / a, y as f32 / a, (x + w) as f32 / a, (y + h) as f32 / a],
            w: w as f32,
            h: h as f32,
            xmin: m.xmin as f32,
            ymin: m.ymin as f32,
            advance: m.advance_width,
        };
        self.map.insert(key, g);
        g
    }

    /// Width in pixels of `s` at `px` pixels.
    pub fn width(&mut self, font: Font, s: &str, px: f32) -> f32 {
        s.chars().map(|c| self.glyph(font, c, px).advance).sum()
    }
}
