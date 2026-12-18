// Blur chain (glass backdrop and bloom) and the final composite.

struct P {
    texel: vec2<f32>, // size of one source texel
    mode: f32,        // 0 down, 1 down + bright-pass, 2 up, 3 composite
    k: f32,           // threshold, or bloom strength
    a: f32,           // composite: impact (chromatic split)
    b: f32,
    c: f32,
    d: f32,
    e: f32,           // composite: camera roll (radians)
    f: f32,           // composite: below this height the picture holds still (0 = off)
    g: f32,
    h: f32,
};

@group(0) @binding(0) var<uniform> U: P;
@group(0) @binding(1) var ta: texture_2d<f32>;
@group(0) @binding(2) var tb: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    let x = f32(i32(vi & 1u) * 4 - 1);
    let y = f32(i32(vi >> 1u) * 4 - 1);
    var o: VOut;
    o.clip = vec4<f32>(x, y, 0.0, 1.0);
    o.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return o;
}

fn s(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(ta, samp, uv, 0.0).rgb;
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

@fragment
fn fs(v: VOut) -> @location(0) vec4<f32> {
    let uv = v.uv;
    let tx = U.texel;
    let mode = u32(U.mode + 0.5);
    if (mode <= 1u) {
        var c = s(uv) * 4.0;
        c = c + s(uv + tx) + s(uv - tx) + s(uv + vec2<f32>(tx.x, -tx.y)) + s(uv + vec2<f32>(-tx.x, tx.y));
        c = c / 8.0;
        if (mode == 1u) {
            let br = max(c.r, max(c.g, c.b));
            c = c * max(br - U.k, 0.0) / max(br, 0.0001);
        }
        return vec4<f32>(c, 1.0);
    }
    if (mode == 2u) {
        var c = s(uv + vec2<f32>(2.0 * tx.x, 0.0)) + s(uv - vec2<f32>(2.0 * tx.x, 0.0))
              + s(uv + vec2<f32>(0.0, 2.0 * tx.y)) + s(uv - vec2<f32>(0.0, 2.0 * tx.y));
        c = c + 2.0 * (s(uv + tx) + s(uv - tx) + s(uv + vec2<f32>(tx.x, -tx.y)) + s(uv + vec2<f32>(-tx.x, tx.y)));
        return vec4<f32>(c / 12.0, 1.0);
    }
    // Composite.
    // Beat effects: zoom punch toward the centre and torn rows on big hits.
    var suv = vec2<f32>(0.5) + (uv - vec2<f32>(0.5)) * (1.0 - U.c * 0.035);
    if (abs(U.e) > 0.0001) {
        // Camera roll: turn the picture about its centre, zoomed just enough to hide the corners.
        let asp = U.texel.y / U.texel.x;
        let d0 = (suv - vec2<f32>(0.5)) * vec2<f32>(asp, 1.0) / (1.0 + abs(U.e) * (asp + 1.0) * 0.5);
        let d1 = vec2<f32>(d0.x * cos(U.e) - d0.y * sin(U.e), d0.x * sin(U.e) + d0.y * cos(U.e));
        suv = vec2<f32>(0.5) + d1 / vec2<f32>(asp, 1.0);
    }
    if (U.d > 0.01) {
        let row = floor(uv.y * 48.0);
        let seed = floor(U.d * 23.0);
        let on = step(0.72, hash(vec2<f32>(row, seed)));
        suv.x = suv.x + (hash(vec2<f32>(row * 1.7, seed + 3.0)) - 0.5) * 0.05 * U.d * on;
    }
    if (U.f > 0.0) {
        // The piano holds still: no zoom, roll or tearing over the keys.
        suv = mix(suv, uv, smoothstep(U.f - 0.006, U.f, uv.y));
    }
    let dir = suv - vec2<f32>(0.5);
    let split = dir * (U.a + U.d * 1.5) * 0.012 * select(1.0, 1.0 - smoothstep(U.f - 0.006, U.f, uv.y), U.f > 0.0);
    var scene = vec3<f32>(s(suv + split).r, s(suv).g, s(suv - split).b);
    let bloom = textureSampleLevel(tb, samp, suv, 0.0).rgb;
    var col = scene + bloom * U.k;
    // Gentle shoulder so highlights roll off instead of clipping.
    let shoulder = vec3<f32>(1.0) - exp(-col * 1.15);
    col = mix(col, shoulder, smoothstep(vec3<f32>(0.55), vec3<f32>(1.6), col));
    // Flicker: a bright, saturated strobe.
    if (U.b > 0.001) {
        let lum = dot(col, vec3<f32>(0.299, 0.587, 0.114));
        col = mix(vec3<f32>(lum), col, 1.0 + U.b * 0.5) * (1.0 + U.b * 0.55);
    }
    let vig = 1.0 - dot(dir, dir) * 0.55;
    col = col * vig;
    col = col + (hash(v.clip.xy) - 0.5) / 255.0;
    return vec4<f32>(col, 1.0);
}
