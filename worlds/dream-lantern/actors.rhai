// The moving things in Dream Lantern: the braided cord drawn across the sky, lanterns, a
// shooting star for every note of the melody, and two lights that look for each other.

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
    }
}

fn back() {
    let a = k * wipe;
    // Lanterns let go into the dusk; over the city they are far away.
    let many = switch place { "dusk" => 16, "comet" => 10, "starfall" => 6, "city" => 7, _ => 0 };
    for i in 0..many {
        let f = i + 0.0;
        let near = hash(f + 2.3);
        let up = fract(hash(f + 6) + time * (0.012 + 0.022 * near));
        let side = if i % 2 == 0 { 0.02 + 0.30 * hash(f + 9) } else { 0.98 - 0.30 * hash(f + 9) };
        let x = w * side + sin(time * 0.5 + f * 2) * 18;
        let y = h * (1.05 - 1.15 * up);
        let size = h * (0.05 + 0.15 * near * near);
        let flick = 0.85 + 0.15 * sin(time * 7 + f * 5) + 0.5 * ping;
        spark(x, y, size * 0.95, 1, 0, fade(c0, 0.32 * flick * a), fade(c0, 0));
        sprite("lantern", 0, x, y, size, 0.08 * sin(time * 0.8 + f), fade(glow(mix(c3, c0, 0.35 + 0.3 * hash(f + 3)), 1.15 * flick), (0.55 + 0.4 * near) * a));
    }

    // The cord: three strands that cross and cross again, tied in her bow in the middle.
    if place != "braid" {
        let n = 108;
        let tug = this.tug * 7;
        let span = w * 1.06;
        let drawn = clamp(since_place / 2.2, 0, 1);
        let ys = h * (if place == "city" { 0.17 } else { 0.24 });
        for s in 0..3 {
            let col = if s == 0 { hex("#ff4030") } else if s == 1 { hex("#ffb050") } else { hex("#40a0ff") };
            let core = fade(glow(col, 1.25), 0.62 * a);
            let soft = fade(col, 0.16 * a);
            let none = fade(col, 0);
            let pts = [];
            for i in 0..(n * drawn).to_int() + 1 {
                let u = i / 108.0;
                let wave = sin(u * 5.2 - time * 0.6) * h * 0.055 + sin(u * 11 + time * 0.9) * h * 0.014;
                let sag = (u - 0.5) * (u - 0.5) * h * 0.55;
                pts.push([u * span - w * 0.03, ys + wave + sag + sin(u * 84 + s * 2.0944) * (7 + tug * sin(time * 30 + u * 40) * 0.6) + tug * sin(u * PI * 7) * sin(time * 26)]);
            }
            if pts.len() > 1 {
                curve(pts, 15, soft, none);
                curve(pts, 4.5, core, none);
            }
        }
    } else {
        sprite("knot", 0, w * 0.5, h * 0.42, h * (0.30 + 0.05 * ping), 0.08 * sin(time), fade(glow(c0, 1.3), 0.55 * a));
        for i in 0..6 {
            let u = fract(time * 0.13 + i / 6.0);
            let ang = i * 1.05 + time * 0.12;
            sprite("knot", 0, w * 0.5 + cos(ang) * w * 0.55 * u, h * 0.42 + sin(ang) * h * 0.75 * u, h * (0.05 + 0.32 * u), ang, fade(if i % 2 == 0 { c0 } else { c1 }, 0.6 * u * a));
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
