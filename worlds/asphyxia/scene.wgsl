// Backdrops for Asphyxia: 10 the white room and its birdcage, 11 the spider lily field,
// 12 inside the kagune, 13 the one eye, 14 torn manga panels.
// Black, white and red. Every note played reaches these through G.hits.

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

// Light of the rings the notes send over a floor seen at a low angle.
fn rings(p: vec2<f32>, aspect: f32, depth: f32) -> f32 {
    var o = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        if (h.y > 2.5) { continue; }
        let r = length((p - vec2<f32>(h.x * aspect, 0.78)) * vec2<f32>(1.0, depth));
        o = o + exp(-pow((r - h.y * 0.55) * 15.0, 2.0)) * (1.0 - h.y / 2.5) * h.z;
    }
    return o;
}

fn slash(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, w: f32) -> f32 {
    // A stroke thick in the middle and gone at both ends.
    let ab = b - a;
    let u = clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0);
    return length(p - a - ab * u) - w * 4.0 * u * (1.0 - u);
}

fn room(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.50;
    let x = q.x - aspect * 0.5;
    let haze = fbm(vec2<f32>(q.x * 1.4 + t * 0.03, q.y * 2.0 - t * 0.05));
    var col = P[1].rgb * (0.10 + 0.20 * haze) + P[3].rgb * exp(-length(vec2<f32>(x, q.y - 0.24) * vec2<f32>(1.0, 1.4)) * 3.6) * (0.30 + 0.25 * ST.z);
    if (q.y > hz) {
        // Chessboard floor. A ring from a note turns each square it crosses red.
        let z = 0.11 / (q.y - hz + 0.012);
        let g = vec2<f32>(x * z * 3.2, z * 3.2 + t * 0.12);
        let sq = floor(g);
        let on = abs((sq.x + sq.y) - 2.0 * floor((sq.x + sq.y) * 0.5));
        let far = exp(-z * 0.35);
        let hit = clamp(rings(q, aspect, 2.8), 0.0, 1.0);
        col = mix(col, mix(P[2].rgb * 0.35, P[1].rgb * 0.40, on), far);
        col = col + P[0].rgb * hit * mix(0.25, 1.15, step(0.35, hash(sq))) * far;
        col = col + P[3].rgb * exp(-abs(x) * 5.0) * (1.0 - far) * 0.14;
    }
    // The birdcage hangs from a chain and swings when the piano strikes.
    let top = vec2<f32>(aspect * 0.5, -0.10);
    let p = rot(q - top, 0.06 * sin(t * 0.9) + 0.07 * ST.z * sin(t * 9.0));
    let c = p - vec2<f32>(0.0, 0.40);
    let wd = select(0.235, sqrt(max(0.055 - c.y * c.y * 0.92, 0.0)), c.y < 0.0);
    var bars = 0.0;
    for (var i = 0; i < 7; i = i + 1) {
        let s = sin((f32(i) - 3.0) * 0.45 + 0.12 * sin(t * 0.4));
        bars = max(bars, smoothstep(0.0034, 0.0014, abs(c.x - s * wd)));
    }
    bars = bars * step(-0.243, c.y) * step(c.y, 0.17);
    bars = max(bars, smoothstep(0.005, 0.003, abs(c.y - 0.17 - 0.02 * (1.0 - c.x * c.x * 18.0))) * step(abs(c.x), 0.235));
    bars = max(bars, smoothstep(0.004, 0.002, abs(c.y - 0.012 * (1.0 - c.x * c.x * 18.0))) * step(abs(c.x), 0.235));
    bars = max(bars, smoothstep(0.0045, 0.002, abs(c.x)) * step(c.y, -0.235) * (0.4 + 0.6 * step(0.5, fract(c.y * 34.0))));
    col = mix(col, P[2].rgb * 0.2 + P[3].rgb * 0.10, bars);
    col = col + P[3].rgb * bars * (0.30 + 0.6 * ST.z);
    // Something red is awake inside.
    let core = length(c + vec2<f32>(0.0, -0.03 + 0.012 * sin(t * 1.7)));
    return col + P[0].rgb * (exp(-core * 15.0) * 1.1 + exp(-core * 5.0) * 0.25) * (0.55 + 0.35 * G.pulse + 0.8 * ST.z);
}

fn field(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let hz = 0.52;
    let y = clamp(q.y / hz, 0.0, 1.0);
    var col = mix(P[2].rgb * 0.4, P[1].rgb * 0.40, y * y * y);
    col = col + P[3].rgb * stars(q, t) * (1.0 - y) * 0.6;
    let m = q - vec2<f32>(aspect * 0.5, 0.26);
    let md = length(m);
    let cloud = fbm(vec2<f32>(q.x * 1.6 - t * 0.05, q.y * 5.0));
    // Blood moon, veined like an eye.
    let vein = pow(1.0 - abs(2.0 * vnoise(m * 26.0 + vec2<f32>(fbm(m * 12.0) * 3.0)) - 1.0), 6.0);
    col = mix(col, P[0].rgb * (0.75 + 0.35 * fbm(m * 13.0)) + P[3].rgb * 0.10 - P[0].rgb * vein * 0.3, smoothstep(0.163, 0.160, md));
    col = col + P[0].rgb * (exp(-max(md - 0.16, 0.0) * 5.0) * 0.38 + ST.z * exp(-md * 2.8) * 0.5);
    col = mix(col, P[2].rgb * 0.7, smoothstep(0.48, 0.78, cloud) * 0.75);
    if (q.y > hz - 0.05) {
        // Rows of flowers to the horizon, the wind running through them.
        let glow = rings(q, aspect, 2.6);
        for (var i = 0; i < 6; i = i + 1) {
            let fi = f32(i);
            let base = hz + 0.012 + fi * fi * 0.0135;
            let sc = 34.0 / (1.0 + fi * 0.62);
            let sway = sin(t * 1.4 + q.x * 4.0 - fi) * 0.25;
            let gx = q.x * sc + fi * 5.3 + sway * clamp((base - q.y) * sc, -1.0, 1.0);
            let id = floor(gx);
            let r = hash(vec2<f32>(id, fi));
            let head = vec2<f32>(fract(gx) - 0.5, (q.y - base + r * 0.45 / sc) * sc);
            let hd = length(head * vec2<f32>(1.0, 1.35));
            let an = atan2(head.y, head.x);
            let ray = abs(sin(an * 5.0 + r * 6.0 + hd * 3.0));
            let bloom = max(smoothstep(0.55 * (0.45 + 0.55 * ray), 0.10, hd) * pow(ray, 1.5) * step(head.y, 0.16 + 0.1 * ray), smoothstep(0.05, 0.01, abs(head.x)) * step(0.0, head.y) * 0.5);
            let shade = 0.20 + 0.14 * fi;
            col = mix(col, P[2].rgb * 0.45, step(base + 0.25 / sc, q.y));
            col = mix(col, P[0].rgb * shade * (0.7 + 0.6 * r) + P[0].rgb * glow * 1.3, bloom);
        }
        col = col + P[0].rgb * glow * 0.10;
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

fn eye(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    let c = q - vec2<f32>(aspect * 0.5, 0.36);
    // It looks at whatever was played last.
    var look = vec2<f32>(0.0);
    var sum = 0.001;
    for (var i = 0; i < 8; i = i + 1) {
        let h = G.hits[i];
        let w = h.z * exp(-h.y * 5.0);
        look = look + vec2<f32>(h.x - 0.5, 0.35) * w;
        sum = sum + w;
    }
    look = look / max(sum, 0.15) * vec2<f32>(0.42, 0.14);
    let open = smoothstep(0.0, 0.5, ST.x) * (1.0 - 0.95 * exp(-pow((fract(t * 0.17) - 0.5) * 60.0, 2.0)));
    let wide = 0.80;
    let u = clamp(abs(c.x) / wide, 0.0, 1.0);
    let lid = (0.31 + 0.06 * G.world.y) * pow(max(1.0 - u * u, 0.0), 0.9) * open;
    let up = c.y + 0.05 * c.x;
    let inside = max(-up - lid, up - lid * 0.72);
    // Skin: black, with the veins crawling out from the corner.
    let a = atan2(c.y, c.x);
    let r = length(c);
    let warp = fbm(q * 4.0) * 1.6;
    let vein = pow(1.0 - abs(2.0 * vnoise(vec2<f32>(a * 7.0 + warp, log(r + 0.05) * 4.0 + warp)) - 1.0), 12.0);
    let grown = smoothstep(1.3, 0.2, r - 0.55 * min(ST.x * 0.3, 1.0) - 0.2 * ST.z);
    var col = P[2].rgb * 0.5 + P[1].rgb * 0.10 * fbm(q * 3.0) + P[0].rgb * vein * grown * (0.55 + 0.9 * max(ST.z, G.world.y));
    if (inside < 0.0) {
        let g = c - look;
        let ir = length(g);
        let ia = atan2(g.y, g.x);
        var white = P[2].rgb * 0.25;
        white = white + P[0].rgb * pow(1.0 - abs(2.0 * vnoise(vec2<f32>(ia * 9.0 + fbm(g * 9.0) * 3.0, ir * 5.0)) - 1.0), 9.0) * smoothstep(0.15, 0.6, ir) * 0.65;
        let rad = 0.205;
        let fibre = vnoise(vec2<f32>(ia * 26.0, ir * 9.0 - t * 0.4)) * 0.6 + vnoise(vec2<f32>(ia * 61.0, ir * 20.0)) * 0.4;
        let shell = smoothstep(rad, 0.05, ir);
        let iris = P[0].rgb * (0.35 + 1.3 * fibre * fibre) * (0.45 + 0.9 * shell) + P[3].rgb * pow(fibre, 5.0) * shell * 0.7;
        let hole = 0.052 - 0.020 * ST.z - 0.012 * G.pulse;
        col = mix(white, iris, smoothstep(rad + 0.004, rad - 0.004, ir));
        col = col + P[0].rgb * exp(-abs(ir - rad) * 26.0) * (0.55 + 0.8 * ST.z);
        col = mix(col, vec3<f32>(0.0), smoothstep(hole + 0.004, hole - 0.004, ir));
        col = col + P[3].rgb * smoothstep(0.030, 0.022, length(g - vec2<f32>(-0.07, -0.075))) * 0.8;
        col = col * smoothstep(0.0, -0.10, inside);
    }
    return col + P[0].rgb * exp(-abs(inside) * 85.0) * (0.45 + 0.7 * ST.z) * open;
}

fn panels(q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    // Manga torn into slanted panels that change places every beat or so.
    let turn = floor(t * 1.7);
    let p = q + vec2<f32>(0.0, 0.0);
    let col_x = p.x * 1.75 + (p.y - 0.5) * 0.55;
    let cx = floor(col_x);
    let row_y = p.y * (1.6 + floor(hash(vec2<f32>(cx, 3.0)) * 2.0)) + (fract(col_x) - 0.5) * (hash(vec2<f32>(cx, 8.0)) - 0.5) * 0.5;
    let id = vec2<f32>(cx, floor(row_y));
    let kind = floor(hash(id + vec2<f32>(turn * 1.3, 5.0)) * 6.0);
    let local = vec2<f32>(fract(col_x) - 0.5, fract(row_y) - 0.5);
    let c = q - vec2<f32>(aspect * 0.5, 0.42);
    var ink = 0.0;
    var red = 0.0;
    if (kind < 1.0) {
        // Speed lines.
        let a = atan2(local.y, local.x * 1.3);
        ink = step(0.52 + 0.3 * smoothstep(0.5, 0.1, length(local)), hash(vec2<f32>(floor(a * 34.0), turn)));
    } else if (kind < 2.0) {
        // Halftone.
        let g = rot(q, 0.6) * 58.0;
        ink = smoothstep(0.02, -0.06, length(fract(g) - 0.5) - 0.62 * (0.5 - local.y) * (0.8 + 0.5 * G.pulse));
    } else if (kind < 3.0) {
        red = 0.85 - 0.5 * smoothstep(0.0, 0.5, abs(local.x));
        ink = pow(1.0 - abs(2.0 * vnoise(q * 9.0 + vec2<f32>(turn)) - 1.0), 14.0);
    } else if (kind < 4.0) {
        let g = floor(rot(q, 0.35) * 15.0);
        ink = abs((g.x + g.y) - 2.0 * floor((g.x + g.y) * 0.5)) * 0.8;
    } else if (kind < 5.0) {
        // An eye in the dark.
        let e = local * vec2<f32>(1.0, 1.0);
        let d = length(e);
        red = smoothstep(0.22, 0.20, d) * (0.5 + 0.5 * vnoise(vec2<f32>(atan2(e.y, e.x) * 14.0, d * 9.0))) * smoothstep(0.05, 0.07, d) + 0.30 * exp(-abs(d - 0.21) * 20.0);
    } else {
        // Claw marks.
        for (var i = 0; i < 4; i = i + 1) {
            let o = (f32(i) - 1.5) * 0.17;
            ink = max(ink, smoothstep(0.004, -0.004, slash(local, vec2<f32>(o + 0.20, -0.45), vec2<f32>(o - 0.20, 0.45), 0.028)));
        }
        red = 0.10;
    }
    var col = P[2].rgb * 0.5 + P[3].rgb * ink * 0.34 + P[0].rgb * red * 0.75;
    // Gutters, and a flash as the panels change.
    let gut = min((0.5 - abs(local.x)) * 0.57, (0.5 - abs(local.y)) * 0.45);
    col = mix(vec3<f32>(0.0), col, smoothstep(0.006, 0.010, gut));
    col = col + P[3].rgb * exp(-abs(gut - 0.009) * 420.0) * 0.35;
    col = col + P[0].rgb * rings(q, aspect, 1.2) * 0.35;
    // Calmer behind the notes.
    return col * (0.42 + 0.72 * smoothstep(0.12, 0.62, abs(c.x)) + 0.35 * max(G.world.y, exp(-fract(t * 1.7) * 7.0)));
}

fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> {
    if (scene == 10u) { return room(q, aspect, t); }
    if (scene == 11u) { return field(q, aspect, t); }
    if (scene == 12u) { return kagune(q, aspect, t); }
    if (scene == 13u) { return eye(q, aspect, t); }
    return panels(q, aspect, t);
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
