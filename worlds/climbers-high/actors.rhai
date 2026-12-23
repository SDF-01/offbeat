// The moving things in Climber's High!: guitars either side of the band, notes and picks thrown
// off the keys, bars that jump at the piano's edge, and strings that ring across on a drop.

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

fn back() {
    let a = k * wipe;
    let indoors = place == "haze" || place == "hall" || place == "film";
    // Two guitars, leaning with the beat, one at each side.
    if indoors {
        let come = clamp(since_place / 0.7, 0, 1);
        let ease = 1 - (1 - come) * (1 - come) * (1 - come);
        for s in [-1.0, 1.0] {
            let size = h * (0.60 + 0.03 * ping);
            let x = w * (0.5 + s * (0.415 + 0.25 * (1 - ease)));
            let y = h * 0.50 - abs(sin(beat * PI)) * 10;
            let turn = 0.16 * sin(time * 2.3 + s) + (if s > 0 { -0.75 } else { 0.05 });
            let col = if s < 0 { c0 } else { c1 };
            sprite("guitar", 0, x, y, size, turn, fade(mix(col, hex("#000000"), 0.25 - 0.2 * ping), 0.80 * a));
        }
        // Big notes hanging in the lights, bouncing on the beat.
        for i in 0..6 {
            let f = i + 0.0;
            let x = w * (if i % 2 == 0 { 0.03 + 0.24 * hash(f + 2) } else { 0.97 - 0.24 * hash(f + 2) });
            let hop = abs(sin((beat + hash(f)) * PI));
            sprite(if i % 3 == 0 { "beam" } else { "quaver" }, 0, x, h * (0.10 + 0.40 * hash(f + 5)) - hop * 16, h * (0.06 + 0.06 * hash(f + 7)), 0.16 * sin(time * 1.6 + f), fade(glow(if i % 2 == 0 { c0 } else { c1 }, 1.2 + ping), 0.6 * a));
        }
    } else {
        // Out of doors: notes and picks carried off on the wind.
        for i in 0..12 + (10 * power).to_int() {
            let f = i + 0.0;
            let near = hash(f + 1.1);
            let u = fract(hash(f + 3) + time * (0.04 + 0.07 * near) * (0.7 + power));
            let y = h * (0.10 + 0.70 * hash(f + 6)) - u * h * 0.12 + sin(u * 11 + f * 2) * h * 0.05;
            let col = switch i % 3 { 0 => white, 1 => hex("#ff4a68"), _ => mix(c0, white, 0.55) };
            let name = switch i % 4 { 0 => "pick", 1 => "beam", _ => "quaver" };
            sprite(name, 0, w * (u * 1.2 - 0.1), y, h * (0.025 + 0.055 * near), if i % 4 == 0 { time * (1 + near) + f } else { 0.3 * sin(u * 13 + f) }, fade(col, (0.35 + 0.5 * near) * a));
        }
    }
    // On a drop, six strings are struck right across the stage and ring out.
    if since_drop < 2.2 {
        let left = 1 - since_drop / 2.2;
        for s in 0..6 {
            let t = since_drop - s * 0.035;
            if t > 0 {
                let pts = [];
                let y0 = h * (0.24 + 0.075 * s);
                for i in 0..49 {
                    let u = i / 48.0;
                    pts.push([w * u, y0 + (u - 0.5) * h * 0.12 + sin(u * PI * (3 + s)) * sin(time * (34 + 5 * s)) * h * 0.028 * exp(-t * 1.6)]);
                }
                let col = switch s % 3 { 0 => c0, 1 => c1, _ => c3 };
                curve(pts, 9, fade(col, 0.25 * left * k), fade(col, 0));
                curve(pts, 2.6 - 0.25 * s, fade(glow(mix(col, white, 0.5), 1.8), left * k), fade(col, 0));
            }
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
