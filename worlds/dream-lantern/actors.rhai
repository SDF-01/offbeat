// The moving things in Dream Lantern: one red cord drawn across the sky, petals, a shooting
// star for every note of the melody, and two lights that look for each other.

fn start() {
    // Shooting stars: x, y, sideways speed, age.
    this.stars = [];
    this.tug = 0.0;
}

fn note() {
    this.tug = 1.0;
    if right {
        if this.stars.len() < 40 {
            this.stars.push(#{ x: x, vx: (x / w - 0.5) * 260 + (rand() - 0.5) * 120, tall: h * (0.45 + 0.45 * strength), age: 0.0, warm: rand() });
        }
        emit("dust", x, h - 6, 4 * k, 1, mix(c0, c3, rand()));
    } else {
        emit("rise", x, h - 6, 5 * k, 0.6 + 0.5 * strength, mix(c1, c3, 0.3));
        emit("dust", x, h - 6, 3 * k, 1, c1);
    }
}

fn drop() {
    for i in 0..16 {
        emit("burst", w * (i + 0.5) / 16, h - 6, 11 * k, 1.1, if i % 3 == 0 { c0 } else if i % 3 == 1 { c1 } else { c3 });
        emit("blossom", w * (i + 0.5) / 16, h - 6, 3 * k, 1.5, mix(hex("#ffb0c8"), c3, rand()));
    }
}

fn back() {
    let a = k * wipe;
    // Petals crossing on the wind.
    let many = switch place { "musubi" => 16, "day" => 22, "crater" => 12, _ => 7 };
    for i in 0..many {
        let f = i + 0.0;
        let near = hash(f + 2.3);
        let u = fract(hash(f + 6) + time * (0.035 + 0.05 * near));
        let x = w * (u * 1.16 - 0.08);
        let y = h * (hash(f + 9) * 0.8 + 0.16 * u) + sin(u * 15 + f) * h * 0.045;
        sprite("blossom", 0, x, y, h * (0.018 + 0.050 * near * near), sin(u * 17 + f) * 1.4 + f, fade(mix(hex("#ff9fbe"), white, 0.2 + 0.5 * hash(f + 1)), (0.35 + 0.5 * near) * a));
    }

    if place == "musubi" {
        // The bow she ties it in, at both sides.
        for s in [0.105, 0.895] {
            sprite("knot", 0, w * s, h * 0.40, h * (0.26 + 0.04 * ping), 0.09 * sin(time * 0.9 + s * 6), fade(c0, 0.85 * a));
        }
    } else {
        // One cord, red, drawn right across; it hums when a note is played.
        let tug = this.tug * 7;
        let drawn = clamp(since_place / 2.2, 0, 1);
        let ys = h * (switch place { "day" => 0.15, "crater" => 0.13, _ => 0.22 });
        let red = hex("#e8202c"); let none = fade(red, 0);
        let pts = [];
        for i in 0..(56 * drawn).to_int() + 1 {
            let u = i / 56.0;
            let wave = sin(u * 5.2 - time * 0.6) * h * 0.060 + sin(u * 11 + time * 0.9) * h * 0.016;
            // It curls once over itself near each side.
            let lp = sin(u * 12.566 - 1.2 + 0.2 * sin(time * 0.4));
            pts.push([u * w * 1.10 - w * 0.05 + cos(u * 12.566) * w * 0.045, ys + wave + lp * h * 0.055 + tug * sin(u * PI * 7) * sin(time * 26)]);
        }
        if pts.len() > 1 {
            curve(pts, 16, fade(red, 0.16 * a), none);
            curve(pts, 6.5, fade(mix(red, hex("#5a0010"), 0.35), 0.85 * a), none);
            curve(pts, 2.6, fade(glow(mix(red, white, 0.25), 1.25), 0.9 * a), none);
        }
    }

    // Two lights, his and hers. Apart in the quiet places; when the song breaks open they meet.
    let near = exp(-since_drop * 0.55);
    let reach = w * (0.40 - 0.38 * near) + sin(time * 0.7) * 14;
    let y = h * (0.44 + 0.03 * sin(time * 0.9));
    for s in [-1.0, 1.0] {
        let col = if s < 0 { c1 } else { c0 };
        for j in 0..9 {
            let lag = j * 0.05;
            let b = time - lag;
            spark(w * 0.5 + s * reach + s * j * 7, y + sin(b * 2.4 + s) * h * 0.03, 15 - j * 1.4, 1, 0, fade(glow(mix(col, white, 0.5), 2.0), (0.85 - 0.09 * j) * a), fade(col, 0));
        }
    }
    if since_drop < 1.8 {
        let u = since_drop / 1.8;
        for r in 0..3 { ring(w * 0.5, y, h * (0.1 + 0.9 * u) * (1 - 0.18 * r), 5 * (1 - u) + 1, fade(glow(if r == 1 { c1 } else { c0 }, 1.6), (1 - u) * 0.8 * k)); }
    }
}

fn floor() {
    this.tug *= exp(-dt * 4);
    // The melody's shooting stars climb from the keys and curve away.
    for s in this.stars {
        let life = 1.25;
        let u = s.age / life;
        let a = clamp((1 - u) / 0.5, 0, 1) * clamp(k, 0, 1);
        let col = if s.warm < 0.5 { c0 } else { c1 };
        let none = fade(col, 0);
        let pts = [];
        for i in 0..9 {
            let t = max(s.age - i * 0.028, 0.0);
            pts.push([s.x + s.vx * t, h - 4 - s.tall * (1 - exp(-t * 3.2))]);
        }
        curve(pts, 12, fade(col, 0.22 * a), none);
        curve(pts.extract(0, 6), 5, fade(col, 0.5 * a), none);
        curve(pts.extract(0, 4), 4, fade(glow(mix(col, white, 0.6), 2), a), none);
        spark(pts[0][0], pts[0][1], 17, 1, 0, fade(glow(white, 2.2), a), none);
        sprite("sparkle", 0, pts[0][0], pts[0][1], 44, time * 2, fade(c3, 0.8 * a));
    }
    for i in 0..this.stars.len() { this.stars[i].age += dt; }
    this.stars.retain(|s| s.age < 1.25);
}
