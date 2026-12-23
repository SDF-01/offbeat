"""Draws the art for the songs with worlds of their own (Drowning Love, Frostbound):
jelly (a pulsing jellyfish), koi (a swimming koi, facing right), snow (an ice crystal growing)
and shatter (ice bursting apart). 16 frames each, white on clear, 256 px. They go into each
song's folder in worlds/, which is packed into its .ob (see docs/worlds.md).
Run from anywhere: python3 assets/decor/src/story_art.py   (needs Pillow)"""
import math, os, random
from PIL import Image, ImageDraw, ImageFilter

WORLDS = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../worlds"))
OWNER = {"jelly": "drowning-love", "koi": "drowning-love", "snow": "frostbound", "shatter": "frostbound"}
N, CELL, SS = 16, 256, 4
S = CELL * SS
TAU = math.tau


class Pic:
    """An alpha canvas in 0..1 coordinates, drawn large and shrunk at the end."""

    def __init__(self):
        self.a = Image.new("L", (S, S), 0)

    def _over(self, draw):
        layer = Image.new("L", (S, S), 0)
        draw(ImageDraw.Draw(layer))
        # Lighten, so overlapping strokes do not cut each other.
        from PIL import ImageChops
        self.a = ImageChops.lighter(self.a, layer)

    def line(self, pts, w, v=255):
        p = [(x * S, y * S) for x, y in pts]
        r = w * S / 2

        def d(g):
            g.line(p, fill=int(v), width=max(1, int(w * S)), joint="curve")
            for x, y in (p[0], p[-1]):
                g.ellipse((x - r, y - r, x + r, y + r), fill=int(v))
        self._over(d)

    def poly(self, pts, v=255):
        self._over(lambda g: g.polygon([(x * S, y * S) for x, y in pts], fill=int(v)))

    def dot(self, x, y, r, v=255):
        self._over(lambda g: g.ellipse(((x - r) * S, (y - r) * S, (x + r) * S, (y + r) * S), fill=int(v)))

    def save(self, name, glow=0.5):
        from PIL import ImageChops
        a = self.a
        if glow:
            g = a.resize((CELL, CELL), Image.LANCZOS).filter(ImageFilter.GaussianBlur(5)).point(lambda v: int(min(255, v * glow)))
            a = ImageChops.lighter(a.resize((CELL, CELL), Image.LANCZOS), g)
        else:
            a = a.resize((CELL, CELL), Image.LANCZOS)
        white = Image.new("L", (CELL, CELL), 255)
        Image.merge("RGBA", (white, white, white, a)).save(os.path.join(WORLDS, OWNER[name.split("_")[0]], "art", name + ".png"), optimize=True)


def jelly(f):
    p, ph = Pic(), TAU * f / N
    c = 0.5 + 0.5 * math.cos(ph)              # 1 = bell squeezed shut
    w, h, y0 = 0.29 - 0.08 * c, 0.24 + 0.05 * c, 0.40 - 0.03 * c
    rim = [(0.5 + w * math.cos(t), y0 - h * math.sin(t) ** 0.85) for t in [math.pi * i / 60 for i in range(61)]]
    hem = [(0.5 - w + 2 * w * i / 80, y0 + 0.020 * abs(math.sin(math.pi * 7 * i / 80)) + 0.012 * c) for i in range(81)]
    p.poly(rim + hem, 70)
    for k, v in ((0.82, 92), (0.58, 122)):
        p.poly([(0.5 + (x - 0.5) * k, y0 - 0.02 + (y - y0) * k) for x, y in rim], v)
    # Trailing tentacles: a wave runs down them with every pulse.
    for i in range(9):
        u = i / 8 * 2 - 1
        ln = 0.40 + 0.08 * math.cos(i * 2.3)
        pts = [(0.5 + u * w * (0.92 - 0.25 * s) + 0.035 * s * math.sin(7 * s - ph + i * 0.7), y0 + 0.015 + ln * s) for s in [j / 40 for j in range(41)]]
        for a, b, s in ((pts[j:j + 11], 0.006 * (1 - j / 44), 1 - j / 46) for j in range(0, 40, 10)):
            p.line(a, max(b, 0.002), 190 * s)
    for i in range(4):
        u = (i - 1.5) / 1.5
        pts = [(0.5 + u * w * 0.34 + 0.030 * s * math.sin(9 * s - ph + i), y0 + 0.26 * s) for s in [j / 30 for j in range(31)]]
        p.line(pts, 0.017, 120)
    p.line(rim, 0.008, 255)
    p.line(hem, 0.006, 225)
    for i in range(7):                        # ribs over the bell
        u = (i - 3) / 3.4
        p.line([(0.5 + u * w * math.cos(t), y0 - h * 0.97 * math.sin(t)) for t in [math.pi / 2 * j / 20 for j in range(21)]], 0.003, 150)
    p.save(f"jelly_{f:02d}", 0.75)


def koi(f):
    p, ph = Pic(), TAU * f / N

    def spine(s):
        return 0.84 - 0.60 * s, 0.5 + (0.008 + 0.085 * s * s) * math.sin(5.2 * s - ph)

    def frame(s):
        x0, y0 = spine(s - 0.01)
        x1, y1 = spine(s + 0.01)
        d = math.hypot(x1 - x0, y1 - y0)
        return (x1 - x0) / d, (y1 - y0) / d

    def wide(s):
        return 0.088 * math.sqrt(1 - (1 - min(1, (s + 0.004) / 0.26)) ** 2) * (1 - s) ** 0.8 + 0.010 * min(1, s * 8)

    def side(s, k):
        (x, y), (dx, dy) = spine(s), frame(s)
        return x - dy * wide(s) * k, y + dx * wide(s) * k
    ss = [i / 50 for i in range(51)]
    # Tail and fins are thin veils, rayed.
    (tx, ty), (dx, dy) = spine(1.0), frame(1.0)
    bend = 0.55 * math.cos(5.2 - ph)
    for sgn in (-1, 1):
        ang = math.atan2(dy, dx) + bend * 0.5
        tip = (tx + 0.17 * math.cos(ang + sgn * 0.55), ty + 0.17 * math.sin(ang + sgn * 0.55))
        mid = (tx + 0.09 * math.cos(ang), ty + 0.09 * math.sin(ang))
        out = (tx + 0.10 * math.cos(ang + sgn * 0.75), ty + 0.10 * math.sin(ang + sgn * 0.75))
        p.poly([(tx, ty), out, tip, mid], 120)
        for k in range(4):
            q = k / 3
            p.line([(tx, ty), (tip[0] * (1 - q) + mid[0] * q, tip[1] * (1 - q) + mid[1] * q)], 0.003, 210)
        for s, ln in ((0.20, 0.13), (0.56, 0.07)):
            bx, by = side(s, sgn * 0.9)
            fdx, fdy = frame(s)
            a = math.atan2(fdy, fdx) + sgn * (0.75 + 0.22 * math.sin(ph + s * 4))
            a1, a2 = a - 0.32, a + 0.32
            p.poly([(bx, by), (bx + ln * math.cos(a1), by + ln * math.sin(a1)), (bx + ln * 1.08 * math.cos(a), by + ln * 1.08 * math.sin(a)), (bx + ln * math.cos(a2), by + ln * math.sin(a2))], 125)
            for k in range(5):
                aa = a1 + (a2 - a1) * k / 4
                p.line([(bx, by), (bx + ln * math.cos(aa), by + ln * math.sin(aa))], 0.0025, 205)
    p.poly([side(s, -1) for s in ss] + [side(s, 1) for s in reversed(ss)], 175)
    for a, b in ((0.03, 0.15), (0.27, 0.50), (0.64, 0.80)):   # bright patches
        r = [a + (b - a) * i / 14 for i in range(15)]
        p.poly([side(s, -0.80 + 0.22 * math.sin(s * 40)) for s in r] + [side(s, 0.80 + 0.18 * math.cos(s * 33)) for s in reversed(r)], 255)
    p.line([side(s, -1) for s in ss], 0.004, 255)
    p.line([side(s, 1) for s in ss], 0.004, 255)
    p.save(f"koi_{f:02d}", 0.5)


def snow(f):
    p, g = Pic(), ((f + 1) / N) ** 0.8
    L = 0.45 * g
    for k in range(6):
        a = TAU * k / 6 + TAU / 12

        def at(r, side=0.0):
            return 0.5 + r * math.cos(a) - side * math.sin(a), 0.5 + r * math.sin(a) + side * math.cos(a)
        p.line([at(0), at(L)], 0.012)
        for r, ln in ((0.10, 0.050), (0.17, 0.105), (0.24, 0.125), (0.31, 0.090), (0.375, 0.050)):
            grow = min(1.0, max(0.0, (L - r) / 0.10))
            if grow <= 0:
                continue
            for s in (-1, 1):
                l = ln * grow
                p.line([at(r), at(r + l * 0.5, s * l * 0.866)], 0.0085)
                if ln > 0.08 and grow > 0.6:
                    q = l * 0.55
                    for turn in (0.0, 1.0):
                        p.line([at(r + q * 0.5, s * q * 0.866), at(r + q * 0.5 + 0.028 * grow * (1 if turn == 0 else -0.5), s * (q * 0.866 + 0.028 * grow * 0.866 * turn))], 0.006)
        if L > 0.06:
            h = min(L * 0.45, 0.085)
            p.line([at(h), (0.5 + h * math.cos(a + TAU / 6), 0.5 + h * math.sin(a + TAU / 6))], 0.008)
            p.poly([(0.5, 0.5), at(h), (0.5 + h * math.cos(a + TAU / 6), 0.5 + h * math.sin(a + TAU / 6))], 80)
    p.save(f"snow_{f:02d}", 0.7)


def shatter(f):
    p, u, rnd = Pic(), f / (N - 1), random.Random(7)
    ease = 1 - (1 - u) ** 2.2
    for i in range(54):
        a, r0 = rnd.random() * TAU, 0.03 + 0.20 * rnd.random() ** 0.7
        far, size = 0.12 + 0.20 * rnd.random(), 0.016 + 0.045 * rnd.random() ** 1.6
        spin, bright = rnd.uniform(-3, 3), rnd.uniform(0.45, 1.0)
        n = rnd.choice((3, 3, 4))
        r = r0 + far * ease
        cx, cy = 0.5 + r * math.cos(a), 0.5 + r * math.sin(a) + 0.06 * u * u
        flat = 0.35 + 0.65 * abs(math.cos(spin * u * 2.0 + i))
        pts = []
        for k in range(n):
            b = TAU * k / n + rnd.uniform(-0.45, 0.45)
            x, y = size * (1.9 if k == 0 else 0.9) * math.cos(b), size * math.sin(b) * flat
            t = a + spin * u
            pts.append((cx + x * math.cos(t) - y * math.sin(t), cy + x * math.sin(t) + y * math.cos(t)))
        v = 255 * bright * (1 - u) ** 0.8
        p.poly(pts, v * 0.45)
        p.line(pts + pts[:1], 0.004, v)
    for i in range(15):                       # cracks racing out ahead of the pieces
        a, r, pts = TAU * i / 15 + rnd.uniform(-0.15, 0.15), 0.02, []
        while r < 0.44 * min(1, 0.35 + u * 4):
            pts.append((0.5 + r * math.cos(a), 0.5 + r * math.sin(a)))
            r += 0.045
            a += rnd.uniform(-0.16, 0.16)
        if len(pts) > 1 and u < 0.5:
            p.line(pts, 0.005, 255 * (1 - u * 2))
    p.save(f"shatter_{f:02d}", 0.6)


if __name__ == "__main__":
    for i in range(N):
        jelly(i), koi(i), snow(i), shatter(i)
