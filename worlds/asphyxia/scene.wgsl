// Backdrops for Asphyxia, after its music video and the Tokyo Ghoul:re opening:
// 10 turquoise sky closed in by black, 11 the grand piano in the dark, 12 the flood of petals,
// 13 Tokyo in single colours, 14 inside the kagune, 15 the split of white and black, 16 the
// ring of light on the water. Every note played reaches these through G.hits.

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


fn edges(p: vec2<f32>) -> vec3<f32> {
    // Voronoi: distance to the nearest edge (roughly), and the cell's own two numbers.
    let n = floor(p);
    let f = fract(p);
    var d1 = 9.0;
    var d2 = 9.0;
    var id = vec2<f32>(0.0);
    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let g = vec2<f32>(f32(i), f32(j));
            let o = vec2<f32>(hash(n + g), hash(n + g + vec2<f32>(37.2, 17.9)));
            let d = length(g + o - f);
            if (d < d1) { d2 = d1; d1 = d; id = n + g; } else if (d < d2) { d2 = d; }
        }
    }
    return vec3<f32>(d2 - d1, hash(id + vec2<f32>(3.1, 8.7)), hash(id + vec2<f32>(71.0, 2.3)));
}

// The video keeps shrinking the picture into a flat pink card. How far that has gone comes
// from the last hard chord; what it returns is 1 inside the picture and 0 on the card.
fn card(q: vec2<f32>, aspect: f32, shut: f32) -> f32 {
    let m = vec2<f32>(aspect * 0.5, 0.36);
    let half = mix(vec2<f32>(aspect * 0.60, 0.62), vec2<f32>(aspect * 0.37, 0.235), shut);
    let d = abs(q - m) - half;
    return step(max(d.x, d.y), 0.0);
}

fn framed(col: vec3<f32>, q: vec2<f32>, aspect: f32) -> vec3<f32> {
    let pink = vec3<f32>(1.0, 0.56, 0.64);
    // Opens on the card, then lets the picture go; hard chords bring it back for a moment.
    let shut = clamp(1.0 - smoothstep(1.2, 2.0, ST.x) + smoothstep(0.35, 0.8, ST.z) * step(0.5, ST.y), 0.0, 1.0);
    let ease = shut * shut * (3.0 - 2.0 * shut);
    var out = mix(pink * 0.62, col, card(q, aspect, ease));
    // The thin pink line it always leaves behind.
    let d = abs(abs(q - vec2<f32>(aspect * 0.5, 0.355)) - vec2<f32>(aspect * 0.455, 0.300));
    let inb = step(abs(q.x - aspect * 0.5), aspect * 0.455 + 0.002) * step(abs(q.y - 0.355), 0.302);
    let line_v = max(smoothstep(0.0030, 0.0015, d.x), smoothstep(0.0030, 0.0015, d.y)) * inb;
    out = mix(out, pink * 0.95, line_v * (1.0 - ease) * 0.85);
    return out;
}

fn azure(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The opening's first breath: turquoise sky, before the black closes in from the edges.
    let p = q * vec2<f32>(1.3, 1.7) + vec2<f32>(t * 0.02, 0.0);
    let h = heap(p, t);
    let k = heap(p * 2.1 + vec2<f32>(7.0, 2.0), t * 1.5);
    var col = mix(P[1].rgb * 0.72, P[0].rgb * 0.78, clamp(q.y * 1.2, 0.0, 1.0));
    col = mix(col, mix(P[0].rgb * 0.62, P[3].rgb * 0.88, h.y), smoothstep(0.36, 0.66, h.x) * 0.9);
    col = mix(col, P[3].rgb * 0.80, smoothstep(0.52, 0.72, k.x) * k.y * 0.5);
    let c = (q - vec2<f32>(aspect * 0.5, 0.34)) * vec2<f32>(0.62, 1.0);
    let r = length(c);
    col = col + P[3].rgb * exp(-r * 4.5) * (0.20 + 0.35 * ST.z);
    // Black, ragged like torn paper, breathing in with the song.
    let a = atan2(c.y, c.x);
    let hole = 0.56 - 0.12 * ST.y - 0.05 * sin(t * 0.8) - 0.10 * max(G.world.y, ST.z);
    let torn = 0.10 * (fbm(vec2<f32>(a * 3.0, t * 0.12) + c * 4.0) - 0.5) + 0.035 * vnoise(vec2<f32>(a * 24.0, t * 0.7));
    let edge = r + torn - hole;
    col = mix(col, P[2].rgb * 0.25, smoothstep(0.0, 0.012, edge));
    // Cracks of light running back from the tear, one with each note.
    let lane = a * 13.0;
    let lh = hash(vec2<f32>(floor(lane), 2.0));
    let crack = pow(1.0 - abs(fract(lane + 0.5 * vnoise(vec2<f32>(r * 16.0, floor(lane)))) * 2.0 - 1.0), 16.0) * step(0.4, lh);
    col = col + P[0].rgb * crack * step(0.0, edge) * exp(-edge * 7.0) * (0.15 + 1.3 * keyglow(q.x / aspect, 6.0, 1.8));
    return col + P[0].rgb * exp(-abs(edge) * 110.0) * 0.35;
}

fn grand(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The video's black room: a grand piano, one hard light, and an arc of white behind.
    let K = max(G.world.y, ST.z);
    let c = q - vec2<f32>(aspect * 0.5, 0.40);
    var col = P[2].rgb * 0.5 + P[1].rgb * 0.05 * fbm(q * 3.0 + vec2<f32>(t * 0.06, 0.0));
    let arc = abs(c.y + 0.02 - 0.10 * c.x * c.x);
    col = col + P[3].rgb * (exp(-arc * 260.0) * 0.8 + exp(-arc * 24.0) * 0.16) * smoothstep(0.95, 0.25, abs(c.x)) * (0.55 + 0.8 * K + 0.4 * G.pulse);
    // A keyboard laid across each side at an angle, its keys going down as the notes come.
    for (var i = 0; i < 2; i = i + 1) {
        let s = select(-1.0, 1.0, i == 1);
        let e = rot(vec2<f32>((q.x - aspect * 0.5) * s - aspect * 0.36, q.y - 0.36), -1.02);
        let along = e.x;
        let across = e.y;
        if (abs(across) < 0.115 && abs(along) < 0.75) {
            let kx = along * 21.0;
            let id = floor(kx);
            let on = keyglow(fract(id * 0.137 + 0.5 * f32(i)), 24.0, 3.0);
            let lit = 0.36 + 0.40 * smoothstep(-0.115, 0.115, across) + 0.25 * exp(-abs(along) * 4.0);
            var key = P[3].rgb * lit * (1.0 - 0.35 * clamp(on, 0.0, 1.0)) + vec3<f32>(1.0, 0.35, 0.5) * clamp(on, 0.0, 1.0) * 0.55;
            key = key * smoothstep(0.02, 0.07, min(fract(kx), 1.0 - fract(kx)));
            let m = id - 7.0 * floor(id / 7.0);
            let bk = abs(fract(kx + 0.5) - 0.5);
            let has = 1.0 - step(abs(m - 0.0), 0.1) - step(abs(m - 3.0), 0.1);
            let next = floor(kx + 0.5) - 7.0 * floor(floor(kx + 0.5) / 7.0);
            let gap = step(abs(next), 0.1) + step(abs(next - 3.0), 0.1);
            key = mix(key, P[2].rgb * 0.6 + P[3].rgb * 0.16 * smoothstep(0.10, 0.02, abs(fract(kx + 0.5) - 0.40)), step(bk, 0.29) * step(across, 0.030) * (1.0 - clamp(gap, 0.0, 1.0)) * step(-0.5, has));
            let shade = smoothstep(0.75, 0.30, abs(along));
            col = mix(col, key, shade);
        } else {
            // The case, black lacquer with the light sliding along it.
            let d = abs(across) - 0.115;
            col = col + P[3].rgb * exp(-d * 70.0) * step(0.0, d) * 0.16 * smoothstep(0.8, 0.2, abs(along)) * (0.6 + 0.4 * sin(along * 7.0 - t));
        }
    }
    // Haze and lamps from the band's room.
    for (var i = 0; i < 6; i = i + 1) {
        let fi = f32(i);
        let l = vec2<f32>(aspect * (0.10 + 0.16 * fi), 0.14 + 0.05 * sin(fi * 3.0));
        let r = length(q - l);
        col = col + mix(P[1].rgb, P[3].rgb, 0.6) * (exp(-r * 60.0) * 0.9 + exp(-r * 9.0) * 0.12) * (0.5 + 0.5 * sin(t * 1.1 + fi * 2.0) + K);
    }
    return framed(col, q, aspect);
}

// One layer of petals pressed against the lens.
fn drift(under: vec3<f32>, q: vec2<f32>, sc: f32, t: f32, seed: f32, light: f32) -> vec3<f32> {
    var col = under;
    let g = q * sc + vec2<f32>(sin(t * 0.21 + seed) * 0.5 + seed * 3.1, -t * (0.16 + 0.05 * seed));
    let n = floor(g);
    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let c = n + vec2<f32>(f32(i), f32(j));
            let h = hash(c + vec2<f32>(seed * 13.0));
            let k = hash(c + vec2<f32>(seed * 7.0, 31.0));
            let o = c + 0.5 + 0.42 * (vec2<f32>(h, k) - 0.5) * 2.0;
            let turn = h * 6.28 + 0.5 * sin(t * (0.5 + k) + h * 9.0);
            let p = rot(g - o, turn) * vec2<f32>(1.0, 1.15 + 0.5 * sin(t * 0.7 + k * 9.0));
            // Round at the tip, drawn in at the base, with a little notch.
            let r = length(p);
            let a = atan2(p.y, p.x);
            let rim = 0.66 * (0.80 + 0.20 * cos(a)) - 0.05 * exp(-a * a * 30.0) - 0.16 * smoothstep(2.0, 3.14, abs(a));
            let d = r - rim;
            if (d > 0.10) { continue; }
            let tone = mix(mix(P[0].rgb, P[1].rgb, smoothstep(0.55, 0.95, k)), P[3].rgb, 0.45 * step(k, 0.22));
            let vein = 0.5 + 0.5 * sin(a * 26.0 + r * 3.0);
            let fold = clamp(0.35 + 0.75 * (p.x + 0.5) + 0.25 * p.y, 0.0, 1.2);
            let body = tone * (0.16 + 0.62 * fold * fold) * (0.86 + 0.14 * vein) + P[3].rgb * exp(-abs(d + 0.02) * 40.0) * 0.16;
            col = mix(col * (1.0 - 0.55 * smoothstep(0.10, 0.0, d)), body * light, smoothstep(0.012, -0.012, d));
        }
    }
    return col;
}

fn flood(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The flood of petals. Notes push them aside and light them from beneath.
    var p = q;
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        if (h.y > 1.6) { continue; }
        let d = q - vec2<f32>(h.x * aspect, 0.55 - 0.25 * h.y);
        p = p - d * exp(-dot(d, d) * 16.0) * h.z * (1.0 - h.y / 1.6) * 0.75;
    }
    let K = max(G.world.y, ST.z);
    var col = P[2].rgb * 0.6 + P[1].rgb * 0.15;
    let light = 0.72 + 0.35 * K;
    col = drift(col, p, 7.5, t, 1.0, light * 0.45);
    col = drift(col, p, 5.2, t, 2.0, light * 0.72);
    col = drift(col, p, 3.6, t, 3.0, light);
    let mid = smoothstep(0.75, 0.10, abs(q.x - aspect * 0.5));
    return framed(col * (1.0 - 0.50 * mid) + P[0].rgb * keyglow(q.x / aspect, 7.0, 2.0) * 0.12, q, aspect);
}

fn duotone(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Tokyo at night in one flat colour at a time, red, then green, then violet.
    let K = max(G.world.y, ST.z);
    let step_v = ST.x * 0.36;
    let n = floor(step_v);
    let m = n - 3.0 * floor(n / 3.0);
    let ink = select(select(P[0].rgb, vec3<f32>(0.10, 0.85, 0.42), m > 0.5), vec3<f32>(0.52, 0.26, 1.0), m > 1.5);
    let side_s = select(-1.0, 1.0, fract(n * 0.5) > 0.25);
    let hz = 0.60;
    // A new colour slides across behind a hard white edge.
    let cut = (q.x / aspect - 0.5) * side_s + 0.5 + (q.y - 0.4) * 0.22 - smoothstep(0.0, 0.16, fract(step_v)) * 1.5 + 0.2;
    let m0 = n - 1.0 - 3.0 * floor((n - 1.0) / 3.0);
    let ink0 = select(select(P[0].rgb, vec3<f32>(0.10, 0.85, 0.42), m0 > 0.5), vec3<f32>(0.52, 0.26, 1.0), m0 > 1.5);
    let tone = mix(ink, ink0, step(0.0, cut));
    let lean = q.x + (q.y - 0.4) * 0.16 * (q.x - aspect * 0.5);
    var col = mix(P[2].rgb * 0.5, tone * 0.62, smoothstep(-0.1, 0.62, q.y + 0.25 * (fbm(q * 2.2 + vec2<f32>(t * 0.05, 0.0)) - 0.5)));
    for (var l = 0; l < 4; l = l + 1) {
        let fl = f32(l);
        let sc = 15.0 - 3.1 * fl;
        let gx = lean * sc + fl * 3.7 + t * 0.03 * fl;
        let id = floor(gx);
        let h = hash(vec2<f32>(id, fl + 3.0));
        let side = abs(q.x / aspect - 0.5) * 2.0;
        let top = hz - (0.05 + 0.30 * h * (0.35 + side)) * (0.55 + 0.22 * fl);
        if (q.y > top && fract(gx) > 0.04) {
            let wv = vec2<f32>(fract(gx) * (5.0 + floor(h * 4.0)), (q.y - top) * (95.0 - 13.0 * fl));
            let on = hash(floor(wv) + vec2<f32>(id * 5.0, fl));
            let pane = step(0.25, fract(wv.x)) * step(0.35, fract(wv.y));
            let face = mix(tone * (0.40 - 0.09 * fl), P[2].rgb * 0.4, 0.25 + 0.17 * fl);
            col = face + tone * pane * step(0.35, on) * (0.10 + 0.05 * fl) + P[3].rgb * pane * step(0.80, on) * (0.12 + 1.0 * keyglow(q.x / aspect, 11.0, 1.7));
        }
    }
    // The title's red beam, standing up through the middle and lying across the town.
    let bx = abs(q.x - aspect * 0.5 - 0.19);
    let by = abs(q.y - 0.345);
    let beam = (exp(-bx * 420.0) + exp(-bx * 34.0) * 0.25) + (exp(-by * 420.0) + exp(-by * 34.0) * 0.20) * exp(-bx * 1.6);
    col = col + vec3<f32>(1.0, 0.10, 0.12) * beam * (0.30 + 0.9 * K);
    col = col + P[3].rgb * exp(-abs(cut) * 260.0) * 0.7;
    if (q.y > hz) {
        let dy = q.y - hz;
        col = P[2].rgb * 0.4 + tone * (0.24 * exp(-dy * 8.0) + 0.35 * keyglow(q.x / aspect, 9.0, 1.8) * exp(-dy * 3.0));
    }
    return col;
}

fn kagune(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let c = q - vec2<f32>(aspect * 0.5, 0.5);
    // Cells drifting in the blood.
    let e = edges(q * 5.0 + vec2<f32>(fbm(q * 2.0 + vec2<f32>(t * 0.1, 0.0)) * 1.5, -t * 0.16));
    var col = mix(P[2].rgb * 0.7, P[1].rgb * 0.30, fbm(q * 2.3 - vec2<f32>(0.0, t * 0.1)));
    col = col + P[0].rgb * (exp(-e.x * 16.0) * 0.20 + 0.10 * step(0.8, e.y)) * (0.8 + 0.8 * G.pulse);
    // Tentacles of scales, out of the dark below and back round the edges.
    for (var i = 0; i < 8; i = i + 1) {
        let fi = f32(i);
        let sd = select(-1.0, 1.0, (i & 1) == 1);
        let d = q - vec2<f32>(aspect * 0.5 + sd * (0.10 + 0.03 * fi), 1.08);
        let r = length(d);
        let reach = 0.62 + 0.13 * hash(vec2<f32>(fi, 4.0)) + 0.16 * ST.y + 0.08 * G.world.y;
        if (r > reach) { continue; }
        let u = r / reach;
        let lean = sd * (0.30 + 0.24 * floor(fi * 0.5)) + sd * u * u * 0.55 * sin(t * 0.6 + fi) + 0.14 * sin(u * 8.0 - t * 2.1 + fi * 1.7) * u;
        let off = (atan2(d.x, -d.y) - lean) * r;
        let half = 0.052 * (1.0 - u * u) * (0.8 + 0.5 * hash(vec2<f32>(fi, 9.0))) + 0.001;
        let k = off / half;
        if (abs(k) < 1.0) {
            let sc = vec2<f32>(k * 1.6, r * 30.0 - abs(k) * 0.9);
            let row = floor(sc.y);
            let tile = fract(sc.x + 0.5 * fract(row * 0.5) * 2.0) - 0.5;
            let scale = smoothstep(0.55, 0.0, length(vec2<f32>(tile, fract(sc.y) - 0.15)));
            var run = 0.0;
            for (var j = 0; j < 8; j = j + 1) {
                let h = G.hits[j];
                run = run + exp(-pow((u - h.y * 1.5) * 9.0, 2.0)) * h.z * step(abs(fract(h.w * 9.0) - hash(vec2<f32>(fi, 2.0))), 0.3);
            }
            let body = sqrt(max(1.0 - k * k, 0.0));
            col = P[1].rgb * 0.18 + P[0].rgb * (0.08 + 0.55 * scale * body) + P[3].rgb * pow(body, 9.0) * scale * 0.10;
            col = col + mix(P[0].rgb, P[3].rgb, 0.35) * (run * (0.35 + scale) + smoothstep(0.75, 1.0, abs(k)) * (0.40 + 0.7 * ST.z));
        }
    }
    return col + P[0].rgb * motes(q * 1.6, t, -1.0) * 0.6 + P[0].rgb * exp(-length(c) * 4.0) * 0.12;
}

fn split(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // White half, black half. Blue breaks out of one edge and red out of the other.
    let K = max(G.world.y, ST.z);
    let x = q.x - aspect * 0.5 + 0.16 * (q.y - 0.36) + 0.03 * sin(t * 0.7);
    let jag = 0.10 * (abs(fract(q.y * 5.0 + 0.4 * vnoise(vec2<f32>(q.y * 9.0, floor(t * 1.4)))) - 0.5) - 0.25) + 0.04 * (vnoise(vec2<f32>(q.y * 40.0, floor(t * 1.4) + 3.0)) - 0.5);
    let d = x + jag * (1.0 + 1.2 * K);
    let grain = fbm(q * 3.0 + vec2<f32>(t * 0.05, 0.0));
    let paper = P[3].rgb * (0.60 + 0.10 * grain);
    let night = P[2].rgb * 0.4 + P[0].rgb * 0.10 * grain;
    var col = mix(paper, night, smoothstep(-0.002, 0.002, d));
    // Shards along the seam.
    let e = edges(vec2<f32>(q.x * 7.0, q.y * 4.0) + vec2<f32>(0.0, floor(t * 1.4) * 3.0));
    let near = exp(-abs(d) * (9.0 - 4.0 * K));
    let shard = step(1.0 - near * 0.95, e.y);
    col = mix(col, mix(vec3<f32>(0.08, 0.20, 0.72), P[0].rgb * 0.85, step(0.0, d)) * (0.7 + 0.5 * e.z), shard * smoothstep(0.02, 0.05, e.x));
    // An eye on either side: a human one drawn in ink, and the red one.
    for (var i = 0; i < 2; i = i + 1) {
        let s = select(-1.0, 1.0, i == 1);
        let c = q - vec2<f32>(aspect * (0.5 + 0.335 * s), 0.33);
        let u = c.x / 0.21;
        let open = 0.085 * (1.0 - 0.94 * pow(abs(sin(t * 0.31 + 0.6)), 60.0));
        let lidt = -open * pow(max(1.0 - u * u, 0.0), 0.65) - 0.012 * u * s;
        let lidb = open * 0.72 * pow(max(1.0 - u * u, 0.0), 0.9) - 0.012 * u * s;
        let inside = step(lidt, c.y) * step(c.y, lidb) * step(abs(u), 1.0);
        let look = vec2<f32>(0.018 * sin(t * 0.5), 0.004);
        let r = length(c - look);
        let a = atan2(c.y, c.x);
        let ink = select(P[2].rgb * 0.3, P[0].rgb, i == 1);
        var ball = select(P[3].rgb * 0.86, P[2].rgb * 0.15, i == 1);
        let fib = 0.55 + 0.45 * vnoise(vec2<f32>(a * 16.0, r * 24.0));
        let iris = select(mix(P[1].rgb, P[2].rgb, 0.4) * fib, P[0].rgb * (0.55 + 0.6 * fib) * (1.0 + K), i == 1);
        ball = mix(ball, iris, smoothstep(0.063, 0.060, r));
        ball = mix(ball, vec3<f32>(0.0), max(smoothstep(0.026, 0.023, r), smoothstep(0.004, 0.0, abs(r - 0.062))));
        ball = ball + P[3].rgb * smoothstep(0.012, 0.009, length(c - look - vec2<f32>(-0.022, -0.022))) * 0.9;
        if (i == 1) {
            // Veins creeping out over the skin.
            let v = pow(1.0 - abs(2.0 * vnoise(vec2<f32>(a * 5.0, r * 13.0 - t * 0.08)) - 1.0), 14.0);
            col = col + P[0].rgb * v * exp(-r * 8.0) * (0.55 + 0.9 * K) * (1.0 - inside);
        }
        col = mix(col, ball, inside);
        let lash = min(abs(c.y - lidt) / (1.0 + 1.0 * step(c.y, lidt)), abs(c.y - lidb) * 2.6);
        col = mix(col, ink, smoothstep(0.011, 0.007, lash) * step(abs(u), 1.03));
        col = mix(col, ink, smoothstep(0.007, 0.003, abs(c.y - lidt * 1.25 + 0.055 - 0.02 * u * s)) * smoothstep(1.0, 0.7, abs(u)) * 0.8);
    }
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        let r = length(q - vec2<f32>(h.x * aspect, 0.66));
        col = mix(col, mix(P[2].rgb * 0.4, P[0].rgb, step(0.0, d)), exp(-pow((r - h.y * 0.6) * 70.0, 2.0)) * exp(-h.y * 2.6) * h.z * 0.6);
    }
    let mid = smoothstep(0.62, 0.15, abs(q.x - aspect * 0.5)) * smoothstep(0.0, 0.3, q.y);
    return mix(col, P[2].rgb * 0.5, 0.55 * mid * step(d, 0.0) + 0.7 * smoothstep(0.62, 0.8, q.y));
}

fn circle(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The opening's last shot: someone small in a ring of light, on black water, the town far off.
    let hz = 0.33;
    let K = max(G.world.y, ST.z);
    var col = mix(P[2].rgb * 0.35, P[1].rgb * 0.30, smoothstep(0.0, hz, q.y));
    let n = fbm(vec2<f32>(q.x * 2.0 - t * 0.02, q.y * 6.0));
    col = col + P[1].rgb * smoothstep(0.45, 0.8, n) * 0.20;
    let gx = q.x * 190.0;
    let h = hash(vec2<f32>(floor(gx), floor(q.y * 210.0)));
    let line_v = smoothstep(0.035, 0.0, abs(q.y - hz + 0.012));
    col = col + mix(P[3].rgb, mix(vec3<f32>(1.0, 0.25, 0.25), P[0].rgb, step(0.5, fract(h * 9.0))), 0.5) * step(0.72, h) * line_v * (0.35 + 0.9 * keyglow(q.x / aspect, 10.0, 1.8));
    if (q.y > hz) {
        let dy = q.y - hz;
        let z = 0.12 / (dy + 0.012);
        let w = fbm(vec2<f32>((q.x - aspect * 0.5) * z * 3.0, z * 6.0 + t * 0.35)) - 0.47;
        col = P[2].rgb * 0.30 + P[1].rgb * (0.10 + 0.5 * max(w, 0.0)) * exp(-dy * 3.0);
        let c = vec2<f32>(q.x - aspect * 0.5, (q.y - 0.50) * 3.2);
        let r = length(c) + w * 0.05;
        // Hard white ring, its glow and its echoes.
        col = col + mix(P[0].rgb, P[3].rgb, 0.6) * (exp(-abs(r - 0.30) * 90.0) * 0.8 + exp(-abs(r - 0.30) * 12.0) * 0.18 + smoothstep(0.30, 0.0, r) * 0.18) * (0.7 + 0.8 * K);
        for (var i = 0; i < 8; i = i + 1) {
            let g = G.hits[i];
            col = col + P[0].rgb * exp(-pow((r - 0.30 - g.y * 0.55) * 34.0, 2.0)) * exp(-g.y * 1.3) * g.z * 0.55;
        }
    }
    let p = (q - vec2<f32>(aspect * 0.5, 0.485)) / 1.5;
    var d = length(p * vec2<f32>(1.0, 0.85) + vec2<f32>(0.0, 0.054)) - 0.0100;
    d = min(d, max(abs(p.x) - 0.011 - 0.10 * (p.y + 0.052), abs(p.y + 0.030) - 0.022));
    d = min(d, max(abs(abs(p.x) - 0.0055) - 0.0036, abs(p.y - 0.006) - 0.018)) * 1.5;
    col = col + P[3].rgb * exp(-abs(p.x) * 26.0) * exp(-max(p.y, -p.y * 0.35) * 22.0) * 0.22;
    return mix(col, P[2].rgb * 0.2, smoothstep(0.002, -0.002, d));
}

fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    if (scene == 10u) { return azure(q, aspect, t); }
    if (scene == 11u) { return grand(q, aspect, t); }
    if (scene == 12u) { return flood(q, aspect, t); }
    if (scene == 13u) { return duotone(q, aspect, t); }
    if (scene == 14u) { return kagune(q, aspect, t); }
    if (scene == 15u) { return split(q, aspect, t); }
    return circle(q, aspect, t);
}

// A drop slices the picture: the two halves slide apart along the cut and close again,
// with torn strips flickering after it.
fn story_bend(q: vec2<f32>, scene: u32, aspect: f32, t: f32) -> vec3<f32> {
    let da = G.prev[2].a;
    var o = vec2<f32>(0.0);
    var shine = 0.0;
    let c = q - vec2<f32>(aspect * 0.5, 0.42);
    if (da < 2.0) {
        for (var i = 0; i < 3; i = i + 1) {
            let late = da - 0.13 * f32(i);
            if (late < 0.0) { continue; }
            let dir = vec2<f32>(cos(-0.42 + 1.1 * f32(i)), sin(-0.42 + 1.1 * f32(i)));
            let side = dot(c, vec2<f32>(-dir.y, dir.x)) - 0.05 * f32(i);
            let hold = pow(max(1.0 - late / 1.6, 0.0), 2.0) * smoothstep(0.0, 0.06, late);
            o = o + dir * sign(side) * 0.055 * hold;
            shine = shine + exp(-abs(side) * mix(500.0, 40.0, hold)) * hold * 1.2;
        }
    }
    let torn = max(1.0 - da / 0.9, 0.0) + 0.35 * ST.z * step(0.6, G.story.y);
    let strip = hash(vec2<f32>(floor(q.y * 46.0), floor(t * 22.0)));
    if (strip > 0.90) { o.x = o.x + (strip - 0.95) * 1.6 * torn; }
    return vec3<f32>(q + o, shine);
}
