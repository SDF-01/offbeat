// The moving things in Reset: one runner in a green jersey, in step with the beat, through the
// rain, the summer, the autumn and the snow; a dog asleep; and the flowers of each season.

fn start() {
    this.gusts = [];
}

fn note() {
    if right {
        if this.gusts.len() < 40 { this.gusts.push(#{ x: x, tall: h * (0.16 + 0.34 * strength), age: 0.0, curl: 0.5 + rand() }); }
        let n = 1 + 1.5 * k * strength; let up = 0.8 + 0.5 * strength;
        switch place {
            "rain" => emit("hydrangea", x, h - 10, n, up, if rand() < 0.5 { c0 } else { mix(c0, hex("#5a8cff"), 0.6) }),
            "summer" => emit("nanohana", x, h - 10, n, up, if rand() < 0.3 { c3 } else { c0 }),
            "autumn" => emit("cosmos", x, h - 10, n, up, if rand() < 0.4 { c3 } else { hex("#ff7ab0") }),
            "winter" => emit("flake", x, h - 8, 7 * k, up, c3),
            _ => emit("cosmos", x, h - 10, n, up, if rand() < 0.5 { c0 } else { c3 }),
        }
    } else {
        // A footfall: water thrown up, dust, or snow.
        emit(switch place { "rain" => "splash", "winter" => "flake", _ => "stride" }, x, h - 5, 8 * k, 0.6 + 0.6 * strength, mix(c3, c0, 0.3));
    }
}

fn drop() {
    let many = 6 * k;
    for i in 0..16 {
        let x = w * (i + 0.5) / 16;
        emit(if place == "summer" { "nanohana" } else { "cosmos" }, x, h * (0.3 + 0.65 * rand()), many, 1.6, switch i % 3 { 0 => c3, 1 => c0, _ => hex("#ff7ab0") });
        emit("stride", x, h - 8, 14 * k, 1.4, switch i % 3 { 0 => c0, 1 => c1, _ => c3 });
    }
}

// Him, with the light of the place along one edge. phase counts strides.
fn run(x, y, size, phase, dark, rim, green, a) {
    sprite("runner", phase, x, y, size, 0, fade(mix(rim, dark, 0.35), 0.80 * a));
    sprite("jersey", phase, x, y, size, 0, fade(green, 0.95 * a));
}

fn back() {
    let a = k * wipe;
    let step = time * 1.45 * 16;
    let green = switch place { "winter" => hex("#1c7a5c"), "autumn" => hex("#0c6a58"), _ => hex("#28b070") };
    let dark = switch place { "summer" => hex("#20344a"), "winter" => hex("#0c1230"), "autumn" => hex("#30121c"), "sky" => hex("#141238"), _ => hex("#16242a") };

    // Flowers of the season standing at both sides, nodding.
    let kind = switch place { "rain" => "hydrangea", "summer" => "nanohana", "autumn" => "cosmos", "sky" => "cosmos", _ => "" };
    if kind != "" {
        for i in 0..16 {
            let f = i + 0.0;
            let near = hash(f + 1.7);
            let side = if i % 2 == 0 { 0.005 + 0.23 * hash(f + 4) } else { 0.995 - 0.23 * hash(f + 4) };
            let size = h * (0.06 + 0.07 * near);
            let tall = h * (0.07 + 0.20 * near);
            let sway = sin(time * 1.7 + f * 1.3) * 9 * (0.5 + power) + 6 * ping;
            let x = w * side; let y = h - tall;
            let stalk = hex("#2c5a34");
            curve([[x, h + 4.0], [x + sway * 0.2, h - tall * 0.5], [x + sway, y]], 4, fade(stalk, 0.85 * a), fade(stalk, 0));
            let col = switch place {
                "rain" => if i % 3 == 0 { hex("#6a8cf0") } else if i % 3 == 1 { c0 } else { hex("#d890d0") },
                "summer" => c0,
                _ => if i % 3 == 0 { c3 } else if i % 3 == 1 { hex("#ff7ab0") } else { hex("#d84a90") },
            };
            if place == "rain" {
                // A head is many small florets.
                for j in 0..7 {
                    let g = j * 2.4;
                    let r = size * 0.30 * (if j == 0 { 0.0 } else { 1.0 });
                    sprite(kind, 0, x + sway + cos(g) * r, y + sin(g) * r * 0.8, size * 0.52, g, fade(mix(col, white, 0.08 * (j % 3)), 0.38 * a));
                }
            } else {
                sprite(kind, 0, x + sway, y, size, 0.25 * sin(time + f) + f, fade(col, (0.42 + 0.25 * near) * a));
            }
        }
    }

    // Small on the road when the song is quiet; close, at both sides, when it opens up.
    if place == "sky" || place == "autumn" {
        for s in [0, 1] {
            let size = h * 0.62;
            let x = w * (if s == 0 { 0.155 } else { 0.845 }) + sin(time * 0.8 + s) * 9;
            let ph = step + s * 8;
            for g in 1..4 { sprite("runner", ph - g * 1.2, x - g * size * 0.10, h * 0.55, size, 0, fade(mix(c0, c3, 0.3), (0.13 - 0.03 * g) * a)); }
            run(x, h * 0.55, size, ph, dark, c3, green, a);
        }
    } else {
        let y = h * (switch place { "rain" => 0.60, "summer" => 0.66, _ => 0.62 });
        let size = h * (switch place { "rain" => 0.42, _ => 0.44 });
        let at = switch place { "rain" => 0.76, "summer" => 0.22, _ => 0.79 };
        let x = w * (at + 0.015 * sin(time * 0.5));
        run(x, y, size, step, dark, c3, green, a);
        if place == "winter" {
            // His breath.
            for j in 0..5 {
                let u = fract(time * 0.72 + j / 5.0);
                spark(x + size * (0.09 - 0.45 * u), y - size * (0.33 + 0.10 * u), size * (0.03 + 0.10 * u), 1, 0, fade(white, 0.20 * (1 - u) * a), fade(white, 0));
            }
        }
    }

    // The dog, asleep on the boards out of the rain, and awake to none of it.
    if place == "rain" || place == "summer" {
        let x = w * (if place == "rain" { 0.145 } else { 0.845 });
        let y = h * 0.60; let size = h * 0.34;
        let wood = hex("#7a5236");
        for j in 0..3 { block(x - size * 0.62, y + size * (0.275 + 0.050 * j), size * 1.24, size * 0.045, 2, fade(mix(wood, white, 0.10 - 0.05 * j), 0.92 * a), fade(mix(wood, hex("#000000"), 0.35), 0.92 * a)); }
        let coat = hex("#d8904e");
        sprite("dog", time * 3.2, x, y, size, 0, fade(coat, 0.92 * a));
        for j in 0..3 {
            let u = fract(time * 0.28 + j / 3.0);
            write("z", x + size * (0.42 + 0.12 * u), y - size * (0.05 + 0.35 * u), 15 + 13 * u, fade(white, 0.7 * (1 - u) * u * 3 * a));
        }
    }

    // What the wind is carrying.
    let blown = switch place { "summer" => "nanohana", "winter" => "", "rain" => "", _ => "cosmos" };
    for i in 0..10 + (26 * power).to_int() {
        let f = i + 0.0;
        let near = hash(f + 0.4);
        let u = fract(hash(f + 2) + time * (0.05 + 0.16 * near) * (0.6 + power));
        let x = w * (u * 1.16 - 0.08);
        let y = h * (hash(f + 5) * 0.95) + sin(u * 14 + f) * h * 0.06;
        if blown == "" {
            sprite("leaf", time * 9 + f * 3, x, y, h * (0.014 + 0.03 * near), 0.7 * sin(u * 17 + f), fade(mix(c0, c3, near), (0.2 + 0.3 * near) * a));
        } else {
            let sort = if i % 3 == 0 { "leaf" } else { blown };
            sprite(sort, if i % 3 == 0 { time * 9 + f * 3 } else { 0 }, x, y, h * (0.016 + 0.045 * near), time * (0.7 + near) + f, fade(if i % 4 == 0 { c3 } else if i % 2 == 0 { c0 } else { hex(if place == "summer" { "#ffe25a" } else { "#ff7ab0" }) }, (0.3 + 0.5 * near) * a));
        }
    }

    if since_drop < 1.5 {
        // The break of light he runs into.
        let u = since_drop / 1.5;
        for r in 0..3 { ring(w * 0.5, h * 0.52, h * (0.1 + 1.1 * u) * (1 - 0.2 * r), 7 * (1 - u) + 1, fade(glow(if r == 1 { c0 } else { c3 }, 1.5), (1 - u) * 0.8 * k)); }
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
