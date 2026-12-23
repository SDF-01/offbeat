// Backdrops for Drowning Love: 10 shore, 11 sinking, 12 abyss, 13 fire festival, 14 maelstrom.
// Every note played reaches these through G.hits, so the water answers the piano.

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
    return col;
}

// How the whole backdrop bends: water always sways, and a drop sends a swell through it.
fn story_bend(q: vec2<f32>, scene: u32, aspect: f32, t: f32) -> vec3<f32> {
    let da = G.prev[2].a;
    let c = q - vec2<f32>(aspect * 0.5, 0.5);
    let r = length(c);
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
