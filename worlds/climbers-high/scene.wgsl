// Backdrops for Climber's High: 10 the summer sky, 11 the school roof at sunset, 12 the live
// stage, 13 climbing through the clouds, 14 pop-art full throttle.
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

fn blue_sky(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let y = clamp(q.y / 0.8, 0.0, 1.0);
    var col = mix(P[2].rgb * 0.95, P[0].rgb * 0.55, y);
    let sun = vec2<f32>(aspect * 0.82, 0.16);
    let s = q - sun;
    let sd = length(s);
    let sa = atan2(s.y, s.x);
    // Two contrails being drawn.
    for (var i = 0; i < 2; i = i + 1) {
        let fi = f32(i);
        let ln = q.y - (0.30 + 0.10 * fi) + (q.x - aspect * 0.5) * (0.20 + 0.05 * fi);
        let head = aspect * fract(t * 0.035 + 0.45 * fi) * 1.3;
        let old = head - q.x;
        if (old > 0.0) { col = col + P[3].rgb * exp(-abs(ln + 0.004 * sin(q.x * 30.0) * old) / (0.0022 + 0.010 * old)) * exp(-old * 1.1) * 0.42; }
    }
    // Clouds in three depths, the nearest a thunderhead at each side.
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let side = abs(q.x / aspect - 0.5) * 2.0;
        let base = 0.62 + 0.07 * fl;
        let tall = (0.12 + 0.10 * fl) + (0.20 + 0.16 * fl) * smoothstep(0.25, 1.0, side) ;
        let p = vec2<f32>(q.x * (2.3 - 0.4 * fl) + t * (0.012 + 0.016 * fl) + fl * 9.0, q.y * (3.0 - 0.4 * fl) + fl * 4.0);
        let h = heap(p, t);
        let up = (base - q.y) / tall;
        let body = smoothstep(0.0, 0.10, h.x - 0.24 - 0.33 * clamp(up, 0.0, 1.6)) * smoothstep(-0.5, 0.0, up + 0.5);
        let lit = mix(mix(P[2].rgb, P[1].rgb, 0.5) * 0.70, P[3].rgb * 0.85, h.y * (0.6 + 0.4 * clamp(up, 0.0, 1.0)));
        col = mix(col, lit + P[3].rgb * keyglow(q.x / aspect, 9.0, 2.4) * 0.10 * h.y, body * 0.92);
    }
    let ray = pow(vnoise(vec2<f32>(sa * 8.0 + t * 0.1, 1.0)), 2.0);
    col = col + P[3].rgb * (exp(-sd * 18.0) * 1.5 + exp(-sd * 3.5) * 0.30 + ray * exp(-sd * 2.0) * (0.14 + 0.4 * ST.z));
    // Lens flare down the diagonal.
    let axis = vec2<f32>(aspect * 0.5, 0.45) - sun;
    for (var i = 1; i < 5; i = i + 1) {
        let fi = f32(i);
        let d = length(q - sun - axis * fi * 0.46);
        let sz = 0.025 + 0.030 * hash(vec2<f32>(fi, 2.0));
        col = col + mix(P[1].rgb, P[3].rgb, 0.4) * (smoothstep(sz, sz - 0.004, d) * 0.05 + exp(-abs(d - sz) * 260.0) * 0.07);
    }
    return col;
}

fn roof(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.60;
    let y = clamp(q.y / hz, 0.0, 1.0);
    var col = mix(P[2].rgb, P[1].rgb * 0.50, smoothstep(0.0, 0.65, y));
    col = mix(col, P[0].rgb * 0.72, smoothstep(0.45, 1.0, y));
    let sun = vec2<f32>(aspect * 0.5, 0.50);
    let sd = length(q - sun);
    let cut = step(0.30, fract((q.y - 0.40) * 26.0 - t * 0.3)) + step(q.y, 0.45);
    col = mix(col, P[3].rgb * 0.95, smoothstep(0.128, 0.125, sd) * clamp(cut, 0.0, 1.0));
    col = col + P[3].rgb * exp(-sd * 4.2) * (0.32 + 0.4 * ST.z);
    // Evening cloud, streaming overhead.
    let z = 0.30 / (hz + 0.04 - min(q.y, hz));
    let cp = vec2<f32>((q.x - aspect * 0.5) * z * 1.3, z * 1.6 + t * 0.16);
    let f = fbm(cp + vec2<f32>(fbm(cp * 2.0)));
    let g = fbm(cp + vec2<f32>(fbm(cp * 2.0)) + vec2<f32>(0.0, 0.22));
    let c = smoothstep(0.48, 0.72, f) * smoothstep(hz, hz - 0.12, q.y);
    col = mix(col, mix(P[1].rgb * 0.38, P[0].rgb * 1.0, clamp((f - g) * 3.0 + 0.5, 0.0, 1.0)), c * 0.85);
    // The town, its lights coming on where the notes fall.
    let gx = q.x * 26.0;
    let id = floor(gx);
    let h = hash(vec2<f32>(id, 4.0));
    let top = hz - 0.018 - 0.055 * h * h;
    if (q.y > top) {
        col = mix(P[2].rgb * 0.55, P[1].rgb * 0.16, 0.4);
        let w = vec2<f32>(fract(gx) * 4.0, (q.y - top) * 110.0);
        let on = hash(floor(w) + vec2<f32>(id * 5.0, 1.0));
        col = col + P[3].rgb * step(0.35, fract(w.x)) * step(0.45, fract(w.y)) * step(0.62, on) * (0.12 + 0.9 * keyglow(q.x / aspect, 12.0, 1.7)) * step(q.y, hz + 0.06);
    }
    // The fence we lean on: chain link, thicker toward the sides.
    let side = smoothstep(0.30, 0.95, abs(q.x / aspect - 0.5) * 2.0);
    if (q.y > 0.28) {
        let wob = 0.004 * sin(q.y * 20.0 + t * 2.0) * (1.0 + 4.0 * ST.z);
        let m = rot(vec2<f32>(q.x + wob, q.y), 0.785) * 21.0;
        let link = min(abs(fract(m.x) - 0.5), abs(fract(m.y) - 0.5));
        let wire = smoothstep(0.045, 0.015, link);
        let rail = smoothstep(0.007, 0.005, abs(q.y - 0.285));
        let post = smoothstep(0.006, 0.004, abs(fract(q.x / aspect * 6.0 + 0.5) - 0.5) / 6.0 * aspect);
        let iron = max(max(wire * 0.75, rail), post) * (0.12 + 0.88 * side);
        col = mix(col, P[2].rgb * 0.35, iron);
        col = col + P[0].rgb * iron * 0.20 * exp(-sd * 1.5);
    }
    return col;
}

fn stage(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let K = max(G.world.y, ST.z);
    var col = P[2].rgb * 0.5 + P[1].rgb * 0.05 * fbm(q * 2.0 + vec2<f32>(t * 0.1, 0.0));
    // The screen behind the band: an equalizer the notes push up.
    let cols = 40.0;
    let cx = floor(q.x / aspect * cols);
    let px = (cx + 0.5) / cols;
    var lvl = 0.05 + 0.10 * vnoise(vec2<f32>(cx * 0.7, t * 5.0)) * (0.5 + G.pulse);
    lvl = lvl + 0.30 * keyglow(px, 11.0, 2.6);
    let base = 0.60;
    let up = (base - q.y) / 0.50;
    let cell = vec2<f32>(fract(q.x / aspect * cols), fract(up * 26.0));
    let dotv = smoothstep(0.10, 0.18, cell.x) * smoothstep(0.90, 0.82, cell.x) * smoothstep(0.16, 0.26, cell.y);
    if (up > 0.0 && up < 1.0) {
        let on = step(floor(up * 26.0) / 26.0, lvl);
        let tone = mix(P[0].rgb, P[1].rgb, clamp(up * 1.8, 0.0, 1.0));
        col = col + tone * dotv * (0.035 + 0.55 * on);
    }
    // Moving heads: beams from the rig, crossing on the beat.
    for (var i = 0; i < 10; i = i + 1) {
        let fi = f32(i);
        let rig = vec2<f32>(aspect * (fi + 0.5) / 10.0, 0.02);
        let d = q - rig;
        let swing = 0.75 * sin(t * (0.7 + 0.10 * f32(i % 3)) + fi * 1.9) + 0.25 * K * sin(fi * 5.0);
        let ang = atan2(d.x, d.y) - swing;
        let r = length(d);
        let tone = select(select(P[1].rgb, P[0].rgb, i % 2 == 0), P[3].rgb, i % 5 == 4);
        let dust = 0.55 + 0.45 * fbm(q * 5.0 - vec2<f32>(t * 0.4, t * 0.15));
        col = col + tone * exp(-pow(ang / (0.050 + 0.03 * ST.y), 2.0)) * exp(-r * 1.0) * dust * (0.40 + 0.55 * K + 0.25 * G.pulse);
        col = col + tone * exp(-r * 48.0) * 1.6;
    }
    // Lasers.
    if (ST.y > 0.6) {
        for (var i = 0; i < 6; i = i + 1) {
            let s = select(-1.0, 1.0, i % 2 == 0);
            let o = vec2<f32>(aspect * (0.5 - 0.5 * s), 0.52);
            let an = 0.10 + 0.13 * f32(i) + 0.10 * sin(t * 1.9 + f32(i));
            let dv = q - o;
            let off = dv.x * sin(an) * s + dv.y * cos(an);
            col = col + P[1].rgb * exp(-abs(off) * 520.0) * 0.55 * step(0.0, dv.x * s);
        }
    }
    // The crowd: heads, raised arms and penlights that go with the beat.
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let sc = 24.0 - 5.0 * fl;
        let gx = q.x * sc + fl * 3.3;
        let id = floor(gx);
        let h = hash(vec2<f32>(id, fl + 60.0));
        let jump = 0.012 * abs(sin(t * 4.6 + h * 1.5)) * (0.5 + ST.y);
        let gy = 0.64 + 0.055 * fl + 0.018 * h - jump;
        let p = vec2<f32>((fract(gx) - 0.5) / sc, q.y - gy);
        var d = length(p * vec2<f32>(1.0, 0.85)) - 0.30 / sc;
        d = min(d, max(abs(p.x) - 0.52 / sc, 0.34 / sc - p.y));
        if (h > 0.35) {
            // Penlight, waving.
            let wave = 0.45 * sin(t * 4.6 + fl + id * 0.15);
            let hand = vec2<f32>(sin(wave), -cos(wave)) * 1.25 / sc;
            let u = clamp(dot(p, hand) / dot(hand, hand), 0.0, 1.0);
            d = min(d, length(p - hand * u) - 0.07 / sc);
            let tip = hand * 1.9;
            let e = p - hand;
            let s = clamp(dot(e, tip - hand) / dot(tip - hand, tip - hand), 0.0, 1.0);
            let ld = length(e - (tip - hand) * s);
            let tone = mix(select(P[0].rgb, P[1].rgb, fract(h * 13.0) > 0.5), P[3].rgb, 0.3);
            col = col + tone * (exp(-ld * 420.0) * 1.3 + exp(-ld * 60.0) * 0.22) * (0.7 + 0.6 * G.pulse);
        }
        let rimv = exp(-max(d, 0.0) * 300.0) * 0.10;
        col = mix(col + P[0].rgb * rimv, P[2].rgb * (0.30 - 0.08 * fl), smoothstep(0.0015, -0.0015, d));
        if (q.y > gy + 0.35 / sc + 0.02) { col = P[2].rgb * (0.30 - 0.08 * fl); }
    }
    return col;
}

fn climb(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Straight up through the clouds, the sun at the top.
    let o = vec2<f32>(aspect * 0.5, 0.20);
    let c = q - o;
    let r = max(length(c), 0.01);
    let a = atan2(c.y, c.x);
    let K = max(G.world.y, ST.z);
    var col = mix(P[1].rgb * 0.75, P[0].rgb * 0.42, smoothstep(0.0, 0.35, r));
    col = mix(col, P[2].rgb * 0.75, smoothstep(0.25, 1.1, r));
    let dir = c / r;
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let z = fract(t * (0.16 + 0.10 * ST.y) + fl / 3.0);
        let k = 0.10 + 1.9 * z * z;
        let p = c / k * 0.55 + vec2<f32>(fl * 7.0 + floor(t * (0.16 + 0.10 * ST.y) + fl / 3.0) * 3.7, fl * 3.0);
        let h = heap(p * 1.5, t * 2.0);
        let hole = smoothstep(0.35 * k, 0.75 * k, r);
        let body = smoothstep(0.44, 0.62, h.x) * hole * smoothstep(0.0, 0.25, z) * smoothstep(1.0, 0.72, z);
        col = mix(col, mix(P[2].rgb * 0.9 + P[0].rgb * 0.15, P[3].rgb * 0.72, h.y), body * 0.85);
    }
    // Wind.
    for (var l = 0; l < 2; l = l + 1) {
        let fl = f32(l);
        let lane = a * (26.0 + 21.0 * fl);
        let h = hash(vec2<f32>(floor(lane), fl));
        let run = fract(log(r) * 0.5 - t * (0.7 + 0.8 * h) * (0.7 + 0.6 * ST.y) + h * 9.0);
        col = col + P[3].rgb * step(0.52, h) * pow(1.0 - abs(fract(lane) * 2.0 - 1.0), 4.0) * pow(run, 8.0) * smoothstep(1.0, 0.96, run) * smoothstep(0.08, 0.5, r) * 0.85;
    }
    let ray = pow(vnoise(vec2<f32>(a * 10.0 - t * 0.2, 7.0)), 2.0);
    col = col + P[3].rgb * (exp(-r * 15.0) * (1.2 + K) + ray * exp(-r * 1.9) * (0.22 + 0.4 * K));
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        col = col + P[1].rgb * exp(-pow((r - h.y * 0.9) * 30.0, 2.0)) * exp(-h.y * 2.6) * h.z * 0.4;
    }
    return col;
}

fn pop(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Comic print: turning rays, halftone, and a star bursting where each note lands.
    let c = q - vec2<f32>(aspect * 0.5, 0.40);
    let r = length(c);
    let a = atan2(c.y, c.x);
    let K = max(G.world.y, ST.z);
    let blade = step(0.0, sin(a * 11.0 + t * 0.55));
    var col = mix(P[2].rgb * 0.75, mix(P[0].rgb, P[1].rgb, 0.5 + 0.5 * sin(a + t * 0.4)) * 0.42, blade);
    let g = rot(q, 0.4) * 44.0;
    let size = 0.10 + 0.52 * smoothstep(0.15, 1.05, r) + 0.16 * K;
    let ht = smoothstep(size, size - 0.10, length(fract(g) - 0.5) * 1.25);
    col = mix(col, mix(P[1].rgb, P[0].rgb, blade) * 0.55, ht * 0.75);
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        if (h.y > 0.9) { continue; }
        // To the sides, where there is room.
        let sd = select(0.86, 0.14, h.x < 0.5);
        let at = vec2<f32>(aspect * (sd + 0.20 * (fract(h.w * 17.0) - 0.5)), 0.24 + 0.40 * fract(h.w * 29.0));
        let d = rot(q - at, h.w * 20.0 + h.y * 0.5);
        let da = atan2(d.y, d.x);
        let grow = (1.0 - exp(-h.y * 14.0)) * (0.07 + 0.09 * h.z);
        let spike = grow * (0.72 + 0.42 * abs(fract(da * 9.0 / 6.2831853) * 2.0 - 1.0));
        let e = length(d) - spike;
        let left = 1.0 - smoothstep(0.5, 0.9, h.y);
        col = mix(col, vec3<f32>(0.0), smoothstep(0.012, 0.009, e) * left);
        col = mix(col, mix(P[3].rgb, P[1].rgb, step(0.45, length(d) / max(spike, 0.001))) * 0.95, smoothstep(0.002, -0.001, e) * left);
    }
    let lane = a * 40.0;
    let lh = hash(vec2<f32>(floor(lane), floor(t * 9.0)));
    col = col + P[3].rgb * step(0.86, lh) * smoothstep(0.55, 0.9, r) * 0.35;
    return col * (0.45 + 0.75 * smoothstep(0.15, 0.75, abs(c.x)));
}

fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    if (scene == 10u) { return blue_sky(q, aspect, t); }
    if (scene == 11u) { return roof(q, aspect, t); }
    if (scene == 12u) { return stage(q, aspect, t); }
    if (scene == 13u) { return climb(q, aspect, t); }
    return pop(q, aspect, t);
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
