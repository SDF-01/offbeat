"""Writes AniCraft command scripts (JSON) for the mandala, ripple and glyph flipbooks.
Usage: ani.py OUTDIR   -> OUTDIR/<name>.json, each exporting PNGs to OUTDIR/<name>_frames
Stage 256x256 at 16 fps. Loops use 17 frames where frame 16 equals frame 0 (only 0..15 are kept)."""
import json, math, os, sys

out = sys.argv[1]
C = 128.0
W = "#ffffff"


def fx(v):
    return round(v, 2)


def poly(points, closed=False):
    d = "M" + " L".join(f"{fx(x)} {fx(y)}" for x, y in points)
    return d + (" Z" if closed else "")


def circle_pts(r, a0=0.0, a1=360.0, cx=C, cy=C, n=None):
    span = a1 - a0
    n = n or max(2, int(abs(span) / 4) + 1)
    return [(cx + r * math.cos(math.radians(a0 + span * i / (n - 1))),
             cy + r * math.sin(math.radians(a0 + span * i / (n - 1)))) for i in range(n)]


def cmd(c, **p):
    return {"cmd": c, "params": p}


def ring_draw(r, width, halo=True):
    """Concentric outline at the centre, with a soft wide halo stroke under it."""
    s = []
    d = r * 2
    if halo:
        s.append(cmd("draw.ellipse", x=C - r, y=C - r, w=d, h=d, fill=None, stroke="#ffffff30", stroke_width=width * 4, object=True))
    s.append(cmd("draw.ellipse", x=C - r, y=C - r, w=d, h=d, fill=None, stroke=W, stroke_width=width, object=True))
    return s


def export(name, frames):
    d = os.path.join(out, name + "_frames").replace("\\", "/")
    return [cmd("file.export_png_sequence", dir=d, background=False)]


def symbol_layer(name, draws, frames, keys):
    """A new layer holding a movie-clip symbol of `draws`, motion-tweened with per-frame keys."""
    s = [cmd("layer.new", name=name), cmd("timeline.goto", frame=0)]
    s += draws
    s += [cmd("edit.deselect"), cmd("layer.select", index=0, select=True)] if False else []
    s += [cmd("edit.select_all"),
          cmd("modify.convert_to_symbol", name=name, kind="movie_clip"),
          cmd("modify.transformation_point", x=C, y=C),
          cmd("timeline.insert_frame", frame=frames - 1),
          cmd("timeline.create_motion_tween", frame=0)]
    for f in range(frames):
        for prop, val in keys(f).items():
            s.append(cmd("motion.set_key", property=prop, value=round(val, 3), frame=f))
    s.append(cmd("layer.toggle_lock"))
    return s


def hide_others(names):
    return []


# ---------------- ripple ----------------
def ripple():
    s = []
    for i, p in enumerate([0, 5, 11]):
        def keys(f, p=p):
            ph = ((f + p) % 16) / 16.0
            sc = 10 + 90 * ph
            a = ph / 0.12 if ph < 0.12 else 1 - ((ph - 0.12) / 0.88) ** 2
            return {"scale_x": sc, "scale_y": sc, "alpha": 100 * max(0.0, min(1.0, a))}
        s += [cmd("layer.new", name=f"ring{i}")]
        s += symbol_layer(f"ripple{i}", ring_draw(100, 5), 17, keys)[1:]  # layer already made
    return s


# ---------------- mandala ----------------
def petal(r0, r1, ang, width):
    a = math.radians(ang)
    ux, uy = math.cos(a), math.sin(a)
    vx, vy = -uy, ux
    p0 = (C + ux * r0, C + uy * r0)
    p1 = (C + ux * r1, C + uy * r1)
    m = (r0 + r1) / 2
    c1 = (C + ux * m + vx * width, C + uy * m + vy * width)
    c2 = (C + ux * m - vx * width, C + uy * m - vy * width)
    return f"M{fx(p0[0])} {fx(p0[1])} Q{fx(c1[0])} {fx(c1[1])} {fx(p1[0])} {fx(p1[1])} Q{fx(c2[0])} {fx(c2[1])} {fx(p0[0])} {fx(p0[1])} Z"


def mandala():
    rings = []
    for r, w in [(104, 1.6), (96, 3.0), (44, 2.0), (22, 1.5)]:
        rings += ring_draw(r, w, halo=(w >= 2))
    for k in range(16):
        x, y = circle_pts(100, k * 22.5, k * 22.5, n=2)[0]
        rr = 3.2 if k % 2 == 0 else 2.0
        rings.append(cmd("draw.ellipse", x=x - rr, y=y - rr, w=2 * rr, h=2 * rr, fill=W, stroke=None, object=True))
    for k in range(8):
        a = k * 45 + 22.5
        x, y = circle_pts(72, a, a, n=2)[0]
        rings.append(cmd("draw.star", cx=x, cy=y, outer=6, shape="polygon", sides=4, fill="#ffffffcc", stroke=None, object=True))
    petals = []
    for k in range(8):
        petals.append(cmd("draw.path", d=petal(30, 88, k * 45, 15), fill="#ffffff26", stroke="#ffffff40", stroke_width=8, object=True))
        petals.append(cmd("draw.path", d=petal(30, 88, k * 45, 15), fill="#ffffff1a", stroke=W, stroke_width=2.2, object=True))
        petals.append(cmd("draw.path", d=petal(26, 60, k * 45 + 22.5, 9), fill="#ffffff55", stroke=W, stroke_width=1.4, object=True))
    petals.append(cmd("draw.star", cx=C, cy=C, outer=16, sides=8, point_size=0.45, fill=W, stroke=None, object=True))

    def ring_keys(f):
        return {"rotation": 45.0 * f / 16}

    def petal_keys(f):
        t = (1 - math.cos(2 * math.pi * f / 16)) / 2
        return {"rotation": -45.0 * f / 16, "scale_x": 100 + 9 * t, "scale_y": 100 + 9 * t, "alpha": 78 + 22 * t}
    return symbol_layer("mandala-rings", rings, 17, ring_keys) + symbol_layer("mandala-petals", petals, 17, petal_keys)


# ---------------- glyph (frame by frame) ----------------
def clamp(v):
    return max(0.0, min(1.0, v))


def glyph():
    R_OUT, R_ARC, R_IN = 74, 61, 48
    tri = [(C + R_IN * math.cos(math.radians(-90 + 120 * k)), C + R_IN * math.sin(math.radians(-90 + 120 * k))) for k in range(3)]

    def partial(pts, t):
        """First fraction t of a polyline (by length)."""
        if t <= 0:
            return []
        L = [math.dist(pts[i], pts[i + 1]) for i in range(len(pts) - 1)]
        want, out = sum(L) * t, [pts[0]]
        for i, l in enumerate(L):
            if want >= l:
                out.append(pts[i + 1]); want -= l
            else:
                a, b = pts[i], pts[i + 1]
                out.append((a[0] + (b[0] - a[0]) * want / l, a[1] + (b[1] - a[1]) * want / l)); break
        return out

    def rot(pts, ang, dx=0.0, dy=0.0):
        c, s = math.cos(math.radians(ang)), math.sin(math.radians(ang))
        return [(C + (x - C) * c - (y - C) * s + dx, C + (x - C) * s + (y - C) * c + dy) for x, y in pts]

    # pieces: (points, start frame, end frame of drawing on, thin width)
    pieces = []
    for k in range(8):  # outer circle in 8 segments, drawn on in order
        pieces.append((circle_pts(R_OUT, -90 + 45 * k, -90 + 45 * (k + 1)), 0 + k * 6 / 8, 0 + (k + 1) * 6 / 8, 2.6))
    for k in range(6):
        pieces.append((circle_pts(R_IN + 8, 90 + 60 * k, 90 + 60 * (k + 1)), 2 + k * 5 / 6, 2 + (k + 1) * 5 / 6, 1.4))
    for k in range(3):
        a = 30 + 120 * k
        pieces.append((circle_pts(R_ARC, a - 38, a + 38), 3, 8, 3.2))
    for k in range(3):
        pieces.append(([tri[k], tri[(k + 1) % 3]], 4 + k * 5 / 3, 4 + (k + 1) * 5 / 3, 2.4))
    dots = [circle_pts(R_ARC, 30 + 120 * k, 30 + 120 * k, n=2)[0] for k in range(3)] + tri

    s = [cmd("timeline.goto", frame=0)]
    for f in range(16):
        if f > 0:
            s += [cmd("timeline.insert_blank_keyframe", frame=f), cmd("timeline.goto", frame=f)]
        spin = 7.5 * f
        brk = clamp((f - 9) / 7.5)  # 0 until frame 9, then breaks apart over 10..15
        alpha = 1 - brk ** 1.3
        flash = 1.0 if f in (9, 10) else 0.0
        for idx, (pts, f0, f1, w) in enumerate(pieces):
            t = clamp((f + 1 - f0) / (f1 - f0)) if f < 10 else 1.0
            seg = partial(pts, t)
            if len(seg) < 2:
                continue
            mx = sum(p[0] for p in pts) / len(pts) - C
            my = sum(p[1] for p in pts) / len(pts) - C
            n = math.hypot(mx, my) or 1
            push = brk * (18 + 10 * ((idx * 37) % 5))
            twist = brk * (((idx * 53) % 7) - 3) * 6
            seg = rot(seg, twist)  # small tumble about the centre
            seg = rot(seg, spin, mx / n * push, my / n * push)
            a_halo = int(255 * alpha * (0.22 + 0.25 * flash))
            a_line = int(255 * alpha)
            if a_line < 4:
                continue
            s.append(cmd("draw.path", d=poly(seg), fill=None, stroke=f"#ffffff{a_halo:02x}", stroke_width=w * 3.5 + 3 * flash, object=True))
            s.append(cmd("draw.path", d=poly(seg), fill=None, stroke=f"#ffffff{a_line:02x}", stroke_width=w, object=True))
        if f >= 8:
            for k, (x, y) in enumerate(rot(dots, spin)):
                dx, dy = x - C, y - C
                n = math.hypot(dx, dy) or 1
                push = brk * 34
                x, y = x + dx / n * push, y + dy / n * push
                rr = 3.4 * (1 - 0.5 * brk)
                a_line = int(255 * alpha)
                if a_line >= 4:
                    s.append(cmd("draw.ellipse", x=x - rr, y=y - rr, w=2 * rr, h=2 * rr, fill=f"#ffffff{a_line:02x}", stroke=None, object=True))
    return s


for name, fn, frames in [("ripple", ripple, 17), ("mandala", mandala, 17), ("glyph", glyph, 16)]:
    steps = fn() + export(name, frames)
    with open(os.path.join(out, name + ".json"), "w") as fh:
        json.dump(steps, fh)
    print(name, len(steps), "steps")


