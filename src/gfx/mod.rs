//! GPU renderer: a painter-ordered canvas of instanced shapes, drawn through
//! scene -> blur chains (glass backdrop, bloom) -> composite + UI.

pub mod text;

use bytemuck::{Pod, Zeroable};
use std::sync::Arc;
use text::{Font, TextAtlas, ATLAS};
use winit::window::Window;

pub type C = [f32; 4];

pub fn hex(rgb: u32) -> C {
    [((rgb >> 16) & 255) as f32 / 255.0, ((rgb >> 8) & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0, 1.0]
}
pub fn alpha(c: C, a: f32) -> C {
    [c[0], c[1], c[2], c[3] * a]
}
/// Brightens past 1.0 for bloom.
pub fn glow(c: C, k: f32) -> C {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}
pub fn mix(a: C, b: C, t: f32) -> C {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}
pub const WHITE: C = [1.0, 1.0, 1.0, 1.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    pub fn scaled(&self, k: f32) -> Rect {
        let (w, h) = (self.w * k, self.h * k);
        Rect::new(self.cx() - w * 0.5, self.cy() - h * 0.5, w, h)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct Quad {
    pub pos: [f32; 2],
    pub half: [f32; 2],
    pub color: C,
    pub color2: C,
    pub uv: [f32; 4],
    /// radius, softness, border, kind
    pub p: [f32; 4],
    /// additive, shear, rotation, extra
    pub q: [f32; 4],
}

#[derive(Clone, Copy, PartialEq)]
pub enum Layer {
    /// Under the glass: blurred, refracted and bloomed.
    World,
    /// On top: panels, widgets, text.
    Ui,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub struct TextStyle {
    pub size: f32,
    pub font: Font,
    pub align: Align,
    pub color: C,
    /// Bottom colour of a vertical gradient (defaults to `color`).
    pub color2: Option<C>,
    pub shear: f32,
    pub additive: f32,
    /// Scanline shimmer.
    pub holo: bool,
}

impl TextStyle {
    pub fn new(size: f32, font: Font, color: C) -> Self {
        Self { size, font, align: Align::Left, color, color2: None, shear: 0.0, additive: 0.0, holo: false }
    }
    pub fn center(mut self) -> Self {
        self.align = Align::Center;
        self
    }
    pub fn right(mut self) -> Self {
        self.align = Align::Right;
        self
    }
    pub fn grad(mut self, c2: C) -> Self {
        self.color2 = Some(c2);
        self
    }
    pub fn slant(mut self, s: f32) -> Self {
        self.shear = s;
        self
    }
}

/// Everything drawn in a frame. Coordinates are logical pixels.
pub struct Canvas {
    pub world: Vec<Quad>,
    pub ui: Vec<Quad>,
    pub text: TextAtlas,
    pub scale: f32,
    pub layer: Layer,
    /// Draw notes as dark glass with a luminous lattice instead of solid colour.
    pub ornate: bool,
    /// Added to world-layer positions (screen shake).
    pub shake: (f32, f32),
    /// Logical size.
    pub w: f32,
    pub h: f32,
    /// A picture (RGBA, ART x ART) waiting to be uploaded for `image` to draw.
    pub art: Option<Vec<u8>>,
    /// A song's own backdrops and artwork waiting to be loaded, and why the last ones could not be.
    pub song_world: Option<SongWorld>,
    pub song_world_failed: Option<String>,
}

/// What the renderer needs of a song's own world (see `crate::story`).
pub struct SongWorld {
    /// Checked shader functions to join to the backdrop shader.
    pub shader: Option<String>,
    /// Artwork, RGBA, `decor::W` wide and `rows` cells high.
    pub rows: usize,
    pub pixels: Vec<u8>,
}

/// Side of the square picture texture (cover art).
pub const ART: usize = 512;

impl Canvas {
    pub fn new() -> Self {
        Self { world: Vec::new(), ui: Vec::new(), text: TextAtlas::new(), scale: 1.0, layer: Layer::Ui, ornate: true, shake: (0.0, 0.0), w: 1280.0, h: 720.0, art: None, song_world: None, song_world_failed: None }
    }

    pub fn push(&mut self, mut q: Quad) {
        let s = self.scale;
        let off = if self.layer == Layer::World { self.shake } else { (0.0, 0.0) };
        q.pos = [(q.pos[0] + off.0) * s, (q.pos[1] + off.1) * s];
        q.half = [q.half[0] * s, q.half[1] * s];
        q.p[0] *= s;
        q.p[1] *= s;
        q.p[2] *= s;
        match self.layer {
            Layer::World => self.world.push(q),
            Layer::Ui => self.ui.push(q),
        }
    }

    fn base(r: Rect, radius: f32, kind: f32) -> Quad {
        Quad { pos: [r.cx(), r.cy()], half: [r.w * 0.5, r.h * 0.5], p: [radius, 0.0, 0.0, kind], ..Default::default() }
    }

    /// Draws the current picture (see `art`) in `r`, rounded, multiplied by `tint`.
    pub fn image(&mut self, r: Rect, radius: f32, tint: C) {
        let mut q = Self::base(r, radius, 0.0);
        q.color = tint;
        q.color2 = tint;
        q.p[3] = 7.0;
        self.push(q);
    }

    /// One frame of decoration art centred at (x, y), `size` across, turned by `rot`,
    /// multiplied by `tint`; `additive` makes it add light instead of covering.
    pub fn sprite(&mut self, art: crate::decor::Art, frame: usize, x: f32, y: f32, size: f32, rot: f32, tint: C, additive: bool) {
        let Some(uv) = crate::decor::uv(art, frame) else { return };
        self.picture(8.0, uv, x, y, size, rot, tint, additive);
    }

    /// The same for a song's own artwork; `uv` is its place in the song's sheet.
    pub fn song_sprite(&mut self, uv: [f32; 4], x: f32, y: f32, size: f32, rot: f32, tint: C) {
        self.picture(9.0, uv, x, y, size, rot, tint, true);
    }

    fn picture(&mut self, kind: f32, uv: [f32; 4], x: f32, y: f32, size: f32, rot: f32, tint: C, additive: bool) {
        let mut q = Self::base(Rect::new(x - size * 0.5, y - size * 0.5, size, size), 0.0, kind);
        q.color = tint;
        q.color2 = tint;
        q.uv = uv;
        q.q[0] = if additive { 1.0 } else { 0.0 };
        q.q[2] = rot;
        self.push(q);
    }

    pub fn rect(&mut self, r: Rect, radius: f32, color: C) {
        self.grad(r, radius, color, color);
    }

    pub fn grad(&mut self, r: Rect, radius: f32, top: C, bottom: C) {
        let mut q = Self::base(r, radius, 0.0);
        q.color = top;
        q.color2 = bottom;
        self.push(q);
    }

    pub fn stroke(&mut self, r: Rect, radius: f32, width: f32, color: C) {
        let mut q = Self::base(r, radius, 0.0);
        q.color = color;
        q.color2 = color;
        q.p[2] = width;
        self.push(q);
    }

    /// Soft additive halo around a rounded rectangle.
    pub fn halo(&mut self, r: Rect, radius: f32, soft: f32, color: C) {
        let mut q = Self::base(r, radius, 0.0);
        q.color = color;
        q.color2 = color;
        q.p[1] = soft;
        q.q[0] = 1.0;
        self.push(q);
    }

    /// A halo that leans with a sheared shape.
    pub fn halo_sheared(&mut self, r: Rect, radius: f32, soft: f32, color: C, shear: f32) {
        let mut q = Self::base(r, radius, 0.0);
        q.color = color;
        q.color2 = color;
        q.p[1] = soft;
        q.q[0] = 1.0;
        q.q[1] = shear;
        self.push(q);
    }

    /// Additive gradient rectangle (light, not paint).
    pub fn add(&mut self, r: Rect, top: C, bottom: C) {
        let mut q = Self::base(r, 0.0, 0.0);
        q.color = top;
        q.color2 = bottom;
        q.q[0] = 1.0;
        self.push(q);
    }

    /// Soft drop shadow.
    pub fn shadow(&mut self, r: Rect, radius: f32, soft: f32, opacity: f32) {
        let mut q = Self::base(Rect::new(r.x, r.y + soft * 0.35, r.w, r.h), radius, 0.0);
        q.color = [0.0, 0.0, 0.05, opacity];
        q.color2 = q.color;
        q.p[1] = soft;
        self.push(q);
    }

    /// Liquid glass pane. `tint` rgb with alpha as frost amount; `rim` is edge-light strength.
    pub fn glass(&mut self, r: Rect, radius: f32, tint: C, rim: f32) {
        self.glass_a(r, radius, tint, rim, 1.0);
    }

    pub fn glass_a(&mut self, r: Rect, radius: f32, tint: C, rim: f32, opacity: f32) {
        self.shadow(r, radius, 26.0, 0.32 * opacity);
        let mut q = Self::base(r, radius, 1.0);
        q.color = tint;
        q.color2 = [0.0, 0.0, 0.0, rim];
        q.q[3] = opacity;
        self.push(q);
    }

    pub fn note(&mut self, r: Rect, radius: f32, top: C, bottom: C, energy: f32) {
        let mut q = Self::base(r, radius, 3.0);
        q.color = top;
        q.color2 = bottom;
        q.uv[0] = if self.ornate { 1.0 } else { 0.0 };
        q.q[3] = energy;
        self.push(q);
    }

    /// A note leaning by `shear` (top edge shifted right by `shear * height / 2`).
    pub fn note_sheared(&mut self, r: Rect, radius: f32, top: C, bottom: C, energy: f32, shear: f32) {
        let mut q = Self::base(r, radius, 3.0);
        q.color = top;
        q.color2 = bottom;
        q.uv[0] = if self.ornate { 1.0 } else { 0.0 };
        q.q[1] = shear;
        q.q[3] = energy;
        self.push(q);
    }

    /// Additive beam, brightest at the bottom edge of `r`.
    pub fn beam(&mut self, r: Rect, color: C) {
        let mut q = Self::base(r, 0.0, 4.0);
        q.color = color;
        q.q[0] = 1.0;
        self.push(q);
    }

    /// Additive holographic panel with corner brackets. `seed` offsets its scan sweep.
    pub fn holo(&mut self, r: Rect, radius: f32, top: C, bottom: C, seed: f32) {
        let mut q = Self::base(r, radius, 6.0);
        q.color = top;
        q.color2 = bottom;
        q.q = [1.0, 0.0, 0.0, seed];
        self.push(q);
        let (l, t) = (16.0f32.min(r.w * 0.2), 2.0);
        let c = glow(top, 1.6);
        for (cx, cy, sx, sy) in [(r.x, r.y, 1.0, 1.0), (r.x + r.w, r.y, -1.0, 1.0), (r.x, r.y + r.h, 1.0, -1.0), (r.x + r.w, r.y + r.h, -1.0, -1.0)] {
            let (ox, oy) = (cx - 5.0 * sx, cy - 5.0 * sy);
            self.add(Rect::new(ox.min(ox + l * sx), oy.min(oy + t * sy), l, t), c, c);
            self.add(Rect::new(ox.min(ox + t * sx), oy.min(oy + l * sy), t, l), c, c);
        }
    }

    /// Holographic text: colour-split ghost images under a scanlined core.
    pub fn holo_text(&mut self, s: &str, x: f32, y: f32, mut st: TextStyle, split: f32) -> f32 {
        st.holo = true;
        st.additive = 1.0;
        let core = st;
        let a = st.color[3];
        st.color2 = None;
        st.color = [1.0, 0.15, 0.55, 0.55 * a];
        self.text(s, x - split, y, st);
        st.color = [0.1, 0.75, 1.0, 0.55 * a];
        self.text(s, x + split, y, st);
        self.text(s, x, y, core)
    }

    /// Additive glowing line segment.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, core: C, edge: C) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt();
        let mut q = Quad { pos: [(a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5], half: [len * 0.5 + width, width], p: [0.0, 0.0, 0.0, 5.0], ..Default::default() };
        q.color = core;
        q.color2 = edge;
        q.q = [1.0, 0.0, dy.atan2(dx), 0.0];
        self.push(q);
    }

    /// Additive beam hanging down from the top edge of `r`.
    pub fn beam_down(&mut self, r: Rect, color: C) {
        let mut q = Self::base(r, 0.0, 4.0);
        q.color = color;
        q.q = [1.0, 0.0, std::f32::consts::PI, 0.0];
        self.push(q);
    }

    /// Additive radial spark; `rot` in radians, `len` stretches it along its heading.
    pub fn spark(&mut self, x: f32, y: f32, radius: f32, len: f32, rot: f32, core: C, edge: C) {
        let mut q = Quad { pos: [x, y], half: [radius * len, radius], p: [0.0, 0.0, 0.0, 5.0], ..Default::default() };
        q.color = core;
        q.color2 = edge;
        q.q = [1.0, 0.0, rot, 0.0];
        self.push(q);
    }

    pub fn ring(&mut self, x: f32, y: f32, radius: f32, width: f32, color: C, additive: bool) {
        let mut q = Self::base(Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0), radius, 0.0);
        q.color = color;
        q.color2 = color;
        q.p[2] = width;
        q.q[0] = if additive { 1.0 } else { 0.0 };
        self.push(q);
    }

    pub fn circle(&mut self, x: f32, y: f32, radius: f32, color: C) {
        self.rect(Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0), radius, color);
    }

    pub fn text_width(&mut self, s: &str, size: f32, font: Font) -> f32 {
        self.text.width(font, s, size * self.scale) / self.scale
    }

    /// Draws one line; `y` is the vertical centre of the capital letters. Returns the width.
    pub fn text(&mut self, s: &str, x: f32, y: f32, st: TextStyle) -> f32 {
        let sc = self.scale;
        let px = st.size * sc;
        let width = self.text.width(st.font, s, px);
        let off = if self.layer == Layer::World { self.shake } else { (0.0, 0.0) };
        let mut pen = (x + off.0) * sc
            - match st.align {
                Align::Left => 0.0,
                Align::Center => width * 0.5,
                Align::Right => width,
            };
        let cy = (y + off.1) * sc;
        let cap = px.round() * 0.70;
        let baseline = (cy + cap * 0.5).round();
        let c2 = st.color2.unwrap_or(st.color);
        for ch in s.chars() {
            let g = self.text.glyph(st.font, ch, px);
            if g.w > 0.0 && g.h > 0.0 {
                let left = (pen + g.xmin).round();
                let top = baseline - g.ymin - g.h;
                // Gradient and slant are measured against the whole line, not each glyph.
                let (t0, t1) = (((top - (baseline - cap)) / cap).clamp(0.0, 1.0), ((top + g.h - (baseline - cap)) / cap).clamp(0.0, 1.0));
                let gcy = top + g.h * 0.5;
                let q = Quad {
                    pos: [left + g.w * 0.5 - (gcy - cy) * st.shear, gcy],
                    half: [g.w * 0.5, g.h * 0.5],
                    color: mix(st.color, c2, t0),
                    color2: mix(st.color, c2, t1),
                    uv: g.uv,
                    p: [0.0, 0.0, 0.0, 2.0],
                    q: [st.additive, st.shear, 0.0, if st.holo { 1.0 } else { 0.0 }],
                };
                match self.layer {
                    Layer::World => self.world.push(q),
                    Layer::Ui => self.ui.push(q),
                }
            }
            pen += g.advance;
        }
        width / sc
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    screen: [f32; 2],
    time: f32,
    energy: f32,
    pulse: f32,
    mood: f32,
    scale: f32,
    pad: f32,
    pal: [[f32; 4]; 4],
    /// The world being wiped away (its lights; `.a` of the first holds its backdrop).
    prev: [[f32; 4]; 4],
    /// Wipe 0..1, kick 0..1, camera turn (radians), camera zoom.
    world: [f32; 4],
    /// Songs with their own worlds: see `World::story` and `World::hits`.
    story: [f32; 4],
    hits: [[f32; 4]; 8],
}

fn attach(view: &wgpu::TextureView) -> [Option<wgpu::RenderPassColorAttachment<'_>>; 1] {
    [Some(wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
    })]
}

#[derive(Clone, Copy, Default)]
pub struct FrameParams {
    pub time: f32,
    /// 0..1, drives speed lines and colour intensity.
    pub energy: f32,
    /// 0..1 decaying kick on big hits.
    pub pulse: f32,
    pub bloom: f32,
    /// 0..1 through the song: drives the backdrop story.
    pub progress: f32,
    /// Height (0..1 of the screen) where the neon grid floor starts; 0 hides it.
    pub horizon: f32,
    /// 0..1 bright strobe over the whole picture.
    pub flicker: f32,
    /// 0..1 zoom punch toward the centre.
    pub zoom: f32,
    /// 0..1 horizontal tearing of the picture.
    pub tear: f32,
    /// Tilt of the whole picture in radians (camera roll on drops).
    pub roll: f32,
    /// From this height down (0..1 of the screen) the picture never zooms, turns or tears:
    /// the piano stays put. 0 = off.
    pub steady: f32,
    /// The song's world for this moment, when worlds are on.
    pub world: Option<World>,
}

/// No note has touched the backdrop lately.
pub const NO_HITS: [[f32; 4]; 8] = [[0.0, 99.0, 0.0, 0.0]; 8];

/// What the backdrop shows: a song section's world, and the one it is replacing.
#[derive(Clone, Copy, Default)]
pub struct World {
    pub scene: u32,
    pub pal: [u32; 4],
    pub prev_scene: u32,
    pub prev_pal: [u32; 4],
    /// 0 just changed .. 1 the new world fills the screen.
    pub wipe: f32,
    /// 0..1 decaying beat kick, for decorations.
    pub kick: f32,
    /// Backdrop camera: turn in radians and zoom (1 = none).
    pub angle: f32,
    pub zoom: f32,
    /// 0..1 snare flash, for the backdrop's colour inversions.
    pub snap: f32,
    /// Seconds since the last drop (large when there was none).
    pub drop_age: f32,
    /// Songs with their own worlds: seconds in this section, its strength (0..1), the last
    /// accent (0..1, decaying) and the strength of the section being wiped away.
    pub story: [f32; 4],
    /// The latest notes: x across the screen (0..1), age in seconds, strength, pitch (0..1).
    pub hits: [[f32; 4]; 8],
}

struct Targets {
    scene: wgpu::TextureView,
    glass: wgpu::TextureView,
    quad_bind: wgpu::BindGroup,
    passes: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    composite_bind: wgpu::BindGroup,
}

pub struct Gfx {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    view_format: wgpu::TextureFormat,
    quad_layout: wgpu::BindGroupLayout,
    post_layout: wgpu::BindGroupLayout,
    pipe_bg: wgpu::RenderPipeline,
    /// The backdrop with a song's own scenes in it, and the source it was built from.
    pipe_song: Option<(String, wgpu::RenderPipeline)>,
    pipe_quad_scene: wgpu::RenderPipeline,
    pipe_quad_ui: wgpu::RenderPipeline,
    pipe_post_hdr: wgpu::RenderPipeline,
    pipe_post_final: wgpu::RenderPipeline,
    globals_buf: wgpu::Buffer,
    composite_buf: wgpu::Buffer,
    atlas_tex: wgpu::Texture,
    atlas_view: wgpu::TextureView,
    art_tex: wgpu::Texture,
    art_view: wgpu::TextureView,
    /// Decoration art (see `crate::decor`), uploaded once.
    decor_view: wgpu::TextureView,
    /// Artwork of the song's own world.
    song_view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    inst: [wgpu::Buffer; 2],
    inst_cap: [usize; 2],
    targets: Option<Targets>,
}

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

fn inst_buffer(device: &wgpu::Device, quads: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("instances"),
        size: (quads * std::mem::size_of::<Quad>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn uniform_buffer(device: &wgpu::Device, data: &[f32; 12]) -> wgpu::Buffer {
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("uniform"),
        size: 48,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: true,
    });
    buf.slice(..).get_mapped_range_mut().expect("buffer is mapped at creation").copy_from_slice(bytemuck::cast_slice(data));
    buf.unmap();
    buf
}

fn layout_4(device: &wgpu::Device, label: &str) -> wgpu::BindGroupLayout {
    let tex = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
            tex(1),
            tex(2),
            wgpu::BindGroupLayoutEntry { binding: 3, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        ],
    })
}

/// A picture for the shaders to read.
fn art_texture(device: &wgpu::Device, label: &str, size: wgpu::Extent3d) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// The backdrop shader, with a song's own scenes or without.
pub fn quad_source(song: Option<&str>) -> String {
    format!("{}\n{}", include_str!("quad.wgsl"), song.unwrap_or(include_str!("no_world.wgsl")))
}

/// The quad layout: `layout_4` plus the picture textures from binding 4 on.
fn layout_quad(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let tex = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("quad"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
            tex(1),
            tex(2),
            wgpu::BindGroupLayoutEntry { binding: 3, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            tex(4),
            tex(5),
            tex(6),
        ],
    })
}

fn bind_4(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, buf: &wgpu::Buffer, a: &wgpu::TextureView, b: &wgpu::TextureView, sampler: &wgpu::Sampler) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(a) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(b) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

#[allow(clippy::too_many_arguments)]
fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    shader: &wgpu::ShaderModule,
    vs: &str,
    fs: &str,
    format: wgpu::TextureFormat,
    instanced: bool,
    blend: bool,
) -> wgpu::RenderPipeline {
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(layout)], ..Default::default() });
    let attrs = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];
    let buffers = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Quad>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &attrs })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module: shader, entry_point: Some(vs), buffers: if instanced { &buffers } else { &[] }, compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: if blend { Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING) } else { None },
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl Gfx {
    pub fn new(window: Arc<Window>) -> Result<Gfx, String> {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window).map_err(|e| format!("Could not create a drawing surface: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            ..Default::default()
        }))
        .map_err(|e| format!("No compatible graphics adapter: {e}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { label: Some("offbeat"), ..Default::default() }))
            .map_err(|e| format!("Could not open the graphics device: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f).unwrap_or(caps.formats[0]);
        let view_format = format.remove_srgb_suffix();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 1,
            alpha_mode: caps.alpha_modes[0],
            view_formats: if view_format != format { vec![view_format] } else { vec![] },
            color_space: Default::default(),
        };

        let quad_layout = layout_quad(&device);
        let post_layout = layout_4(&device, "post");
        let quad_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("quad"), source: wgpu::ShaderSource::Wgsl(quad_source(None).into()) });
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("post"), source: wgpu::ShaderSource::Wgsl(include_str!("post.wgsl").into()) });

        let pipe_bg = pipeline(&device, &quad_layout, &quad_shader, "vs_bg", "fs_bg", HDR, false, false);
        let pipe_quad_scene = pipeline(&device, &quad_layout, &quad_shader, "vs", "fs", HDR, true, true);
        let pipe_quad_ui = pipeline(&device, &quad_layout, &quad_shader, "vs", "fs", view_format, true, true);
        let pipe_post_hdr = pipeline(&device, &post_layout, &post_shader, "vs", "fs", HDR, false, false);
        let pipe_post_final = pipeline(&device, &post_layout, &post_shader, "vs", "fs", view_format, false, false);

        let atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d { width: ATLAS as u32, height: ATLAS as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let atlas_view = atlas_tex.create_view(&Default::default());
        let art_tex = art_texture(&device, "art", wgpu::Extent3d { width: ART as u32, height: ART as u32, depth_or_array_layers: 1 });
        let art_view = art_tex.create_view(&Default::default());
        let decor_size = wgpu::Extent3d { width: crate::decor::W as u32, height: crate::decor::H as u32, depth_or_array_layers: 1 };
        let decor_tex = art_texture(&device, "decor", decor_size);
        let decor_px = crate::decor::take_pixels();
        if decor_px.len() == crate::decor::W * crate::decor::H * 4 {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &decor_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &decor_px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(crate::decor::W as u32 * 4), rows_per_image: Some(crate::decor::H as u32) },
                decor_size,
            );
        }
        drop(decor_px);
        let decor_view = decor_tex.create_view(&Default::default());
        let song_view = art_texture(&device, "song art", wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }).create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let mut gfx = Gfx {
            globals_buf: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("globals"),
                size: std::mem::size_of::<Globals>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            composite_buf: uniform_buffer(&device, &[0.0; 12]),
            inst: [inst_buffer(&device, 8192), inst_buffer(&device, 8192)],
            inst_cap: [8192, 8192],
            surface,
            device,
            queue,
            config,
            view_format,
            quad_layout,
            post_layout,
            pipe_bg,
            pipe_song: None,
            pipe_quad_scene,
            pipe_quad_ui,
            pipe_post_hdr,
            pipe_post_final,
            atlas_tex,
            atlas_view,
            art_tex,
            art_view,
            decor_view,
            song_view,
            sampler,
            targets: None,
        };
        gfx.resize(size.width, size.height);
        Ok(gfx)
    }

    fn target(&self, w: u32, h: u32) -> wgpu::TextureView {
        self.device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("target"),
                size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HDR,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default())
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            self.targets = None; // minimised: skip drawing until we have a size again
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);

        let scene = self.target(w, h);
        let mut passes: Vec<(wgpu::TextureView, wgpu::BindGroup)> = Vec::new();
        // Runs a down/up chain from the scene and returns the final half-resolution view.
        let mut chain = |levels: u32, threshold: Option<f32>| -> wgpu::TextureView {
            let mut src = scene.clone();
            let (mut sw, mut sh) = (w, h);
            let mut sizes = Vec::new();
            for l in 0..levels {
                let (dw, dh) = ((sw / 2).max(1), (sh / 2).max(1));
                let dst = self.target(dw, dh);
                let mode = if l == 0 && threshold.is_some() { 1.0 } else { 0.0 };
                let u = uniform_buffer(&self.device, &[1.0 / sw as f32, 1.0 / sh as f32, mode, threshold.unwrap_or(0.0), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
                passes.push((dst.clone(), bind_4(&self.device, &self.post_layout, &u, &src, &src, &self.sampler)));
                sizes.push((dw, dh));
                src = dst;
                sw = dw;
                sh = dh;
            }
            for l in (0..levels - 1).rev() {
                let (dw, dh) = sizes[l as usize];
                let dst = self.target(dw, dh);
                let u = uniform_buffer(&self.device, &[1.0 / sw as f32, 1.0 / sh as f32, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
                passes.push((dst.clone(), bind_4(&self.device, &self.post_layout, &u, &src, &src, &self.sampler)));
                src = dst;
                sw = dw;
                sh = dh;
            }
            src
        };
        let glass = chain(3, None);
        let bloom = chain(4, Some(0.95));
        let quad_bind = self.bind_quad(&glass);
        let composite_bind = bind_4(&self.device, &self.post_layout, &self.composite_buf, &scene, &bloom, &self.sampler);
        self.targets = Some(Targets { scene, glass, quad_bind, passes, composite_bind });
    }

    fn bind_quad(&self, glass: &wgpu::TextureView) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("quad"),
            layout: &self.quad_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.globals_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.atlas_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(glass) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&self.art_view) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&self.decor_view) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&self.song_view) },
            ],
        })
    }

    /// Takes in a song's own backdrops and artwork. The shader came with the song, so whatever
    /// is wrong with it is caught here and told, and the game goes on without it.
    fn load_song_world(&mut self, w: SongWorld) -> Result<(), String> {
        if let Some(src) = w.shader.filter(|s| self.pipe_song.as_ref().map_or(true, |p| p.0 != *s)) {
            self.pipe_song = None;
            let invalid = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let internal = self.device.push_error_scope(wgpu::ErrorFilter::Internal);
            let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("song world"), source: wgpu::ShaderSource::Wgsl(quad_source(Some(&src)).into()) });
            let pipe = pipeline(&self.device, &self.quad_layout, &shader, "vs_bg", "fs_bg", HDR, false, false);
            let failed = pollster::block_on(internal.pop());
            if let Some(e) = pollster::block_on(invalid.pop()).or(failed) {
                return Err(format!("scene.wgsl: {e}"));
            }
            self.pipe_song = Some((src, pipe));
        }
        if w.rows > 0 && w.pixels.len() == crate::decor::W * w.rows * crate::decor::CELL * 4 {
            let size = wgpu::Extent3d { width: crate::decor::W as u32, height: (w.rows * crate::decor::CELL) as u32, depth_or_array_layers: 1 };
            let tex = art_texture(&self.device, "song art", size);
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &w.pixels,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.width * 4), rows_per_image: Some(size.height) },
                size,
            );
            self.song_view = tex.create_view(&Default::default());
            if let Some(glass) = self.targets.as_ref().map(|t| t.glass.clone()) {
                let bind = self.bind_quad(&glass);
                self.targets.as_mut().unwrap().quad_bind = bind;
            }
        }
        Ok(())
    }

    fn upload(&mut self, slot: usize, quads: &[Quad]) {
        if quads.len() > self.inst_cap[slot] {
            self.inst_cap[slot] = quads.len().next_power_of_two();
            self.inst[slot] = inst_buffer(&self.device, self.inst_cap[slot]);
        }
        if !quads.is_empty() {
            self.queue.write_buffer(&self.inst[slot], 0, bytemuck::cast_slice(quads));
        }
    }

    /// Draws and clears the canvas.
    pub fn render(&mut self, cv: &mut Canvas, fp: FrameParams) {
        if let Some(w) = cv.song_world.take() {
            cv.song_world_failed = self.load_song_world(w).err();
        }
        if self.targets.is_none() {
            cv.world.clear();
            cv.ui.clear();
            return;
        }
        if cv.text.dirty {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.atlas_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &cv.text.pixels,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ATLAS as u32), rows_per_image: Some(ATLAS as u32) },
                wgpu::Extent3d { width: ATLAS as u32, height: ATLAS as u32, depth_or_array_layers: 1 },
            );
            cv.text.dirty = false;
        }
        if let Some(px) = cv.art.take().filter(|p| p.len() == ART * ART * 4) {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.art_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ART as u32 * 4), rows_per_image: Some(ART as u32) },
                wgpu::Extent3d { width: ART as u32, height: ART as u32, depth_or_array_layers: 1 },
            );
        }
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        let th = crate::theme::cur();
        let wd = fp.world.unwrap_or(World { scene: th.scene, pal: th.bg, prev_scene: th.scene, prev_pal: th.bg, wipe: 1.0, kick: 0.0, angle: 0.0, zoom: 1.0, snap: 0.0, drop_age: 99.0, story: [0.0; 4], hits: NO_HITS });
        let mut globals = Globals { screen: [w, h], time: fp.time, energy: fp.energy, pulse: fp.pulse, mood: fp.horizon, scale: cv.scale, pad: fp.progress, pal: wd.pal.map(hex), prev: wd.prev_pal.map(hex), world: [wd.wipe, wd.kick, wd.angle, wd.zoom], story: wd.story, hits: wd.hits };
        globals.pal[0][3] = wd.scene as f32;
        globals.prev[0][3] = wd.prev_scene as f32;
        globals.prev[1][3] = wd.snap;
        globals.prev[2][3] = wd.drop_age;
        globals.prev[3][3] = if fp.world.is_some() { 1.0 } else { 0.0 };
        self.queue.write_buffer(&self.globals_buf, 0, bytemuck::bytes_of(&globals));
        self.queue.write_buffer(&self.composite_buf, 0, bytemuck::cast_slice(&[1.0 / w, 1.0 / h, 3.0, fp.bloom, fp.pulse, fp.flicker, fp.zoom, fp.tear, fp.roll, fp.steady, 0.0, 0.0]));
        let (nw, nu) = (cv.world.len() as u32, cv.ui.len() as u32);
        let world = std::mem::take(&mut cv.world);
        let ui = std::mem::take(&mut cv.ui);
        self.upload(0, &world);
        self.upload(1, &ui);
        // Hand the allocations back for the next frame.
        cv.world = world;
        cv.ui = ui;
        cv.world.clear();
        cv.ui.clear();

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            _ => return,
        };
        let frame_view = frame.texture.create_view(&wgpu::TextureViewDescriptor { format: Some(self.view_format), ..Default::default() });
        let t = self.targets.as_ref().unwrap();
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let att = attach(&t.scene);
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("scene"), color_attachments: &att, ..Default::default() });
            rp.set_bind_group(0, &t.quad_bind, &[]);
            let own = wd.scene.max(wd.prev_scene) >= crate::story::FIRST_SCENE;
            rp.set_pipeline(self.pipe_song.as_ref().filter(|_| own).map_or(&self.pipe_bg, |p| &p.1));
            rp.draw(0..3, 0..1);
            if nw > 0 {
                rp.set_pipeline(&self.pipe_quad_scene);
                rp.set_vertex_buffer(0, self.inst[0].slice(..));
                rp.draw(0..6, 0..nw);
            }
        }
        for (view, bind) in &t.passes {
            let att = attach(view);
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("blur"), color_attachments: &att, ..Default::default() });
            rp.set_pipeline(&self.pipe_post_hdr);
            rp.set_bind_group(0, bind, &[]);
            rp.draw(0..3, 0..1);
        }
        {
            let att = attach(&frame_view);
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("final"), color_attachments: &att, ..Default::default() });
            rp.set_pipeline(&self.pipe_post_final);
            rp.set_bind_group(0, &t.composite_bind, &[]);
            rp.draw(0..3, 0..1);
            if nu > 0 {
                rp.set_pipeline(&self.pipe_quad_ui);
                rp.set_bind_group(0, &t.quad_bind, &[]);
                rp.set_vertex_buffer(0, self.inst[1].slice(..));
                rp.draw(0..6, 0..nu);
            }
        }
        self.queue.submit([enc.finish()]);
        self.queue.present(frame);
    }
}
