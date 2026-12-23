// The moving things in Climber's High: paper planes, notes and guitar picks thrown off the
// keys, bars that jump at the piano's edge, and a squadron that loops the loop on a drop.

fn start() {
    this.bars = [];
    for i in 0..48 { this.bars.push(0.0); }
    this.n = 0;
}

fn note() {
    this.n += 1;
    let at = clamp(x / w * 48, 0, 47).to_int();
    for d in -2..3 {
        let i = at + d;
        if i >= 0 && i < 48 { this.bars[i] = max(this.bars[i], (0.55 + 0.45 * strength) * (1 - 0.30 * abs(d))); }
    }
    let col = switch this.n % 3 { 0 => c0, 1 => c1, _ => c3 };
    if right {
        emit(if this.n % 2 == 0 { "quaver" } else { "beam" }, x, h - 12, 1, 0.8 + 0.5 * strength, mix(col, white, 0.25));
        emit("confetti", x, h - 8, 2 * k, 0.6, col);
    } else {
        emit("spark", x, h - 6, 6 * k, 0.7 + 0.6 * strength, c1);
        if strength > 0.55 { emit("pick", x, h - 10, 1, 0.7 + 0.3 * strength, mix(col, white, 0.2)); }
    }
}

fn drop() {
    for i in 0..16 {
        let x = w * (i + 0.5) / 16;
        emit("confetti", x, h - 8, 14 * k, 1.4, switch i % 4 { 0 => c0, 1 => c1, 2 => c3, _ => mix(c0, c1, 0.5) });
        emit("pick", x, h - 8, 1, 1.3, if i % 2 == 0 { c0 } else { c1 });
    }
    for i in 0..48 { this.bars[i] = 1.0; }
}

// A plane with its trail. The way it points comes from where it was a moment ago.
fn fly(x, y, bx, by, size, roll, col, a) {
    let turn = atan2(y - by, x - bx);
    let none = fade(col, 0);
    let tx = x - cos(turn) * size * 0.4; let ty = y - sin(turn) * size * 0.4;
    line(tx, ty, tx - cos(turn) * size * 2.6, ty - sin(turn) * size * 2.6, size * 0.10, fade(hex("#ffffff"), 0.28 * a), none);
    sprite("plane", roll, x, y, size, turn, fade(glow(col, 1.2), a));
}

fn back() {
    let a = k * wipe;
    // Planes gliding across, each on its own thermal.
    let many = switch place { "stage" => 4, "pop" => 8, "climb" => 14, _ => 10 };
    for i in 0..many {
        let f = i + 0.0;
        let near = hash(f + 1.1);
        let size = h * (0.05 + 0.13 * near * near);
        let col = mix(white, if i % 3 == 0 { c0 } else { c1 }, 0.25 + 0.2 * hash(f + 8));
        if place == "climb" {
            // Everything streams outward past us.
            let u = fract(hash(f + 3) + time * (0.12 + 0.16 * near));
            let ang = hash(f + 5) * 6.283 + 0.15 * sin(time + f);
            let r = u * u * w * 0.75;
            let b = r - 12;
            fly(w * 0.5 + cos(ang) * r, h * 0.25 + sin(ang) * r * 0.75, w * 0.5 + cos(ang) * b, h * 0.25 + sin(ang) * b * 0.75, h * (0.02 + 0.22 * u * u), time * (6 + 6 * near) + f * 3, col, clamp(u * 4, 0, 1) * 0.9 * a);
        } else {
            let way = if i % 2 == 0 { 1.0 } else { -1.0 };
            let speed = (0.045 + 0.07 * near) * (0.7 + 0.8 * power);
            let u = fract(hash(f + 3) + time * speed);
            let x = w * (if way > 0 { u * 1.3 - 0.15 } else { 1.15 - u * 1.3 });
            let base = h * (0.16 + 0.60 * hash(f + 6));
            let y = base + sin(u * 11 + f * 2) * h * 0.07;
            let b = u - 0.004;
            fly(x, y, x - way * w * 1.3 * 0.004, base + sin(b * 11 + f * 2) * h * 0.07, size, 5 * sin(time * 1.3 + f) + 4, col, (0.55 + 0.4 * near) * a);
        }
    }
    // On a drop, five in formation loop the loop.
    if since_drop < 3.2 {
        let u = since_drop / 3.2;
        for i in 0..5 {
            let lag = u - 0.022 * abs(i - 2.0);
            if lag > 0.004 {
                let rr = h * (0.27 + 0.045 * (i - 2));
                let place_at = |v| {
                    let turn = clamp((v - 0.28) / 0.44, 0, 1) * 6.283;
                    [w * (v * 1.5 - 0.25) + sin(turn) * rr, h * 0.62 - (1 - cos(turn)) * rr]
                };
                let p = place_at.call(lag); let b = place_at.call(lag - 0.004);
                fly(p[0], p[1], b[0], b[1], h * 0.13, 4, switch i { 2 => white, 1 => c1, 3 => c1, _ => c0 }, 0.98 * k);
            }
        }
    }
    if place == "stage" || place == "pop" {
        // Big notes hanging in the lights, bouncing on the beat.
        for i in 0..6 {
            let f = i + 0.0;
            let x = w * (if i % 2 == 0 { 0.05 + 0.17 * hash(f + 2) } else { 0.95 - 0.17 * hash(f + 2) });
            let hop = abs(sin((beat + hash(f)) * PI));
            sprite(if i % 3 == 0 { "beam" } else { "quaver" }, 0, x, h * (0.25 + 0.42 * hash(f + 5)) - hop * 16, h * (0.10 + 0.07 * hash(f + 7)), 0.16 * sin(time * 1.6 + f), fade(glow(if i % 2 == 0 { c0 } else { c1 }, 1.3 + ping), 0.7 * a));
        }
    }
}

fn floor() {
    // Equalizer along the edge of the keys.
    let each = w / 48.0;
    for i in 0..48 {
        let v = this.bars[i];
        if v > 0.03 {
            let tall = v * h * 0.13;
            let col = mix(c1, c0, i / 47.0);
            let n = (tall / 9).to_int() + 1;
            for j in 0..n { block(each * i + 2, h - 8 - j * 9, each - 4, 6, 2, fade(glow(col, 1.3), 0.55 * v * k), fade(col, 0.55 * v * k)); }
        }
        this.bars[i] = v * exp(-dt * 3.4);
    }
}
