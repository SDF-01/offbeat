// The moving things in Drowning Love: jellyfish, koi, lanterns, bubbles, the red thread that
// ties the two hands together, and the heart it draws when the song breaks open.

fn start() {
    // The two ends of the thread (left hand, right hand): where it is, where it is heading, warmth.
    this.x0 = 0.0; this.to0 = 0.0; this.a0 = 0.0;
    this.x1 = 0.0; this.to1 = 0.0; this.a1 = 0.0;
    this.pluck = 0.0;
}

fn note() {
    if right {
        if this.a1 < 0.02 { this.x1 = x; }
        this.to1 = x;
        this.a1 = 1.0;
    } else {
        if this.a0 < 0.02 { this.x0 = x; }
        this.to0 = x;
        this.a0 = 1.0;
    }
    this.pluck = 1.0;
    if place == "fire" {
        emit("flame", x, h - 4, 7 * k, 0.7 + 0.6 * strength, c1);
        emit("bubble", x, h - 4, 2 * k, 0.8, c3);
    } else {
        emit("bubble", x, h - 4, (6 * k).ceiling(), 0.7 + 0.6 * strength, mix(c0, white, 0.4));
    }
}

fn drop() {
    for i in 0..14 {
        let col = mix(if i % 2 == 0 { c0 } else { c1 }, white, 0.35);
        let at = w * (i + 0.5) / 14;
        if place == "fire" { emit("flame", at, h - 6, 12 * k, 1.7, col); } else { emit("bubble", at, h - 6, 10 * k, 1.7, col); }
    }
}

fn bubble(x, y, r, col, shine) {
    ring(x, y, r, max(r * 0.16, 1.0), col);
    spark(x - r * 0.35, y - r * 0.38, r * 0.42, 1, 0, shine, fade(col, 0));
}

fn back() {
    // Jellyfish climb the sides, squeezing once a beat.
    let shoal = switch place { "abyss" => 9, "sink" => 4, _ => 0 };
    for i in 0..shoal {
        let f = i + 0.0;
        let rise = fract(time * (0.018 + 0.014 * hash(f + 0.3)) + hash(f + 5.1));
        let near = hash(f + 2.2);
        let side = if i % 2 == 0 { 0.03 + 0.21 * hash(f + 8) } else { 0.97 - 0.21 * hash(f + 8) };
        let size = h * (0.16 + 0.26 * near);
        let x = w * side + sin(time * 0.4 + f) * 22;
        let y = h * (1.2 - 1.45 * rise);
        let own = if i % 2 == 0 { c0 } else { c1 };
        spark(x, y, size * 0.52, 1, 0, fade(own, 0.24 * k * wipe), fade(own, 0));
        sprite("jelly", (beat + hash(f + 1) * 0.4) * 16, x, y, size, 0.12 * sin(time * 0.5 + f * 2), fade(mix(own, c3, 0.25 * hash(f + 3)), (0.75 + 0.35 * near + 0.6 * ping) * k * wipe));
    }

    // Two koi, one red and one white, forever circling each other: height, reach, speed.
    let pair = switch place { "shore" => [0.80, 0.25, 0.10, 0.70], "sink" => [0.48, 0.42, 0.30, 0.45], "maelstrom" => [0.48, 0.30, 0.34, 1.9], _ => () };
    if pair != () {
        let cy = pair[0]; let rx = pair[1] * w; let ry = pair[2]; let speed = pair[3];
        for i in 0..2 {
            let a = time * speed + i * PI;
            let turn = atan2(cos(a) * ry * h, -sin(a) * rx);
            let size = h * (0.20 + 0.05 * sin(a));
            let col = if i == 0 { hex("#ff4a3a") } else { hex("#f4f6ff") };
            let frame = fract(time * (0.9 + speed * 0.5)) * 16;
            for ghost in [[0.10, 0.18], [0.05, 0.32], [0.0, 0.9]] {
                let b = if ghost[0] == 0.0 { a } else { a - ghost[0] * (1 + 0.2 / speed) };
                sprite("koi", frame, w * 0.5 + cos(b) * rx, h * (cy + ry * sin(b)), size, turn, fade(col, ghost[1] * k * wipe));
            }
        }
    }

    if place == "fire" {
        // Paper lanterns drifting out on the tide.
        for i in 0..14 {
            let f = i + 0.0;
            let z = fract(hash(f + 0.7) + time * 0.012);
            let x = w * (hash(f + 4) + 0.02 * sin(time * 0.3 + f));
            let y = h * (0.99 - 0.30 * z) + sin(time * 1.3 + f * 2) * 3;
            let s = 26 * (1.15 - 0.85 * z);
            let flick = 0.8 + 0.2 * sin(time * 9 + f * 5) + 0.5 * ping;
            let col = mix(c0, c1, hash(f + 9));
            halo(x - s * 0.5, y - s * 1.3, s, s * 1.3, 3, s * 1.6, fade(col, 0.30 * flick * k * wipe));
            block(x - s * 0.5, y - s * 1.3, s, s * 1.3, 3, fade(col, 0.55 * wipe), fade(glow(c3, 1.3 * flick), 0.85 * wipe));
            line(x, y, x, y + s * 1.8, s * 0.45, fade(col, 0.35 * flick * wipe), fade(col, 0));
        }
    } else if place != "shore" {
        // Bubbles always finding their way up.
        for i in 0..26 {
            let f = i + 0.0;
            let up = fract(time * (0.05 + 0.10 * hash(f + 0.9)) + hash(f + 6));
            let big = hash(f + 13);
            let a = 0.55 * (1 - up) * k * wipe;
            bubble(w * hash(f + 11) + sin(time * 1.4 + f * 3 + up * 9) * 12, h * (1.02 - 1.05 * up), 2.5 + 9 * big * big, fade(c3, a), fade(glow(white, 1.6), a));
        }
    }

    // The thread's heart: drawn in one stroke, then let go.
    let t = since_drop;
    if t <= 2.6 {
        let red = hex("#ff2038");
        let drawn = clamp(t / 0.7, 0, 1);
        let late = clamp((t - 1.5) / 1.1, 0, 1);
        let left = (1 - late) * (1 - late);
        let size = h * 0.36 / 16 * (1 + 0.07 * exp(-fract(t * 2.2) * 6));
        let loose = max(t - 1.4, 0.0) * 26;
        let n = 90;
        let pts = [];
        for i in 0..n + 2 {
            let u = i / (n + 0.0);
            let a = PI + (u - 0.5) * 2 * PI;
            let s = sin(a);
            let off = loose * sin(u * 37 + t * 5);
            pts.push([w * 0.5 + 16 * s * s * s * size + off, h * 0.46 - (13 * cos(a) - 5 * cos(2 * a) - 2 * cos(3 * a) - cos(4 * a)) * size + off * 0.6]);
        }
        let soft = fade(red, 0.55 * left * k);
        let core = fade(glow(hex("#ff7080"), 2.4), left);
        let none = fade(red, 0);
        let last = (n * drawn).to_int();
        for i in 0..last {
            let a = pts[i]; let b = pts[i + 1];
            line(a[0], a[1], b[0], b[1], 20, soft, none);
            line(a[0], a[1], b[0], b[1], 5, core, none);
        }
        if drawn < 1 {
            spark(pts[last][0], pts[last][1], 34, 1, 0, fade(glow(white, 2.4), 0.9), none);
        }
    }
}

fn floor() {
    // The thread between the hands, plucked by every note.
    let ease = 1 - exp(-dt * 16);
    this.x0 += (this.to0 - this.x0) * ease;
    this.x1 += (this.to1 - this.x1) * ease;
    this.a0 *= exp(-dt * 0.55);
    this.a1 *= exp(-dt * 0.55);
    this.pluck *= exp(-dt * 3.5);
    let x0 = this.x0; let x1 = this.x1; let pluck = this.pluck;
    let warm = min(this.a0, this.a1);
    if warm < 0.03 { return; }
    let span = abs(x1 - x0);
    let col = if place == "fire" { hex("#ff7a20") } else { hex("#ff2038") };
    let none = fade(col, 0);
    let soft = fade(col, (0.22 + 0.3 * pluck) * warm * k);
    let core = fade(glow(mix(col, white, 0.25), 1.8), 0.9 * warm);
    let shake = sin(time * 38) * 9 * pluck;
    let n = 44;
    let px = x0; let py = h - 5;
    for i in 1..n + 1 {
        let u = i / (n + 0.0);
        let bow = 4 * u * (1 - u);
        let x = x0 + (x1 - x0) * u;
        let y = h - 5 - bow * (22 + span * 0.16) + (sin(u * PI * 5) * shake + sin(u * 7 - time * 1.8) * 9 * bow) * sqrt(bow);
        line(px, py, x, y, 9, soft, none);
        line(px, py, x, y, 2.4, core, none);
        px = x; py = y;
    }
    // Tied in a loop round each key.
    ring(x0, h - 6, 9, 2, fade(glow(col, 1.8), 0.9 * this.a0));
    ring(x1, h - 6, 9, 2, fade(glow(col, 1.8), 0.9 * this.a1));
}
