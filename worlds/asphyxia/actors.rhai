// The moving things in Asphyxia: petals and roses pressed at the lens like the music video's,
// and kagune that lash up out of the left hand's keys when the song turns to the anime's side.

fn start() {
    // Lashes: x, height, age, lean.
    this.lash = [];
    this.cuts = [];
}

fn note() {
    let wild = place == "kagune" || place == "split" || place == "city";
    if right {
        emit("petal", x, h - 8, 1 + 2 * k * strength, 0.8 + 0.5 * strength, if rand() < 0.35 { c3 } else { c0 });
        emit("glass", x, h - 6, 2 * k, 0.5, c3);
    } else if wild {
        if this.lash.len() < 14 {
            this.lash.push(#{ x: x, tall: h * (0.20 + 0.30 * strength), age: 0.0, lean: (if x < w * 0.5 { -1 } else { 1 }) * (0.5 + 0.7 * rand()), seed: rand() * 6 });
        }
        emit("blood", x, h - 6, 7 * k, 0.6 + 0.7 * strength, c0);
    } else {
        emit("petal", x, h - 8, 2 * k, 0.7 + 0.6 * strength, mix(c0, c1, rand()));
        emit("glow", x, h - 6, 5 * k, 0.6 + 0.6 * strength, c0);
    }
}

fn drop() {
    for i in 0..14 {
        emit("glass", w * (i + 0.5) / 14, h - 6, 9 * k, 1.5, if i % 2 == 0 { c0 } else { c3 });
        emit("petal", w * (i + 0.5) / 14, h - 6, 5 * k, 1.9, if i % 3 == 0 { c3 } else { c0 });
    }
    this.cuts = [];
    if place != "petals" && place != "city" {
        for i in 0..5 { emit("splat", w * (0.08 + 0.84 * rand()), h * (0.12 + 0.6 * rand()), 1, 1, c0); }
        for i in 0..4 { this.cuts.push([0.30 + 0.16 * i + 0.05 * rand(), 0.05 * i, 0.22 + 0.1 * rand()]); }
    }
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
    if place == "petals" || place == "piano" {
        // Roses so close to the lens that they run off the edges.
        let full = place == "petals";
        for i in 0..if full { 10 } else { 4 } {
            let f = i + 0.0;
            let left = i % 2 == 0;
            let near = hash(f + 2.2);
            let come = clamp((since_place - 0.12 * f) / 1.2, 0, 1);
            let ease = 1 - (1 - come) * (1 - come);
            let out = if left { -0.03 + 0.15 * hash(f + 5) } else { 1.03 - 0.15 * hash(f + 5) };
            let x = w * (out + (if left { -0.18 } else { 0.18 }) * (1 - ease)) + sin(time * 0.6 + f) * 9;
            let y = h * (0.06 + 0.92 * hash(f + 8)) + cos(time * 0.5 + f * 2) * 8;
            let size = h * (0.20 + 0.24 * near) * (1 + 0.06 * ping);
            let col = switch i % 4 { 0 => c0, 1 => c1, 2 => mix(c0, white, 0.45), _ => c3 };
            sprite("petal", 0, x + size * 0.3, y + size * 0.25, size * 0.8, f + time * 0.1, fade(col, 0.35 * a));
            sprite("rose", 0, x, y, size, time * (0.05 + 0.05 * near) * (if left { 1 } else { -1 }) + f, fade(col, (0.55 + 0.30 * near) * a));
        }
    }
    // Petals always coming down, faster when the song is stronger.
    let many = switch place { "sky" => 8, "circle" => 6, "city" => 10, _ => 18 };
    for i in 0..many + (22 * power).to_int() {
        let f = i + 0.0;
        let near = hash(f + 0.6);
        let down = fract(time * (0.05 + 0.07 * near + 0.10 * power) + hash(f + 3));
        let across = fract(hash(f + 7) + time * 0.03 * (1 + near) + 0.03 * sin(time + f));
        let col = switch i % 5 { 0 => c3, 1 => mix(c0, c1, 0.5), _ => c0 };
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
