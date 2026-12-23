// Backdrops for Reset, after the anime ending it plays over (Run with the Wind): one runner,
// four seasons. 10 the rainy season, 11 summer, 12 an autumn evening, 13 snow, 14 a new morning.
// Every note played reaches these through G.hits.

fn keyglow(x: f32, wide: f32, fast: f32) -> f32 {
    // How much the latest notes near x (0 to 1) are still ringing.
    var o = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        o = o + exp(-abs(x - h.x) * wide) * exp(-h.y * fast) * h.z;
    }
    return o;
}

// Heaped summer cloud: how much of it, and how lit.
fn heap(p: vec2<f32>, t: f32) -> vec2<f32> {
    let w = vec2<f32>(fbm(p * 1.7 + vec2<f32>(t * 0.02, 0.0)), fbm(p * 1.7 + vec2<f32>(5.0, t * 0.015)));
    let f = fbm(p + w * 0.9);
    let g = fbm(p + w * 0.9 + vec2<f32>(0.10, -0.16));
    return vec2<f32>(f, clamp((f - g) * 3.2 + 0.45, 0.0, 1.0));
}

// Cumulus standing on a line, towering at both sides where there is room.
fn cumulus(under: vec3<f32>, q: vec2<f32>, aspect: f32, t: f32, foot: f32) -> vec3<f32> {
    var col = under;
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let side = abs(q.x / aspect - 0.5) * 2.0;
        let tall = (0.12 + 0.10 * fl) + (0.20 + 0.16 * fl) * smoothstep(0.25, 1.0, side);
        let p = vec2<f32>(q.x * (2.3 - 0.4 * fl) + t * (0.012 + 0.016 * fl) + fl * 9.0, q.y * (3.0 - 0.4 * fl) + fl * 4.0);
        let h = heap(p, t);
        let up = (foot + 0.05 * fl - q.y) / tall;
        let body = smoothstep(0.0, 0.10, h.x - 0.24 - 0.33 * clamp(up, 0.0, 1.6)) * smoothstep(-0.5, 0.0, up + 0.5);
        let lit = mix(mix(P[2].rgb, P[1].rgb, 0.6) * 1.00, P[3].rgb * 1.04, h.y * (0.6 + 0.4 * clamp(up, 0.0, 1.0)));
        col = mix(col, lit + P[3].rgb * keyglow(q.x / aspect, 9.0, 2.4) * 0.10 * h.y, body * 0.92);
    }
    return col;
}

fn rain(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The road in the rainy season, hydrangeas along the kerb and the wet tarmac shining.
    let hz = 0.40;
    let x = q.x - aspect * 0.5;
    var col = mix(P[1].rgb * 0.62, P[3].rgb * 0.74, exp(-length(vec2<f32>(x * 0.8, q.y - hz)) * 4.5));
    // Dark trees leaning over from both sides.
    let leafy = fbm(vec2<f32>(q.x * 6.0, q.y * 7.0) + vec2<f32>(t * 0.03));
    let tree = abs(x) - 0.10 - 0.62 * smoothstep(0.0, hz + 0.05, q.y) * 0.45 + 0.26 * (leafy - 0.5);
    col = mix(col, mix(P[2].rgb * 0.7, P[1].rgb * 0.60, leafy * 0.9), smoothstep(0.0, 0.16, tree) * step(q.y, hz + 0.02));
    if (q.y > hz) {
        let dy = q.y - hz + 0.004;
        let z = 0.14 / dy;
        let gx = x * z;
        let zz = z * 2.4 + t * 1.1;
        let n = fbm(vec2<f32>(gx * 5.0, zz * 1.6));
        let far = exp(-z * 0.12);
        // The wet road holds the grey light, broken by puddles.
        var road = mix(P[2].rgb * 1.2, P[1].rgb * 0.62, smoothstep(0.42, 0.62, n)) + P[3].rgb * 0.50 * exp(-abs(gx) * 2.6) * smoothstep(0.40, 0.66, n);
        road = road + P[3].rgb * 0.42 * smoothstep(0.030, 0.018, abs(abs(gx) - 0.52)) * far;
        let verge = smoothstep(0.62, 0.66, abs(gx));
        // Heads of hydrangea, each a ball of small petals.
        let g = vec2<f32>(gx * 5.5, zz * 2.2);
        let c = floor(g);
        let f = fract(g) - 0.5;
        let h = hash(c);
        let ball = smoothstep(0.48, 0.40, length(f)) * step(0.35, h);
        let bits = 0.55 + 0.45 * vnoise(g * 13.0);
        let bloom = mix(P[0].rgb, mix(P[1].rgb, vec3<f32>(0.85, 0.45, 0.75), h), fract(h * 7.0)) * bits * (0.72 + 0.50 * (0.5 - f.y));
        let bush = mix(P[2].rgb * 0.8, vec3<f32>(0.05, 0.17, 0.10), vnoise(g * 5.0));
        road = mix(road, mix(bush, bloom, ball), verge);
        col = mix(col, road, clamp(far * 1.4, 0.0, 1.0));
        // Every note is a drop landing: rings on the road.
        for (var i = 0; i < 8; i = i + 1) {
            let k = G.hits[i];
            if (k.y > 2.2) { continue; }
            let d = length((q - vec2<f32>(k.x * aspect, 0.70)) * vec2<f32>(1.0, 2.8));
            col = col + P[3].rgb * exp(-pow((d - k.y * 0.30) * 46.0, 2.0)) * (1.0 - k.y / 2.2) * k.z * 0.42;
        }
    }
    // The rain, in three depths.
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let sc = 95.0 - 26.0 * fl;
        let px = q.x * sc + q.y * 5.0;
        let h = hash(vec2<f32>(floor(px), fl));
        let run = fract(q.y * (1.1 + 0.3 * fl) - t * (1.7 + 0.7 * h) + h * 11.0);
        col = col + P[3].rgb * smoothstep(0.5, 0.1, abs(fract(px) - 0.5)) * smoothstep(0.86, 1.0, run) * step(0.45, h) * (0.14 + 0.05 * fl);
    }
    return col;
}

fn summer(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // High summer: a train over the viaduct, a wire fence and a field of yellow flowers.
    let y = clamp(q.y / 0.6, 0.0, 1.0);
    var col = cumulus(mix(P[1].rgb * 0.62, mix(P[1].rgb, P[3].rgb, 0.35) * 0.80, y), q, aspect, t, 0.52);
    let top = 0.235;
    let gx = q.x + t * 0.16;
    // Town, then the viaduct with its columns.
    let th = 0.52 - 0.05 * hash(vec2<f32>(floor(gx * 13.0), 3.0));
    col = mix(col, mix(P[1].rgb, P[3].rgb, 0.55) * (0.46 + 0.1 * hash(vec2<f32>(floor(gx * 13.0), 7.0))), step(th, q.y));
    let leg = abs(fract(gx * 1.35) - 0.5) / 1.35;
    let flare = 0.045 + 0.05 * smoothstep(0.13, 0.0, q.y - top - 0.075);
    let pier = step(leg, flare) * step(top + 0.07, q.y);
    let deck = step(top, q.y) * step(q.y, top + 0.085);
    let stone = mix(P[3].rgb, P[1].rgb, 0.30) * (0.52 - 0.16 * step(top + 0.018, q.y) + 0.06 * vnoise(vec2<f32>(gx * 40.0, q.y * 20.0)));
    col = mix(col, stone - vec3<f32>(0.14) * smoothstep(-0.02, 0.05, fract(gx * 1.35) / 1.35 - 0.37) * pier, max(pier, deck));
    // The train goes the runner's way and beats him easily.
    let tx = q.x - (fract(t * 0.075) * 4.4 - 2.2) * aspect * 0.7;
    if (abs(tx) < 1.25 && q.y > top - 0.115 && q.y < top) {
        let car = fract(tx * 1.8);
        let v = (top - q.y) / 0.115;
        var body = P[3].rgb * 0.82;
        body = mix(body, vec3<f32>(0.62, 0.20, 0.42), step(abs(v - 0.30), 0.07));
        body = mix(body, P[2].rgb * 0.6 + P[1].rgb * 0.2, step(abs(v - 0.62), 0.16) * step(0.10, car) * step(car, 0.92) * step(0.16, fract(car * 6.0)));
        col = mix(col, body, step(0.02, car) * step(v, 0.95));
    }
    // Chain fence, and the flowers in front of it.
    if (q.y > 0.46) {
        let m = rot(vec2<f32>(gx * 1.6, q.y * 1.6), 0.785) * 22.0;
        let wire = smoothstep(0.10, 0.03, min(abs(fract(m.x) - 0.5), abs(fract(m.y) - 0.5)));
        let post = smoothstep(0.006, 0.004, abs(fract(gx * 3.0) - 0.5) / 3.0);
        col = mix(col, P[2].rgb * 0.7 + P[1].rgb * 0.15, max(max(wire * 0.6, post), smoothstep(0.005, 0.003, abs(q.y - 0.465))));
    }
    for (var l = 0; l < 4; l = l + 1) {
        let fl = f32(l);
        let px = q.x + t * (0.17 + 0.05 * fl);
        let base = 0.575 + 0.048 * fl;
        let sway = 0.012 * sin(t * 2.2 + px * 7.0 + fl);
        let g = vec2<f32>((px + sway) * (34.0 - 5.0 * fl), (q.y - base) * (34.0 - 5.0 * fl));
        let h = hash(vec2<f32>(floor(g.x), fl + 20.0));
        let lift = 0.9 * h;
        let head = length((vec2<f32>(fract(g.x) - 0.5, g.y + lift)) * vec2<f32>(1.0, 0.8)) - 0.46 + 0.20 * vnoise(g * 5.0);
        let low = step(0.0, q.y - base);
        col = mix(col, mix(vec3<f32>(0.10, 0.30, 0.08), P[0].rgb * 0.55, vnoise(g * 2.3)) * 0.75, low);
        col = mix(col, P[0].rgb * (0.86 + 0.30 * vnoise(g * 6.0)) + P[3].rgb * keyglow(q.x / aspect, 11.0, 2.0) * 0.22, smoothstep(0.05, -0.05, head));
    }
    return col;
}

fn autumn(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Evening: the whole sky on fire over the river path, with the town small under it.
    let hz = 0.58;
    let y = clamp(q.y / hz, 0.0, 1.0);
    let sun = vec2<f32>(aspect * 0.5, 0.30);
    let c = q - sun;
    let sd = length(c);
    var col = mix(P[2].rgb * 0.8 + P[0].rgb * 0.30, P[0].rgb * 0.86, y);
    // Banks of cloud lit from beneath.
    let p = vec2<f32>(q.x * 1.3 - t * 0.02, q.y * 5.0 + t * 0.015);
    let f = fbm(p + vec2<f32>(fbm(p * 1.4) * 1.1, 0.0));
    let g = fbm(p + vec2<f32>(fbm(p * 1.4) * 1.1, 0.0) + vec2<f32>(0.0, 0.40));
    let lit = clamp((g - f) * -3.2 + 0.5, 0.0, 1.0);
    col = mix(col, mix(P[2].rgb * 0.9 + P[1].rgb * 0.12, mix(P[0].rgb, P[3].rgb, 0.6), lit), smoothstep(0.44, 0.66, f) * 0.80);
    let ray = pow(vnoise(vec2<f32>(atan2(c.y, c.x) * 7.0 + t * 0.08, 2.0)), 2.0);
    col = col + P[3].rgb * (smoothstep(0.066, 0.060, sd) * 0.7 + exp(-sd * 5.5) * (0.55 + 0.5 * ST.z) + ray * exp(-sd * 1.8) * (0.30 + 0.4 * G.world.y));
    // Far town, the river, and a railing.
    let th = hz - 0.012 - 0.030 * hash(vec2<f32>(floor(q.x * 34.0), 3.0)) * hash(vec2<f32>(floor(q.x * 9.0), 8.0)) * 2.0;
    col = mix(col, P[2].rgb * 0.75 + P[0].rgb * 0.10, step(th, q.y));
    if (q.y > hz) {
        let dy = q.y - hz;
        let z = 0.10 / (dy + 0.015);
        let n = fbm(vec2<f32>((q.x - aspect * 0.5) * z * 4.0, z * 7.0 + t * 0.5));
        col = mix(P[0].rgb * 0.45, P[2].rgb * 0.7, clamp(dy * 5.0, 0.0, 1.0)) + P[3].rgb * smoothstep(0.50, 0.66, n) * (0.55 * exp(-abs(c.x) * 5.0) + 0.9 * keyglow(q.x / aspect, 11.0, 1.8));
    }
    let gx = q.x + t * 0.12;
    let rail = max(smoothstep(0.007, 0.004, abs(q.y - 0.635)), smoothstep(0.005, 0.003, abs(q.y - 0.700)));
    let post = smoothstep(0.009, 0.006, abs(fract(gx * 2.4) - 0.5) / 2.4) * step(0.628, q.y);
    return mix(col, P[2].rgb * 0.35, max(rail, post) * 0.9);
}

fn winter(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Snow on the river bank at night. The water is black, with white islands in it.
    let s = q.y - 0.30 - (q.x / aspect - 0.5) * 0.10;
    var col = mix(P[1].rgb * 0.34, P[2].rgb * 0.9, smoothstep(0.0, 0.32, q.y));
    let n = fbm(vec2<f32>(q.x * 2.0 + 3.0, s * 11.0));
    let isle = smoothstep(0.50, 0.545, n + 0.10 * vnoise(vec2<f32>(q.x * 11.0, s * 26.0))) ;
    let flow = fbm(vec2<f32>(q.x * 3.0 - t * 0.12, s * 22.0));
    var river = P[2].rgb * 0.75 + P[1].rgb * 0.22 * flow + P[3].rgb * smoothstep(0.55, 0.75, flow) * (0.05 + 0.8 * keyglow(q.x / aspect, 10.0, 1.7));
    let white = mix(P[1].rgb * 0.52, mix(P[0].rgb, P[3].rgb, 0.55) * 0.74, vnoise(vec2<f32>(q.x * 3.0, s * 12.0)));
    river = mix(river, white, isle);
    col = mix(col, river, smoothstep(-0.006, 0.006, s));
    let far = smoothstep(0.02, 0.0, abs(s)) ;
    col = mix(col, white * 0.85, far);
    // The bank he runs along, deep and blue, with dead grass standing out of it.
    let gx = q.x + t * 0.20;
    let bank = 0.60 + 0.05 * sin(q.x * 1.3 + 0.6) + 0.012 * vnoise(vec2<f32>(gx * 8.0, 1.0));
    let d = q.y - bank;
    if (d > 0.0) {
        let drift = fbm(vec2<f32>(gx * 3.0, d * 9.0));
        col = mix(P[1].rgb * 0.62, mix(P[0].rgb, P[3].rgb, 0.65) * 0.80, clamp(drift * 1.3 - d * 0.9, 0.0, 1.0));
        col = col + P[3].rgb * exp(-d * 60.0) * 0.18 + P[3].rgb * keyglow(q.x / aspect, 12.0, 2.0) * 0.16;
    }
    let bx = gx * 60.0;
    let h = hash(vec2<f32>(floor(bx), 5.0));
    let blade = step(0.62, h) * step(-0.055 * h, d) * step(d, 0.012) * smoothstep(0.22, 0.10, abs(fract(bx + d * 14.0) - 0.5));
    col = mix(col, P[2].rgb * 0.5 + vec3<f32>(0.10, 0.07, 0.04), blade * 0.8);
    // Snow, near flakes large and soft.
    for (var l = 0; l < 4; l = l + 1) {
        let fl = f32(l);
        let sc = 22.0 - 4.6 * fl;
        let g = vec2<f32>(q.x * sc + t * (0.5 + 0.5 * fl) + sin(t * 0.7 + q.y * 3.0) * 0.6, q.y * sc - t * (1.5 + 0.6 * fl));
        let c = floor(g);
        let k = hash(c + vec2<f32>(fl * 31.0));
        let e = length(fract(g) - vec2<f32>(0.25 + 0.5 * fract(k * 17.0), 0.25 + 0.5 * fract(k * 41.0)));
        let sz = 0.06 + 0.10 * fract(k * 7.0);
        col = col + P[3].rgb * smoothstep(sz, sz * 0.3, e) * step(0.45, k) * (0.40 + 0.10 * fl);
    }
    return col;
}

fn morning(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The sky turning, blue to rose, and the clouds all pulled toward the light he runs to.
    let hz = 0.60;
    let o = vec2<f32>(aspect * 0.5, hz - 0.04);
    let c = q - o;
    let r = length(c * vec2<f32>(0.8, 1.0));
    let K = max(G.world.y, ST.z);
    var col = mix(P[0].rgb * 0.80, P[1].rgb * 0.60, smoothstep(0.02, 0.36, r));
    col = mix(col, P[2].rgb * 0.95, smoothstep(0.28, 0.80, r));
    col = col + P[3].rgb * stars(q, t) * smoothstep(0.35, 0.8, r) * 0.6;
    let z = 0.22 / (hz + 0.05 - min(q.y, hz));
    let p = vec2<f32>(c.x * z * 1.5, z * 2.0 + t * 0.20);
    let f = fbm(p + vec2<f32>(fbm(p * 1.7) * 0.9));
    let g = fbm(p + vec2<f32>(fbm(p * 1.7) * 0.9) + vec2<f32>(0.0, 0.28));
    let lit = clamp((f - g) * 3.2 + 0.5, 0.0, 1.0);
    col = mix(col, mix(P[2].rgb * 0.8 + P[1].rgb * 0.22, mix(P[0].rgb, P[3].rgb, 0.55), lit), smoothstep(0.42, 0.68, f) * 0.82 * exp(-z * 0.07));
    let ray = pow(vnoise(vec2<f32>(atan2(c.y, c.x) * 11.0 + t * 0.12, 4.0)), 2.2);
    col = col + P[3].rgb * (exp(-r * 7.0) * (0.70 + 0.6 * K) + ray * exp(-r * 1.6) * (0.30 + 0.6 * K));
    // The road to it.
    if (q.y > hz) {
        let dy = q.y - hz + 0.003;
        let k = 0.12 / dy;
        let gx = c.x * k;
        let zz = k * 2.4 + t * (3.0 + 2.6 * ST.y);
        let n = vnoise(vec2<f32>(gx * 7.0, zz * 1.4));
        col = mix(P[2].rgb * 0.55, P[1].rgb * 0.24, n);
        let tar = smoothstep(0.62, 0.58, abs(gx));
        col = mix(col, P[2].rgb * 0.45 + P[0].rgb * 0.16 * exp(-abs(gx) * 2.0), tar);
        col = col + P[3].rgb * (smoothstep(0.024, 0.012, abs(gx)) * step(0.45, fract(zz * 0.35)) * 0.55 + smoothstep(0.022, 0.012, abs(abs(gx) - 0.54)) * 0.35);
        col = col + P[0].rgb * keyglow(q.x / aspect, 10.0, 1.8) * 0.30;
        col = mix(P[0].rgb * 0.75, col, clamp(exp(-k * 0.10) * 1.5, 0.0, 1.0));
    }
    return col;
}

fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    if (scene == 10u) { return rain(q, aspect, t); }
    if (scene == 11u) { return summer(q, aspect, t); }
    if (scene == 12u) { return autumn(q, aspect, t); }
    if (scene == 13u) { return winter(q, aspect, t); }
    return morning(q, aspect, t);
}

// A drop is a gust: it crosses from left to right, dragging the picture along with it.
fn story_bend(q: vec2<f32>, scene: u32, aspect: f32, t: f32) -> vec3<f32> {
    let da = G.prev[2].a;
    if (da > 2.0) { return vec3<f32>(q, 0.0); }
    let ragged = 0.25 * (vnoise(vec2<f32>(q.y * 7.0, da * 2.0)) - 0.5);
    let x = q.x / aspect - (da * 0.95 - 0.2) + ragged;
    let life = 1.0 - da / 2.0;
    let hold = exp(-x * x * 26.0) * life;
    let lane = pow(1.0 - abs(fract(q.y * 38.0) * 2.0 - 1.0), 3.0) * step(0.5, hash(vec2<f32>(floor(q.y * 38.0), 1.0)));
    return vec3<f32>(q.x - 0.20 * hold, q.y + 0.03 * hold * sin(q.x * 14.0 - da * 12.0), hold * lane * 0.9 + 0.15 * hold);
}
