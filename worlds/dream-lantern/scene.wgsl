// Backdrops for Yumetourou / Dream Lantern, after the opening of the film it was written for:
// 10 falling on to a sea of cloud, 11 the comet, 12 Tokyo by day, 13 the red cord on pale
// light, 14 the night the star fell, 15 the green crater.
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

fn falling(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // How the film opens: pieces of a star coming down through the blue on to a sea of cloud.
    let hz = 0.40;
    let far = clamp(q.y / hz, 0.0, 1.0);
    var col = mix(P[2].rgb * 0.9, P[1].rgb * 0.62, far);
    col = mix(col, P[0].rgb * 0.88, smoothstep(0.70, 1.0, far));
    col = col + P[3].rgb * stars(q, t) * (1.0 - far) * 0.9;
    let o = vec2<f32>(aspect * 0.5, hz - 0.01);
    if (q.y > hz) {
        // The cloud sea, lit from its far edge.
        let dy = q.y - hz + 0.012;
        let z = 0.16 / dy;
        let p = vec2<f32>((q.x - aspect * 0.5) * z * 1.6, z * 2.2 + t * 0.22);
        let w = vec2<f32>(fbm(p * 1.3), fbm(p * 1.3 + vec2<f32>(4.0)));
        let f = fbm(p + w);
        let g = fbm(p + w + vec2<f32>(0.0, 0.24));
        let lit = clamp((f - g) * 3.4 + 0.45, 0.0, 1.0);
        col = mix(P[1].rgb * 0.34 + P[2].rgb * 0.35, mix(P[0].rgb, P[3].rgb, 0.45) * 0.88, lit * (0.40 + 0.6 * exp(-dy * 3.4)));
        col = mix(P[0].rgb * 0.92, col, clamp(dy * 9.0, 0.0, 1.0));
        col = col + P[3].rgb * keyglow(q.x / aspect, 9.0, 1.8) * lit * 0.34;
        col = col + mix(P[0].rgb, P[3].rgb, 0.5) * rings(q, aspect, 2.4).z * 0.16;
    }
    // The sun just up: a cross of light, tall and thin.
    let c = q - o;
    let r = length(c);
    let K = max(G.world.y, ST.z);
    col = col + P[3].rgb * (exp(-r * 34.0) * 1.6 + exp(-abs(c.x) * 190.0) * exp(-abs(c.y) * 7.0) * 0.8 + exp(-abs(c.y) * 150.0) * exp(-abs(c.x) * 2.6) * 0.55 + exp(-r * 4.6) * (0.34 + 0.4 * K));
    col = col + P[0].rgb * exp(-abs(r - 0.10) * 90.0) * 0.12;
    // The pieces, white hot, all falling the same way.
    for (var i = 0; i < 16; i = i + 1) {
        let fi = f32(i);
        let h = hash(vec2<f32>(fi, 3.0));
        let k = hash(vec2<f32>(fi, 8.0));
        let u = t * (0.10 + 0.13 * k) + h;
        let id = floor(u);
        let x0 = aspect * (hash(vec2<f32>(fi, id)) * 1.3 - 0.05);
        let head = vec2<f32>(x0 - 0.16 * fract(u), fract(u) * 0.62 - 0.08);
        let d = q - head;
        let dir = normalize(vec2<f32>(0.16, -0.62));
        let along = dot(d, dir);
        let off = abs(d.x * dir.y - d.y * dir.x);
        let len = 0.16 + 0.34 * k;
        let gone = smoothstep(0.95, 0.75, fract(u));
        if (along > 0.0) { col = col + mix(P[3].rgb, P[0].rgb, along / len) * exp(-off * (900.0 - 500.0 * k)) * max(1.0 - along / len, 0.0) * gone * (0.65 + 0.4 * k); }
        col = col + P[3].rgb * exp(-length(d) * 170.0) * gone;
    }
    return col;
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

fn day(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Tokyo in the morning: glass towers either side of a great clear sky.
    let y = clamp(q.y / 0.62, 0.0, 1.0);
    var col = cumulus(mix(P[2].rgb * 1.05, P[1].rgb * 0.78, y), q, aspect, t, 0.54);
    let sun = q - vec2<f32>(aspect * 0.5, 0.06);
    let sa = atan2(sun.x, sun.y);
    let shaft = pow(vnoise(vec2<f32>(sa * 7.0 + t * 0.05, 3.0)), 2.0);
    col = col + P[3].rgb * shaft * exp(-length(sun) * 1.3) * (0.34 + 0.5 * max(G.world.y, ST.z)) + P[0].rgb * exp(-abs(q.y - 0.54) * 8.0) * 0.20;
    // The low town, far off.
    let far = 0.565 - 0.040 * hash(vec2<f32>(floor(q.x * 40.0), 2.0)) * hash(vec2<f32>(floor(q.x * 7.0), 4.0)) * 2.0;
    col = mix(col, mix(P[1].rgb, P[3].rgb, 0.35) * 0.55, step(far, q.y));
    for (var l = 0; l < 3; l = l + 1) {
        let fl = f32(l);
        let sc = 9.5 - 2.2 * fl;
        let gx = q.x * sc + fl * 4.7;
        let id = floor(gx);
        let mid = abs((id + 0.5 - fl * 4.7) / sc / aspect - 0.5) * 2.0;
        let h = hash(vec2<f32>(id, fl + 12.0));
        let tall = (0.05 + 0.52 * h * smoothstep(0.35 + 0.08 * fl, 1.0, mid)) * (0.75 + 0.22 * fl);
        let top = 0.60 + 0.02 * fl - tall;
        let fx = fract(gx);
        if (q.y > top && fx > 0.05 && fx < 0.95 && h * mid > 0.10) {
            // Glass holding the sky: the cloud again, broken up by floors.
            let floorv = fract((q.y - top) * 62.0);
            let pane = fract(fx * 7.0);
            let seen = fbm(vec2<f32>(q.x * 4.0 + floor(fx * 7.0) * 0.35, (q.y - top) * 5.0 + id) + vec2<f32>(t * 0.03, 0.0));
            var glass = mix(P[2].rgb * 0.9, mix(P[1].rgb, P[3].rgb, 0.55) * 0.80, smoothstep(0.35, 0.65, seen));
            glass = glass * (0.80 + 0.28 * step(0.5, fx)) - vec3<f32>(0.10) * max(step(floorv, 0.22), step(pane, 0.12));
            glass = glass + P[0].rgb * step(0.80, hash(vec2<f32>(floor(fx * 7.0) + id * 9.0, floor((q.y - top) * 62.0)))) * (0.05 + 0.9 * keyglow(q.x / aspect, 11.0, 1.7));
            col = mix(mix(P[1].rgb, P[3].rgb, 0.4) * 0.55, glass, 0.55 + 0.20 * fl);
        }
    }
    if (q.y > 0.645) { col = mix(col, P[2].rgb * 0.8 + P[1].rgb * 0.10, smoothstep(0.645, 0.72, q.y)); }
    return col;
}

// The red cord: a flat plaited band that bends through the air. x along, y across.
fn cord(under: vec3<f32>, q: vec2<f32>, mid: f32, wide: f32, run: f32, lit: f32) -> vec3<f32> {
    let k = (q.y - mid) / max(wide, 0.0008);
    let shade = mix(under, under * 0.72, smoothstep(2.6, 0.6, abs(k - 0.7)) * 0.5);
    if (abs(k) > 1.0) { return shade; }
    let plait = 0.5 + 0.5 * cos((run * 150.0 + abs(k) * 2.4) * 1.0);
    let body = sqrt(1.0 - k * k * 0.85);
    let gold = step(abs(k), 0.16);
    return mix(P[0].rgb * (0.38 + 0.55 * plait * body), P[3].rgb * (0.55 + 0.3 * plait), gold * 0.55) + P[3].rgb * pow(body, 6.0) * plait * 0.10 * (1.0 + 3.0 * lit);
}

fn musubi(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Nothing but pale light, a faceless crowd going by, and the cord between two people.
    let y = clamp(q.y / 0.75, 0.0, 1.0);
    let K = max(G.world.y, ST.z);
    var col = mix(P[3].rgb * 0.60, P[1].rgb * 0.56, y) + P[1].rgb * 0.06 * fbm(q * 2.0 + vec2<f32>(t * 0.05, 0.0));
    for (var l = 0; l < 2; l = l + 1) {
        let fl = f32(l);
        let sc = 6.4 - 1.9 * fl;
        let way = select(-1.0, 1.0, l == 1);
        let gx = q.x * sc + way * t * (0.16 + 0.08 * fl) + fl * 7.0;
        let id = floor(gx);
        let h = hash(vec2<f32>(id, fl + 40.0));
        let p = vec2<f32>((fract(gx) - 0.5) / sc, q.y - 0.36 + 0.05 * fl - 0.05 * h + 0.004 * sin(t * 4.0 + h * 9.0));
        var d = length(p * vec2<f32>(1.0, 0.80)) - 0.034 - 0.008 * fl;
        d = min(d, max(length(vec2<f32>(p.x, max(0.09 - p.y, 0.0) * 1.0)) - 0.062 - 0.012 * fl, 0.040 - p.y));
        let side = smoothstep(0.12, 0.55, abs(q.x / aspect - 0.5) * 2.0);
        col = mix(col, mix(P[1].rgb, P[2].rgb, 0.45 + 0.2 * fl) * 0.80, smoothstep(0.012, -0.012, d) * (0.34 + 0.26 * fl) * side * step(0.2, h));
    }
    // A loom's golden threads at the edges, plucked by each note.
    for (var i = 0; i < 22; i = i + 1) {
        let fi = f32(i);
        let s = select(-1.0, 1.0, i % 2 == 1);
        let hgt = fi / 22.0;
        let e = (q.x - aspect * 0.5) * s;
        let line_y = 0.05 + 0.62 * hgt + (e - aspect * 0.5) * (0.55 - 1.05 * hgt);
        let hum = keyglow(0.5 + 0.45 * s * hgt, 8.0, 2.2) * 0.005 * sin(t * 40.0 + fi) * sin(e * 20.0);
        col = col + mix(vec3<f32>(0.95, 0.62, 0.20), P[3].rgb, 0.3) * exp(-abs(q.y - line_y - hum) * 760.0) * smoothstep(aspect * 0.26, aspect * 0.48, e) * 0.55;
    }
    let x = q.x;
    for (var i = 0; i < 3; i = i + 1) {
        let fi = f32(i);
        let a = x * (2.1 + 0.7 * fi) - t * (0.42 + 0.10 * fi) + fi * 2.1;
        let mid = 0.30 + 0.12 * fi + 0.13 * sin(a) + 0.05 * sin(a * 2.3 + 1.0) + 0.006 * K * sin(x * 50.0 - t * 30.0);
        let slope = 0.13 * cos(a) * (2.1 + 0.7 * fi) + 0.115 * cos(a * 2.3 + 1.0) * (2.1 + 0.7 * fi);
        let turn = 0.25 + 0.75 * abs(sin(x * 1.9 - t * 0.33 + fi * 1.4));
        col = cord(col, q, mid, (0.020 - 0.004 * fi) * turn * sqrt(1.0 + slope * slope), x * (1.0 + 0.4 * abs(slope)) - t * 0.05, keyglow(q.x / aspect, 10.0, 1.6));
    }
    let dim = smoothstep(0.60, 0.95, q.y);
    return mix(col, P[2].rgb * 0.7, dim * 0.8);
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

// The crater on the mountain, green in its ring of rock, high over the cloud.
fn crater(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.30;
    var col = cumulus(mix(P[2].rgb * 1.05, P[1].rgb * 0.80, clamp(q.y / hz, 0.0, 1.0)), q, aspect, t, hz + 0.02);
    if (q.y > hz - 0.06) {
        let c = vec2<f32>((q.x - aspect * 0.5) / (aspect * 0.56), (q.y - 0.56) / 0.27);
        let r = length(c);
        let a = atan2(c.y, c.x);
        let rough = 0.05 * (fbm(vec2<f32>(a * 5.0, 3.0)) - 0.5) + 0.03 * vnoise(vec2<f32>(a * 30.0, 1.0));
        let e = r + rough;
        let ridge = 0.05 * fbm(vec2<f32>(a * 9.0, r * 6.0));
        // Grass inside, streams running to the middle, shadows of cloud crossing it.
        let g = vec2<f32>(c.x * 5.0, c.y * 9.0);
        let turf = fbm(g * 1.6);
        let shade = smoothstep(0.40, 0.60, fbm(c * 1.6 + vec2<f32>(t * 0.05, 0.0)));
        var grass = mix(vec3<f32>(0.10, 0.27, 0.09), vec3<f32>(0.44, 0.62, 0.20), turf * 0.9) * (0.55 + 0.45 * shade);
        let bend = c.x + 0.055 * sin(c.y * 6.0 + 0.6) + 0.014 * sin(c.y * 17.0);
        grass = mix(grass, P[1].rgb * 0.75 + P[3].rgb * (0.12 + 0.9 * keyglow(q.x / aspect, 7.0, 1.8)), smoothstep(0.018, 0.008, abs(bend) - 0.006 * c.y));
        let pool = length((c - vec2<f32>(0.0, 0.05)) * vec2<f32>(1.0, 1.8)) - 0.16 - 0.03 * vnoise(vec2<f32>(a * 4.0, 2.0));
        grass = mix(grass, mix(P[1].rgb, P[3].rgb, 0.3) * 0.72, smoothstep(0.02, 0.0, pool));
        var rippled = 0.0;
        for (var i = 0; i < 8; i = i + 1) {
            let h = G.hits[i];
            rippled = rippled + exp(-pow((r - h.y * 0.75) * 22.0, 2.0)) * exp(-h.y * 1.6) * h.z;
        }
        grass = grass + mix(P[3].rgb, P[0].rgb, 0.3) * rippled * 0.22;
        let rock = mix(vec3<f32>(0.18, 0.14, 0.12), P[0].rgb * 0.62, vnoise(vec2<f32>(a * 40.0, r * 12.0)) * smoothstep(1.10, 0.95, e));
        let wall = mix(grass, rock, smoothstep(0.90, 0.95, e));
        // Outside the ring, the slope falls into cloud.
        let p = vec2<f32>(q.x * 2.0 + t * 0.03, q.y * 5.0);
        let f = heap(p, t);
        let sea = mix(P[1].rgb * 0.50, P[3].rgb * 0.80, f.y);
        let out = mix(vec3<f32>(0.12, 0.25, 0.12) * (0.6 + turf), sea, smoothstep(1.10, 1.22, e + 0.35 * (f.x - 0.5)));
        let ground = mix(wall, out, smoothstep(1.03 + ridge, 1.05 + ridge, e));
        col = mix(col, ground, smoothstep(hz - 0.03, hz + 0.02, q.y + 0.05 * (f.x - 0.5)));
    }
    return col;
}

fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    if (scene == 10u) { return falling(q, aspect, t); }
    if (scene == 11u) { return above(q, aspect, t); }
    if (scene == 12u) { return day(q, aspect, t); }
    if (scene == 13u) { return musubi(q, aspect, t); }
    if (scene == 14u) { return starfall(q, aspect, t); }
    return crater(q, aspect, t);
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
