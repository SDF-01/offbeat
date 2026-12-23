//! Decoration art for the song worlds: white-on-clear shapes and flipbooks made with the
//! ArtCraft tools (in `assets/decor`), packed into one atlas. The game tints them with each
//! world's colours. No drawing here: only packing and lookups.

use std::sync::OnceLock;

/// Size of one picture (one flipbook frame) in the atlas.
pub const CELL: usize = 256;
pub const COLS: usize = 16;
pub const ROWS: usize = 10;
pub const W: usize = CELL * COLS;
pub const H: usize = CELL * ROWS;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Art {
    Ring,
    HexRing,
    Shard,
    Sparkle,
    Tile,
    Orb,
    Burst,
    Shock,
    Mandala,
    Ripple,
    Glyph,
    Jelly,
    Koi,
    Snow,
    Shatter,
}

impl Art {
    pub const ALL: [Art; 15] = [Art::Ring, Art::HexRing, Art::Shard, Art::Sparkle, Art::Tile, Art::Orb, Art::Burst, Art::Shock, Art::Mandala, Art::Ripple, Art::Glyph, Art::Jelly, Art::Koi, Art::Snow, Art::Shatter];

    pub fn name(self) -> &'static str {
        match self {
            Art::Ring => "ring",
            Art::HexRing => "hexring",
            Art::Shard => "shard",
            Art::Sparkle => "sparkle",
            Art::Tile => "tile",
            Art::Orb => "orb",
            Art::Burst => "burst",
            Art::Shock => "shock",
            Art::Mandala => "mandala",
            Art::Ripple => "ripple",
            Art::Glyph => "glyph",
            Art::Jelly => "jelly",
            Art::Koi => "koi",
            Art::Snow => "snow",
            Art::Shatter => "shatter",
        }
    }

    /// 1 for a still picture, otherwise the flipbook's length.
    pub fn frames(self) -> usize {
        match self {
            Art::Ring | Art::HexRing | Art::Shard | Art::Sparkle | Art::Tile | Art::Orb => 1,
            _ => 16,
        }
    }

    fn file(self, frame: usize) -> String {
        if self.frames() == 1 {
            format!("{}.png", self.name())
        } else {
            format!("{}_{:02}.png", self.name(), frame)
        }
    }
}

pub struct Atlas {
    /// RGBA, `W` by `H`. Taken by the renderer when it uploads them.
    pub pixels: Vec<u8>,
    /// First cell of each art, in `Art::ALL` order; `None` when its files are missing or broken.
    first: [Option<usize>; 15],
}

impl Atlas {
    /// Packs every art whose files `get` can supply (by file name, e.g. "burst_03.png").
    /// A flipbook with any frame missing is left out whole.
    pub fn pack(get: impl Fn(&str) -> Option<Vec<u8>>) -> Atlas {
        let mut pixels = vec![0u8; W * H * 4];
        let mut first = [None; 15];
        let mut next = 0usize;
        for (k, art) in Art::ALL.iter().enumerate() {
            let n = art.frames();
            if next + n > COLS * ROWS {
                break;
            }
            let decoded: Option<Vec<image::RgbaImage>> = (0..n)
                .map(|f| {
                    let bytes = get(&art.file(f))?;
                    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
                    Some(if img.width() as usize == CELL && img.height() as usize == CELL { img } else { image::imageops::resize(&img, CELL as u32, CELL as u32, image::imageops::FilterType::Triangle) })
                })
                .collect();
            let Some(frames) = decoded else { continue };
            for (f, img) in frames.iter().enumerate() {
                let cell = next + f;
                let (cx, cy) = ((cell % COLS) * CELL, (cell / COLS) * CELL);
                for (y, row) in img.as_raw().chunks_exact(CELL * 4).enumerate() {
                    let at = ((cy + y) * W + cx) * 4;
                    pixels[at..at + CELL * 4].copy_from_slice(row);
                }
            }
            first[k] = Some(next);
            next += n;
        }
        Atlas { pixels, first }
    }

    #[allow(dead_code)]
    pub fn has(&self, art: Art) -> bool {
        self.first[Art::ALL.iter().position(|a| *a == art).unwrap()].is_some()
    }

    /// Where a frame sits in the atlas, as (x, y, w, h) in 0..1, inset half a texel so
    /// neighbouring cells never bleed in. Frames wrap around.
    pub fn uv(&self, art: Art, frame: usize) -> Option<[f32; 4]> {
        let first = self.first[Art::ALL.iter().position(|a| *a == art).unwrap()]?;
        let cell = first + frame % art.frames();
        let (x, y) = ((cell % COLS) * CELL, (cell / COLS) * CELL);
        Some([(x as f32 + 0.5) / W as f32, (y as f32 + 0.5) / H as f32, (CELL as f32 - 1.0) / W as f32, (CELL as f32 - 1.0) / H as f32])
    }
}

include!(concat!(env!("OUT_DIR"), "/decor_files.rs"));

static ATLAS: OnceLock<std::sync::Mutex<Atlas>> = OnceLock::new();

fn atlas() -> &'static std::sync::Mutex<Atlas> {
    ATLAS.get_or_init(|| std::sync::Mutex::new(Atlas::pack(|name| FILES.iter().find(|f| f.0 == name).map(|f| f.1.to_vec()))))
}

/// The packed pixels, once, for the renderer to upload.
pub fn take_pixels() -> Vec<u8> {
    std::mem::take(&mut atlas().lock().unwrap().pixels)
}

pub fn uv(art: Art, frame: usize) -> Option<[f32; 4]> {
    atlas().lock().unwrap().uv(art, frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(v: u8) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(CELL as u32, CELL as u32, image::Rgba([v, v, v, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn packs_present_art_and_skips_incomplete_flipbooks() {
        let a = Atlas::pack(|name| match name {
            "ring.png" => Some(png(10)),
            n if n.starts_with("burst_") => Some(png(20)),
            "shock_00.png" => Some(png(30)),
            _ => None,
        });
        assert!(a.has(Art::Ring) && a.has(Art::Burst));
        assert!(!a.has(Art::Shock) && !a.has(Art::Shard));
        // Ring is cell 0, burst cells 1..17.
        assert_eq!(a.pixels[0], 10);
        assert_eq!(a.pixels[CELL * 4], 20);
        let uv0 = a.uv(Art::Burst, 0).unwrap();
        let uv16 = a.uv(Art::Burst, 16).unwrap();
        assert_eq!(uv0, uv16);
        assert!((uv0[0] - (CELL as f32 + 0.5) / W as f32).abs() < 1e-6);
        assert!(a.uv(Art::Shock, 0).is_none());
    }

    #[test]
    fn built_in_art_is_complete() {
        if FILES.is_empty() {
            return;
        }
        let a = Atlas::pack(|name| FILES.iter().find(|f| f.0 == name).map(|f| f.1.to_vec()));
        for art in Art::ALL {
            assert!(a.has(art), "{} is missing or broken", art.name());
        }
    }

    #[test]
    fn odd_sizes_are_scaled_to_a_cell() {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(100, 100, image::Rgba([255, 255, 255, 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
        let bytes = out.into_inner();
        let a = Atlas::pack(|name| (name == "orb.png").then(|| bytes.clone()));
        assert!(a.has(Art::Orb));
        assert_eq!(a.pixels[((CELL - 1) * W + CELL - 1) * 4 + 3], 255);
    }
}
