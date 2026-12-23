// Backdrops for Canaria's Song: 10 the bay by moonlight, 11 the voice, 12 the code of a World,
// 13 the true red sky, 14 the light her song brings back.
// Every note played reaches these through G.hits.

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

fn keyglow(x: f32, wide: f32, fast: f32) -> f32 {
    var o = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        o = o + exp(-abs(x - h.x) * wide) * exp(-h.y * fast) * h.z;
    }
    return o;
}

// The tower and the drowned city round it. Positive where there is something. y up from the sea.
fn ruins(x: f32, y: f32, aspect: f32) -> f32 {
    var d = 0.0;
    // The steel tower, a little bent at the top.
    let tx = x - aspect * 0.215 - 0.05 * smoothstep(0.22, 0.36, y);
    let legs = 0.070 * exp(-y * 8.5) + 0.006;
    let lattice = step(0.32, abs(fract((y + abs(tx) * 0.9) * 46.0) - 0.5) * 2.0);
    if (y < 0.37 && abs(tx) < legs) { d = max(d, max(lattice, step(legs - 0.005, abs(tx)))); }
    d = max(d, step(abs(y - 0.125), 0.008) * step(abs(tx), 0.036));
    d = max(d, step(abs(y - 0.215), 0.006) * step(abs(tx), 0.022));
    // Broken blocks.
    let gx = x * 12.0;
    let id = floor(gx);
    let h = hash(vec2<f32>(id, 5.0));
    let side = smoothstep(0.12, 0.8, abs(x / aspect - 0.5) * 2.0);
    let tall = (0.02 + 0.17 * h * h) * (0.35 + 0.9 * side);
    let slope = (fract(gx) - 0.5) * (hash(vec2<f32>(id, 8.0)) - 0.5) * 0.10 + 0.012 * step(0.5, hash(vec2<f32>(floor(x * 90.0), 2.0)));
    d = max(d, step(y, tall + slope) * step(0.05, fract(gx)));
    // The great bridge, its middle fallen in.
    let bx = (x - aspect * 0.76) / 0.30;
    let deck = step(abs(y - 0.060), 0.004) * step(abs(bx), 1.0) * step(0.16, abs(bx - 0.10));
    let tower = step(abs(abs(bx) - 0.52), 0.018) * step(y, 0.165);
    let cab = 0.062 + 0.10 * pow(abs(abs(bx) - 0.0) / 0.52, 2.0);
    let cable = step(abs(y - cab), 0.0022) * step(abs(bx), 0.52) * step(0.22, abs(bx - 0.10));
    let back = step(abs(y - 0.165 + (abs(bx) - 0.52) * 0.21), 0.0022) * step(0.52, abs(bx)) * step(abs(bx), 1.0);
    return max(d, max(max(deck, tower), max(cable, back)));
}

fn bay(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.54;
    var y = q.y;
    var dim = 1.0;
    var wob = 0.0;
    if (q.y > hz) {
        let dy = q.y - hz;
        let z = 0.10 / (dy + 0.014);
        let n = fbm(vec2<f32>((q.x - aspect * 0.5) * z * 3.0, z * 5.0 + t * 0.4)) - 0.47;
        wob = n * 0.05 * (0.4 + dy * 3.0) + waves(q, vec2<f32>(aspect * 0.5, 0.80), 30.0) * 0.012;
        y = hz - dy * 0.95 + n * 0.05;
        dim = 0.60;
    }
    let p = vec2<f32>(q.x + wob, clamp(y, 0.0, hz));
    let v = clamp(p.y / hz, 0.0, 1.0);
    var col = mix(P[2].rgb * 0.6, mix(P[1].rgb * 0.55, P[0].rgb * 0.45, v * v), v * v);
    col = col + P[3].rgb * stars(p, t) * (1.0 - v);
    let m = p - vec2<f32>(aspect * 0.5, 0.27);
    let md = length(m);
    // A moon with a halo of written music around it.
    col = mix(col, P[3].rgb * (0.70 + 0.28 * fbm(m * 15.0)), smoothstep(0.112, 0.110, md));
    col = col + P[3].rgb * exp(-md * 5.0) * (0.34 + 0.4 * ST.z);
    let ma = atan2(m.y, m.x);
    for (var i = 0; i < 5; i = i + 1) {
        let fi = f32(i);
        let line_r = 0.185 + 0.016 * fi + 0.012 * sin(ma * 3.0 + t * 0.5);
        col = col + P[0].rgb * exp(-abs(md - line_r) * 620.0) * 0.55;
    }
    let na = fract(ma / 6.2831853 * 14.0 + t * 0.10);
    let ni = floor(ma / 6.2831853 * 14.0 + t * 0.10);
    let nh = hash(vec2<f32>(ni - 14.0 * floor(ni / 14.0), 3.0));
    let np = vec2<f32>((na - 0.5) * 0.095, md - 0.185 - 0.016 * floor(nh * 5.0) - 0.012 * sin(ma * 3.0 + t * 0.5));
    col = col + P[3].rgb * step(0.25, nh) * (smoothstep(0.0085, 0.006, length(np * vec2<f32>(0.8, 1.1))) + step(abs(np.x - 0.0065), 0.0012) * step(0.0, np.y) * step(np.y, 0.042)) * 0.9;
    let cl = fbm(vec2<f32>(p.x * 1.4 - t * 0.02, p.y * 6.5));
    col = mix(col, P[1].rgb * 0.5 + P[0].rgb * 0.12, smoothstep(0.52, 0.80, cl) * 0.55);
    let s = ruins(p.x, hz - p.y, aspect);
    col = mix(col, P[2].rgb * 0.45 + P[1].rgb * 0.06, s);
    col = col * dim;
    if (q.y > hz) {
        col = col + P[3].rgb * smoothstep(0.004, 0.022, wob) * exp(-abs(q.x - aspect * 0.5) * 3.5) * 0.7;
        col = col + P[0].rgb * keyglow(q.x / aspect, 10.0, 1.8) * smoothstep(0.0, 0.02, abs(wob)) * 0.22;
    }
    return col;
}

fn voice(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The sound itself: rings from the singer, and staves of light bending round them.
    let o = vec2<f32>(aspect * 0.5, 0.36);
    let c = q - o;
    let r = length(c);
    let a = atan2(c.y, c.x);
    let K = max(G.world.y, ST.z);
    let w = waves(q, o, 60.0);
    var col = mix(P[1].rgb * 0.34, P[2].rgb * 0.8, smoothstep(0.0, 0.95, r)) + P[1].rgb * 0.10 * fbm(q * 2.4 + vec2<f32>(t * 0.08, 0.0));
    for (var s = 0; s < 3; s = s + 1) {
        let fs = f32(s);
        let mid = 0.20 + 0.24 * fs + 0.09 * sin(q.x * (1.6 + 0.5 * fs) + t * (0.35 + 0.1 * fs) + fs * 2.0) + w * 0.035;
        let gap = 0.018 + 0.006 * sin(q.x * 2.0 - t * 0.3 + fs);
        for (var i = 0; i < 5; i = i + 1) {
            let y = q.y - mid - (f32(i) - 2.0) * gap;
            col = col + mix(P[0].rgb, P[1].rgb, fs * 0.4) * (exp(-abs(y) * 700.0) * 0.42 + exp(-abs(y) * 90.0) * 0.05) * (0.7 + 0.8 * K);
        }
    }
    // The ear of the world: a ring that is the waveform of the last few notes.
    let amp = 0.012 + 0.05 * K + 0.03 * G.pulse;
    let form = 0.24 + amp * sin(a * 24.0 + t * 3.0) * vnoise(vec2<f32>(a * 5.0, t * 3.0)) + amp * 0.6 * sin(a * 9.0 - t * 2.0);
    col = col + P[3].rgb * (exp(-abs(r - form) * 260.0) * 0.8 + exp(-abs(r - form) * 34.0) * 0.16);
    let petal = pow(abs(cos(a * 4.0 + t * 0.12)), 10.0);
    col = col + P[0].rgb * petal * exp(-r * 3.0) * 0.28;
    col = col + mix(P[0].rgb, P[3].rgb, 0.4) * max(w, 0.0) * 0.42;
    return col + P[3].rgb * exp(-r * 8.0) * (0.30 + 0.5 * K) + P[0].rgb * motes(q * 1.7, t * 0.7, -1.0) * 0.5;
}

fn cog(p: vec2<f32>, r0: f32, turn: f32, n: f32) -> f32 {
    // One ring of a magic circle: two rims, ticks and written blocks between.
    let r = length(p);
    if (abs(r - r0) > 0.05) { return 0.0; }
    let a = fract(atan2(p.y, p.x) / 6.2831853 + turn) * n;
    let id = floor(a);
    let f = fract(a);
    var o = exp(-abs(r - r0 - 0.026) * 700.0) + exp(-abs(r - r0 + 0.026) * 700.0);
    let h = hash(vec2<f32>(id, n));
    let g = floor(vec2<f32>(f * 5.0, (r - r0 + 0.020) / 0.040 * 5.0));
    let bit = step(0.5, hash(g + vec2<f32>(id * 7.0, n + 3.0)));
    o = o + step(0.12, f) * step(f, 0.88) * step(abs(r - r0), 0.018) * bit * step(0.25, h) * 0.8;
    return o + step(abs(f - 0.02), 0.03) * step(abs(r - r0), 0.026) * 0.7;
}

fn code(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let c = q - vec2<f32>(aspect * 0.5, 0.38);
    let r = length(c);
    let K = max(G.world.y, ST.z);
    var col = mix(P[1].rgb * 0.26, P[2].rgb * 0.7, smoothstep(0.0, 0.9, r));
    // Code raining behind, brighter over the keys being played.
    for (var l = 0; l < 2; l = l + 1) {
        let fl = f32(l);
        let sc = 44.0 - 16.0 * fl;
        let cx = floor(q.x * sc);
        let h = hash(vec2<f32>(cx, fl + 2.0));
        let yy = q.y * sc * 0.62 - t * (3.0 + 7.0 * h);
        let cy = floor(yy);
        let g = floor(vec2<f32>(fract(q.x * sc) * 4.0, fract(yy) * 5.0));
        let on = step(0.52, hash(g + vec2<f32>(cx * 3.0, cy))) * step(g.x, 2.5) * step(g.y, 3.5);
        let trail = pow(1.0 - fract((q.y - t * (3.0 + 7.0 * h) / (sc * 0.62)) * 0.9 + h * 5.0) , 2.0);
        col = col + mix(P[0].rgb, P[1].rgb, h) * on * (1.0 - trail) * step(0.35, h) * (0.16 + 0.10 * fl + 0.8 * keyglow(q.x / aspect, 14.0, 1.8));
    }
    // The World opening: rings within rings, each stepping on its own beat.
    let grow = 1.0 - exp(-ST.x * 1.6);
    var ringv = 0.0;
    for (var i = 0; i < 5; i = i + 1) {
        let fi = f32(i);
        let way = select(-1.0, 1.0, i % 2 == 0);
        let stepv = floor(t * 1.1 + fi * 0.3) + smoothstep(0.0, 0.25, fract(t * 1.1 + fi * 0.3));
        ringv = ringv + cog(c / max(grow, 0.05), 0.12 + 0.115 * fi, way * (t * 0.012 + stepv * 0.021), 10.0 + 8.0 * fi) * (1.0 - 0.10 * fi);
    }
    // A hexagram through the middle.
    let ha = rot(c, t * 0.10);
    var hexv = 0.0;
    for (var i = 0; i < 6; i = i + 1) {
        let an = 1.0471976 * f32(i);
        let e = dot(ha, vec2<f32>(cos(an), sin(an))) - 0.29 * grow;
        let along = abs(dot(ha, vec2<f32>(-sin(an), cos(an))));
        hexv = hexv + exp(-abs(e) * 520.0) * step(along, 0.503 * grow);
    }
    col = col + mix(P[0].rgb, P[3].rgb, 0.35) * (ringv * 0.52 + hexv * 0.36) * (0.65 + 0.9 * K);
    return col + P[3].rgb * exp(-r * 9.0) * (0.35 + 0.5 * K) + P[0].rgb * max(waves(q, vec2<f32>(aspect * 0.5, 0.38), 90.0), 0.0) * 0.40;
}

fn beast(p: vec2<f32>, t: f32) -> f32 {
    // The Unknown: a hull like a mask, hung with long limbs. Negative inside.
    let ax = abs(p.x);
    var d = length(p * vec2<f32>(0.72, 1.7)) - 0.15;
    d = min(d, length((vec2<f32>(ax, p.y) - vec2<f32>(0.16, -0.035)) * vec2<f32>(0.62, 1.9)) - 0.070);
    d = min(d, max(abs(ax - 0.10 - (-p.y) * 0.45) - 0.014 * clamp(1.0 + (p.y + 0.02) * 6.0, 0.0, 1.0), max(p.y, -p.y - 0.19)));
    for (var i = 0; i < 4; i = i + 1) {
        let fi = f32(i);
        let len = 0.17 + 0.05 * sin(fi * 2.3 + 1.0);
        let u = clamp(p.y / len, 0.0, 1.0);
        let at = 0.045 + 0.060 * fi + 0.022 * sin(u * 5.0 - t * 1.1 + fi) * u;
        d = min(d, max(abs(ax - at) - 0.0115 * (1.0 - u) - 0.0012, max(-p.y, p.y - len)));
    }
    return d;
}

fn redsky(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.60;
    let v = clamp(q.y / hz, 0.0, 1.0);
    let K = max(G.world.y, ST.z);
    let f = fbm(vec2<f32>(q.x * 1.5 + t * 0.06, q.y * 3.4 - t * 0.03) + vec2<f32>(fbm(q * 2.6) * 0.9));
    var col = mix(P[2].rgb * 0.8, P[0].rgb * 0.62, clamp(f * 1.25 * (0.45 + 0.75 * v), 0.0, 1.0));
    col = col + P[1].rgb * exp(-abs(q.y - hz) * 10.0) * 0.38;
    // The false blue sky is still flaking away.
    let g = q * 6.0;
    let sh = fbm(q * 5.0) * 0.55 + 0.45 * hash(floor(rot(g, 0.5)));
    let gone = smoothstep(0.0, 5.0, ST.x);
    let left = step(0.80 + 0.17 * gone, sh) * step(q.y, hz);
    col = mix(col, vec3<f32>(0.05, 0.22, 0.42) + 0.10 * f, left * 0.85);
    // Lightning, only when the piano strikes.
    let bolt_x = aspect * (0.18 + 0.64 * hash(vec2<f32>(floor(t * 1.3), 1.0)));
    let bx = q.x - bolt_x - 0.16 * (vnoise(vec2<f32>(q.y * 9.0, floor(t * 1.3))) - 0.5) - 0.05 * (vnoise(vec2<f32>(q.y * 34.0, floor(t * 1.3) + 5.0)) - 0.5);
    col = col + P[3].rgb * (exp(-abs(bx) * 330.0) * 1.3 + exp(-abs(bx) * 16.0) * 0.20) * K * step(q.y, hz);
    // It hangs over the middle, and smaller ones stand further off.
    for (var i = 2; i >= 0; i = i - 1) {
        let fi = f32(i);
        let at = vec2<f32>(aspect * (0.5 + select(0.0, select(-0.33, 0.35, i == 2), i > 0)), 0.27 + 0.02 * fi + 0.014 * sin(t * 0.6 + fi * 2.0));
        let sc = select(0.52, 1.35, i == 0);
        let p = (q - at) / sc;
        let d = beast(p, t + fi * 3.0) * sc;
        let e = vec2<f32>(abs(p.x) - 0.052, p.y + 0.012 + abs(p.x) * 0.22);
        let look = exp(-length(e * vec2<f32>(1.0, 2.6)) * 60.0);
        col = mix(col, P[2].rgb * (0.30 + 0.35 * fi) + P[0].rgb * 0.05 * fi, smoothstep(0.003, -0.003, d));
        col = col + P[0].rgb * exp(-abs(d) * 120.0) * (0.35 + 0.7 * K) + P[3].rgb * look * (0.9 + 0.8 * K);
    }
    let s = ruins(q.x, hz - q.y, aspect) * step(q.y, hz);
    col = mix(col, P[2].rgb * 0.28, s);
    if (q.y > hz) {
        let dy = q.y - hz;
        let z = 0.10 / (dy + 0.014);
        let n = fbm(vec2<f32>((q.x - aspect * 0.5) * z * 3.0, z * 5.0 + t * 0.6));
        col = mix(P[1].rgb * 0.30, P[2].rgb * 0.6, clamp(dy * 5.0, 0.0, 1.0)) + P[0].rgb * smoothstep(0.52, 0.72, n) * (0.22 + 1.1 * keyglow(q.x / aspect, 9.0, 1.8));
        col = col + P[3].rgb * max(waves(q, vec2<f32>(aspect * 0.5, 0.80), 70.0), 0.0) * 0.10;
    }
    return col;
}

fn morning(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let o = vec2<f32>(aspect * 0.5, 0.26);
    let c = q - o;
    let r = length(c);
    let a = atan2(c.y, c.x);
    let K = max(G.world.y, ST.z);
    var col = mix(P[1].rgb * 0.62, P[2].rgb * 0.9, smoothstep(0.05, 0.95, r));
    let ray = pow(vnoise(vec2<f32>(a * 9.0 + t * 0.10, 1.0)), 1.8) * 0.7 + pow(vnoise(vec2<f32>(a * 27.0 - t * 0.2, 6.0)), 2.4) * 0.6;
    col = col + P[0].rgb * ray * exp(-r * 1.5) * (0.65 + 0.6 * K);
    // Clouds opening round it.
    let ls = log(r + 0.02);
    let f = fbm(vec2<f32>(a * 1.9 + ls * 1.4 - t * 0.05, ls * 2.3 - t * 0.16));
    let g = fbm(vec2<f32>(a * 1.9 + ls * 1.4 - t * 0.05 + 0.12, ls * 2.3 - t * 0.16 + 0.15));
    let open = smoothstep(0.16, 0.42, r);
    let seam = smoothstep(3.14159, 2.6, abs(a));
    col = mix(col, mix(P[2].rgb * 1.1 + P[1].rgb * 0.12, P[3].rgb * 0.85, clamp((g - f) * 3.0 + 0.5, 0.0, 1.0)), smoothstep(0.46, 0.68, f) * open * seam * 0.75);
    col = col + P[3].rgb * (exp(-r * 12.0) * (1.1 + 0.8 * K) + exp(-r * 3.2) * 0.22);
    // Five gold lines of staff, wound into a spiral.
    for (var i = 0; i < 5; i = i + 1) {
        let sp = fract((ls * 1.25 - a / 6.2831853 + t * 0.05) + f32(i) * 0.028) - 0.5;
        col = col + P[0].rgb * exp(-abs(sp) * 190.0) * smoothstep(0.06, 0.25, r) * 0.55 * (0.7 + 0.7 * K);
    }
    return col + P[3].rgb * max(waves(q, o, 80.0), 0.0) * 0.38 + P[0].rgb * motes(q * 1.5, t, -1.0) * 0.6;
}

fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    if (scene == 10u) { return bay(q, aspect, t); }
    if (scene == 11u) { return voice(q, aspect, t); }
    if (scene == 12u) { return code(q, aspect, t); }
    if (scene == 13u) { return redsky(q, aspect, t); }
    return morning(q, aspect, t);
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
