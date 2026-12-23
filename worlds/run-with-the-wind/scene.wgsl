// Backdrops for the Run with the Wind ending: 10 the river bank at dawn, 11 the road to the
// mountain, 12 the wind itself, 13 running at night, 14 the last stretch.
// Everything scrolls at a runner's pace. Every note played reaches these through G.hits.

fn keyglow(x: f32, wide: f32, fast: f32) -> f32 {
    var o = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        o = o + exp(-abs(x - h.x) * wide) * exp(-h.y * fast) * h.z;
    }
    return o;
}

// Mount Fuji. x from its middle, y up from its foot; both in screen heights. Positive inside.
fn fuji(x: f32, y: f32, tall: f32) -> f32 {
    let ax = abs(x + 0.01) / tall;
    let side = 1.12 * exp(-max(ax - 0.17, 0.0) * 1.35) - 0.12;
    let lip = 0.020 * sin(x / tall * 46.0) * smoothstep(0.24, 0.10, ax);
    return min(side, 1.0 + lip) * tall - y;
}

fn with_fuji(col: vec3<f32>, q: vec2<f32>, at: vec2<f32>, tall: f32, warm: f32) -> vec3<f32> {
    let x = q.x - at.x;
    let y = at.y - q.y;
    let f = fuji(x, y, tall);
    if (y < 0.0) { return col; }
    let up = y / tall;
    let gully = 0.10 * abs(fract(x / tall * 5.0 + 0.3 * vnoise(vec2<f32>(x * 20.0, y * 9.0))) - 0.5) + 0.10 * vnoise(vec2<f32>(x * 26.0 / (0.3 + tall), y * 8.0));
    let snow = smoothstep(0.60, 0.66, up - gully + 0.03);
    let face = smoothstep(-0.10, 0.12, x + 0.05 * vnoise(q * 30.0));
    let rock = mix(P[2].rgb * 0.9, P[1].rgb * 0.40, 0.35 + 0.4 * face);
    let ice = mix(P[1].rgb * 0.6, mix(P[3].rgb, P[0].rgb, warm) * 0.85, 0.30 + 0.65 * face);
    let body = mix(rock, ice, snow);
    // Its foot is lost in haze.
    let out = mix(col, body, smoothstep(0.0, 0.004, f) * smoothstep(0.0, 0.30, up));
    return out + P[3].rgb * exp(-abs(f) * 170.0) * smoothstep(0.2, 0.7, up) * (0.16 + 0.5 * ST.z);
}

fn haze_cloud(q: vec2<f32>, t: f32, sc: f32) -> vec2<f32> {
    let p = vec2<f32>(q.x * sc - t * 0.05, q.y * sc * 4.2);
    let f = fbm(p + vec2<f32>(fbm(p * 1.4) * 0.6, 0.0));
    return vec2<f32>(f, clamp((f - fbm(p + vec2<f32>(0.06, 0.45))) * 3.0 + 0.45, 0.0, 1.0));
}

fn dawn(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.52;
    let y = clamp(q.y / hz, 0.0, 1.0);
    let rise = smoothstep(0.0, 24.0, ST.x);
    var col = mix(P[2].rgb, P[1].rgb * 0.50, smoothstep(0.0, 0.7, y));
    col = mix(col, P[0].rgb * 0.78, smoothstep(0.42, 1.0, y));
    col = col + P[3].rgb * stars(q, t) * pow(1.0 - y, 2.0) * (1.0 - rise);
    let sun = vec2<f32>(aspect * 0.70, hz - 0.01 - 0.13 * rise);
    let sd = length(q - sun);
    col = col + P[3].rgb * (smoothstep(0.050, 0.046, sd) * 1.1 + exp(-sd * 6.5) * 0.65 + exp(-sd * 2.2) * 0.18 * (1.0 + 2.0 * ST.z));
    let c = haze_cloud(q, t, 1.3);
    col = mix(col, mix(P[1].rgb * 0.42, mix(P[0].rgb, P[3].rgb, 0.35), c.y), smoothstep(0.50, 0.72, c.x) * 0.72 * smoothstep(hz, hz - 0.1, q.y));
    if (q.y < hz) { col = with_fuji(col, q, vec2<f32>(aspect * 0.22, hz), 0.17, 0.7); }
    // The far bank, then the river holding the sky.
    let bank = hz - 0.014 - 0.018 * vnoise(vec2<f32>(q.x * 9.0 + t * 0.25, 1.0)) - 0.012 * vnoise(vec2<f32>(q.x * 40.0 + t * 1.1, 3.0));
    col = mix(col, P[2].rgb * 0.7 + P[1].rgb * 0.05, smoothstep(bank, bank + 0.003, q.y));
    if (q.y > hz) {
        let dy = q.y - hz;
        let z = 0.10 / (dy + 0.02);
        let n = fbm(vec2<f32>(q.x * z * 3.0 + t * 0.5, z * 6.0 + t * 0.3)) - 0.47;
        col = mix(P[0].rgb * 0.55, P[1].rgb * 0.22, clamp(dy * 7.0 + n, 0.0, 1.0));
        col = col + P[3].rgb * smoothstep(0.05, 0.22, n + 0.10 * keyglow(q.x / aspect, 8.0, 2.0)) * (0.9 * exp(-abs(q.x - sun.x) * 5.0) + 1.1 * keyglow(q.x / aspect, 12.0, 1.8));
    }
    // Our side: the levee, its grass, and poles going by.
    let top = 0.655 + 0.006 * sin(q.x * 3.0 + t * 0.4);
    let gx = q.x + t * 0.42;
    let blade = 0.022 * vnoise(vec2<f32>(gx * 90.0, 1.0)) * (0.6 + 0.6 * vnoise(vec2<f32>(gx * 6.0 - t * 1.5, 4.0)));
    if (q.y > top - blade) {
        let d = q.y - top;
        let gust = vnoise(vec2<f32>(gx * 5.0 - t * 2.2, d * 12.0));
        col = P[2].rgb * 0.45 + mix(P[1].rgb, P[0].rgb, 0.4) * (0.05 + 0.10 * gust * exp(-d * 7.0));
        col = col + P[3].rgb * exp(-abs(d) * 160.0) * 0.45;
    }
    let pole = fract(gx * 0.55);
    let pid = floor(gx * 0.55);
    let px = (pole - 0.5) / 0.55;
    var w = smoothstep(0.0055, 0.004, abs(px)) * step(0.17, q.y) * step(q.y, top);
    w = max(w, smoothstep(0.004, 0.0025, abs(q.y - 0.205)) * step(abs(px), 0.052));
    w = max(w, smoothstep(0.004, 0.0025, abs(q.y - 0.235)) * step(abs(px), 0.036));
    for (var i = 0; i < 3; i = i + 1) {
        let fi = f32(i);
        let sag = 0.20 + 0.017 * fi + 0.05 * (1.0 - 4.0 * (px * 0.55) * (px * 0.55)) * 0.0 + 0.060 * (0.25 - (fract(gx * 0.55 + 0.5) - 0.5) * (fract(gx * 0.55 + 0.5) - 0.5)) * 4.0;
        w = max(w, smoothstep(0.0022, 0.0008, abs(q.y - sag)));
    }
    return mix(col, P[2].rgb * 0.35, w * 0.9);
}

fn trees(under: vec3<f32>, q: vec2<f32>, aspect: f32, hz: f32, pace: f32) -> vec3<f32> {
    var col = under;
    // Roadside trees rushing past.
    for (var i = 0; i < 9; i = i + 1) {
        let n = 9.0 - f32(i) - fract(pace * 0.42);
        let id = floor(pace * 0.42) + 9.0 - f32(i);
        let depth = 0.32 + n * 0.42;
        let sc = 0.14 / depth;
        let s = select(-1.0, 1.0, fract(id * 0.5) > 0.25);
        let h = hash(vec2<f32>(id, 6.0));
        let foot = vec2<f32>(aspect * 0.5 + s * (0.95 + 0.35 * h) * sc / 0.14 * 0.75, hz + sc);
        let p = (q - foot) / (sc * 2.6);
        var d = max(abs(p.x) - 0.05, max(p.y, -1.0 - p.y));
        d = min(d, length((p - vec2<f32>(0.0, -1.25)) * vec2<f32>(1.0, 0.82)) - 0.52 - 0.16 * vnoise(p * 7.0 + vec2<f32>(id)));
        let near = exp(-n * 0.20);
        let tone = mix(P[1].rgb * 0.5, P[2].rgb * 0.5 + P[0].rgb * 0.10 * vnoise(p * 9.0), near);
        col = mix(col, tone, smoothstep(0.02, -0.02, d) * clamp(9.0 - n, 0.0, 1.0));
    }
    return col;
}

fn road(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.47;
    let y = clamp(q.y / hz, 0.0, 1.0);
    let x = q.x - aspect * 0.5;
    let pace = t * (3.2 + 2.6 * ST.y);
    if (q.y < hz) {
        var col = mix(P[2].rgb * 0.95, P[1].rgb * 0.72, y);
        let c = haze_cloud(q, t, 1.0);
        col = mix(col, mix(P[1].rgb * 0.62, P[3].rgb * 0.90, c.y), smoothstep(0.50, 0.72, c.x) * 0.8);
        col = with_fuji(col, q, vec2<f32>(aspect * 0.5, hz), 0.34, 0.15);
        let band = fbm(vec2<f32>(q.x * 1.6 - t * 0.05, 3.0)) * 0.03;
        col = mix(col, P[3].rgb * 0.55, exp(-pow((q.y - hz + 0.075 + band) * 30.0, 2.0)) * 0.5);
        return trees(col, q, aspect, hz, pace);
    }
    let dy = q.y - hz + 0.004;
    let z = 0.14 / dy;
    let bend = 0.10 * sin(t * 0.17) * (z * z) * 0.05;
    let gx = x * z - bend;
    let far = exp(-z * 0.16);
    let zz = z * 2.4 + pace;
    // Fields either side, in strips, then the road with its lines.
    let row = 0.5 + 0.5 * sin(gx * 9.0 + 4.0 * vnoise(vec2<f32>(gx, zz * 0.3)));
    var col = mix(P[2].rgb * 0.8, mix(P[0].rgb, P[2].rgb, 0.45) * 0.55, row * 0.6 + 0.4 * vnoise(vec2<f32>(gx * 3.0, zz)));
    let wide = 0.62;
    let on = smoothstep(wide + 0.01, wide - 0.01, abs(gx));
    let tar = P[2].rgb * 0.38 + P[1].rgb * 0.10 * vnoise(vec2<f32>(gx * 40.0, zz * 14.0));
    col = mix(col, tar, on);
    let edge = smoothstep(0.022, 0.012, abs(abs(gx) - wide * 0.90));
    let dash = smoothstep(0.022, 0.012, abs(gx)) * step(0.45, fract(zz * 0.35));
    var ring = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        // Each note runs away up the road ahead of us.
        let h = G.hits[i];
        let at = 0.36 + h.y * h.y * 5.0 + h.y * 2.0;
        ring = ring + exp(-pow((z - at) * 2.4 / (1.0 + h.y * 2.0), 2.0)) * h.z * exp(-h.y * 1.3) * exp(-abs(gx - (h.x - 0.5) * 1.1) * 3.0);
    }
    col = col + P[3].rgb * (edge * 0.40 + dash * 0.60) * far + mix(P[0].rgb, P[3].rgb, 0.5) * ring * (0.35 + 0.8 * (edge + dash)) * (0.4 + 0.6 * on);
    col = mix(P[3].rgb * 0.42, col, clamp(far * 1.5, 0.0, 1.0));
    return trees(col, q, aspect, hz, pace);
}

fn wind(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The wind made visible: long threads that swerve round every note.
    let K = max(G.world.y, ST.z);
    var p = q;
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        if (h.y > 2.0) { continue; }
        let d = q - vec2<f32>(h.x * aspect + h.y * 0.35, 0.66 - h.y * 0.18);
        p = p + vec2<f32>(-d.y, d.x) * exp(-dot(d, d) * 14.0) * h.z * (1.0 - h.y / 2.0) * 1.8;
    }
    let flow = vec2<f32>(p.x * 0.8 - t * 0.35, p.y * 1.5);
    let bendv = fbm(flow) * 0.55 + 0.12 * sin(p.x * 2.4 - t * 0.9);
    let v = p.y + bendv;
    var col = mix(P[2].rgb * 0.85, P[1].rgb * 0.55, smoothstep(0.2, 1.3, v));
    for (var l = 0; l < 4; l = l + 1) {
        let fl = f32(l);
        let lane = v * (15.0 + 13.0 * fl) + fl * 5.0;
        let id = floor(lane);
        let h = hash(vec2<f32>(id, fl + 1.0));
        let run = fract(p.x * (0.28 + 0.25 * h) - t * (0.25 + 0.45 * h) * (0.8 + 0.9 * ST.y) + h * 7.0);
        let thin = pow(1.0 - abs(fract(lane) * 2.0 - 1.0), 3.0);
        let gust = smoothstep(0.0, 0.6, run) * smoothstep(1.0, 0.93, run) * step(0.30, h);
        col = col + mix(mix(P[0].rgb, P[1].rgb, h), P[3].rgb, 0.25 + 0.5 * step(0.8, h)) * thin * gust * (0.30 + 0.30 * K) * (1.0 - 0.13 * fl);
    }
    let sun = q - vec2<f32>(aspect * 0.5, 0.18);
    col = col + P[3].rgb * exp(-length(sun) * 3.2) * (0.32 + 0.35 * K);
    // Tall grass, leaning with each gust.
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let base = 0.66 + 0.06 * fl;
        let gust = fbm(vec2<f32>(q.x * 1.8 - t * (0.9 + ST.y), fl * 4.0));
        let up = clamp((base + 0.05 - q.y) / 0.20, 0.0, 1.0);
        let gx = (q.x - up * up * (0.02 + 0.16 * gust) + t * 0.05 * fl) * (62.0 - 13.0 * fl);
        let h = hash(vec2<f32>(floor(gx), fl + 30.0));
        let tall = 0.35 + 0.65 * h;
        let blade = step(up, tall) * step(abs(fract(gx) - 0.5), 0.46 * (1.0 - up / tall));
        let tone = mix(P[2].rgb * 0.55, P[0].rgb * (0.16 + 0.42 * gust), up) + P[3].rgb * keyglow(q.x / aspect, 9.0, 2.2) * up * 0.30;
        col = mix(col, tone, max(blade * step(q.y, base + 0.05), step(base + 0.049, q.y)));
    }
    return col;
}

fn night(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.52;
    let y = clamp(q.y / hz, 0.0, 1.0);
    var col = mix(P[2].rgb * 0.5, P[1].rgb * 0.26, y * y);
    // A sky that has turned while they ran: star trails round the pole.
    let pc = q - vec2<f32>(aspect * 0.5, 0.10);
    let pr = length(pc);
    let ring = pr * 85.0;
    let rh = hash(vec2<f32>(floor(ring), 2.0));
    let arc = fract(atan2(pc.y, pc.x) / 6.2831853 * (2.0 + floor(rh * 4.0)) + rh * 9.0 - t * 0.010);
    let len = 0.18 + 0.45 * smoothstep(0.0, 16.0, ST.x);
    if (q.y < hz) {
        col = col + mix(P[3].rgb, mix(P[0].rgb, P[1].rgb, fract(rh * 13.0)), 0.45) * step(0.42, rh) * pow(1.0 - abs(fract(ring) * 2.0 - 1.0), 2.0) * smoothstep(0.0, 0.05, arc) * smoothstep(len, len * 0.6, arc) * (0.32 + 0.45 * ST.z) * (1.0 - 0.6 * y);
        col = col + P[3].rgb * stars(q, t) * (1.0 - y) * 0.8;
        col = with_fuji(col, q, vec2<f32>(aspect * 0.5, hz), 0.20, 0.0);
    }
    // Town lights out of focus, passing.
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let sc = 7.0 + 5.0 * fl;
        let g = vec2<f32>(q.x * sc + t * (0.55 + 0.30 * (2.0 - fl)), (q.y - hz + 0.045) * sc * 1.2);
        let c = floor(g);
        if (c.y < -0.5 || c.y > 0.5) { continue; }
        for (var k = -1; k <= 1; k = k + 1) {
            let cc = c + vec2<f32>(f32(k), 0.0);
            let h = hash(cc + vec2<f32>(fl * 17.0));
            let o = cc + vec2<f32>(0.2 + 0.6 * h, 0.35 + 0.3 * fract(h * 7.0));
            let d = length((g - o) * vec2<f32>(1.0, 0.85));
            let sz = 0.16 + 0.20 * fract(h * 31.0);
            col = col + mix(P[0].rgb, mix(P[1].rgb, P[3].rgb, fract(h * 5.0)), fract(h * 11.0)) * (smoothstep(sz, sz - 0.05, d) * 0.22 + exp(-abs(d - sz) * 40.0) * 0.12) * (0.55 + 1.6 * keyglow(q.x / aspect, 10.0, 1.8));
        }
    }
    if (q.y > hz + 0.02) {
        // Wet road, holding every light.
        let dy = q.y - hz - 0.02;
        let z = 0.12 / (dy + 0.015);
        let n = fbm(vec2<f32>(q.x * z * 4.0 + t * 0.8, z * 5.0));
        col = P[2].rgb * 0.42;
        let gx = q.x * 9.0 + t * 0.85 + (n - 0.5) * 0.6;
        let h = hash(vec2<f32>(floor(gx), 9.0));
        col = col + mix(P[0].rgb, mix(P[1].rgb, P[3].rgb, h), fract(h * 9.0)) * pow(1.0 - abs(fract(gx) * 2.0 - 1.0), 2.0) * exp(-dy * 5.0) * n * (0.40 + 1.8 * keyglow(q.x / aspect, 9.0, 1.7));
        col = col + P[3].rgb * smoothstep(0.012, 0.006, abs(dy - 0.13 - 0.006 * n)) * step(0.4, fract(q.x * 1.4 + t * 0.9)) * 0.35;
    }
    return col;
}

fn finish(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The last stretch: nothing but light ahead, and people on both sides.
    let K = max(G.world.y, ST.z);
    let o = vec2<f32>(aspect * 0.5, 0.40);
    let c = q - o;
    let r = length(c);
    let a = atan2(c.y, c.x);
    let ray = pow(vnoise(vec2<f32>(a * 8.0 + t * 0.15, 2.0)), 1.6) * 0.7 + pow(vnoise(vec2<f32>(a * 23.0 - t * 0.3, 5.0)), 2.0) * 0.6;
    var col = mix(P[0].rgb * 0.62, P[2].rgb * 0.95, smoothstep(0.05, 0.95, r));
    col = col + P[3].rgb * (ray * exp(-r * 1.7) * (0.55 + 0.5 * K) + exp(-r * 7.0) * (0.75 + 0.6 * K));
    for (var l = 0; l < 2; l = l + 1) {
        let fl = f32(l);
        let lane = a * (30.0 + 24.0 * fl);
        let h = hash(vec2<f32>(floor(lane), fl + 5.0));
        let run = fract(log(r + 0.01) * 0.5 - t * (0.8 + 0.9 * h) + h * 9.0);
        col = col + mix(P[3].rgb, P[1].rgb, fl * 0.6) * step(0.5, h) * pow(1.0 - abs(fract(lane) * 2.0 - 1.0), 4.0) * pow(run, 9.0) * smoothstep(1.0, 0.96, run) * smoothstep(0.10, 0.5, r) * 0.9;
    }
    // Two walls of people with flags, closing toward the light.
    let ax = abs(c.x);
    let s = sign(c.x);
    for (var i = 5; i >= 0; i = i - 1) {
        let n = f32(i) + 1.0 - fract(t * 0.85);
        let id = f32(i) - floor(t * 0.85);
        let k = 1.0 / (0.30 + n * 0.55);
        let p = vec2<f32>(ax / k - 0.40, (q.y - 0.42) / k);
        let gx = p.x * 7.0;
        let h = hash(vec2<f32>(floor(gx) + 40.0 * s, id));
        if (p.x > 0.0) {
            let hop = 0.018 * abs(sin(t * 5.0 + h * 9.0));
            let e = vec2<f32>((fract(gx) - 0.5) / 7.0, p.y - 0.115 - 0.05 * h + hop);
            var d = length(e) - 0.036;
            d = min(d, max(abs(e.x) - 0.062, 0.045 - e.y));
            let tone = P[2].rgb * 0.35 + P[0].rgb * 0.34 * (n / 6.0);
            if (h > 0.45) {
                let fw = 0.012 * sin(e.x * 60.0 - t * 9.0 + h * 9.0);
                let f = max(abs(e.x - 0.045) - 0.050, abs(e.y + 0.125 + fw) - 0.034);
                let pole = max(abs(e.x + 0.006) - 0.004, abs(e.y + 0.07) - 0.09);
                let cloth = mix(select(P[3].rgb, P[1].rgb, fract(h * 9.0) > 0.5), P[0].rgb, step(length(e - vec2<f32>(0.045, -0.125)), 0.018));
                col = mix(col, cloth * 0.62, smoothstep(0.003, -0.003, f) * smoothstep(6.0, 4.5, n));
                col = mix(col, tone, smoothstep(0.003, -0.003, pole));
            }
            col = mix(col, tone, smoothstep(0.004, -0.004, d) * smoothstep(6.0, 5.0, n));
        }
    }
    let road = smoothstep(0.42, 0.44, q.y) * smoothstep(0.0, 0.02, (q.y - 0.42) * 1.15 - ax);
    let z = 0.12 / max(q.y - 0.42, 0.004);
    col = mix(col, P[2].rgb * 0.55 + P[0].rgb * 0.10 + P[3].rgb * 0.40 * step(0.5, fract(z * 2.0 + t * 3.4)) * smoothstep(0.03, 0.02, ax * z / 0.12 * 0.35), road * clamp(1.0 - z * 0.12, 0.0, 1.0) * 0.8);
    return col * (0.70 + 0.30 * smoothstep(0.0, 0.5, ax));
}

fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    if (scene == 10u) { return dawn(q, aspect, t); }
    if (scene == 11u) { return road(q, aspect, t); }
    if (scene == 12u) { return wind(q, aspect, t); }
    if (scene == 13u) { return night(q, aspect, t); }
    return finish(q, aspect, t);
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
