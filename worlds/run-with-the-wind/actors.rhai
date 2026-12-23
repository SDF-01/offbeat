// The moving things in Run with the Wind: ten runners in step with the beat, the relay sash
// flying across the sky, gusts from every key, and leaves.

fn start() {
    this.gusts = [];
    this.warm = 0.0;
}

fn note() {
    this.warm = 1.0;
    if right {
        if this.gusts.len() < 40 { this.gusts.push(#{ x: x, tall: h * (0.16 + 0.34 * strength), age: 0.0, curl: 0.5 + rand() }); }
        emit("leaf", x, h - 10, 1 + 1.5 * k * strength, 0.8 + 0.5 * strength, if rand() < 0.3 { c3 } else { c0 });
    } else {
        // A footfall.
        emit("stride", x, h - 5, 7 * k, 0.6 + 0.6 * strength, mix(c3, c0, 0.4));
        emit("dust", x, h - 5, 4 * k, 1, c1);
    }
}

fn drop() {
    for i in 0..16 {
        let x = w * (i + 0.5) / 16;
        emit("leaf", x, h * (0.3 + 0.65 * rand()), 7 * k, 1.6, if i % 3 == 0 { c3 } else { c0 });
        emit(if place == "finish" { "tape" } else { "stride" }, x, h - 8, 14 * k, 1.4, switch i % 3 { 0 => c0, 1 => c1, _ => c3 });
    }
}

fn back() {
    let a = k * wipe;
    // The sash: a long ribbon in the team's colours, blown the way they run.
    let n = 40;
    let come = clamp(since_place / 1.6, 0, 1);
    let y0 = h * (switch place { "finish" => 0.20, "night" => 0.30, _ => 0.23 });
    let reach = 1.25 * come;
    let top = []; let low = []; let mid = [];
    for i in 0..n + 1 {
        let u = i / 40.0;
        let x = w * (-0.12 + reach * u);
        let y = y0 + (sin(u * 6 - time * 2.1) * 0.050 + sin(u * 13 - time * 3.4) * 0.018 + (u - 0.5) * (u - 0.5) * 0.30) * h;
        let wide = 9 + 8 * sin(u * 9 - time * 2.6);
        top.push([x, y - wide]); low.push([x, y + wide]); mid.push([x, y]);
    }
    let green = hex("#1fae6a"); let silver = hex("#eaf6f0");
    curve(mid, 26, fade(green, 0.34 * a), fade(green, 0));
    curve(top, 3, fade(glow(silver, 1.3), 0.7 * a), fade(green, 0));
    curve(low, 3, fade(glow(silver, 1.3), 0.7 * a), fade(green, 0));

    // The ten. One stride takes two beats' worth of steps, so a foot lands on every beat.
    if place != "finish" && place != "wind" {
        let ground = h * (switch place { "dawn" => 0.835, "road" => 0.90, _ => 0.86 });
        let tone = switch place { "dawn" => hex("#0c0f26"), "road" => hex("#0a1a30"), _ => hex("#05071a") };
        for i in 0..10 {
            let f = i + 0.0;
            // Five to a side, so the notes never cover them.
            let side = if i < 5 { 0.025 + 0.048 * i } else { 0.755 + 0.048 * (i - 5) };
            let x = w * (side + 0.010 * sin(time * 0.35 + f * 1.7)) + 14;
            let size = h * (0.215 + 0.02 * hash(f + 3));
            let phase = (time * 1.45 + hash(f + 9) * 0.35) * 16;
            // Not glowing: a dark figure with a lit edge.
            sprite("runner", phase, x + 2.5, ground - size * 0.38 - 2, size, 0, fade(c3, 0.55 * a));
            sprite("runner", phase, x, ground - size * 0.38, size, 0, fade(mix(c0, c3, 0.3 + 0.5 * ping), 0.35 * a));
        }
    } else {
        // Close enough to touch: two great figures at the sides, made of light.
        for i in 0..3 {
            for s in [0, 1] {
                let near = 1 - i * 0.26;
                let x = w * (if s == 0 { 0.13 + 0.10 * i } else { 0.87 - 0.10 * i }) + sin(time * 0.8 + i + s) * 8;
                let size = h * 0.60 * near;
                let col = if s == 0 { c0 } else { c1 };
                for g in 0..4 {
                    let lag = 3 - g;
                    sprite("runner", (time * 1.45 + i * 0.3 + s * 0.5) * 16 - lag * 1.2, x - lag * size * 0.11, h * 0.60 + 6 * i, size, 0, fade(mix(col, c3, 0.2 + 0.2 * g), (if g == 3 { 0.62 } else { 0.05 + 0.03 * g }) * (1 - 0.24 * i) * a));
                }
            }
        }
    }

    // Leaves on the wind.
    for i in 0..14 + (26 * power).to_int() {
        let f = i + 0.0;
        let near = hash(f + 0.4);
        let u = fract(hash(f + 2) + time * (0.05 + 0.16 * near) * (0.6 + power));
        let y = h * (hash(f + 5) * 0.95) + sin(u * 14 + f) * h * 0.06;
        sprite("leaf", time * 9 + f * 3, w * (u * 1.16 - 0.08), y, h * (0.018 + 0.05 * near), 0.7 * sin(u * 17 + f), fade(if i % 4 == 0 { c3 } else { c0 }, (0.3 + 0.5 * near) * a));
    }

    if since_drop < 1.6 {
        // The goal tape breaking.
        let u = since_drop / 1.6;
        for s in [-1.0, 1.0] {
            let pts = [];
            for i in 0..16 {
                let v = i / 15.0;
                pts.push([w * 0.5 + s * (w * 0.62 * u + v * w * 0.5), h * 0.45 + sin(v * 9 - since_drop * 13) * h * 0.07 * u + v * v * h * 0.10 * u]);
            }
            curve(pts, 12, fade(glow(white, 1.6), (1 - u) * 0.9 * k), fade(c0, 0));
        }
    }
}

fn floor() {
    // Each note of the melody blows a curl of wind up from its key.
    for g in this.gusts {
        let u = g.age / 0.9;
        let a = (1 - u) * clamp(k, 0, 1);
        let head = 1 - exp(-g.age * 5);
        let pts = [];
        for i in 0..14 {
            let v = head * (0.35 * u + (1 - 0.35 * u) * i / 13.0);
            let roll = max(v - 0.62, 0.0) * 9 * g.curl;
            pts.push([g.x + v * v * 74 + sin(roll) * 26 * v, h - 3 - g.tall * v + (1 - cos(roll)) * 24]);
        }
        curve(pts, 9, fade(c1, 0.35 * a), fade(c1, 0));
        curve(pts, 2.6, fade(glow(mix(c0, white, 0.6), 1.8), a), fade(c0, 0));
    }
    for i in 0..this.gusts.len() { this.gusts[i].age += dt; }
    this.gusts.retain(|g| g.age < 0.9);
}
