// Backdrops for the songs with worlds of their own (see `story.rs`). Appended to quad.wgsl.
// 10-14 Drowning Love: shore, sinking, abyss, fire festival, maelstrom.
// 15-18 Frostbound: frozen lake, ice cathedral, blizzard, aurora over broken ice.
// Every note played reaches these through G.hits, so the water and the ice answer the piano.

// Seconds in this section, its strength 0..1, last accent 0..1 (decaying).
var<private> ST: vec3<f32>;

fn cell_noise(p: vec2<f32>) -> vec4<f32> {
    // Voronoi: distance to the nearest edge, distance to the centre, and the cell's own id.
    let n = floor(p);
    let f = fract(p);
    var best = 9.0;
    var mr = vec2<f32>(0.0);
    var mg = vec2<f32>(0.0);
    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let g = vec2<f32>(f32(i), f32(j));
            let o = vec2<f32>(hash(n + g), hash(n + g + vec2<f32>(37.2, 17.9)));
            let r = g + o - f;
            let d = dot(r, r);
            if (d < best) { best = d; mr = r; mg = g; }
        }
    }
    var edge = 9.0;
    for (var j = -2; j <= 2; j = j + 1) {
        for (var i = -2; i <= 2; i = i + 1) {
            let g = mg + vec2<f32>(f32(i), f32(j));
            let o = vec2<f32>(hash(n + g), hash(n + g + vec2<f32>(37.2, 17.9)));
            let r = g + o - f;
            let dr = r - mr;
            if (dot(dr, dr) > 0.00001) { edge = min(edge, dot(0.5 * (mr + r), normalize(dr))); }
        }
    }
    let id = n + mg;
    // The nearest cell is looked for close by only, so the edge can come out a hair negative.
    return vec4<f32>(max(edge, 0.0), sqrt(best), hash(id + vec2<f32>(3.1, 8.7)), hash(id + vec2<f32>(71.0, 2.3)));
}

fn caustic(p_in: vec2<f32>, t: f32) -> f32 {
    let p = (fract(p_in) * 6.2831853) - vec2<f32>(250.0);
    var i = p;
    var c = 1.0;
    for (var n = 0; n < 4; n = n + 1) {
        let tt = t * (1.0 - 3.5 / f32(n + 1));
        i = p + vec2<f32>(cos(tt - i.x) + sin(tt + i.y), sin(tt - i.y) + cos(tt + i.x));
        c = c + 1.0 / length(vec2<f32>(p.x / (sin(i.x + tt) * 200.0), p.y / (cos(i.y + tt) * 200.0)));
    }
    c = 1.17 - pow(c / 4.0, 1.4);
    return min(pow(abs(c), 8.0), 1.6);
}

// Rings spreading from the notes over a floor seen at a low angle (y stretched).
// xy: slope of the rings, z: their light.
fn note_rings(p: vec2<f32>, aspect: f32, depth: f32) -> vec3<f32> {
    var o = vec3<f32>(0.0);
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        if (h.y > 3.0) { continue; }
        let d = (p - vec2<f32>(h.x * aspect, 0.72 + 0.20 * fract(h.w * 7.3))) * vec2<f32>(1.0, depth);
        let r = length(d);
        let front = h.y * 0.42;
        let life = (1.0 - h.y / 3.0) * h.z;
        let w = exp(-pow((r - front) * 26.0, 2.0)) * life;
        o = o + vec3<f32>(d / max(r, 0.01) * cos((r - front) * 70.0) * w, w * (0.5 + 0.5 * cos((r - front) * 90.0)));
    }
    return o;
}

// The shrine gate standing in the sea. `p` is measured from its foot, y up. Negative inside.
fn gate(p: vec2<f32>, s: f32) -> f32 {
    let q = p / s;
    let ax = abs(q.x);
    let lean = 0.30 - 0.055 * q.y;
    var d = max(abs(ax - lean) - 0.032, max(q.y - 0.86, -q.y - 0.2));
    d = min(d, max(abs(q.y - 0.68) - 0.024, ax - 0.37));
    let sweep = 0.09 * ax * ax;
    d = min(d, max(abs(q.y - 0.885 - sweep) - 0.022, ax - 0.44));
    d = min(d, max(abs(q.y - 0.94 - sweep * 1.5) - 0.032, ax - 0.52 - (q.y - 0.94) * 0.5));
    d = min(d, max(ax - 0.028, abs(q.y - 0.785) - 0.09));
    return d * s;
}

// Sky over the sea, with whatever stands on the horizon. Sampled twice: straight and mirrored.
fn shore_sky(q: vec2<f32>, aspect: f32, t: f32, fire: f32) -> vec3<f32> {
    let hz = 0.56;
    let y = clamp(q.y / hz, 0.0, 1.0);
    var col = mix(P[2].rgb * 0.5, mix(P[1].rgb * 0.55, P[0].rgb * 0.5, y * y), y * y * y);
    col = col + vec3<f32>(0.86, 0.9, 1.0) * stars(q, t) * (1.0 - y) * (1.0 - 0.7 * fire);
    let mc = vec2<f32>(aspect * 0.5, 0.33);
    let md = length(q - mc);
    let cloud = fbm(vec2<f32>(q.x * 1.7 - t * 0.02, q.y * 6.0));
    if (fire < 0.5) {
        let disc = smoothstep(0.145, 0.142, md);
        col = mix(col, P[3].rgb * (0.80 + 0.25 * fbm(q * 14.0)), disc);
        col = col + P[3].rgb * (exp(-md * 5.5) * 0.35 + ST.z * exp(-md * 3.0) * 0.4);
    } else {
        // Smoke lit from below.
        let smoke = fbm(vec2<f32>(q.x * 2.4 + t * 0.05, q.y * 3.2 + t * 0.16));
        col = col + mix(P[0].rgb, P[1].rgb, smoke) * smoke * smoke * (0.35 + 0.8 * y) * (0.8 + 0.6 * G.world.y);
    }
    col = mix(col, mix(col, P[1].rgb * 0.5, 0.6), smoothstep(0.5, 0.8, cloud) * 0.5);
    // Headlands.
    let far = hz - 0.035 - 0.07 * smoothstep(0.25, 0.9, abs(q.x / aspect - 0.5) * 2.0) * (0.6 + 0.8 * vnoise(vec2<f32>(q.x * 5.0, 1.0)));
    col = mix(col, P[2].rgb * 0.55, smoothstep(far - 0.002, far + 0.002, q.y));
    if (fire > 0.5) {
        // Torches along the shore, each answering the notes nearest to it.
        for (var i = 0; i < 12; i = i + 1) {
            let fx = (f32(i) + 0.5) / 12.0;
            var lit = 0.7 + 0.5 * G.world.y;
            for (var k = 0; k < 8; k = k + 1) {
                let h = G.hits[k];
                lit = lit + exp(-abs(h.x - fx) * 14.0) * exp(-h.y * 3.5) * h.z * 1.2;
            }
            let b = q - vec2<f32>(fx * aspect, hz - 0.03);
            let hgt = 0.085 * lit;
            let up = clamp(-b.y / hgt, 0.0, 1.0);
            let sway = (vnoise(vec2<f32>(b.y * 26.0 + t * 5.0, f32(i) * 9.0)) - 0.5) * 0.05 * up;
            let wd = 0.018 * lit * (1.0 - up) * sqrt(up + 0.10) * 2.2;
            let fl = smoothstep(wd, wd * 0.2, abs(b.x + sway)) * step(b.y, 0.0) * step(-b.y, hgt);
            col = col + mix(P[0].rgb, P[3].rgb, (1.0 - up) * fl) * fl * 1.7;
            col = col + P[0].rgb * exp(-length(b + vec2<f32>(0.0, 0.03)) * 13.0) * 0.45 * lit;
            col = mix(col, vec3<f32>(0.01), step(abs(b.x), 0.003) * step(0.0, b.y));
        }
    }
    let g = gate(vec2<f32>(q.x - aspect * 0.5, hz + 0.02 - q.y), 0.41);
    let ink = smoothstep(0.0015, -0.0015, g);
    let red = mix(vec3<f32>(0.10, 0.015, 0.03), vec3<f32>(0.75, 0.10, 0.06), fire * (0.55 + 0.45 * G.world.y));
    col = mix(col, red, ink);
    col = col + mix(P[3].rgb, P[1].rgb, fire) * exp(-abs(g) * 260.0) * (0.30 + 0.9 * ST.z);
    return col;
}

fn shore(uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32, fire: f32) -> vec3<f32> {
    let hz = 0.56;
    if (q.y < hz) { return shore_sky(q, aspect, t, fire) + P[1].rgb * motes(q, t * 1.6, -1.0) * fire * 0.9; }
    let dy = q.y - hz;
    let z = 0.10 / (dy + 0.012);
    let wp = vec2<f32>((q.x - aspect * 0.5) * z * 3.0, z * 5.0);
    let sea = 1.0 + 1.6 * fire + ST.y;
    let n = vec2<f32>(fbm(wp + vec2<f32>(t * 0.25, t * 0.6)) - 0.47, fbm(wp * 1.3 - vec2<f32>(t * 0.2, -t * 0.7) + vec2<f32>(9.0)) - 0.47);
    let rg = note_rings(q, aspect, 3.2);
    let m = vec2<f32>(q.x + n.x * 0.07 * sea * (0.3 + dy) + rg.x * 0.05, hz - dy * 0.95 + n.y * 0.16 * sea * (0.25 + dy) + rg.y * 0.05);
    var col = shore_sky(vec2<f32>(m.x, clamp(m.y, 0.0, hz)), aspect, t, fire) * vec3<f32>(0.55, 0.68, 0.80);
    col = col + P[2].rgb * 0.35 * dy;
    // Glitter road under the light, and the note rings catching it.
    let road = exp(-abs(q.x - aspect * 0.5) * (5.0 - 3.0 * fire) / (0.35 + dy * 2.0));
    col = col + P[3].rgb * smoothstep(0.02, 0.20, n.x + n.y) * road * (0.75 + 0.8 * ST.z);
    col = col + mix(P[0].rgb, P[3].rgb, 0.5) * rg.z * 0.85;
    // Foam lapping at the bottom edge.
    let lap = 0.965 + 0.02 * sin(q.x * 5.0 + t * 0.8) + 0.02 * sin(t * 0.55) + 0.02 * n.x;
    return col + P[0].rgb * exp(-abs(uv.y - lap) * 90.0) * 0.35;
}

fn whale(p: vec2<f32>, t: f32) -> f32 {
    // Swims to the right; body, jaw, flipper and a slow tail.
    let bend = 0.05 * sin(t * 0.7 - p.x * 5.0) * smoothstep(0.1, -0.45, p.x);
    let y = p.y - bend;
    let u = clamp((p.x + 0.44) / 0.80, 0.0, 1.0);
    let half_h = 0.105 * pow(u, 0.75) * sqrt(max(1.0 - u * u * u * u, 0.0)) + 0.008;
    var d = max(abs(y - 0.012 * u) - half_h, max(-p.x - 0.44, p.x - 0.36));
    let f = p - vec2<f32>(0.10, 0.075);
    let fr = rot(f, -0.75 - 0.22 * sin(t * 0.7));
    d = min(d, length(fr * vec2<f32>(1.0, 4.2) + vec2<f32>(0.09, 0.0)) - 0.105);
    let tl = vec2<f32>(p.x + 0.47, abs(y) - 0.002);
    let tr = rot(tl, 0.75);
    return min(d, length(tr * vec2<f32>(1.0, 3.2) + vec2<f32>(0.055, 0.0)) - 0.075);
}

fn frost_edge(q: vec2<f32>, uv: vec2<f32>, amount: f32) -> f32 {
    // Ferns of ice creeping in from the edges of the glass.
    let d = min(min(uv.x, 1.0 - uv.x), min(uv.y * 1.3, 1.6 - uv.y)) + (fbm(q * 5.0) - 0.5) * 0.22;
    let reach = 0.30 * amount;
    if (d > reach) { return 0.0; }
    let v = cell_noise(q * 13.0 + vec2<f32>(fbm(q * 9.0) * 2.0));
    let v2 = cell_noise(q * 34.0);
    let depth = clamp((reach - d) / 0.2, 0.0, 1.0);
    return depth * (0.10 + 0.55 * exp(-v.x * 26.0) + 0.35 * exp(-v2.x * 14.0) + 0.25 * v.z * depth);
}

fn snowfall(q: vec2<f32>, t: f32, wind: f32) -> f32 {
    var s = 0.0;
    for (var l = 0; l < 4; l = l + 1) {
        let fl = f32(l);
        let sc = 7.0 + 6.0 * fl;
        let g = vec2<f32>(q.x * sc + t * wind * (3.0 - 0.4 * fl) + sin(t * 0.5 + q.y * 4.0 + fl) * 0.4, q.y * sc - t * (1.1 + 0.25 * fl + wind));
        let cell = floor(g);
        let h = hash(cell + vec2<f32>(fl * 19.0));
        if (h > 0.45) {
            let c = vec2<f32>(hash(cell + vec2<f32>(2.1, fl)), hash(cell + vec2<f32>(fl, 5.3))) * 0.6 + vec2<f32>(0.2);
            let rel = fract(g) - c;
            s = s + smoothstep(0.10, 0.0, length(rel)) * (0.9 - 0.16 * fl) * (0.4 + 0.6 * h);
        }
    }
    return s;
}

fn aurora(q: vec2<f32>, t: f32, k: f32) -> vec3<f32> {
    var col = vec3<f32>(0.0);
    for (var i = 0; i < 4; i = i + 1) {
        let fi = f32(i);
        let y0 = 0.36 - 0.055 * fi + 0.07 * sin(q.x * (1.6 + 0.4 * fi) + t * (0.22 + 0.05 * fi) + fi * 1.9) + 0.03 * sin(q.x * 5.0 - t * 0.4 + fi);
        let up = y0 - q.y;
        let ray = 0.35 + 0.65 * vnoise(vec2<f32>(q.x * 24.0 + sin(t * 0.3 + fi) * 3.0, fi * 7.0 + t * 0.5));
        let body = smoothstep(-0.012, 0.012, up) * exp(-max(up, 0.0) * (6.5 - 2.0 * k));
        col = col + mix(P[0].rgb, P[1].rgb, clamp(up * 3.2 + 0.12 * fi, 0.0, 1.0)) * body * ray * (0.42 + 0.5 * k);
    }
    return col;
}

fn peaks(q: vec2<f32>, l: f32) -> f32 {
    let x = q.x * (1.6 + l) + l * 7.3;
    let a = 1.0 - abs(fract(x) - 0.5) * 2.0;
    let b = 1.0 - abs(fract(x * 2.7 + 0.3) - 0.5) * 2.0;
    return 0.14 * a * (0.6 + 0.6 * hash(vec2<f32>(floor(x), l))) + 0.05 * b + 0.02 * vnoise(vec2<f32>(x * 9.0, l));
}

fn ice_sky(q: vec2<f32>, aspect: f32, t: f32, lights: f32) -> vec3<f32> {
    let hz = 0.54;
    let y = clamp(q.y / hz, 0.0, 1.0);
    var col = mix(P[2].rgb * 0.6, mix(P[2].rgb, P[1].rgb, 0.55) * 0.8, y * y);
    col = col + vec3<f32>(0.86, 0.92, 1.0) * stars(q, t) * (1.0 - 0.6 * y);
    if (lights > 0.0) {
        col = col + aurora(q, t, lights) * (0.8 + 0.5 * ST.z);
    } else {
        // The moon in an ice halo, with its mock moons and light pillar.
        let m = q - vec2<f32>(aspect * 0.5, 0.25);
        let md = length(m);
        col = mix(col, P[3].rgb, smoothstep(0.052, 0.049, md));
        col = col + P[0].rgb * (exp(-md * 9.0) * 0.40 + exp(-pow((md - 0.205) * 60.0, 2.0)) * (0.26 + 0.5 * ST.z) + exp(-abs(m.x) * 60.0) * exp(-abs(m.y) * 4.0) * 0.30);
        let dogs = vec2<f32>(abs(m.x) - 0.205, m.y);
        col = col + P[3].rgb * exp(-length(dogs * vec2<f32>(1.0, 1.8)) * 38.0) * (0.55 + 0.6 * ST.z);
    }
    for (var i = 0; i < 2; i = i + 1) {
        let l = f32(i);
        let h = peaks(q, l) * (1.0 + 0.7 * smoothstep(0.2, 0.9, abs(q.x / aspect - 0.5) * 2.0));
        let top = hz - h + 0.03 * l;
        if (q.y > top) {
            let snowcap = smoothstep(0.055, 0.0, (q.y - top) + 0.05 * (vnoise(q * 60.0) - 0.3));
            let face = 0.5 + 0.5 * sign(fract(q.x * (1.6 + l) + l * 7.3) - 0.5);
            col = mix(P[2].rgb * (0.9 - 0.3 * l), P[0].rgb * (0.30 + 0.32 * face), snowcap);
        }
    }
    return col;
}

// The frozen lake: a black mirror with cracks that light up as each note's wave passes.
fn lake(uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32, lights: f32, broken: f32) -> vec3<f32> {
    let hz = 0.54;
    if (q.y < hz) { return ice_sky(q, aspect, t, lights); }
    let dy = q.y - hz;
    let z = 0.16 / (dy + 0.05);
    let wp = vec2<f32>((q.x - aspect * 0.5) * z * 2.4, z * 4.6 + (1.0 - broken) * t * 0.02);
    let v = cell_noise(wp * (1.0 + 0.4 * broken) + vec2<f32>(3.0));
    let v2 = cell_noise(wp * 3.1 + vec2<f32>(11.0));
    // Broken ice: every plate tips its own way and throws the sky back from a different place.
    let tip = (vec2<f32>(v.z, v.w) - 0.5) * broken * (0.34 + 0.05 * sin(t * 0.8 + v.z * 20.0));
    let m = vec2<f32>(q.x + tip.x, clamp(hz - dy * 0.9 + tip.y * 0.5 + (v2.z - 0.5) * 0.012, 0.0, hz));
    var col = ice_sky(m, aspect, t, lights) * mix(vec3<f32>(0.55, 0.66, 0.80), vec3<f32>(0.9), broken * v.z);
    col = col + P[1].rgb * 0.05;
    let rg = note_rings(q, aspect, 2.6);
    let wide = 0.02 + 0.10 * broken * min(ST.x * 0.25, 1.0);
    let crack = exp(-v.x / wide * 1.6);
    let fine = exp(-v2.x * 26.0);
    col = mix(col, P[2].rgb * 0.25, smoothstep(wide, wide * 0.5, v.x) * broken);
    col = col + P[3].rgb * crack * (0.16 + 0.35 * ST.z) + P[0].rgb * fine * 0.09;
    col = col + mix(P[0].rgb, P[3].rgb, 0.5) * rg.z * (0.22 + 2.6 * crack + 1.3 * fine);
    return col;
}

fn arch(p: vec2<f32>, w: f32, spring: f32) -> f32 {
    // Pointed arch, y up from the floor.
    let ax = abs(p.x);
    if (p.y < spring) { return ax - w; }
    return length(vec2<f32>(ax + w * 0.9, p.y - spring)) - w * 1.9;
}

fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let K = G.world.y;
    let c = q - vec2<f32>(aspect * 0.5, 0.5);
    let r = length(c);
    let a = atan2(c.y, c.x);
    let age = ST.x;
    let power = ST.y;
    let ping = ST.z;
    var col = vec3<f32>(0.0);
    if (scene == 10u) { return shore(uv, q, aspect, t, 0.0); }
    if (scene == 13u) { return shore(uv, q, aspect, t, 1.0); }
    if (scene == 11u) {
        // Sinking: the surface slides away overhead while the light reaches after you.
        let sink = 0.30 - 0.20 * smoothstep(0.0, 14.0, age);
        col = mix(P[0].rgb * 0.58, P[2].rgb * 0.7, pow(clamp((q.y - sink) * 1.25 + 0.12, 0.0, 1.0), 0.65));
        let src = vec2<f32>(aspect * 0.5, sink - 0.42);
        let s = q - src;
        let sa = atan2(s.x, s.y);
        let shaft = pow(vnoise(vec2<f32>(sa * 13.0 + t * 0.13, t * 0.21)), 1.6) * 0.8 + pow(vnoise(vec2<f32>(sa * 31.0 - t * 0.2, 4.0 + t * 0.17)), 2.5) * 0.7;
        col = col + P[3].rgb * shaft * exp(-max(length(s) - 0.4, 0.0) * 2.0) * (0.42 + 0.5 * K + 0.5 * ping);
        if (q.y < sink + 0.16) {
            // The underside of the waves.
            let z = 0.10 / (sink + 0.19 - q.y);
            let web = caustic(vec2<f32>((q.x - aspect * 0.5) * z * 0.9 + 0.5, z * 0.8 + t * 0.02), t * 0.7);
            col = col + P[3].rgb * web * smoothstep(sink + 0.16, sink - 0.06, q.y) * (0.65 + 0.6 * ping) * smoothstep(-0.02, 0.20, q.y);
        }
        // Net of light falling through the water, and rings where the notes went in.
        col = col + P[0].rgb * caustic(q * 0.55 + vec2<f32>(0.0, t * 0.01), t * 0.5 + 9.0) * 0.16 * (1.0 - uv.y * 0.6);
        let rg = note_rings(q, aspect, 1.0);
        col = col + P[3].rgb * rg.z * 0.35;
        col = col + P[3].rgb * motes(q * 1.8, t * 0.5, -1.0) * 0.22;
        return col;
    }
    if (scene == 12u) {
        // Abyss: nothing but living lights, woken as each note's wave goes by.
        col = mix(P[2].rgb * 2.0, P[2].rgb, uv.y) + P[1].rgb * 0.07 * fbm(q * 2.0 + vec2<f32>(t * 0.03, 0.0));
        var wave = 0.0;
        for (var i = 0; i < 8; i = i + 1) {
            let h = G.hits[i];
            let d = length(q - vec2<f32>(h.x * aspect, 0.86));
            wave = wave + exp(-pow((d - h.y * 0.55) * 9.0, 2.0)) * exp(-h.y * 0.8) * h.z;
        }
        // The whale passes behind the lights.
        let wx = (fract(t / 46.0 + 0.30) * 1.9 - 0.45) * aspect;
        let wp = (q - vec2<f32>(wx, 0.36 + 0.03 * sin(t * 0.23))) / 1.15;
        let wd = whale(wp, t);
        let body = smoothstep(0.004, -0.004, wd);
        col = mix(col, P[1].rgb * 0.13 + P[0].rgb * 0.09 * smoothstep(0.02, -0.09, wp.y), body);
        col = col + P[0].rgb * exp(-abs(wd) * 110.0) * (0.40 + 0.9 * ping);
        let belly = pow(0.5 + 0.5 * sin(wp.y * 330.0), 6.0) * smoothstep(0.02, 0.06, wp.y) * smoothstep(0.0, 0.12, wp.x);
        col = col + P[0].rgb * belly * body * 0.35;
        for (var l = 0; l < 3; l = l + 1) {
            let fl = f32(l);
            let sc = 13.0 + 11.0 * fl;
            let g = q * sc + vec2<f32>(sin(t * 0.2 + fl) * 0.6, -t * (0.10 + 0.06 * fl)) + vec2<f32>(fl * 23.0);
            let cell = floor(g);
            let h = hash(cell);
            if (h > 0.45) {
                let o = vec2<f32>(hash(cell + vec2<f32>(1.3, 0.0)), hash(cell + vec2<f32>(0.0, 2.7))) * 0.6 + vec2<f32>(0.2);
                let d = length(fract(g) - o);
                let own = 0.12 + 0.18 * pow(0.5 + 0.5 * sin(t * (0.5 + h) + h * 50.0), 4.0);
                col = col + mix(P[0].rgb, mix(P[1].rgb, P[3].rgb, fract(h * 31.0)), fract(h * 13.0)) * (smoothstep(0.10, 0.0, d) * 1.6 + smoothstep(0.42, 0.0, d) * 0.22) * (own + 2.6 * wave);
            }
        }
        return col + P[0].rgb * wave * 0.05;
    }
    if (scene == 14u) {
        // Maelstrom: looking down the throat of the whirlpool.
        let lr = log(max(r, 0.01));
        let sp = rot(c / max(r, 0.01), lr * 2.6 - t * (0.9 + 0.5 * power) - K * 0.25);
        let f = fbm(sp * 3.2 + vec2<f32>(lr * 2.0 + t * 1.1, 0.0));
        let arms = 0.5 + 0.5 * sin(atan2(sp.y, sp.x) * 5.0 + f * 5.0);
        let deep = smoothstep(0.06, 0.55, r);
        col = mix(P[2].rgb * 0.4, mix(P[2].rgb * 1.6, P[0].rgb * 0.75, arms * f * 1.3), deep);
        let foam = smoothstep(0.52, 0.80, f * 0.75 + arms * 0.33);
        col = col + P[3].rgb * foam * deep * (0.40 + 0.55 * K);
        // Rungs of light sucked down the hole, one colour for each of the two lovers.
        let rung = pow(0.5 + 0.5 * sin(lr * 9.0 + t * 5.0), 18.0);
        col = col + mix(P[0].rgb, P[1].rgb, step(0.0, sin(atan2(sp.y, sp.x)))) * rung * smoothstep(0.7, 0.05, r) * (0.55 + 1.0 * K);
        col = col + P[1].rgb * exp(-r * 11.0) * (0.9 + 1.4 * max(K, ping));
        // Spray torn off the rim.
        let lane = floor(a * 24.0);
        let lh = hash(vec2<f32>(lane, 2.0));
        let thin = pow(1.0 - abs(fract(a * 24.0) * 2.0 - 1.0), 3.0);
        let sprayv = fract(r * 1.6 - t * (0.9 + lh) - lh * 7.0);
        return col + P[3].rgb * step(0.55, lh) * thin * pow(sprayv, 7.0) * smoothstep(0.35, 0.8, r) * 0.9;
    }
    if (scene == 15u) {
        col = lake(uv, q, aspect, t, 0.0, 0.0);
        col = col + P[3].rgb * snowfall(q, t, 0.12 + 0.3 * power) * 0.75;
        return col + P[0].rgb * frost_edge(q, uv, 0.45 + 0.6 * smoothstep(0.0, 20.0, age)) * (0.55 + 0.7 * ping);
    }
    if (scene == 16u) {
        // Cathedral: pointed arches of cut ice, walked through slowly, lit from the far window.
        let p = vec2<f32>(c.x, 0.30 - c.y);
        var lit = P[3].rgb * exp(-length(c - vec2<f32>(0.0, -0.06)) * 6.0) * (0.55 + 0.7 * max(K, ping));
        col = mix(P[1].rgb, P[0].rgb, 0.5) * 0.35 + lit;
        let walk = fract(t * 0.07);
        for (var i = 6; i >= 0; i = i - 1) {
            let depth = f32(i) + 1.0 - walk;
            let k = 2.5 / (depth + 0.75);
            let pp = vec2<f32>(p.x, p.y - 0.17) / k + vec2<f32>(0.0, 0.17);
            let d = arch(pp, 0.20, 0.20) * k;
            if (d > 0.0) {
                let near = 1.0 / (1.0 + depth * 0.55);
                let tag = f32(i) - floor(t * 0.07);
                let v = cell_noise(pp * vec2<f32>(9.0, 6.0) * (0.7 + 0.75 * k) + vec2<f32>(tag * 5.7, tag * 3.1));
                var wake = 0.0;
                for (var j = 0; j < 8; j = j + 1) {
                    let h = G.hits[j];
                    wake = wake + step(abs(fract(h.w * 5.1 + f32(j) * 0.37) - v.z), 0.09) * exp(-h.y * 2.6) * h.z;
                }
                let facet = 0.13 + 0.42 * v.z * v.z + 0.12 * sin(t * 0.8 + v.w * 40.0);
                let tint = mix(P[1].rgb, P[0].rgb, v.w);
                col = tint * facet * (0.16 + 0.5 * exp(-d * 7.0)) * (1.25 - 0.8 * near) + P[2].rgb * near;
                col = col + tint * wake * 0.8;
                col = col + P[3].rgb * exp(-v.x * 30.0) * (0.10 + 0.25 * wake + 0.2 * exp(-d * 9.0));
                col = col + mix(P[0].rgb, P[3].rgb, 0.6) * exp(-d * 85.0 / k) * (0.65 + 0.7 * ping);
                col = col * smoothstep(0.0, 0.35, walk + f32(6 - i));
            }
        }
        // Light shafts across the nave.
        let sh = pow(vnoise(vec2<f32>(a * 9.0 + t * 0.1, 3.0)), 2.0) * exp(-r * 1.8);
        col = col + P[0].rgb * sh * (0.30 + 0.5 * ping);
        col = col + P[3].rgb * snowfall(q, t * 0.45, 0.0) * 0.45;
        return col + P[0].rgb * frost_edge(q, uv, 0.35 + 0.5 * power) * 0.5;
    }
    if (scene == 17u) {
        // Blizzard: a dead sun, spires of ice growing out of the dark, and the wind.
        let d = q - vec2<f32>(aspect * 0.5, 0.30);
        let gust = fbm(vec2<f32>(q.x * 1.5 - t * 1.5, q.y * 3.0 + t * 0.35));
        col = mix(P[2].rgb, P[1].rgb * 0.7, gust * (0.5 + 0.5 * uv.y));
        col = col + P[3].rgb * (smoothstep(0.10, 0.09, length(d)) * 0.45 + exp(-length(d) * 5.0) * 0.30) * (0.8 - 0.6 * gust);
        for (var l = 0; l < 3; l = l + 1) {
            let fl = f32(l);
            let grow = smoothstep(0.0, 1.6 + fl, age + 0.4) * (0.75 + 0.25 * power) + 0.10 * K;
            let x = q.x * (3.4 - 0.7 * fl) + fl * 3.7;
            let id = floor(x);
            let h = hash(vec2<f32>(id, fl + 40.0));
            let sidev = 0.35 + 0.65 * smoothstep(0.1, 0.8, abs(q.x / aspect - 0.5) * 2.0);
            let tall = (0.26 + 0.52 * h) * sidev * grow * (0.7 + 0.25 * fl);
            let fx = fract(x) - 0.5 - (h - 0.5) * 0.5 * (1.0 - uv.y);
            let up = (1.02 - q.y) / max(tall, 0.001);
            let halfw = 0.46 * (1.0 - up) * (0.7 + 0.3 * h);
            if (abs(fx) < halfw && up < 1.0) {
                let edge = halfw - abs(fx);
                let ridge = fx - halfw * (h - 0.5) * 0.7;
                let face = select(0.18, 0.55, ridge > 0.0);
                col = mix(P[2].rgb, P[0].rgb, face * (0.35 + 0.35 * up)) * (0.55 + 0.25 * fl);
                col = col + P[3].rgb * (exp(-edge * 34.0) * 0.55 + exp(-abs(ridge) * 42.0) * 0.45) * (0.5 + 0.9 * max(K, ping));
            }
        }
        // Snow driven flat across the screen.
        let wq = rot(q, 0.30);
        for (var l = 0; l < 4; l = l + 1) {
            let fl = f32(l);
            let g = vec2<f32>(wq.x * (2.2 + fl) + t * (4.6 - 0.7 * fl) * (0.6 + 0.6 * power), wq.y * (26.0 + 15.0 * fl));
            let cell = floor(g);
            let h = hash(cell + vec2<f32>(fl * 13.0));
            if (h > 0.62) {
                let f = fract(g);
                let len = 0.25 + 0.6 * fract(h * 17.0);
                col = col + P[3].rgb * smoothstep(0.5, 0.0, abs(f.y - 0.5)) * smoothstep(0.0, 0.05, f.x) * smoothstep(len, 0.0, f.x) * (0.42 - 0.06 * fl);
            }
        }
        col = col + P[3].rgb * snowfall(rot(q, 0.2), t * 1.7, 2.2) * 0.55;
        col = mix(col, P[3].rgb * 0.75, smoothstep(0.50, 0.95, gust) * (0.35 + 0.5 * K));
        return col + P[0].rgb * frost_edge(q, uv, 0.9 + 0.25 * K) * (0.6 + 0.6 * K);
    }
    // Aurora over the broken lake.
    col = lake(uv, q, aspect, t, 0.45 + 0.55 * power, smoothstep(0.55, 0.8, power));
    col = col + P[3].rgb * snowfall(q, t * 0.6, 0.05) * 0.5;
    return col + P[0].rgb * frost_edge(q, uv, 0.55) * 0.45;
}

// How the whole backdrop bends: water always sways, and a drop sends a swell through it;
// ice holds still until a drop, when the picture breaks into plates that slide back together.
fn story_bend(q: vec2<f32>, scene: u32, aspect: f32, t: f32) -> vec3<f32> {
    let da = G.prev[2].a;
    let c = q - vec2<f32>(aspect * 0.5, 0.5);
    let r = length(c);
    if (scene < 15u) {
        var o = vec2<f32>(sin(q.y * 11.0 + t * 1.1), cos(q.x * 9.0 - t * 0.9)) * select(0.0012, 0.0045, scene == 11u || scene == 12u);
        var shine = 0.0;
        if (da < 2.2) {
            let x = r - da * 0.75;
            let life = 1.0 - da / 2.2;
            o = o - c / max(r, 0.01) * sin(x * 34.0) * exp(-x * x * 60.0) * 0.075 * life;
            shine = exp(-x * x * 900.0) * life + 0.5 * exp(-pow(x + 0.11, 2.0) * 1600.0) * life;
        }
        return vec3<f32>(q + o, shine);
    }
    if (da < 2.6) {
        let v = cell_noise(c * (3.2 + 1.2 * r) + vec2<f32>(5.3));
        let hold = pow(1.0 - da / 2.6, 2.0) * smoothstep(da * 3.4 + 0.12, da * 3.4 - 0.05, r);
        let push = (vec2<f32>(v.z, v.w) - 0.5) * 0.20 * hold;
        let turn = rot(c, (v.w - 0.5) * 0.35 * hold) + push;
        return vec3<f32>(turn + vec2<f32>(aspect * 0.5, 0.5), exp(-v.x * 55.0) * hold * 1.5);
    }
    return vec3<f32>(q, 0.0);
}
