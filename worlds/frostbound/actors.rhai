// The moving things in Frostbound: a great crystal in every place, falling snow, ice that
// grows over each struck key and shatters, and the glass that breaks when the song does.

fn start() {
    // Ice over struck keys: x, key width, height, age, lean, whether it has broken.
    this.spikes = [];
}

fn note() {
    if this.spikes.len() < 60 {
        this.spikes.push(#{ x: x, key: key, tall: 34 + 60 * strength, age: 0.0, lean: (rand() - 0.5) * 0.5, broke: false });
    }
    emit("flake", x, h - 6, 1 + k, 0.8, mix(c0, white, 0.5));
}

fn drop() {
    for i in 0..14 {
        emit("shard", w * (i + 0.5) / 14, h - 6, 11 * k, 1.7, mix(if i % 2 == 0 { c0 } else { c1 }, white, 0.35));
    }
}

fn back() {
    // A great crystal grows through each new place, then hangs there turning.
    let g = clamp(since_place / 5, 0, 1);
    sprite("snow", g * 15, w * 0.5, h * 0.44, h * 1.15, time * 0.03, fade(c0, (0.13 + 0.10 * ping + 0.35 * (1 - g)) * k * wipe));

    // Crystals falling at every distance; the harder the wind, the flatter they fly.
    let wind = power * power * if place == "blizzard" { 1.0 } else { 0.25 };
    for i in 0..26 + (34 * wind).to_int() {
        let f = i + 0.0;
        let near = hash(f + 0.4);
        let fall = fract(time * (0.035 + 0.06 * near + 0.18 * wind) + hash(f + 3));
        let across = fract(hash(f + 7) + time * wind * (0.15 + 0.35 * near) + 0.02 * sin(time * 0.7 + f));
        let turn = time * (0.3 + hash(f + 5)) * if i % 2 == 0 { 1 } else { -1 };
        sprite("snow", 9 + i % 7, w * (across * 1.1 - 0.05), h * (fall * 1.1 - 0.05), h * (0.036 + 0.11 * near * near), turn, fade(mix(c0, white, near), (0.25 + 0.45 * near) * k * wipe));
    }

    // The break: glass bursting outward, one pane after another (place, size, delay).
    if since_drop < 2 {
        let i = 0;
        for pane in [[0.5, 0.42, 1.9, 0.0], [0.2, 0.55, 1.0, 0.10], [0.8, 0.50, 1.1, 0.16], [0.5, 0.75, 1.3, 0.24]] {
            let u = (since_drop - pane[3]) / 1.5;
            if u >= 0.0 && u < 1.0 {
                sprite("shatter", u * 16, w * pane[0], h * pane[1], h * pane[2], i * 1.3, fade(mix(if i % 2 == 0 { c0 } else { c1 }, white, 0.5), 0.95 * k));
            }
            i += 1;
        }
    }
}

fn floor() {
    let life = 0.75;
    let pale = hex("#c8ecff"); let blue = hex("#8fd8ff");
    let none = fade(blue, 0);
    let level = clamp(k, 0, 1);
    for s in this.spikes {
        let young = 1 - clamp(s.age / 0.14, 0, 1);
        let grow = 1 - young * young * young;
        let a = if s.broke { clamp(1 - (s.age / life - 0.75) / 0.25, 0, 1) } else { 1.0 } * level;
        let half = s.key * 0.17;
        let edge1 = fade(glow(pale, 1.5), 0.85 * a);
        let edge2 = fade(glow(pale, 1.5), 0.45 * a);
        let body = fade(blue, 0.26 * a);
        let tip = fade(glow(white, 2.2), 0.7 * a);
        for f in [-2.0, -1.0, 0.0, 1.0, 2.0] {
            let tall = s.tall * grow * (1 - 0.17 * abs(f));
            let bx = s.x + f * s.key * 0.28;
            let tx = bx + tall * (f * 0.30 + s.lean);
            line(bx - half, h, tx, h - tall, 1.8, edge1, none);
            line(bx + half, h, tx, h - tall, 1.8, edge2, none);
            line(bx, h, tx, h - tall, half * 1.7, body, none);
            spark(tx, h - tall, 5, 1, 0, tip, none);
        }
    }
    for i in 0..this.spikes.len() {
        this.spikes[i].age += dt;
        let s = this.spikes[i];
        if s.age > life * 0.75 && !s.broke {
            this.spikes[i].broke = true;
            emit("shard", s.x, h - s.tall * 0.5, 4, 0.45, hex("#d8f2ff"));
        }
    }
    this.spikes.retain(|s| s.age < 0.75);
}
