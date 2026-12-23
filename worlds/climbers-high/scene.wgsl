// Backdrops for Climber's High!, after the Fuuka opening and the song's own music video:
// 10 the band in teal haze, 11 the sky over the town, 12 the school roof, 13 the live house,
// 14 burnt film. Every note played reaches these through G.hits.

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

// Distance to a limb, a to b, thinning from ra to rb.
fn limb(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32) -> f32 {
    let v = b - a;
    let u = clamp(dot(p - a, v) / dot(v, v), 0.0, 1.0);
    return length(p - a - v * u) - mix(ra, rb, u);
}

// A band lit from behind. Positive where someone or something stands; p from the middle, y up.
fn band(p: vec2<f32>, t: f32) -> f32 {
    var d = 9.0;
    // The drummer on a riser, in the middle.
    d = min(d, length((p - vec2<f32>(0.0, 0.235)) * vec2<f32>(1.0, 0.85)) - 0.026);
    d = min(d, limb(p, vec2<f32>(0.0, 0.190), vec2<f32>(0.0, 0.110), 0.034, 0.030));
    d = min(d, limb(p, vec2<f32>(-0.030, 0.200), vec2<f32>(0.030, 0.200), 0.014, 0.014));
    d = min(d, length(p - vec2<f32>(0.0, 0.062)) - 0.062);
    for (var i = 0; i < 2; i = i + 1) {
        let s = select(-1.0, 1.0, i == 1);
        d = min(d, max(abs(p.x - s * 0.052) - 0.032, abs(p.y - 0.142) - 0.018));
        d = min(d, max(abs(p.x - s * 0.105) - 0.036, abs(p.y - 0.080) - 0.030));
        let tip = 0.012 * sin(t * 9.0 + s);
        d = min(d, length((rot(p - vec2<f32>(s * 0.130, 0.205), s * 0.25 + tip)) * vec2<f32>(1.0, 8.0)) - 0.048);
        d = min(d, length((rot(p - vec2<f32>(s * 0.078, 0.238), s * -0.18 + tip)) * vec2<f32>(1.0, 8.0)) - 0.038);
        d = min(d, max(abs(p.x - s * 0.130) - 0.002, abs(p.y - 0.10) - 0.10));
        let arm = 0.03 * abs(sin(t * 4.6 + s));
        let e = p - vec2<f32>(s * 0.040, 0.195);
        let hand = vec2<f32>(s * 0.045, -0.030 + arm);
        d = min(d, length(e - hand * clamp(dot(e, hand) / dot(hand, hand), 0.0, 1.0)) - 0.010);
    }
    // Four at the front: guitar, bass, keys and one more guitar.
    for (var i = 0; i < 4; i = i + 1) {
        let fi = f32(i);
        let at = select(select(-0.62, -0.36, i == 1), select(0.38, 0.64, i == 3), i > 1);
        let s = select(-1.0, 1.0, i > 1);
        let lean = 0.13 * sin(t * 2.3 + fi * 2.0) + 0.05 * s;
        let e = rot(p - vec2<f32>(at, 0.0), lean * 0.6);
        // Legs apart, a loose shirt, a bent head with hair falling over it.
        d = min(d, limb(e, vec2<f32>(-0.012, 0.125), vec2<f32>(-0.040, 0.0), 0.0150, 0.0095));
        d = min(d, limb(e, vec2<f32>(0.012, 0.125), vec2<f32>(0.044, 0.0), 0.0150, 0.0095));
        d = min(d, limb(e, vec2<f32>(0.0, 0.205), vec2<f32>(0.0, 0.120), 0.0300, 0.0250));
        d = min(d, limb(e, vec2<f32>(-0.022, 0.214), vec2<f32>(0.022, 0.214), 0.0135, 0.0135));
        let hd = e - vec2<f32>(0.008 * s + 0.008 * sin(t * 4.6 + fi), 0.258);
        d = min(d, limb(e, vec2<f32>(0.0, 0.215), vec2<f32>(0.004 * s, 0.250), 0.0090, 0.0090));
        d = min(d, length(hd * vec2<f32>(1.12, 0.92)) - 0.0215 - 0.0030 * sin(atan2(hd.y, hd.x) * 7.0 + fi * 2.0) * step(-0.004, hd.y));
        if (i == 2) {
            // Keys on a stand, both arms out to them.
            d = min(d, max(abs(e.x + 0.075) - 0.100, abs(e.y - 0.138) - 0.0075));
            d = min(d, limb(e, vec2<f32>(-0.150, 0.0), vec2<f32>(-0.010, 0.135), 0.0032, 0.0032));
            d = min(d, limb(e, vec2<f32>(-0.010, 0.0), vec2<f32>(-0.150, 0.135), 0.0032, 0.0032));
            d = min(d, limb(e, vec2<f32>(-0.026, 0.208), vec2<f32>(-0.090, 0.150 + 0.008 * abs(sin(t * 6.0))), 0.0105, 0.0065));
            d = min(d, limb(e, vec2<f32>(0.020, 0.205), vec2<f32>(-0.045, 0.150 + 0.008 * abs(cos(t * 6.0))), 0.0105, 0.0065));
        } else {
            let g = rot(e - vec2<f32>(-0.014 * s, 0.148), s * -0.34);
            let gx = g.x * s;
            d = min(d, length(vec2<f32>(gx + 0.022, g.y) * vec2<f32>(0.92, 1.10)) - 0.0300);
            d = min(d, length(vec2<f32>(gx - 0.014, g.y) * vec2<f32>(1.0, 1.10)) - 0.0235);
            d = min(d, max(abs(gx - 0.090) - 0.080, abs(g.y) - 0.0042));
            d = min(d, max(abs(gx - 0.178) - 0.014, abs(g.y - 0.002) - 0.0078));
            let hand = rot(vec2<f32>((0.085 + 0.020 * sin(t * 1.7 + fi)) * s, 0.0), s * 0.34) + vec2<f32>(-0.014 * s, 0.148);
            d = min(d, limb(e, vec2<f32>(0.026 * s, 0.210), vec2<f32>(0.058 * s, 0.150), 0.0105, 0.0080));
            d = min(d, limb(e, vec2<f32>(0.058 * s, 0.150), hand, 0.0080, 0.0062));
            d = min(d, limb(e, vec2<f32>(-0.026 * s, 0.210), vec2<f32>(-0.054 * s, 0.160), 0.0105, 0.0080));
            d = min(d, limb(e, vec2<f32>(-0.054 * s, 0.160), vec2<f32>(-0.012 * s, 0.140 + 0.010 * sin(t * 13.8 + fi)), 0.0080, 0.0060));
        }
    }
    return d;
}

fn haze(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The opening: a stage full of teal haze, the band only shapes against the lamps.
    let K = max(G.world.y, ST.z);
    let o = vec2<f32>(aspect * 0.5, 0.26);
    let smoke = fbm(q * 2.4 + vec2<f32>(t * 0.07, -t * 0.05) + vec2<f32>(fbm(q * 3.0 - vec2<f32>(t * 0.05, 0.0))));
    var col = mix(P[2].rgb * 0.8, P[0].rgb * 0.55, clamp(smoke * 1.2 - abs(q.x - o.x) * 0.25, 0.0, 1.0));
    // Lamps in a row behind, each with a cone of light through the smoke.
    for (var i = 0; i < 7; i = i + 1) {
        let fi = f32(i);
        let lamp = vec2<f32>(aspect * (fi + 0.5) / 7.0, 0.11 + 0.02 * sin(fi * 2.0));
        let d = q - lamp;
        let r = length(d);
        let lit = 0.55 + 0.45 * sin(t * 1.6 + fi * 1.3) + 1.4 * keyglow((fi + 0.5) / 7.0, 7.0, 2.0);
        let ang = atan2(d.x, d.y) - 0.35 * sin(t * 0.5 + fi);
        col = col + mix(P[1].rgb, P[3].rgb, 0.4) * (exp(-r * 26.0) * 1.1 + exp(-r * 5.0) * 0.20 + exp(-ang * ang * 38.0) * exp(-r * 1.7) * (0.35 + 0.6 * smoke)) * lit * (0.62 + 0.5 * K);
    }
    // Floating bokeh.
    for (var l = 0; l < 2; l = l + 1) {
        let sc = 4.0 + 3.0 * f32(l);
        let g = q * sc + vec2<f32>(t * 0.12, t * 0.09 * f32(l + 1));
        let c = floor(g);
        let h = hash(c + vec2<f32>(f32(l) * 9.0));
        let d = length(fract(g) - 0.5) - (0.10 + 0.28 * fract(h * 9.0));
        col = col + P[1].rgb * smoothstep(0.02, -0.02, d) * step(0.62, h) * 0.10 * (1.0 + 2.0 * G.pulse);
    }
    let ft = 0.645;
    let b = band(vec2<f32>(q.x - aspect * 0.5, ft - q.y) / 1.45, t) * 1.45;
    col = mix(col, P[2].rgb * 0.55, smoothstep(0.004, -0.004, b) * 0.94);
    col = col + P[3].rgb * exp(-abs(b) * 190.0) * 0.32 * (0.6 + K);
    if (q.y > ft) {
        let dy = q.y - ft;
        let sheen = exp(-pow((fract(q.x / aspect * 7.0) - 0.5) * 3.4, 2.0)) * exp(-dy * 5.0);
        col = P[2].rgb * 0.5 + P[0].rgb * (0.30 * sheen + 0.5 * keyglow(q.x / aspect, 9.0, 1.8) * exp(-dy * 4.0));
    }
    return col;
}

// Where he looks up: blue sky, tall cloud and the town spread out under it.
fn sky(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let y = clamp(q.y / 0.62, 0.0, 1.0);
    var col = cumulus(mix(P[2].rgb * 1.05, P[0].rgb * 0.70, y), q, aspect, t, 0.56);
    let sun = q - vec2<f32>(aspect * 0.82, 0.13);
    let sd = length(sun);
    let ray = pow(vnoise(vec2<f32>(atan2(sun.y, sun.x) * 8.0 + t * 0.1, 1.0)), 2.0);
    col = col + P[3].rgb * (exp(-sd * 18.0) * 1.3 + exp(-sd * 3.5) * 0.26 + ray * exp(-sd * 2.0) * (0.14 + 0.4 * ST.z));
    // Roofs by the hundred, from far to near.
    for (var l = 0; l < 6; l = l + 1) {
        let fl = f32(l);
        let sc = 78.0 / (1.0 + 0.52 * fl);
        let gx = (q.x + t * 0.004 * fl) * sc + fl * 5.0;
        let h = hash(vec2<f32>(floor(gx), fl + 2.0));
        let top = 0.555 + 0.004 * fl * fl + 0.012 * fl - (0.008 + 0.034 * h * h) * (0.6 + 0.30 * fl);
        if (q.y > top) {
            let wall = mix(P[3].rgb, mix(P[0].rgb, vec3<f32>(0.75, 0.42, 0.34), step(0.6, fract(h * 13.0))), 0.35 + 0.4 * fract(h * 7.0));
            let win = step(0.45, fract(gx * 4.0)) * step(0.5, fract((q.y - top) * (90.0 - 9.0 * fl)));
            col = mix(P[0].rgb * 0.50, wall * (0.62 - 0.16 * win), 0.40 + 0.11 * fl) + P[3].rgb * keyglow(q.x / aspect, 13.0, 1.9) * win * 0.35;
            col = mix(col, vec3<f32>(0.06, 0.22, 0.12), step(0.80, hash(vec2<f32>(floor(gx * 1.7), fl + 9.0))) * 0.6);
        }
    }
    return col;
}

fn roof(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The school roof at noon: railings, and a floodlight tower over the trees.
    let y = clamp(q.y / 0.62, 0.0, 1.0);
    var col = cumulus(mix(P[2].rgb * 1.05, P[0].rgb * 0.72, y), q, aspect, t, 0.50);
    let tree = 0.585 - 0.05 * fbm(vec2<f32>(q.x * 5.0, 2.0)) - 0.018 * vnoise(vec2<f32>(q.x * 34.0, t * 0.6));
    col = mix(col, mix(vec3<f32>(0.03, 0.14, 0.11), vec3<f32>(0.10, 0.34, 0.18), vnoise(q * 26.0)), step(tree, q.y));
    // Floodlights, one at each side.
    for (var i = 0; i < 2; i = i + 1) {
        let s = select(-1.0, 1.0, i == 1);
        let p = vec2<f32>((q.x - aspect * (0.5 + 0.40 * s)) * s, q.y - 0.20);
        let mast = max(abs(p.x) - 0.006 - 0.02 * max(p.y, 0.0), -p.y);
        let head = max(abs(p.x) - 0.085, abs(p.y + 0.01) - 0.034);
        let g = vec2<f32>((p.x + 0.085) / 0.17 * 5.0, (p.y + 0.044) / 0.068 * 2.0);
        let lamp = smoothstep(0.42, 0.34, length(fract(g) - 0.5));
        col = mix(col, P[2].rgb * 0.55, step(min(mast, head), 0.0) * step(q.y, tree));
        col = col + P[3].rgb * lamp * step(head, 0.0) * (0.45 + 0.8 * ST.z + 0.6 * G.pulse);
    }
    // Wet concrete holding the sky, and the fence in front.
    if (q.y > 0.625) {
        let dy = q.y - 0.625;
        let z = 0.12 / (dy + 0.02);
        let n = fbm(vec2<f32>((q.x - aspect * 0.5) * z * 2.0, z * 3.0));
        col = mix(P[2].rgb * 0.7, P[0].rgb * 0.45, smoothstep(0.40, 0.65, n)) + P[3].rgb * (0.08 * n + 0.45 * keyglow(q.x / aspect, 10.0, 1.9) * smoothstep(0.4, 0.6, n));
    }
    let side = smoothstep(0.20, 0.85, abs(q.x / aspect - 0.5) * 2.0);
    let gx = q.x * 24.0;
    let bar = smoothstep(0.13, 0.07, abs(fract(gx) - 0.5)) * step(0.385, q.y) * step(q.y, 0.66);
    let rail = max(smoothstep(0.009, 0.006, abs(q.y - 0.385)), smoothstep(0.007, 0.004, abs(q.y - 0.640)));
    let iron = max(bar, rail) * (0.25 + 0.75 * side);
    return mix(col, P[3].rgb * 0.62 + P[0].rgb * 0.12, iron * 0.85);
}

// The front rows: heads, and arms up in time. y down from the shoulders of the row.
fn hands(under: vec3<f32>, q: vec2<f32>, t: f32, foot: f32, rim: vec3<f32>, dark: vec3<f32>) -> vec3<f32> {
    var col = under;
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let sc = 21.0 - 5.0 * fl;
        for (var n = -1; n <= 1; n = n + 1) {
            let gx = q.x * sc + fl * 3.3;
            let id = floor(gx) + f32(n);
            let h = hash(vec2<f32>(id, fl + 60.0));
            let jump = 0.016 * abs(sin(t * 4.6 + h * 1.2)) * (0.5 + ST.y);
            let gy = foot + 0.050 * fl + 0.018 * h - jump;
            let p = vec2<f32>((gx - id - 0.5) / sc, q.y - gy);
            var d = length(p * vec2<f32>(1.0, 0.85)) - 0.30 / sc;
            d = min(d, max(abs(p.x) - 0.50 / sc, 0.34 / sc - p.y));
            if (h > 0.30) {
                let wave = 0.22 * sin(t * 4.6 + fl + id * 0.2) + 0.35 * (fract(h * 7.0) - 0.5);
                let hand = vec2<f32>(sin(wave), -cos(wave)) * (1.7 + 1.1 * fract(h * 3.0)) / sc;
                let e = p - vec2<f32>(0.30 / sc, 0.10 / sc);
                d = min(d, length(e - hand * clamp(dot(e, hand) / dot(hand, hand), 0.0, 1.0)) - 0.085 / sc);
                // Palm and fingers.
                let f = rot(e - hand, wave);
                d = min(d, length(f * vec2<f32>(1.0, 0.8)) - 0.14 / sc);
                d = min(d, max(abs(abs(f.x) - 0.07 / sc) - 0.035 / sc, abs(f.y + 0.20 / sc) - 0.15 / sc));
            }
            col = mix(col + rim * exp(-max(d, 0.0) * 260.0) * 0.12, dark * (1.0 - 0.2 * fl), smoothstep(0.0015, -0.0015, d));
        }
        if (q.y > foot + 0.05 * fl + 0.05) { col = dark * (1.0 - 0.2 * fl); }
    }
    return col;
}

fn hall(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The music video: a packed live house, violet and blue beams raking over raised hands.
    let K = max(G.world.y, ST.z);
    let smoke = fbm(q * 3.0 + vec2<f32>(t * 0.12, -t * 0.04));
    var col = P[2].rgb * 0.6 + P[0].rgb * 0.16 * smoke;
    for (var i = 0; i < 12; i = i + 1) {
        let fi = f32(i);
        let rig = vec2<f32>(aspect * (fi + 0.5) / 12.0, 0.06 + 0.035 * sin(fi * 2.4));
        let d = q - rig;
        let r = length(d);
        let ang = atan2(d.x, d.y) - 0.70 * sin(t * (0.6 + 0.08 * f32(i % 4)) + fi * 1.4) - 0.35 * K * sin(fi * 5.0);
        let tone = select(P[1].rgb, mix(P[0].rgb, P[3].rgb, 0.25), i % 3 == 0);
        col = col + tone * (exp(-pow(ang / 0.070, 2.0)) * exp(-r * 1.2) * (0.35 + 0.8 * smoke) * (0.50 + 0.55 * K + 0.3 * G.pulse) + exp(-r * 42.0) * 1.8);
    }
    // The wall of lamps behind the band flares on the hard chords.
    for (var i = 0; i < 9; i = i + 1) {
        let p = q - vec2<f32>(aspect * 0.5 + (f32(i) - 4.0) * 0.105, 0.33);
        let r = length(p);
        col = col + P[3].rgb * (smoothstep(0.022, 0.016, r) * 0.7 + exp(-r * 15.0) * 0.35) * (0.25 + 0.9 * K + 0.8 * keyglow(0.5 + (f32(i) - 4.0) * 0.1, 9.0, 2.5));
    }
    let b = band(vec2<f32>(q.x - aspect * 0.5, 0.60 - q.y) / 1.05, t) * 1.05;
    col = mix(col, P[2].rgb * 0.35, smoothstep(0.003, -0.003, b));
    col = col + mix(P[1].rgb, P[3].rgb, 0.4) * exp(-abs(b) * 220.0) * 0.30;
    return hands(col, q, t, 0.60, mix(P[0].rgb, P[1].rgb, 0.5), P[2].rgb * 0.30);
}

fn film(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The video's burnt film: orange light leaking in, dust and scratches, the crowd against it.
    let K = max(G.world.y, ST.z);
    let jit = floor(t * 8.0);
    let warp = fbm(q * 1.5 + vec2<f32>(t * 0.25, -t * 0.12));
    let edge = min(q.x, aspect - q.x) / aspect;
    let burn = fbm(q * 1.2 + vec2<f32>(warp * 1.6 + t * 0.10, t * 0.16));
    let leak = smoothstep(0.42, 0.78, burn + 0.34 * smoothstep(0.30, 0.0, edge) + 0.10 * K);
    let o = vec2<f32>(aspect * 0.5, 0.25);
    let c = q - o;
    let r = length(c);
    let ray = pow(vnoise(vec2<f32>(atan2(c.y, c.x) * 9.0 + t * 0.2, 2.0)), 2.0);
    let glow = exp(-r * 3.4) * (0.62 + 0.4 * K) + ray * exp(-r * 1.5) * (0.42 + 0.5 * K);
    var col = P[2].rgb * 0.6 + mix(P[1].rgb, P[3].rgb, 0.45) * glow;
    let b = band(vec2<f32>(q.x - aspect * 0.5, 0.60 - q.y) / 1.25, t) * 1.25;
    col = mix(col, P[2].rgb * 0.40, smoothstep(0.004, -0.004, b));
    col = col + P[3].rgb * exp(-abs(b) * 200.0) * 0.32;
    col = hands(col, q, t, 0.61, P[1].rgb, P[2].rgb * 0.34);
    col = col + mix(P[0].rgb, P[1].rgb, smoothstep(0.55, 0.95, burn + 0.2 * leak)) * leak * (0.62 + 0.3 * K);
    col = col + P[3].rgb * smoothstep(0.86, 1.0, burn + 0.25 * smoothstep(0.2, 0.0, edge)) * 0.8;
    // Scratches and specks.
    for (var i = 0; i < 4; i = i + 1) {
        let x = aspect * hash(vec2<f32>(f32(i), floor(t * 2.0)));
        col = col + P[3].rgb * smoothstep(0.0018, 0.0004, abs(q.x - x - 0.003 * sin(q.y * 9.0 + jit))) * 0.22;
    }
    let g = q * 16.0;
    let h = hash(floor(g) + vec2<f32>(jit * 3.0, jit));
    col = col + P[3].rgb * step(0.985, h) * smoothstep(0.16, 0.05, length(fract(g) - 0.5)) * 0.4;
    return col * (0.92 + 0.16 * (hash(floor(q * 420.0) + vec2<f32>(jit)) - 0.5));
}

fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    if (scene == 10u) { return haze(q, aspect, t); }
    if (scene == 11u) { return sky(q, aspect, t); }
    if (scene == 12u) { return roof(q, aspect, t); }
    if (scene == 13u) { return hall(q, aspect, t); }
    return film(q, aspect, t);
}

// A drop throws the picture outward from the middle, in steps, like zoom lines.
fn story_bend(q: vec2<f32>, scene: u32, aspect: f32, t: f32) -> vec3<f32> {
    let da = G.prev[2].a;
    if (da > 1.6) { return vec3<f32>(q, 0.0); }
    let o = vec2<f32>(aspect * 0.5, 0.42);
    let c = q - o;
    let r = length(c);
    let a = atan2(c.y, c.x);
    let life = pow(1.0 - da / 1.6, 2.0);
    let h = hash(vec2<f32>(floor(a * 22.0), 3.0));
    let pull = 1.0 - (0.10 + 0.34 * h) * life * smoothstep(0.05, 0.5, r);
    let x = r - da * 1.3;
    return vec3<f32>(c * pull + o, exp(-x * x * 500.0) * life + step(0.80, h) * smoothstep(0.2, 0.9, r) * life * 0.7);
}
