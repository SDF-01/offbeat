// Instanced SDF shapes, liquid glass panels, text glyphs, notes, and the animated backdrop.

struct Globals {
    screen: vec2<f32>,
    time: f32,
    energy: f32,
    pulse: f32,
    mood: f32,
    scale: f32,
    pad: f32,
    pal: array<vec4<f32>, 4>,
    prev: array<vec4<f32>, 4>,
    world: vec4<f32>, // wipe, kick, camera turn, camera zoom
    story: vec4<f32>, // seconds in this section, its strength, last accent, strength of the last section
    hits: array<vec4<f32>, 8>, // latest notes: x 0..1, age in seconds, strength, pitch 0..1
};

@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var glass_tex: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;
@group(0) @binding(4) var art: texture_2d<f32>;
@group(0) @binding(5) var decor: texture_2d<f32>;
@group(0) @binding(6) var song_art: texture_2d<f32>;

struct Inst {
    @location(0) pos: vec2<f32>,
    @location(1) half: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) color2: vec4<f32>,
    @location(4) uv: vec4<f32>,
    @location(5) p: vec4<f32>, // radius, softness, border, kind
    @location(6) q: vec4<f32>, // additive, shear, rotation, extra
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) half: vec2<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) color2: vec4<f32>,
    @location(4) @interpolate(flat) uv: vec4<f32>,
    @location(5) @interpolate(flat) p: vec4<f32>,
    @location(6) @interpolate(flat) q: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, i: Inst) -> VOut {
    var cs = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0));
    let c = cs[vi];
    var pad = i.p.y + 1.5;
    if (u32(i.p.w + 0.5) == 2u) { pad = 0.0; }
    let local = c * (i.half + vec2<f32>(pad));
    var w = vec2<f32>(local.x - local.y * i.q.y, local.y);
    let cr = cos(i.q.z);
    let sr = sin(i.q.z);
    w = vec2<f32>(w.x * cr - w.y * sr, w.x * sr + w.y * cr);
    let world = i.pos + w;
    var o: VOut;
    o.clip = vec4<f32>(world.x / G.screen.x * 2.0 - 1.0, 1.0 - world.y / G.screen.y * 2.0, 0.0, 1.0);
    o.local = local;
    o.half = i.half;
    o.color = i.color;
    o.color2 = i.color2;
    o.uv = i.uv;
    o.p = i.p;
    o.q = i.q;
    return o;
}

fn sd_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs(v: VOut) -> @location(0) vec4<f32> {
    let kind = u32(v.p.w + 0.5);
    let r = min(v.p.x, min(v.half.x, v.half.y));
    let d = sd_box(v.local, v.half, r);
    let t = clamp(v.local.y / max(v.half.y, 0.001) * 0.5 + 0.5, 0.0, 1.0);
    var col = mix(v.color, v.color2, t);
    var a = 0.0;
    let soft = v.p.y;
    let border = v.p.z;

    if (kind == 0u) {
        // Solid, stroked, or soft-edged rounded rectangle.
        if (border > 0.0) {
            a = clamp(0.5 - (abs(d + border * 0.5) - border * 0.5), 0.0, 1.0);
        } else if (soft > 0.0) {
            let k = clamp(1.0 - max(d, 0.0) / soft, 0.0, 1.0);
            a = k * k;
        } else {
            a = clamp(0.5 - d, 0.0, 1.0);
        }
    } else if (kind == 1u) {
        // Liquid glass: refract the blurred scene at the bezel, add rim light and sheen.
        let bezel = min(26.0 * G.scale, min(v.half.x, v.half.y));
        let edge = clamp(1.0 + d / bezel, 0.0, 1.0);
        let qq = abs(v.local) - v.half + vec2<f32>(r);
        var n = vec2<f32>(0.0, 1.0);
        if (qq.x > 0.0 && qq.y > 0.0) {
            n = normalize(qq);
        } else if (qq.x > qq.y) {
            n = vec2<f32>(1.0, 0.0);
        }
        n = n * sign(v.local);
        let bend = edge * edge * edge;
        let px = v.clip.xy;
        let uv0 = (px - n * bend * 46.0 * G.scale) / G.screen;
        let ca = n * bend * 7.0 * G.scale / G.screen;
        let cr = textureSampleLevel(glass_tex, samp, uv0 - ca, 0.0).r;
        let cg = textureSampleLevel(glass_tex, samp, uv0, 0.0).g;
        let cb = textureSampleLevel(glass_tex, samp, uv0 + ca, 0.0).b;
        var base = min(vec3<f32>(cr, cg, cb), vec3<f32>(1.4));
        // Frost: lift and tint what is behind the pane.
        base = base * (1.0 - v.color.a * 0.55) + v.color.rgb * v.color.a;
        base = base + vec3<f32>(0.085) * (1.0 - t) * (1.0 - t);
        let rim = smoothstep(-2.4 * G.scale, -0.3, d);
        let ldir = normalize(vec2<f32>(-0.45, -0.9));
        let lit = pow(max(dot(n, ldir), 0.0), 1.4) + 0.4 * pow(max(dot(n, -ldir), 0.0), 2.0) + 0.14;
        base = base + vec3<f32>(1.0, 0.97, 1.0) * rim * lit * v.color2.a;
        // Soft caustic band just inside the bezel.
        base = base + vec3<f32>(0.5, 0.6, 1.0) * bend * (1.0 - bend) * 0.22 * v.color2.a;
        base = base * (1.0 - 0.12 * bend);
        col = vec4<f32>(base, v.q.w);
        a = clamp(0.5 - d, 0.0, 1.0);
    } else if (kind == 2u) {
        let uvm = v.local / v.half * 0.5 + 0.5;
        a = textureSampleLevel(atlas, samp, mix(v.uv.xy, v.uv.zw, uvm), 0.0).r;
        if (v.q.w > 0.5) {
            // Holographic text: scanlines and a faint flicker.
            a = a * (0.72 + 0.28 * sin(v.clip.y * 1.7 / G.scale + G.time * 7.0)) * (0.92 + 0.08 * sin(G.time * 47.0));
        }
    } else if (kind == 3u) {
        // Falling note: lit core, bright rim, gloss stripe, shimmer while sounding.
        a = clamp(0.5 - d, 0.0, 1.0);
        let energy = v.q.w;
        var c = mix(v.color.rgb, v.color2.rgb, t);
        let rimn = smoothstep(-3.5 * G.scale, -0.4, d);
        let xn = v.local.x / max(v.half.x, 0.001);
        let core = exp(-xn * xn * 2.2);
        c = c * (0.5 + 0.75 * core) + vec3<f32>(1.0) * rimn * 0.5;
        let stripe = clamp(1.0 - abs((xn + 0.45) / 0.22), 0.0, 1.0);
        c = c + vec3<f32>(stripe * 0.16);
        let sh = 0.5 + 0.5 * sin(v.local.y * 0.09 / G.scale + G.time * 16.0);
        if (v.uv.x > 0.5) {
            // Ornate: a dark glass bar carrying a luminous lattice of interlaced arcs.
            let base = mix(v.color.rgb, v.color2.rgb, t);
            let su = max(v.half.x, 0.001);
            let pp = vec2<f32>(v.local.x / su, (v.local.y + v.half.y) / su);
            let cq = vec2<f32>(pp.x, (fract(pp.y * 0.5) - 0.5) * 2.0);
            let lw = max(0.10, 1.3 * G.scale / su);
            let a1 = abs(length(cq - vec2<f32>(-1.0, 0.0)) - 0.95);
            let a2 = abs(length(cq - vec2<f32>(1.0, 0.0)) - 0.95);
            let a3 = abs(length(cq - vec2<f32>(0.0, 1.0)) - 0.55);
            let a4 = abs(length(cq - vec2<f32>(0.0, -1.0)) - 0.55);
            var pat = max(max(smoothstep(lw, 0.0, a1), smoothstep(lw, 0.0, a2)), max(smoothstep(lw, 0.0, a3), smoothstep(lw, 0.0, a4)));
            pat = max(pat, smoothstep(0.20, 0.08, length(cq)));
            let edge = smoothstep(-3.0 * G.scale, -0.9 * G.scale, d);
            c = base * 0.20 + mix(base, vec3<f32>(1.0), 0.7) * (pat * 0.85 + edge * 1.25);
        }
        c = c * (1.0 + energy * (1.3 + 0.9 * sh));
        col = vec4<f32>(c, v.color.a);
    } else if (kind == 4u) {
        // Light beam rising from the bottom edge.
        let x = max(1.0 - abs(v.local.x) / max(v.half.x, 0.001), 0.0);
        a = pow(x, 1.5) * pow(t, 2.2);
        col = v.color;
    } else if (kind == 7u) {
        // Picture (cover art), stretched over the rectangle and tinted.
        let uv = clamp(v.local / max(v.half, vec2<f32>(0.001)) * 0.5 + vec2<f32>(0.5), vec2<f32>(0.0), vec2<f32>(1.0));
        let px = textureSampleLevel(art, samp, uv, 0.0);
        a = clamp(0.5 - d, 0.0, 1.0);
        col = vec4<f32>(px.rgb * v.color.rgb, v.color.a);
    } else if (kind == 8u) {
        // Decoration art: one atlas cell (uv = x, y, w, h), tinted.
        let f = clamp(v.local / max(v.half, vec2<f32>(0.001)) * 0.5 + vec2<f32>(0.5), vec2<f32>(0.0), vec2<f32>(1.0));
        let px = textureSampleLevel(decor, samp, v.uv.xy + f * v.uv.zw, 0.0);
        a = px.a * step(abs(v.local.x), v.half.x) * step(abs(v.local.y), v.half.y);
        col = vec4<f32>(px.rgb * v.color.rgb * 1.6, v.color.a);
    } else if (kind == 9u) {
        // The same, from the artwork a song brought with it.
        let f = clamp(v.local / max(v.half, vec2<f32>(0.001)) * 0.5 + vec2<f32>(0.5), vec2<f32>(0.0), vec2<f32>(1.0));
        let px = textureSampleLevel(song_art, samp, v.uv.xy + f * v.uv.zw, 0.0);
        a = px.a * step(abs(v.local.x), v.half.x) * step(abs(v.local.y), v.half.y);
        col = vec4<f32>(px.rgb * v.color.rgb * 1.6, v.color.a);
    } else if (kind == 6u) {
        // Holographic panel: scanlines, a travelling sweep, grid ticks and a lit edge.
        let inside = clamp(0.5 - d, 0.0, 1.0);
        let edge = smoothstep(-2.6 * G.scale, -0.4, d);
        let scan = 0.5 + 0.5 * sin(v.clip.y * 1.7 / G.scale + G.time * 7.0);
        let sweep_at = fract(G.time * 0.33 + v.q.w) * 2.2 - 0.6;
        let sweep = exp(-(sweep_at - t) * (sweep_at - t) * 70.0);
        let grid = step(0.95, fract(v.local.x / (24.0 * G.scale)));
        let flick = 0.88 + 0.12 * sin(G.time * 41.0 + v.q.w * 17.0);
        a = inside * (0.10 + 0.14 * scan + 0.45 * sweep + 0.10 * grid + 0.95 * edge) * flick;
        col = mix(v.color, v.color2, t);
    } else {
        // Radial spark.
        let k = clamp(1.0 - length(v.local / max(v.half, vec2<f32>(0.001))), 0.0, 1.0);
        a = k * k * (0.6 + 0.4 * k);
        col = mix(v.color2, v.color, k);
    }

    a = a * col.a;
    return vec4<f32>(col.rgb * a, a * (1.0 - v.q.x));
}

// ---------- Backdrop ----------

@vertex
fn vs_bg(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vi & 1u) * 4 - 1);
    let y = f32(i32(vi >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x), mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < 4; i = i + 1) {
        v = v + a * vnoise(q);
        q = q * 2.03 + vec2<f32>(7.1, 3.3);
        a = a * 0.5;
    }
    return v;
}

fn stars(q: vec2<f32>, t: f32) -> f32 {
    var s = 0.0;
    for (var l = 0; l < 3; l = l + 1) {
        let sc = 48.0 + 38.0 * f32(l);
        let g = q * sc + vec2<f32>(17.0 * f32(l));
        let cell = floor(g);
        let h = hash(cell);
        if (h > 0.955) {
            let c = vec2<f32>(hash(cell + vec2<f32>(1.3, 0.0)), hash(cell + vec2<f32>(0.0, 2.7))) * 0.6 + vec2<f32>(0.2);
            let tw = 0.55 + 0.45 * sin(t * (0.8 + h * 5.0) + h * 60.0);
            s = s + smoothstep(0.11, 0.0, length(fract(g) - c)) * tw * (0.35 + 0.65 * fract(h * 77.0));
        }
    }
    return s;
}

// Drifting motes: petals falling (dir = 1) or embers rising (dir = -1).
fn motes(q: vec2<f32>, t: f32, dir: f32) -> f32 {
    var s = 0.0;
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let sc = 5.0 + 3.0 * fl;
        let g = vec2<f32>(q.x * sc + sin(t * 0.35 + fl * 2.0 + q.y * 3.0) * 0.35, q.y * sc - dir * t * (0.55 + 0.25 * fl));
        let cell = floor(g);
        let h = hash(cell + vec2<f32>(fl * 31.0));
        if (h > 0.55) {
            let c = vec2<f32>(hash(cell + vec2<f32>(4.1, fl)), hash(cell + vec2<f32>(fl, 9.3))) * 0.6 + vec2<f32>(0.2);
            let ang = t * (0.8 + h) + h * 30.0;
            let rel = fract(g) - c;
            let rr = vec2<f32>(rel.x * cos(ang) - rel.y * sin(ang), rel.x * sin(ang) + rel.y * cos(ang));
            let stretch = mix(1.0, 2.4, step(0.0, dir));
            s = s + smoothstep(0.085, 0.03, length(rr * vec2<f32>(1.0, stretch))) * (0.35 + 0.65 * h) * (0.6 + 0.4 * sin(t * 3.0 * h + h * 9.0));
        }
    }
    return s;
}

// Lights of the world being drawn (the current one, or the one being wiped away).
var<private> P: array<vec4<f32>, 4>;
// For a song's own backdrops: seconds in this section, its strength 0..1, last accent 0..1 (decaying).
var<private> ST: vec3<f32>;

fn rot(v: vec2<f32>, a: f32) -> vec2<f32> {
    return vec2<f32>(v.x * cos(a) - v.y * sin(a), v.x * sin(a) + v.y * cos(a));
}

// One backdrop. `q` is aspect-corrected (x 0..aspect, y 0..1), `uv` the same in 0..1.
fn scene_col(scene: u32, uv_in: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32, prog: f32) -> vec3<f32> {
    // The camera can turn past the screen's edges; keep gradients defined there.
    let uv = clamp(uv_in, vec2<f32>(0.0), vec2<f32>(1.0));
    if (scene >= 10u) { return story_scene(scene, uv, q, aspect, t); }
    var col = vec3<f32>(0.0);
    let K = G.world.y;
    let c = q - vec2<f32>(aspect * 0.5, 0.5);
    let r = length(c);
    let a = atan2(c.y, c.x);
    if (scene == 5u) {
        // Tunnel: hexagon rings rushing toward the camera; kicks shove them forward.
        let seg = 1.0471976;
        let aa = abs(fract(a / seg + 0.5) - 0.5) * seg;
        let rh = max(r * cos(aa), 0.002);
        let z = 0.75 / rh + t * (1.6 + 2.6 * G.energy) + K * 0.6;
        let band = pow(1.0 - abs(fract(z) * 2.0 - 1.0), 14.0);
        let checker = step(0.5, fract(floor(z) * 0.5 + floor((a + 3.14159) / seg) * 0.5));
        let ring_col = mix(P[0].rgb, P[1].rgb, step(0.5, fract(floor(z) * 0.5)));
        let fade = smoothstep(0.015, 0.22, rh);
        col = P[2].rgb * (0.10 + 0.25 * checker * fade) * (1.0 + r) + ring_col * band * fade * (0.7 + 0.9 * K);
        let spokes = pow(abs(cos(a * 3.0 + t * 0.25)), 80.0) * smoothstep(0.05, 0.6, r);
        col = col + P[1].rgb * spokes * 0.22;
        col = col + P[3].rgb * exp(-r * 9.0) * (0.35 + 0.6 * K);
        return col;
    }
    if (scene == 6u) {
        // Kaleidoscope: mirrored ink that turns with the music.
        let n = 0.7853982;
        let am = abs(fract((a + t * 0.05) / n) - 0.5) * n;
        let pp = vec2<f32>(cos(am), sin(am)) * r;
        let f = fbm(pp * 3.2 + vec2<f32>(t * 0.09, -t * 0.06));
        let petal = smoothstep(0.5, 0.78, f);
        col = mix(P[2].rgb * 0.12, P[0].rgb * 0.8, petal * 0.7);
        col = col + P[1].rgb * pow(0.5 + 0.5 * sin(r * 22.0 - t * 1.6 - K * 4.0), 10.0) * (0.25 + 0.5 * K);
        col = col + P[3].rgb * smoothstep(0.02, 0.0, abs(f - 0.62)) * 0.35;
        col = col * exp(-r * 1.1);
        return col;
    }
    if (scene == 7u) {
        // Skyline: a striped sun behind three rows of towers whose windows blink on the beat.
        col = mix(P[2].rgb * 0.15, mix(P[0].rgb, P[3].rgb, 0.4) * 0.55, pow(uv.y, 2.2));
        let sc = vec2<f32>(aspect * 0.5, 0.62);
        let sd = length(q - sc);
        let stripes = step(0.35, fract(uv.y * 26.0 - t * 0.4)) + step(uv.y, 0.55);
        col = col + P[3].rgb * smoothstep(0.24, 0.235, sd) * min(stripes, 1.0) * 0.9;
        col = col + P[0].rgb * exp(-sd * 5.0) * 0.25;
        col = col + vec3<f32>(0.86, 0.9, 1.0) * stars(q, t) * smoothstep(0.6, 0.2, uv.y) * 0.5;
        for (var l = 0; l < 3; l = l + 1) {
            let fl = f32(l);
            let wd = 9.0 + 7.0 * fl;
            let x = q.x * wd + t * (0.15 + 0.35 * fl) + fl * 13.0;
            let cell = floor(x);
            let top = 1.0 - (0.18 + 0.16 * fl) - 0.22 * hash(vec2<f32>(cell, fl)) * (1.0 - 0.3 * fl);
            if (uv.y > top) {
                let shade = 0.02 + 0.025 * fl;
                var b = P[2].rgb * shade;
                let wx = fract(x) * 6.0;
                let wy = (uv.y - top) * (60.0 - 12.0 * fl);
                let win = step(0.35, fract(wx)) * step(0.4, fract(wy)) * step(0.15, fract(x)) * step(fract(x), 0.85);
                let hw = hash(vec2<f32>(floor(wx) + cell * 7.0, floor(wy) + fl * 3.0));
                let lit = step(0.72 - 0.25 * K, hw);
                b = b + mix(P[1].rgb, P[3].rgb, hw) * win * lit * (0.25 + 0.2 * fl + 0.5 * K);
                col = b;
            }
        }
        return col;
    }
    if (scene == 8u) {
        // Orbits: moons circle a bright core on tilted rings.
        col = mix(P[2].rgb * 0.06, P[2].rgb * 0.35, pow(uv.y, 1.5));
        col = col + vec3<f32>(0.86, 0.9, 1.0) * stars(q, t) * 0.7;
        let e = vec2<f32>(c.x, c.y * 2.4);
        let er = length(e);
        col = col + P[3].rgb * (exp(-r * 14.0) * (1.2 + 1.5 * K) + exp(-r * 4.0) * 0.18);
        for (var i = 0; i < 4; i = i + 1) {
            let fi = f32(i);
            let rad = 0.16 + 0.11 * fi;
            col = col + mix(P[0].rgb, P[1].rgb, fi / 3.0) * smoothstep(0.004, 0.0, abs(er - rad)) * (0.25 + 0.3 * K);
            let ang = t * (0.5 - 0.09 * fi) * select(1.0, -1.0, i % 2 == 1) + fi * 1.7;
            let mp = vec2<f32>(cos(ang) * rad, sin(ang) * rad / 2.4);
            let md = length(c - mp);
            col = col + mix(P[1].rgb, P[0].rgb, fi / 3.0) * (smoothstep(0.018 - 0.002 * fi, 0.012 - 0.002 * fi, md) * 1.2 + exp(-md * 30.0) * 0.3);
        }
        return col;
    }
    if (scene == 9u) {
        // Tide: glowing swell lines under a low moon.
        col = mix(P[2].rgb * 0.08, P[2].rgb * 0.45, pow(uv.y, 1.3));
        col = col + vec3<f32>(0.86, 0.9, 1.0) * stars(q, t) * smoothstep(0.55, 0.15, uv.y) * 0.8;
        let mc = vec2<f32>(aspect * (0.3 + 0.4 * prog), 0.3);
        let md = length(q - mc);
        col = col + P[3].rgb * (smoothstep(0.07, 0.066, md) * 0.9 + exp(-md * 8.0) * 0.2);
        for (var i = 0; i < 16; i = i + 1) {
            let fi = f32(i);
            let y = 0.5 + fi * 0.034 + 0.018 * (1.0 + fi * 0.15) * sin(q.x * (3.0 - fi * 0.08) + t * (0.6 + 0.05 * fi) + fi * 0.7) * (1.0 + 1.5 * K);
            let glowv = exp(-abs(uv.y - y) * (420.0 - fi * 14.0));
            let reflect = exp(-abs(q.x - mc.x) * 6.0) * 0.6;
            col = col + mix(P[0].rgb, P[1].rgb, fi / 15.0) * glowv * (0.35 + reflect + 0.4 * K);
        }
        return col;
    }
    if (scene == 0u) {
        // Drifting colour fields.
        col = mix(vec3<f32>(0.030, 0.018, 0.090), vec3<f32>(0.085, 0.030, 0.150), uv.y) * 0.55 + P[2].rgb * (0.015 + 0.035 * uv.y);
        let boost = 0.34 + 0.16 * G.energy + 0.06 * G.pulse;
        for (var i = 0; i < 4; i = i + 1) {
            let f = f32(i);
            let c = vec2<f32>((0.5 + 0.42 * sin(t * (0.07 + 0.023 * f) + f * 2.1)) * aspect, 0.5 + 0.40 * cos(t * (0.06 + 0.019 * f) + f * 1.3));
            let dd = q - c;
            col = col + P[i].rgb * exp(-dot(dd, dd) * (3.2 - 0.4 * f)) * boost;
        }
        col = col + vec3<f32>(0.8, 0.85, 1.0) * stars(q, t) * 0.5;
    } else {
        // A night that unfolds with the song: the moon crosses the sky and fills,
        // meteors answer the combo, and the horizon warms toward the last bars.
        let deep = P[2].rgb;
        col = mix(deep * 0.10, deep * 0.55 + vec3<f32>(0.004, 0.006, 0.014), pow(uv.y, 1.4));
        let haze = fbm(q * 2.2 + vec2<f32>(t * 0.006, 0.0));
        col = col + P[1].rgb * haze * haze * 0.16;
        col = col + vec3<f32>(0.86, 0.90, 1.0) * stars(q, t) * (0.85 + 0.3 * G.pulse);

        // Moon (an eclipsed sun in the ember scene).
        let big = scene == 2u;
        let rad = mix(0.085, 0.13, f32(big));
        let mc = vec2<f32>((0.13 + 0.74 * prog) * aspect, 0.34 - 0.20 * sin(prog * 3.14159));
        let md = length(q - mc);
        let disc = smoothstep(rad, rad - 0.004, md);
        var lit = disc;
        if (scene == 3u) {
            lit = 0.0;
            let corona = exp(-abs(md - rad) * (38.0 - 22.0 * prog)) * (0.7 + 0.5 * prog + 0.4 * G.pulse);
            let rays = 0.75 + 0.25 * sin(atan2(q.y - mc.y, q.x - mc.x) * 14.0 + t * 0.6);
            col = col * (1.0 - disc) + P[0].rgb * corona * rays * 1.5 + P[3].rgb * exp(-md * 5.0) * 0.20;
        } else {
            if (!big) {
                let off = rad * (0.45 + 1.75 * prog);
                lit = disc * (1.0 - smoothstep(rad * 1.03, rad * 0.97, length(q - mc - vec2<f32>(off, -off * 0.2))));
            }
            let surface = 0.80 + 0.20 * fbm(q * 34.0) - 0.10 * fbm(q * 90.0);
            let moon_col = mix(vec3<f32>(0.93, 0.95, 1.0), P[0].rgb, 0.25);
            col = col * (1.0 - disc * 0.9) + moon_col * lit * surface * 1.15;
            col = col + P[0].rgb * (exp(-md * md * 40.0) * 0.30 + exp(-md * 7.0) * 0.10) * (0.5 + 0.5 * prog + 0.3 * G.pulse);
        }

        // Thin cloud drifting past.
        let cl = fbm(vec2<f32>(q.x * 1.5 - t * 0.014, q.y * 5.0 + 3.0));
        col = col + P[0].rgb * smoothstep(0.52, 0.9, cl) * 0.075;

        // Aurora: always in the aurora scene, otherwise earned by the combo.
        let au = mix(0.55 * G.energy * G.energy, 0.75 + 0.4 * G.energy, f32(scene == 4u));
        if (au > 0.01) {
            let y0 = 0.20 + 0.07 * sin(q.x * 2.1 + t * 0.13) + 0.035 * sin(q.x * 5.3 - t * 0.21);
            let band = exp(-pow((uv.y - y0) / 0.10, 2.0)) * (0.45 + 0.55 * sin(q.x * 34.0 + t * 0.5 + fbm(q * 3.0) * 9.0));
            col = col + mix(P[0].rgb, P[1].rgb, 0.5 + 0.5 * sin(q.x * 1.7 + t * 0.1)) * max(band, 0.0) * au * 0.42;
        }

        // Meteors.
        let slot = floor(t / 4.0);
        let ph = fract(t / 4.0);
        if (hash(vec2<f32>(slot, 3.0)) < 0.30 + 0.6 * G.energy) {
            let dir = normalize(vec2<f32>(-0.85, 0.42));
            let head = vec2<f32>(hash(vec2<f32>(slot, 5.0)) * aspect + 0.3, hash(vec2<f32>(slot, 9.0)) * 0.35) + dir * ph * 1.6;
            let rel = q - head;
            let along = -dot(rel, dir);
            let perp = length(rel + dir * along);
            if (along > 0.0 && along < 0.22) {
                col = col + vec3<f32>(1.0, 0.97, 0.9) * (1.0 - along / 0.22) * smoothstep(0.0035, 0.0, perp) * (1.0 - ph) * 1.6;
            }
        }

        if (scene == 2u) {
            col = col + mix(P[0].rgb, vec3<f32>(1.0), 0.35) * motes(q, t, 1.0) * 0.55;
        }
        if (scene == 3u) {
            col = col + mix(P[0].rgb, P[3].rgb, 0.5) * motes(q, t, -1.0) * 0.9;
        }
        // Dawn gathers under the last bars.
        col = col + P[3].rgb * smoothstep(0.78, 1.0, prog) * pow(uv.y, 2.5) * 0.45;
    }
    return col;
}

// Beat decorations over every world: light rays on kicks, tumbling shapes, screentone,
// colour inversions on snares, and shock rings and a speed burst on drops.
fn chaos(base: vec3<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    var col = base;
    let K = G.world.y;
    let snap = G.prev[1].a;
    let da = G.prev[2].a;
    let E = G.energy;
    let c = q - vec2<f32>(aspect * 0.5, 0.5);
    let r = length(c);
    let a = atan2(c.y, c.x);
    // Rays that flare on every kick.
    let rays = pow(abs(sin(a * 9.0 + t * 0.4)), 24.0) * smoothstep(0.05, 0.5, r) * exp(-r * 1.2);
    col = col + G.pal[0].rgb * rays * K * K * 0.7;
    // Tumbling outlined shapes: triangles, squares and hexagons, more of them when it is loud.
    for (var i = 0; i < 9; i = i + 1) {
        let fi = f32(i);
        let h1 = hash(vec2<f32>(fi, 1.7));
        let h2 = hash(vec2<f32>(fi, 8.3));
        if (h1 > 0.25 + 0.6 * (1.0 - E)) { continue; }
        let orbit = 0.25 + 0.55 * h2;
        let ang = t * (0.15 + 0.3 * h1) * select(1.0, -1.0, i % 2 == 0) + fi * 2.4;
        let pc = vec2<f32>(cos(ang) * orbit * aspect * 0.6, sin(ang) * orbit * 0.45);
        let size = (0.035 + 0.05 * h2) * (1.0 + 0.6 * K);
        let lp = rot(c - pc, t * (0.8 + h1 * 2.0) * select(1.0, -1.0, i % 3 == 0));
        let n = 3.0 + floor(h2 * 3.0) + select(0.0, 1.0, h2 > 0.66);
        let seg = 6.2831853 / n;
        let la = atan2(lp.y, lp.x);
        let dd = length(lp) * cos(abs(fract(la / seg + 0.5) - 0.5) * seg);
        let edge = smoothstep(0.004, 0.0, abs(dd - size));
        col = col + mix(G.pal[1].rgb, G.pal[3].rgb, h1) * edge * (0.45 + 0.8 * K);
    }
    // Screentone dots in the corners, swelling with the beat.
    let cell = q * 70.0;
    let dot = length(fract(cell) - vec2<f32>(0.5));
    let corner = smoothstep(0.35, 0.75, r);
    col = col + G.pal[1].rgb * smoothstep(0.22 + 0.2 * K, 0.12 + 0.2 * K, dot) * corner * (0.05 + 0.18 * K) * (0.5 + E);
    // Snares swap the backdrop's colours for a blink.
    if (snap > 0.25) {
        col = mix(col, col.gbr * 2.2 + G.pal[1].rgb * 0.12, smoothstep(0.25, 0.9, snap) * 0.8);
    }
    // Drops: rings race outward, a speed burst streaks past, warning stripes sweep through.
    if (da < 2.0) {
        let life = 1.0 - da / 2.0;
        for (var k = 0; k < 3; k = k + 1) {
            let rr = da * (0.9 + 0.45 * f32(k)) - 0.05 * f32(k);
            col = col + mix(G.pal[0].rgb, vec3<f32>(1.0), 0.3) * exp(-abs(r - rr) * 55.0) * life * 1.3;
        }
        let lane = floor((a + 3.14159) * 40.0);
        let lh = hash(vec2<f32>(lane, 4.0));
        let streak = fract(r * 2.0 - da * 5.0 - lh * 3.0);
        col = col + G.pal[3].rgb * step(0.65, lh) * pow(streak, 10.0) * smoothstep(0.1, 0.6, r) * life * 1.2;
        let stripe = step(0.5, fract((q.x + q.y) * 9.0 - t * 3.0));
        let band = smoothstep(0.08, 0.0, abs(q.y - (1.2 - da * 0.9)));
        col = mix(col, mix(G.pal[0].rgb, vec3<f32>(0.02), stripe), band * life * 0.6);
    }
    return col;
}

@fragment
fn fs_bg(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let uv0 = p.xy / G.screen;
    let aspect = G.screen.x / G.screen.y;
    let t = G.time;
    let prog = clamp(G.pad, 0.0, 1.0);
    // Backdrop camera: each section turns and zooms the world slowly; drops swing it.
    let ctr = vec2<f32>(aspect * 0.5, 0.5);
    var qc = rot(vec2<f32>(uv0.x * aspect, uv0.y) - ctr, G.world.z) / max(G.world.w, 0.2) + ctr;
    let scene = u32(G.pal[0].a + 0.5);
    var shine = 0.0;
    if (scene >= 10u) {
        let b = story_bend(qc, scene, aspect, t);
        qc = b.xy;
        shine = b.z;
    }
    let uvc = vec2<f32>(qc.x / aspect, qc.y);
    for (var i = 0; i < 4; i = i + 1) { P[i] = G.pal[i]; }
    ST = G.story.xyz;
    var col = scene_col(scene, uvc, qc, aspect, t, prog);
    let wipe = G.world.x;
    if (wipe < 0.999) {
        // The new world opens out of the centre over the old one.
        for (var i = 0; i < 4; i = i + 1) { P[i] = G.prev[i]; }
        ST = vec3<f32>(60.0, G.story.w, G.story.z);
        let old = scene_col(u32(G.prev[0].a + 0.5), uvc, qc, aspect, t, prog);
        let e = 1.0 - pow(1.0 - wipe, 3.0);
        let rad = e * (length(vec2<f32>(aspect, 1.0)) * 0.5 + 0.05);
        let d = length(vec2<f32>(uv0.x * aspect, uv0.y) - ctr);
        let m = smoothstep(rad, rad - 0.03, d);
        col = mix(old, col, m) + mix(G.pal[0].rgb, vec3<f32>(1.0), 0.4) * exp(-abs(d - rad) * 70.0) * (1.0 - wipe) * 1.4;
    }
    if (scene >= 10u) {
        col = col + mix(G.pal[0].rgb, G.pal[3].rgb, 0.6) * shine;
        // Dimmer behind the song's title bar, so that stays readable.
        col = col * mix(0.40, 1.0, smoothstep(0.05, 0.20, uv0.y));
    } else if (G.prev[3].a > 0.5) {
        col = chaos(col, qc, aspect, t);
    }
    let q = vec2<f32>(uv0.x * aspect, uv0.y);
    let uv = uv0;

    // Speed lines that wake up with the combo.
    let lane = floor(uv.x * 150.0);
    let lh = hash(vec2<f32>(lane, 7.0));
    if (lh > 0.80 && scene < 10u) {
        let ph2 = fract(uv.y * 0.55 - t * (0.5 + lh * 1.6) + lh * 13.0);
        col = col + mix(G.pal[1].rgb, G.pal[0].rgb, lh) * pow(ph2, 14.0) * G.energy * 0.32;
    }

    // Neon grid floor (mood = horizon height, 0 = off).
    if (G.mood > 0.0 && uv.y > G.mood) {
        let dy = uv.y - G.mood;
        let z = 0.12 / max(dy, 0.0008);
        let gx = abs(fract((uv.x - 0.5) * z * 2.4 * aspect) - 0.5);
        let gz = abs(fract(z * 1.6 + t * (0.9 + 1.6 * G.energy)) - 0.5);
        let wdt = 0.035 + 0.02 * z;
        let ln = max(smoothstep(wdt, 0.0, gx), smoothstep(wdt, 0.0, gz));
        let fade = smoothstep(0.0, 0.05, dy) * (0.55 + 0.45 * G.energy);
        col = col * 0.45 + mix(G.pal[0].rgb, G.pal[1].rgb, uv.x) * ln * fade * (0.7 + 0.6 * G.pulse);
    }
    return vec4<f32>(col, 1.0);
}
