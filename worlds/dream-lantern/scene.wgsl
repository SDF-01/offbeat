// Backdrops for Dream Lantern: 10 twilight over the crater lake, 11 the comet above the clouds,
// 12 the city at first light, 13 inside the braided cord, 14 the night the stars fell.
// Every note played reaches these through G.hits.

fn rings(p: vec2<f32>, aspect: f32, depth: f32) -> vec3<f32> {
    // Rings from the notes on the water. xy: their slope, z: their light.
    var o = vec3<f32>(0.0);
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        if (h.y > 3.0) { continue; }
        let d = (p - vec2<f32>(h.x * aspect, 0.66 + 0.16 * fract(h.w * 7.3))) * vec2<f32>(1.0, depth);
        let r = length(d);
        let w = exp(-pow((r - h.y * 0.40) * 24.0, 2.0)) * (1.0 - h.y / 3.0) * h.z;
        o = o + vec3<f32>(d / max(r, 0.01) * w, w);
    }
    return o;
}

// The comet: head at `at`, tail blowing along `dir`. Three ribbons of colour that never mix.
fn comet(q: vec2<f32>, at: vec2<f32>, dir: vec2<f32>, len: f32, t: f32, wide: f32) -> vec3<f32> {
    let d = q - at;
    let u = dot(d, dir);
    let v = dot(d, vec2<f32>(-dir.y, dir.x)) + 0.10 * wide * sin(u * 5.0 - t * 0.7) * u;
    var col = vec3<f32>(0.0);
    if (u > -0.02) {
        let s = clamp(u / len, 0.0, 1.0);
        let fan = 0.006 + wide * 0.17 * pow(s, 0.75);
        let k = v / fan;
        let silk = 0.55 + 0.45 * vnoise(vec2<f32>(k * 9.0, u * 3.0 - t * 1.6));
        let fadev = pow(1.0 - s, 1.7) * silk;
        col = col + P[0].rgb * exp(-pow((k - 0.55) * 2.0, 2.0)) * fadev;
        col = col + P[1].rgb * exp(-pow((k + 0.55) * 2.0, 2.0)) * fadev;
        col = col + P[3].rgb * exp(-k * k * 7.0) * fadev * 0.9;
        // Dust shed along the tail.
        let g = vec2<f32>(u * 46.0 - t * 5.0, v * 46.0);
        let c = floor(g);
        let h = hash(c);
        if (h > 0.86) { col = col + P[3].rgb * smoothstep(0.22, 0.0, length(fract(g) - 0.5)) * exp(-k * k * 0.8) * (1.0 - s) * 1.2; }
    }
    let r = length(d);
    return col + P[3].rgb * (exp(-r * 95.0 / max(wide, 0.3)) * 2.6 + exp(-r * 15.0) * 0.45);
}

fn meteors(q: vec2<f32>, dir: f32, t: f32, many: f32) -> f32 {
    let p = rot(q, dir);
    var s = 0.0;
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let lane = p.y * (13.0 + 9.0 * fl);
        let id = floor(lane);
        let h = hash(vec2<f32>(id, fl * 7.0 + 1.0));
        let u = fract(p.x * (0.42 + 0.2 * h) - t * (0.35 + 0.5 * h) + h * 9.0);
        let beatv = hash(vec2<f32>(id, floor(p.x * (0.42 + 0.2 * h) - t * (0.35 + 0.5 * h) + h * 9.0)));
        let thin = pow(1.0 - abs(fract(lane) * 2.0 - 1.0), 5.0);
        s = s + step(1.0 - many, beatv) * thin * pow(u, 9.0) * smoothstep(1.0, 0.992, u) * 1.5;
    }
    return s;
}

fn dusk_sky(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.50;
    let y = clamp(q.y / hz, 0.0, 1.0);
    // Neither day nor night: violet overhead, burning along the rim.
    var col = mix(P[2].rgb * 0.8, P[1].rgb * 0.48, smoothstep(0.0, 0.62, y));
    col = mix(col, P[0].rgb * 0.68, smoothstep(0.50, 0.95, y));
    col = col + P[3].rgb * exp(-abs(y - 0.97) * 13.0) * exp(-abs(q.x / aspect - 0.5) * 2.6) * (0.55 + 0.4 * ST.z);
    col = col + vec3<f32>(0.9, 0.93, 1.0) * stars(q, t) * pow(1.0 - y, 1.3) * 1.2;
    let cl = fbm(vec2<f32>(q.x * 1.2 - t * 0.018, q.y * 7.5));
    let lit = fbm(vec2<f32>(q.x * 1.2 - t * 0.018, q.y * 7.5 + 0.35));
    col = mix(col, mix(P[1].rgb * 0.34, P[0].rgb * 0.95, clamp((cl - lit) * 4.0 + y * 0.6, 0.0, 1.0)), smoothstep(0.50, 0.74, cl) * 0.75);
    return col + comet(q, vec2<f32>(aspect * 0.80 - t * 0.0010, 0.15), normalize(vec2<f32>(0.90, -0.42)), 0.5, t, 0.35) * 0.5;
}

fn rim(q: vec2<f32>, aspect: f32) -> f32 {
    // The far wall of the crater, rising toward both sides.
    let s = abs(q.x / aspect - 0.5) * 2.0;
    return 0.50 - 0.018 - 0.14 * s * s * s - 0.05 * s * vnoise(vec2<f32>(q.x * 3.0, 2.0)) - 0.012 * vnoise(vec2<f32>(q.x * 16.0, 5.0));
}

fn lake(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.50;
    if (q.y < hz) {
        let sky = dusk_sky(q, aspect, t);
        let e = rim(q, aspect);
        let wall = mix(P[2].rgb * 0.55, P[1].rgb * 0.20, clamp((q.y - e) * 7.0, 0.0, 1.0));
        return mix(sky, wall, smoothstep(e - 0.002, e + 0.002, q.y)) + P[0].rgb * exp(-abs(q.y - e) * 190.0) * 0.30;
    }
    let dy = q.y - hz;
    let z = 0.10 / (dy + 0.014);
    let wp = vec2<f32>((q.x - aspect * 0.5) * z * 3.0, z * 5.0 + t * 0.35);
    let n = vec2<f32>(fbm(wp) - 0.47, fbm(wp * 1.3 + vec2<f32>(9.0)) - 0.47);
    let rg = rings(q, aspect, 3.0);
    let m = vec2<f32>(q.x + n.x * 0.05 + rg.x * 0.05, clamp(hz - dy * 0.95 + n.y * 0.05 + rg.y * 0.05, 0.0, hz));
    var col = dusk_sky(m, aspect, t);
    let e = rim(m, aspect);
    col = mix(col, P[2].rgb * 0.5, smoothstep(e - 0.004, e + 0.004, m.y)) * vec3<f32>(0.62, 0.66, 0.78);
    return col + mix(P[0].rgb, P[3].rgb, 0.6) * rg.z * 0.8;
}

fn above(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Above the clouds. The comet has the sky, and in strong passages it splits.
    let hz = 0.56;
    let y = clamp(q.y / hz, 0.0, 1.0);
    var col = mix(P[2].rgb * 0.55, P[1].rgb * 0.30, y * y);
    col = col + vec3<f32>(0.88, 0.94, 1.0) * stars(q, t) * (1.0 - 0.7 * y) * 1.3;
    let dir = normalize(vec2<f32>(0.90, -0.44));
    let at = vec2<f32>(aspect * (0.27 - 0.010 * min(ST.x, 14.0)), 0.34 + 0.004 * min(ST.x, 14.0));
    let c = comet(q, at, dir, 1.55, t, 1.0);
    col = col + c * (0.95 + 0.45 * ST.z + 0.15 * G.pulse);
    let split = smoothstep(0.55, 0.75, ST.y) * smoothstep(0.0, 6.0, ST.x);
    if (split > 0.01) {
        for (var i = 0; i < 3; i = i + 1) {
            let fi = f32(i);
            let p = at + vec2<f32>(-0.02 - 0.06 * fi, 0.05 + 0.045 * fi) * split * (1.0 + 0.10 * ST.x);
            col = col + comet(q, p, normalize(vec2<f32>(0.90, -0.40 - 0.10 * fi)), 0.6 - 0.1 * fi, t + fi, 0.32) * split * 0.6;
        }
    }
    col = col + P[3].rgb * meteors(q, 0.45, t, 0.10 + 0.25 * ST.y) * 0.7;
    // A sea of cloud, lit in the comet's colours as each note sounds beneath it.
    if (q.y > hz - 0.12) {
        for (var l = 0; l < 3; l = l + 1) {
            let fl = f32(l);
            let sc = 2.6 - 0.6 * fl;
            let f = fbm(vec2<f32>(q.x * sc + t * (0.02 + 0.02 * fl) + fl * 7.0, fl * 3.0 + q.y * 1.6));
            let top = hz - 0.07 + 0.13 * fl + 0.13 * (0.5 - f);
            let into = q.y - top;
            if (into > -0.02) {
                var glowv = 0.0;
                for (var i = 0; i < 8; i = i + 1) {
                    let h = G.hits[i];
                    glowv = glowv + exp(-abs(q.x / aspect - h.x) * 9.0) * exp(-h.y * 2.2) * h.z;
                }
                let puff = fbm(vec2<f32>(q.x * 6.0 - t * 0.04, q.y * 9.0 + fl * 5.0));
                let tint = mix(P[1].rgb, P[0].rgb, smoothstep(0.2, 0.8, q.x / aspect));
                let body = mix(P[2].rgb * 0.7, tint * 0.42, puff * exp(-max(into, 0.0) * 5.0)) + tint * exp(-abs(into) * 38.0) * 0.42;
                col = mix(col, body + tint * glowv * puff * 0.75, smoothstep(-0.02, 0.02, into));
            }
        }
    }
    return col;
}

fn city(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.60;
    let y = clamp(q.y / hz, 0.0, 1.0);
    let rise = smoothstep(0.0, 14.0, ST.x);
    let sun = vec2<f32>(aspect * 0.5, 0.50 - 0.13 * rise);
    let sd = length(q - sun);
    var col = mix(P[2].rgb, P[1].rgb * 0.50, y);
    col = mix(col, P[0].rgb * 0.62, smoothstep(0.35, 1.0, y));
    let a = atan2(q.y - sun.y, q.x - sun.x);
    let rays = pow(vnoise(vec2<f32>(a * 7.0 + t * 0.06, 2.0)), 2.0);
    col = col + P[3].rgb * (smoothstep(0.055, 0.050, sd) * 0.8 + exp(-sd * 5.0) * 0.45 + rays * exp(-sd * 2.0) * (0.25 + 0.4 * ST.z));
    let cl = fbm(vec2<f32>(q.x * 1.5 + t * 0.03, q.y * 6.0));
    col = mix(col, mix(P[0].rgb, P[3].rgb, 0.4) * 0.62, smoothstep(0.52, 0.76, cl) * 0.5 * (1.0 - y * 0.4));
    // Three depths of towers; windows light with the notes above them.
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let sc = 15.0 - 4.2 * fl;
        let gx = q.x * sc + fl * 4.7 + t * 0.03 * fl;
        let id = floor(gx);
        let h = hash(vec2<f32>(id, fl + 20.0));
        let side = 0.45 + 0.75 * smoothstep(0.10, 0.85, abs(q.x / aspect - 0.5) * 2.0);
        let tall = (0.06 + 0.20 * h * h + 0.05 * fl) * side;
        let base = hz + 0.05 * fl;
        let top = base - tall;
        let fx = fract(gx);
        let mast = step(0.7, h) * step(abs(fx - 0.5), 0.035) * step(top - 0.05, q.y);
        if ((q.y > top && fx > 0.03 && fx < 0.97) || mast > 0.5) {
            let dark = mix(P[1].rgb * 0.36, P[2].rgb * 0.45, fl * 0.5);
            col = mix(col, dark, 0.80 + 0.1 * fl);
            let win = vec2<f32>(fx * 7.0, (q.y - top) * (95.0 - 14.0 * fl));
            let wi = floor(win);
            let on = hash(wi + vec2<f32>(id * 3.1, fl * 11.0));
            var lit = step(0.80, on) * 0.35;
            for (var i = 0; i < 8; i = i + 1) {
                let n = G.hits[i];
                lit = lit + step(0.45, on) * exp(-abs(q.x / aspect - n.x) * 13.0) * exp(-n.y * 1.9) * n.z;
            }
            let pane = step(0.25, fract(win.x)) * step(0.35, fract(win.y)) * step(0.5, wi.x) * step(wi.x, 5.5) * step(0.5, wi.y);
            col = col + mix(P[3].rgb, P[0].rgb, fract(on * 17.0) * 0.5) * pane * lit * 0.9;
            col = col + P[3].rgb * exp(-min(fx, 1.0 - fx) * 40.0) * exp(-abs(q.x - sun.x) * 1.5) * 0.10;
        }
        // Two trains cross between the towers, each toward the other.
        if (l < 2) {
            let ty = hz + 0.015 + 0.055 * fl;
            let v = (q.y - ty) / 0.011;
            if (abs(v) < 1.0) {
                let way = 1.0 - 2.0 * fl;
                let x = fract(q.x / aspect * 0.75 - way * t * 0.09 + 0.5 * fl);
                let car = step(x, 0.42);
                let glass = step(0.22, fract(x * 62.0)) * step(-0.5, v) * step(v, 0.35);
                col = mix(col, P[2].rgb * 0.8 + P[3].rgb * (0.10 + 0.95 * glass), car);
            }
        }
    }
    if (q.y > hz + 0.10) {
        let dy = q.y - hz - 0.10;
        col = mix(col, P[2].rgb * 0.5 + P[0].rgb * 0.05, smoothstep(0.0, 0.03, dy));
        col = col + P[3].rgb * rings(q, aspect, 2.4).z * 0.28;
    }
    return col;
}

fn braid(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Falling through the cord: threads wind round, part and tie again. Musubi.
    let c = q - vec2<f32>(aspect * 0.5 + 0.05 * sin(t * 0.4), 0.42 + 0.03 * cos(t * 0.5));
    let r = max(length(c), 0.012);
    let a = atan2(c.y, c.x);
    let z = 0.32 / r + t * (0.55 + 0.7 * ST.y);
    var col = P[2].rgb * 0.5;
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let way = 1.0 - 2.0 * f32(l & 1);
        let n = 9.0 + 2.0 * fl;
        let twist = a / 6.2831853 * n + way * (z * 0.42 + 0.30 * sin(z * 0.9 + fl * 2.0));
        let id = floor(twist);
        let x = fract(twist) - 0.5;
        let wide = 0.15 + 0.10 * hash(vec2<f32>(id - n * floor(id / n), fl));
        if (abs(x) < wide) {
            let k = x / wide;
            // Over and under.
            let over = 0.5 + 0.5 * sin(z * 2.6 + id * 2.1 + fl * 2.0);
            let ply = 0.62 + 0.38 * sin((k * 1.5 + z * 7.0 * way) * 6.2831853);
            let pick = fract(id * 0.381 + fl * 0.29);
            var dye = P[0].rgb;
            if (pick > 0.66) { dye = P[3].rgb * 0.8; } else if (pick > 0.36) { dye = P[1].rgb; }
            let body = sqrt(max(1.0 - k * k, 0.0));
            let lit = dye * ply * body * (0.12 + 0.42 * over);
            col = mix(col, lit, 0.55 + 0.45 * over);
            // Every note runs down its own thread toward us.
            for (var i = 0; i < 8; i = i + 1) {
                let h = G.hits[i];
                let mine = step(abs(fract(h.w * 11.0) - fract(id * 0.27 + fl * 0.4)), 0.16);
                col = col + mix(dye, P[3].rgb, 0.5) * mine * body * exp(-pow((r - 0.03 - h.y * 0.75) * 9.0, 2.0)) * h.z * 1.1;
            }
        }
    }
    let far = smoothstep(0.02, 0.42, r);
    col = col * far + P[3].rgb * (exp(-r * 9.0) * (0.55 + 0.6 * ST.z) + exp(-r * 30.0));
    return col + P[3].rgb * stars(rot(c, t * 0.05) + vec2<f32>(3.0), t) * 0.25;
}

fn starfall(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // The night it fell. Everything streams out of one burning point.
    let o = vec2<f32>(aspect * 0.5, 0.20);
    let c = q - o;
    let r = length(c);
    let a = atan2(c.y, c.x);
    let K = G.world.y;
    let sky = fbm(vec2<f32>(q.x * 1.6 + t * 0.06, q.y * 2.6 - t * 0.10));
    var col = mix(P[2].rgb * 0.6, P[1].rgb * 0.40, sky * (0.4 + 0.9 * q.y));
    col = col + mix(P[0].rgb, P[1].rgb, 0.5 + 0.5 * sin(a * 3.0 + t * 0.7)) * pow(vnoise(vec2<f32>(a * 9.0, t * 0.6)), 2.0) * exp(-r * 1.4) * (0.55 + 0.5 * K);
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let lane = a * (17.0 + 12.0 * fl) + fl * 3.0;
        let id = floor(lane);
        let h = hash(vec2<f32>(id, fl + 3.0));
        let run = fract(log(r + 0.02) * 0.55 - t * (0.45 + 0.7 * h) + h * 11.0);
        let thin = pow(1.0 - abs(fract(lane) * 2.0 - 1.0), 3.0);
        let head = pow(run, 11.0) * smoothstep(1.0, 0.985, run) * step(0.35, h);
        col = col + mix(P[3].rgb, mix(P[0].rgb, P[1].rgb, step(0.68, h)), 1.0 - pow(run, 40.0)) * thin * head * smoothstep(0.03, 0.35, r) * 1.8;
    }
    col = col + P[3].rgb * (exp(-r * 13.0) * (1.3 + 1.2 * max(K, ST.z)) + exp(-r * 3.4) * 0.28);
    // Shock rings, one for each blow.
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        col = col + mix(P[1].rgb, P[0].rgb, h.w) * exp(-pow((r - h.y * 1.1) * 26.0, 2.0)) * exp(-h.y * 2.4) * h.z * 0.40;
    }
    // The town's valley below, black, its rim alight.
    let e = 0.66 - 0.13 * pow(abs(q.x / aspect - 0.5) * 2.0, 1.6) - 0.03 * vnoise(vec2<f32>(q.x * 6.0, 1.0));
    col = mix(col, P[2].rgb * 0.35 + P[0].rgb * rings(q, aspect, 2.4).z * 0.30, smoothstep(e, e + 0.004, q.y));
    return col + P[0].rgb * exp(-abs(q.y - e) * 80.0) * (0.35 + 0.6 * K);
}

fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    if (scene == 10u) { return lake(q, aspect, t); }
    if (scene == 11u) { return above(q, aspect, t); }
    if (scene == 12u) { return city(q, aspect, t); }
    if (scene == 13u) { return braid(q, aspect, t); }
    return starfall(q, aspect, t);
}

// A drop is time slipping: the picture folds along a ring, turning as it passes.
fn story_bend(q: vec2<f32>, scene: u32, aspect: f32, t: f32) -> vec3<f32> {
    let da = G.prev[2].a;
    if (da > 2.2) { return vec3<f32>(q, 0.0); }
    let o = vec2<f32>(aspect * 0.5, 0.42);
    let c = q - o;
    let r = length(c);
    let x = r - da * 0.8;
    let life = 1.0 - da / 2.2;
    let hold = exp(-x * x * 38.0) * life;
    let p = rot(c, hold * 0.7 * sign(x)) * (1.0 - 0.22 * hold);
    return vec3<f32>(p + o, (exp(-x * x * 1100.0) + 0.5 * exp(-pow(x + 0.09, 2.0) * 1800.0)) * life);
}
