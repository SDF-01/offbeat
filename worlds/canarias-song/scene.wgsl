// Backdrops for Canaria's Song, after the scene where she sings it over the sea (it has no
// music video of its own): 10 the white tower at noon, 11 her voice turning the sea gold,
// 12 the gates, 13 the Unknown, 14 the cross of light. Every note reaches these through G.hits.

fn keyglow(x: f32, wide: f32, fast: f32) -> f32 {
    // How much the latest notes near x (0 to 1) are still ringing.
    var o = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        o = o + exp(-abs(x - h.x) * wide) * exp(-h.y * fast) * h.z;
    }
    return o;
}

fn waves(q: vec2<f32>, at: vec2<f32>, wide: f32) -> f32 {
    // Sound going out from where the song is, one ring for each note, close-set like a groove.
    let r = length(q - at);
    var o = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        if (h.y > 2.6) { continue; }
        let x = r - h.y * 0.62;
        o = o + exp(-x * x * wide) * (0.45 + 0.55 * cos(x * 150.0)) * (1.0 - h.y / 2.6) * h.z;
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

// The open sea from a horizon down: swell, glitter toward x = sun, rings from each note.
fn ocean(q: vec2<f32>, aspect: f32, t: f32, hz: f32, sun: f32, deep: vec3<f32>, near_c: vec3<f32>, shine: vec3<f32>) -> vec3<f32> {
    let dy = max(q.y - hz, 0.0);
    let z = 0.10 / (dy + 0.012);
    let p = vec2<f32>((q.x - aspect * 0.5) * z * 3.2, z * 5.5 + t * 0.42);
    let n = fbm(p) * 0.65 + 0.35 * fbm(p * 2.7 + vec2<f32>(t * 0.2, 0.0));
    let r = waves(q, vec2<f32>(aspect * 0.5, 0.80), 40.0);
    var col = mix(near_c, deep, clamp(dy * 3.6, 0.0, 1.0)) * (0.72 + 0.62 * n);
    let path = exp(-abs(q.x - sun) * (5.5 - 6.0 * dy));
    col = col + shine * smoothstep(0.52, 0.70, n + 0.05 * r) * (0.12 + 0.85 * path + 0.9 * keyglow(q.x / aspect, 9.0, 1.7));
    return col + shine * max(r, 0.0) * 0.10;
}

// The white tower she sings from. p from the foot of it, y up. x: how solid, y: how lit, z: her.
fn tower(p: vec2<f32>, t: f32) -> vec3<f32> {
    let y = p.y;
    let half = 0.030 + 0.050 * exp(-max(y, 0.0) * 9.0) + 0.030 * smoothstep(0.235, 0.300, y);
    let body = step(abs(p.x), half) * step(0.0, y) * step(y, 0.305);
    let deck = step(abs(p.x), 0.074) * step(abs(y - 0.306), 0.006);
    let u = clamp(p.x / half, -1.0, 1.0);
    // Ribs round it, and the long shadow side.
    let rib = 0.80 + 0.20 * cos(asin(u * 0.99) * 14.0);
    let lit = (0.50 + 0.50 * smoothstep(0.9, -0.7, u)) * rib * (0.88 + 0.12 * step(0.12, fract(y * 24.0)));
    // Someone small with a stand microphone, hair and dress moving in the wind.
    let g = (p - vec2<f32>(0.0, 0.312)) / 1.3;
    let blow = 0.007 * sin(t * 2.1 + g.y * 50.0);
    var d = length(g - vec2<f32>(0.0, 0.064)) - 0.0095;
    d = min(d, max(abs(g.x) - 0.006 - 0.24 * max(0.036 - g.y, 0.0), abs(g.y - 0.028) - 0.028));
    d = min(d, length((g - vec2<f32>(-0.014 + blow, 0.052)) * vec2<f32>(0.9, 0.62)) - 0.0105);
    d = min(d, max(abs(g.x - 0.022) - 0.0012, abs(g.y - 0.028) - 0.028));
    d = min(d, length(g - vec2<f32>(0.0205, 0.058)) - 0.0034);
    return vec3<f32>(max(body, deck), lit, smoothstep(0.0015, -0.0015, d));
}

fn sea(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Noon over the open sea: she stands on a white tower and sings.
    let hz = 0.54;
    var col = cumulus(mix(P[2].rgb * 1.10, P[0].rgb * 0.74, clamp(q.y / hz, 0.0, 1.0)), q, aspect, t, hz - 0.03);
    let sun = q - vec2<f32>(aspect * 0.60, 0.05);
    let ray = pow(vnoise(vec2<f32>(atan2(sun.y, sun.x) * 8.0 + t * 0.08, 1.0)), 2.0);
    col = col + P[3].rgb * (exp(-length(sun) * 7.0) * 0.8 + ray * exp(-length(sun) * 1.8) * (0.22 + 0.4 * ST.z));
    if (q.y > hz) { col = ocean(q, aspect, t, hz, aspect * 0.60, P[2].rgb * 0.75, P[1].rgb * 0.62, P[3].rgb); }
    // One tower near, others far out.
    for (var i = 2; i >= 0; i = i - 1) {
        let sc = select(select(0.34, 0.24, i == 2), 1.0, i == 0);
        let at = vec2<f32>(aspect * select(select(0.70, 0.93, i == 2), 0.175, i == 0), select(hz + 0.006, 0.640, i == 0));
        let w = tower(vec2<f32>(q.x - at.x, at.y - q.y) / sc, t);
        let haze = select(0.55, 0.0, i == 0);
        col = mix(col, mix(P[3].rgb * 0.86 * w.y + P[1].rgb * 0.08, P[1].rgb * 0.7, haze), w.x);
        if (i == 0) {
            col = mix(col, P[3].rgb * 0.62 + vec3<f32>(0.22, 0.10, -0.12), w.z);
            // Her voice going out over the water.
            let r = length(q - vec2<f32>(at.x, at.y - 0.37));
            for (var j = 0; j < 8; j = j + 1) {
                let h = G.hits[j];
                col = col + vec3<f32>(1.0, 0.85, 0.40) * exp(-pow((r - 0.02 - h.y * 0.55) * 80.0, 2.0)) * exp(-h.y * 1.5) * h.z * 0.40;
            }
        }
    }
    return col;
}

fn voice(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The song taking hold: gold runs out from her across the whole sea and up into the cloud.
    let hz = 0.50;
    let o = vec2<f32>(aspect * 0.5, 0.33);
    let c = q - o;
    let r = length(c);
    let K = max(G.world.y, ST.z);
    let grow = 1.0 - exp(-ST.x * 0.5);
    var col = cumulus(mix(P[2].rgb, P[1].rgb * 0.62, clamp(q.y / hz, 0.0, 1.0)), q, aspect, t, hz - 0.02);
    if (q.y > hz) { col = ocean(q, aspect, t, hz, aspect * 0.5, P[2].rgb * 0.7, P[1].rgb * 0.5, P[0].rgb); }
    let front = grow * 1.5 + 0.10 * (fbm(q * 5.0 + vec2<f32>(t * 0.1)) - 0.5);
    let lum = dot(col, vec3<f32>(0.3, 0.55, 0.25));
    col = mix(col, mix(vec3<f32>(0.30, 0.10, 0.06), mix(P[0].rgb, P[3].rgb, 0.25), clamp(lum * 1.5, 0.0, 1.0)) * (0.35 + 0.75 * lum), smoothstep(front, front - 0.35, r) * 0.88);
    // Curtains of light that sway like cloth, and glitter hanging in them.
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let x = q.x + 0.09 * sin(q.y * (3.0 + fl) + t * (0.5 + 0.12 * fl) + fl * 2.0);
        let fold = pow(vnoise(vec2<f32>(x * (5.0 + 3.0 * fl) + fl * 9.0, t * 0.16)), 3.0);
        col = col + mix(P[0].rgb, P[3].rgb, 0.25 * fl) * fold * smoothstep(0.02, 0.30, q.y) * smoothstep(hz + 0.14, hz - 0.10, q.y) * (0.34 + 0.5 * K) * grow;
    }
    let sp = rot(q, 0.4) * 34.0;
    let id = floor(sp + vec2<f32>(0.0, t * 0.8));
    let h = hash(id);
    let tw = pow(0.5 + 0.5 * sin(t * (1.5 + 3.0 * h) + h * 40.0), 6.0);
    let e = fract(sp + vec2<f32>(0.0, t * 0.8)) - 0.5;
    col = col + P[3].rgb * step(0.72, h) * tw * (exp(-abs(e.x) * 30.0 - abs(e.y) * 7.0) + exp(-abs(e.y) * 30.0 - abs(e.x) * 7.0)) * 0.75 * grow;
    // Rings of sound, drawn close together like a groove.
    col = col + mix(P[0].rgb, P[3].rgb, 0.4) * max(waves(q, o, 70.0), 0.0) * 0.15;
    let aim = abs(r - 0.215 - 0.008 * sin(t * 1.2));
    let a = atan2(c.y, c.x);
    col = col + P[3].rgb * (exp(-aim * 420.0) * 0.7 + exp(-aim * 40.0) * 0.12) * (0.55 + 0.45 * sin(a * 3.0 + t * 0.7)) * (0.7 + 0.8 * K);
    return col + P[3].rgb * exp(-r * 7.5) * (0.34 + 0.6 * K);
}

fn gate(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Something opens over the sea: whirlpools of blue and green, with teal lightning under them.
    let hz = 0.56;
    let K = max(G.world.y, ST.z);
    var col = mix(P[2].rgb * 0.6, P[1].rgb * 0.46, clamp(q.y / hz, 0.0, 1.0));
    let cl = fbm(vec2<f32>(q.x * 1.8 - t * 0.04, q.y * 5.0));
    col = mix(col, P[2].rgb * 0.5 + P[1].rgb * 0.30, smoothstep(0.42, 0.72, cl) * 0.8);
    if (q.y > hz) { col = ocean(q, aspect, t, hz, aspect * 0.5, P[2].rgb * 0.5, P[1].rgb * 0.36, P[0].rgb); }
    for (var i = 0; i < 3; i = i + 1) {
        let fi = f32(i);
        let at = vec2<f32>(aspect * select(select(0.14, 0.87, i == 2), 0.5, i == 0), select(0.30 - 0.03 * fi, 0.25, i == 0));
        let size = select(0.150 + 0.02 * sin(t * 0.7 + fi), 0.265, i == 0) * (1.0 - exp(-ST.x * 1.1 + 0.4 * fi - 0.2)) * (1.0 + 0.10 * K);
        let c = (q - at) * vec2<f32>(0.86, 1.0) / max(size, 0.02);
        let r = length(c);
        if (r > 1.9) { continue; }
        let a = atan2(c.y, c.x);
        let ls = log(r + 0.06);
        // Arms wound in; sampled on the circle so there is no seam.
        let turn = a + ls * 2.6 - t * 0.55;
        let w = vec2<f32>(cos(turn), sin(turn)) * (1.2 + r);
        let f = fbm(w * 1.5 + vec2<f32>(fi * 5.0, t * 0.10));
        let g = fbm(w * 3.4 + vec2<f32>(t * 0.2, fi * 3.0));
        var neb = mix(P[1].rgb * 0.8, P[0].rgb, smoothstep(0.35, 0.68, f)) * (0.35 + 1.0 * g);
        neb = neb + P[3].rgb * smoothstep(0.60, 0.80, g) * 0.6 + P[3].rgb * exp(-r * 5.0) * (0.8 + 0.8 * K);
        let rag = r + 0.35 * (f - 0.5);
        col = mix(col, neb * 0.86, smoothstep(1.0, 0.78, rag));
        col = col + mix(P[0].rgb, P[3].rgb, 0.4) * exp(-abs(rag - 0.96) * 16.0) * 0.30 * (0.7 + K);
    }
    // Lightning on the water, new for every few beats, thrown up from the note just played.
    for (var i = 0; i < 4; i = i + 1) {
        let h = G.hits[i];
        if (h.y > 0.7) { continue; }
        let top = vec2<f32>(aspect * mix(h.x, 0.5, 0.35), 0.30);
        let u = clamp((q.y - top.y) / (0.68 - top.y), 0.0, 1.0);
        let jag = 0.10 * (vnoise(vec2<f32>(q.y * 9.0, h.x * 90.0)) - 0.5) + 0.04 * (vnoise(vec2<f32>(q.y * 36.0, h.x * 50.0)) - 0.5);
        let d = abs(q.x - mix(top.x, h.x * aspect, u) - jag * (1.0 - u * 0.6));
        col = col + mix(P[0].rgb, P[3].rgb, 0.5) * (exp(-d * 420.0) + exp(-d * 26.0) * 0.16) * step(top.y, q.y) * step(q.y, 0.70) * (1.0 - h.y / 0.7) * h.z * 0.8;
    }
    return col;
}

// A smooth, drifting thing with no face: p from its middle. Negative inside.
fn hull(p: vec2<f32>, t: f32) -> f32 {
    let ax = abs(p.x);
    var d = length(p * vec2<f32>(0.95, 1.20)) - 0.125;
    // Four long blades sweeping back from it.
    for (var i = 0; i < 2; i = i + 1) {
        let s = select(-1.0, 1.0, i == 1);
        let e = rot(vec2<f32>(ax - 0.075, p.y - s * 0.030), -s * 0.36 + 0.07 * sin(t * 0.8 + f32(i)));
        let u = clamp(e.x / 0.31, 0.0, 1.0);
        d = min(d, max(abs(e.y - s * 0.055 * sin(u * 3.0)) - 0.046 * (1.0 - u) * (0.6 + 0.9 * u) - 0.001, max(-e.x, e.x - 0.31)));
    }
    let crown = rot(vec2<f32>(p.x, p.y + 0.10), 0.0);
    let v = clamp(-crown.y / 0.13, 0.0, 1.0);
    return min(d, max(abs(crown.x) - 0.030 * (1.0 - v) - 0.001, max(crown.y, -crown.y - 0.13)));
}

fn unknown(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Broad daylight, and it is hanging there, white and pink, with one red heart.
    let hz = 0.60;
    let K = max(G.world.y, ST.z);
    var col = cumulus(mix(P[2].rgb, P[1].rgb * 0.70, clamp(q.y / hz, 0.0, 1.0)), q, aspect, t * 1.6, hz - 0.02);
    if (q.y > hz) { col = ocean(q, aspect, t * 1.3, hz, aspect * 0.5, P[2].rgb * 0.7, P[1].rgb * 0.45, P[3].rgb); }
    let at = vec2<f32>(aspect * 0.5 + 0.03 * sin(t * 0.5), 0.265 + 0.014 * sin(t * 0.9));
    let c = q - at;
    let r = length(c);
    let a = atan2(c.y, c.x);
    // Magenta power streaming off it.
    let turn = vec2<f32>(cos(a), sin(a));
    let f = fbm(turn * 2.4 + vec2<f32>(0.0, -r * 5.0 + t * 1.4) + vec2<f32>(t * 0.1));
    let halo_v = exp(-r * 4.2) * smoothstep(0.34, 0.74, f);
    col = mix(col, P[0].rgb * 0.95, clamp(halo_v * (1.0 + 1.1 * K), 0.0, 0.85));
    let sc = 1.45;
    let p = c / sc;
    let d = hull(p, t) * sc;
    let e = vec2<f32>(0.004, 0.0);
    let nx = (hull(p + e.xy, t) - hull(p - e.xy, t)) / 0.008;
    let ny = (hull(p + e.yx, t) - hull(p - e.yx, t)) / 0.008;
    let round_v = clamp(-d * 13.0, 0.0, 1.0);
    let lit = clamp(0.60 - 0.42 * ny * (1.0 - round_v) - 0.14 * nx + 0.24 * round_v, 0.0, 1.0);
    var skin = mix(P[0].rgb * 0.62 + P[1].rgb * 0.10, P[3].rgb * 0.92, lit);
    // Violet lines that run inward along it when it is struck.
    let seam = min(abs(abs(p.x) - 0.052 - 0.35 * p.y * p.y * 6.0), abs(p.y - 0.020 + 0.5 * p.x * p.x));
    skin = mix(skin, vec3<f32>(0.36, 0.10, 0.62) * (1.0 + 1.4 * K), smoothstep(0.0042, 0.0020, seam) * 0.9);
    let contour = abs(fract(-d * 26.0 - t * 0.35) - 0.5);
    skin = mix(skin, vec3<f32>(0.50, 0.20, 0.75), smoothstep(0.07, 0.02, contour) * 0.42);
    let er = length(p * vec2<f32>(1.0, 1.0));
    let iris = 0.55 + 0.45 * vnoise(vec2<f32>(a * 9.0, er * 60.0 - t));
    skin = mix(skin, vec3<f32>(0.10, 0.0, 0.04), smoothstep(0.050, 0.047, er));
    skin = mix(skin, vec3<f32>(1.0, 0.08, 0.14) * iris * (1.0 + 1.2 * K), smoothstep(0.040, 0.037, er));
    skin = mix(skin, vec3<f32>(1.0, 0.75, 0.72), smoothstep(0.013, 0.009, er));
    col = mix(col, skin, smoothstep(0.002, -0.002, d));
    col = col + P[0].rgb * exp(-abs(d) * 90.0) * 0.18;
    // The red light out of the heart of it, on the hard chords.
    let beam = exp(-abs(c.y) * 130.0) * exp(-abs(c.x) * 2.0) + exp(-abs(c.x) * 130.0) * exp(-abs(c.y) * 4.0) * 0.6;
    return col + vec3<f32>(1.0, 0.16, 0.24) * (beam * 1.1 + exp(-r * 13.0) * 0.8) * K;
}

fn light(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The last strike: the sky goes red, and a white cross of light opens over the sea.
    let hz = 0.60;
    let K = max(G.world.y, ST.z);
    let o = vec2<f32>(aspect * 0.5, 0.27);
    let c = q - o;
    let r = length(c);
    let a = atan2(c.y, c.x);
    let p = vec2<f32>(q.x * 1.6 + t * 0.03, q.y * 3.4);
    let f = heap(p, t);
    var col = mix(P[2].rgb, P[1].rgb * 0.70, clamp(q.y / hz + 0.15, 0.0, 1.0));
    col = mix(col, mix(P[2].rgb * 0.8, mix(P[1].rgb, P[0].rgb, 0.55) * 0.95, f.y), smoothstep(0.38, 0.66, f.x) * 0.8);
    if (q.y > hz) { col = ocean(q, aspect, t, hz, o.x, P[2].rgb * 0.55, P[1].rgb * 0.40, P[0].rgb); }
    let wide = 1.0 + 0.8 * K + 0.12 * sin(t * 1.3);
    let bar_h = exp(-abs(c.y) * 95.0 / wide - pow(abs(c.x) * 0.9, 2.0) * 1.6);
    let bar_v = exp(-abs(c.x) * 95.0 / wide - pow(abs(c.y) * 1.7, 2.0) * 1.6);
    let soft = exp(-abs(c.y) * 14.0 - abs(c.x) * 2.0) + exp(-abs(c.x) * 14.0 - abs(c.y) * 3.0);
    let ray = pow(vnoise(vec2<f32>(a * 10.0 + t * 0.12, 1.0)), 2.0) * step(abs(a), 3.05);
    col = col + P[3].rgb * ((bar_h + bar_v) * 0.95 + exp(-r * 15.0) * 1.2) + P[0].rgb * (soft * 0.42 + ray * exp(-r * 1.8) * (0.35 + 0.6 * K));
    // Flecks of light hanging in the air, rising.
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let g = q * (9.0 + 6.0 * fl) + vec2<f32>(0.3 * sin(t * 0.5 + fl), t * (0.35 + 0.15 * fl));
        let id = floor(g);
        let h = hash(id + vec2<f32>(fl * 17.0));
        let e = fract(g) - vec2<f32>(0.3 + 0.4 * h, 0.3 + 0.4 * fract(h * 13.0));
        let s = abs(e.x) + abs(e.y);
        col = col + P[3].rgb * step(0.55, h) * (smoothstep(0.075, 0.03, s) * 0.8 + exp(-s * 14.0) * 0.20) * (0.55 + 0.45 * sin(t * 2.0 + h * 30.0));
    }
    return col + P[3].rgb * max(waves(q, o, 80.0), 0.0) * 0.12;
}

fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    if (scene == 10u) { return sea(q, aspect, t); }
    if (scene == 11u) { return voice(q, aspect, t); }
    if (scene == 12u) { return gate(q, aspect, t); }
    if (scene == 13u) { return unknown(q, aspect, t); }
    return light(q, aspect, t);
}

// A drop is a held note loud enough to ring the air: close-set waves run out from the middle.
fn story_bend(q: vec2<f32>, scene: u32, aspect: f32, t: f32) -> vec3<f32> {
    let da = G.prev[2].a;
    if (da > 2.4) { return vec3<f32>(q, 0.0); }
    let c = q - vec2<f32>(aspect * 0.5, 0.36);
    let r = length(c);
    let x = r - da * 0.70;
    let life = 1.0 - da / 2.4;
    let hold = exp(-x * x * 16.0) * life;
    return vec3<f32>(q - c / max(r, 0.01) * sin(x * 52.0) * hold * 0.030, hold * (0.14 + 0.45 * pow(0.5 + 0.5 * cos(x * 52.0), 6.0)));
}
