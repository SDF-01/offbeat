// The moving things in Asphyxia: kagune that lash up out of the left hand's keys, petals from
// the right hand's, spider lilies that open as the song goes on, and claws when it breaks.

fn start() {
    // Lashes: x, height, age, lean.
    this.lash = [];
    this.cuts = [];
}

fn note() {
    if right {
        emit("petal", x, h - 8, 1 + 2 * k * strength, 0.8 + 0.5 * strength, if rand() < 0.35 || place == "cage" { c3 } else { c0 });
        emit("glass", x, h - 6, 2 * k, 0.5, c3);
    } else {
        if this.lash.len() < 14 {
            this.lash.push(#{ x: x, tall: h * (0.20 + 0.30 * strength), age: 0.0, lean: (if x < w * 0.5 { -1 } else { 1 }) * (0.5 + 0.7 * rand()), seed: rand() * 6 });
        }
        emit("blood", x, h - 6, 7 * k, 0.6 + 0.7 * strength, c0);
    }
}

fn drop() {
    for i in 0..14 {
        emit("glass", w * (i + 0.5) / 14, h - 6, 9 * k, 1.5, if i % 2 == 0 { c0 } else { c3 });
        emit("petal", w * (i + 0.5) / 14, h - 6, 4 * k, 1.9, c0);
    }
    for i in 0..5 { emit("splat", w * (0.08 + 0.84 * rand()), h * (0.12 + 0.6 * rand()), 1, 1, c0); }
    this.cuts = [];
    for i in 0..4 { this.cuts.push([0.30 + 0.16 * i + 0.05 * rand(), 0.05 * i, 0.22 + 0.1 * rand()]); }
}

// A tapering tentacle: a run of short curves, each thinner than the last, ringed like armour.
fn tentacle(x, y, tall, lean, bend, wide, a, red, pale) {
    let none = fade(red, 0);
    let pts = [];
    for i in 0..22 {
        let u = i / 21.0;
        pts.push([x + tall * (lean * u * u * 0.6 + sin(u * 5.0 + bend) * 0.10 * u), y - tall * u * (1.0 - 0.22 * u * abs(lean))]);
    }
    curve(pts, wide * 1.6, fade(red, 0.10 * a), none);
    for i in 0..7 {
        let u = i / 7.0;
        let part = pts.extract(i * 3, 4);
        let t = wide * (1.0 - u) + 2;
        curve(part, t, fade(mix(red, hex("#30000c"), 0.35), 0.75 * a), none);
        curve(part, t * 0.35, fade(glow(mix(red, pale, 0.15 + 0.6 * u), 1.6), a), none);
    }
    for i in 1..20 {
        let p = pts[i]; let q = pts[i + 1];
        let half = (wide * (1.0 - i / 21.0) + 2) * 0.42;
        let d = max(sqrt((q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1])), 0.01);
        let nx = -(q[1] - p[1]) / d * half; let ny = (q[0] - p[0]) / d * half;
        line(p[0] - nx, p[1] - ny, p[0] + nx, p[1] + ny, 2.4, fade(glow(pale, 1.2), 0.6 * a), none);
    }
    spark(pts[21][0], pts[21][1], 8, 1, 0, fade(glow(pale, 2), a), none);
}

fn back() {
    let a = k * wipe;
    if place == "lilies" || place == "cage" {
        // Lilies open down both sides; in the white room only a few, and pale.
        let many = if place == "lilies" { 14 } else { 6 };
        for i in 0..many {
            let f = i + 0.0;
            let near = hash(f + 1.7);
            let side = if i % 2 == 0 { 0.01 + 0.27 * hash(f + 4) } else { 0.99 - 0.27 * hash(f + 4) };
            let open = clamp((since_place - 0.25 * f) / 2.2, 0, 1);
            let size = h * (0.22 + 0.26 * near);
            let col = if place == "cage" { mix(c3, c0, 0.3 * ping) } else { mix(c0, c3, 0.10 + 0.3 * ping) };
            sprite("lily", open * 15, w * side + sin(time * 1.3 + f) * 5, h - size * 0.40 + 14 * (1 - near), size, 0.07 * sin(time * 1.1 + f * 1.9), fade(col, (0.45 + 0.45 * near) * a));
        }
    }
    // Petals always coming down, faster when the song is stronger.
    for i in 0..18 + (22 * power).to_int() {
        let f = i + 0.0;
        let near = hash(f + 0.6);
        let down = fract(time * (0.05 + 0.07 * near + 0.10 * power) + hash(f + 3));
        let across = fract(hash(f + 7) + time * 0.03 * (1 + near) + 0.03 * sin(time + f));
        let col = if i % 4 == 0 { c3 } else { c0 };
        sprite("petal", 0, w * (across * 1.1 - 0.05), h * (down * 1.1 - 0.05), h * (0.022 + 0.05 * near), time * (0.8 + near) + f, fade(col, (0.25 + 0.5 * near) * a));
    }
    // The claws.
    if since_drop < 1.1 {
        let i = 0;
        for c in this.cuts {
            let t = (since_drop - c[1]) / 0.10;
            if t > 0 {
                let u = clamp(t, 0, 1);
                let left = clamp(1 - (since_drop - 0.25) / 0.8, 0, 1);
                let x0 = w * (c[0] + 0.16); let y0 = -20.0;
                let x1 = x0 - w * 0.30 * u; let y1 = y0 + h * 1.05 * u;
                line(x0, y0, x1, y1, 46 * left, fade(c0, 0.75 * left * k), fade(c0, 0));
                line(x0, y0, x1, y1, 9 * left + 1, fade(glow(white, 2.6), left), fade(c0, 0));
            }
            i += 1;
        }
    }
}

fn floor() {
    let life = 0.95;
    for s in this.lash {
        let u = s.age / life;
        let up = 1 - clamp(s.age / 0.13, 0, 1);
        let tall = s.tall * (1 - up * up * up) * (1 - 0.35 * clamp((u - 0.55) / 0.45, 0, 1));
        let a = clamp((1 - u) / 0.35, 0, 1) * clamp(k, 0, 1);
        tentacle(s.x, h - 2.0, tall, s.lean, s.seed + time * 7, 17.0, a * 0.85, c0, c3);
    }
    for i in 0..this.lash.len() { this.lash[i].age += dt; }
    this.lash.retain(|s| s.age < 0.95);
}
