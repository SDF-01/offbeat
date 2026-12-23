// The moving things in Canaria's Song: golden canaries that gather as the song grows, feathers,
// and a staff between the hands on which the melody writes itself.

fn start() {
    // What the melody has written: x, step on the staff, age.
    this.notes = [];
    this.hum = 0.0;
}

fn note() {
    this.hum = 1.0;
    if right {
        if this.notes.len() < 40 { this.notes.push(#{ x: x, step: (pitch - 60) % 12 / 11.0, age: 0.0, tall: strength }); }
        emit("gold", x, h - 8, 5 * k, 0.8 + 0.4 * strength, if place == "code" { c0 } else { hex("#ffd35a") });
        if rand() < 0.55 { emit("feather", x, h - 12, 1, 0.8 + 0.4 * strength, mix(hex("#ffdc70"), white, rand())); }
    } else {
        switch place {
            "redsky" => emit("ember", x, h - 6, 7 * k, 0.7 + 0.6 * strength, c0),
            "code" => emit("bits", x, h - 6, 5 * k, 0.6 + 0.5 * strength, c0),
            _ => emit("gold", x, h - 6, 5 * k, 0.6 + 0.5 * strength, c1),
        }
        emit("quaver", x, h - 12, 1, 0.8, mix(c0, white, 0.4));
    }
}

fn drop() {
    for i in 0..16 {
        let x = w * (i + 0.5) / 16;
        emit("feather", x, h - 10, 4 * k, 2.2, mix(hex("#ffd35a"), white, rand()));
        emit(switch place { "redsky" => "ember", "code" => "bits", _ => "gold" }, x, h - 8, 12 * k, 1.6, if i % 2 == 0 { c0 } else { c3 });
    }
}

fn bird(x, y, bx, by, size, flap, col, a) {
    // Facing the way it flies; the picture faces right, so a bird going left is turned over by angle.
    let turn = atan2(y - by, x - bx);
    spark(x, y, size * 0.55, 1, 0, fade(col, 0.22 * a), fade(col, 0));
    sprite("canary", flap, x, y, size, turn, fade(glow(col, 1.15), a));
}

fn back() {
    let a = k * wipe;
    let gold = hex("#ffd24a"); let pale = hex("#fff4c8");

    // The flock: always flying round to the right, wider and faster as the song grows.
    let many = switch place { "bay" => 5, "voice" => 12, "code" => 8, "redsky" => 7, _ => 26 };
    for i in 0..many {
        let f = i + 0.0;
        let near = hash(f + 1.3);
        let size = h * (0.06 + 0.13 * near * near);
        let flap = (time * (1.7 + 0.8 * near) + hash(f + 6)) * 16;
        let col = mix(gold, pale, hash(f + 4));
        if place == "morning" {
            // Up the spiral into the light.
            let u = fract(hash(f + 2) + time * (0.07 + 0.05 * near));
            let r = w * 0.62 * (1 - u) * (1 - u) + 20;
            let ang = f * 2.4 + u * 5.5 + time * 0.10;
            let v = u + 0.004;
            let r2 = w * 0.62 * (1 - v) * (1 - v) + 20;
            let ang2 = f * 2.4 + v * 5.5 + time * 0.10;
            let x = w * 0.5 + cos(ang) * r; let y = h * 0.33 + sin(ang) * r * 0.62;
            bird(w * 0.5 + cos(ang2) * r2, h * 0.33 + sin(ang2) * r2 * 0.62, x, y, h * (0.03 + 0.17 * (1 - u)), flap, col, clamp(u * 6, 0, 1) * (1 - u * 0.5) * a);
        } else {
            let u = fract(hash(f + 2) + time * (0.030 + 0.035 * near) * (0.8 + power));
            let base = h * (0.13 + 0.50 * hash(f + 8));
            let x = w * (u * 1.24 - 0.12);
            let y = base + sin(u * 13 + f * 3) * h * 0.06 + sin(time * 4 + f) * 4;
            bird(x, y, x - w * 0.00496, base + sin((u - 0.004) * 13 + f * 3) * h * 0.06 + sin(time * 4 + f) * 4, size, flap, col, (0.5 + 0.45 * near) * a);
        }
    }

    // Feathers falling, turning over as they come.
    for i in 0..10 + (16 * power).to_int() {
        let f = i + 0.0;
        let near = hash(f + 0.9);
        let u = fract(hash(f + 5) + time * (0.03 + 0.045 * near));
        let x = w * hash(f + 7) + sin(u * 15 + f) * 40;
        sprite("feather", time * 5 + f * 3, x, h * (u * 1.12 - 0.06), h * (0.028 + 0.065 * near), sin(u * 15 + f + 1.5) * 0.9, fade(if place == "redsky" { mix(c0, pale, 0.4 * near) } else { mix(gold, white, near) }, (0.25 + 0.45 * near) * a));
    }

    if since_drop < 2.4 {
        // The clef, struck large, then rings of sound.
        let u = since_drop / 2.4;
        let left = (1 - u) * (1 - u);
        for s in [0.14, 0.86] { sprite("clef", 0, w * s, h * 0.50, h * (0.62 + 0.25 * u), 0, fade(glow(gold, 1.8), 0.85 * left * k)); }
        for r in 0..4 {
            let v = clamp(since_drop - r * 0.12, 0, 9);
            ring(w * 0.5, h * 0.44, h * 0.95 * v, 7 * left + 1, fade(glow(mix(c0, white, 0.3), 1.6), left * 0.8 * k));
        }
    }
}

fn floor() {
    this.hum *= exp(-dt * 2.2);
    let gold = hex("#ffd35a");
    let level = clamp(k, 0, 1);
    // Five strings over the keys, humming with every note.
    let y0 = h - 30.0;
    let shake = this.hum * 5;
    for s in 0..5 {
        let pts = [];
        for i in 0..41 {
            let u = i / 40.0;
            pts.push([w * u, y0 - s * 11 + sin(u * 9 - time * 1.1) * 7 + sin(u * PI * (5 + s)) * sin(time * 34 + s) * shake]);
        }
        curve(pts, 1.8, fade(gold, (0.16 + 0.34 * this.hum) * level), fade(gold, 0));
    }
    // The melody, written where it was played, lifting off the page.
    for n in this.notes {
        let u = n.age / 1.8;
        let a = clamp((1 - u) * 1.8, 0, 1) * level;
        let lift = n.age * n.age * 46;
        let y = y0 - n.step * 44 + sin(n.x / w * 9 - time * 1.1) * 7 - lift - 14;
        let pop = 1 + 0.9 * exp(-n.age * 11);
        sprite("quaver", 0, n.x + 6, y, 44 * pop * (0.8 + 0.4 * n.tall), 0.10 * sin(time * 3 + n.x), fade(glow(mix(gold, white, 0.35), 1.7), a));
        ring(n.x, y + 12, 8 + 130 * u, 2.5 * (1 - u) + 0.5, fade(glow(gold, 1.4), 0.55 * a * (1 - u)));
    }
    for i in 0..this.notes.len() { this.notes[i].age += dt; }
    this.notes.retain(|n| n.age < 1.8);
}
