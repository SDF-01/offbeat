"""Draws the art for the five anime song worlds (worlds/asphyxia, dream-lantern, climbers-high,
run-with-the-wind, canarias-song), white on clear, 256 px, with the pen from story_art.py.
Run from anywhere: python3 assets/decor/src/anime_art.py   (needs Pillow)"""
import math, os, random
import story_art
from story_art import Pic, N, TAU


class Always(dict):
    """The pen asks who owns each picture; here one world owns them all."""

    def __missing__(self, _):
        return self["world"]


def into(world):
    story_art.OWNER = Always(world=world)
    os.makedirs(os.path.join(story_art.WORLDS, world, "art"), exist_ok=True)


class Ink(Pic):
    """A pen that covers what is under it, so a dark mark can be made on a light shape."""

    def _over(self, draw):
        layer = story_art.Image.new("L", self.a.size, 0)
        draw(story_art.ImageDraw.Draw(layer))
        mask = layer.point(lambda v: 255 if v else 0)
        self.a.paste(layer, (0, 0), mask)


def curve(p0, p1, p2, p3, n=24):
    """A cubic Bezier as points."""
    out = []
    for i in range(n + 1):
        t = i / n
        a, b, c, d = (1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3
        out.append((a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0], a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1]))
    return out


def taper(p, pts, w0, w1, v=255):
    """A stroke that changes width along its length."""
    left, right = [], []
    for i, (x, y) in enumerate(pts):
        a, b = pts[max(i - 1, 0)], pts[min(i + 1, len(pts) - 1)]
        d = math.hypot(b[0] - a[0], b[1] - a[1]) or 1
        nx, ny = -(b[1] - a[1]) / d, (b[0] - a[0]) / d
        w = (w0 + (w1 - w0) * i / (len(pts) - 1)) / 2
        left.append((x + nx * w, y + ny * w))
        right.append((x - nx * w, y - ny * w))
    p.poly(left + right[::-1], v)


# --- Asphyxia -------------------------------------------------------------------------------
def rose():
    """A full rose from above: petals wrapped round and round, each with a lit lip."""
    p = Ink()
    for ring, (far, many) in enumerate(((0.40, 7), (0.31, 6), (0.22, 5), (0.14, 4), (0.075, 3))):
        for i in range(many):
            a = TAU * (i / many + 0.13 * ring)
            wide = TAU / many * 0.72
            out = [(0.5 + far * (1.0 + 0.10 * math.cos(3 * s)) * math.cos(a + s * wide), 0.5 + far * (1.0 + 0.10 * math.cos(3 * s)) * math.sin(a + s * wide)) for s in [k / 10 for k in range(-10, 11)]]
            back = [(0.5 + far * 0.45 * math.cos(a + s * wide), 0.5 + far * 0.45 * math.sin(a + s * wide)) for s in [k / 10 for k in range(10, -11, -1)]]
            p.poly(out + back, 95 + 22 * ring + 14 * (i % 2))
            inner = [(0.5 + (x - 0.5) * 0.86, 0.5 + (y - 0.5) * 0.86) for x, y in out]
            p.poly(inner + back, 62 + 22 * ring + 10 * (i % 2))
            p.line(out, 0.007, 235)
    p.dot(0.5, 0.5, 0.030, 150)
    p.save("rose", 0.5)


def blot(f):
    """Ink (or blood) hitting paper."""
    p, u, r = Pic(), (f + 1) / 8, random.Random(3)
    e = 1 - (1 - u) ** 3
    pts = []
    for i in range(90):
        a = TAU * i / 90
        pts.append((0.5 + (0.17 * e + 0.022 * math.sin(a * 5 + 1) + 0.014 * math.sin(a * 11)) * math.cos(a), 0.5 + (0.17 * e + 0.02 * math.sin(a * 7)) * math.sin(a)))
    p.poly(pts, 255)
    for _ in range(34):
        a, far, s = r.random() * TAU, r.uniform(0.22, 0.47), r.uniform(0.004, 0.022)
        d = 0.12 + (far - 0.12) * e
        x, y = 0.5 + d * math.cos(a), 0.5 + d * math.sin(a)
        p.dot(x, y, s, 255)
        taper(p, [(0.5 + 0.14 * e * math.cos(a), 0.5 + 0.14 * e * math.sin(a)), (x, y)], s * 1.5, s * 0.6, 235)
    p.save(f"blot_{f:02d}", 0.2)


def petal():
    """A rose petal: broad, cupped, its lip turned over and catching the light."""
    p = Ink()
    rim = curve((0.10, 0.56), (0.18, 0.20), (0.62, 0.08), (0.84, 0.26)) + curve((0.84, 0.26), (0.98, 0.44), (0.90, 0.74), (0.66, 0.82)) + curve((0.66, 0.82), (0.42, 0.90), (0.16, 0.80), (0.10, 0.56))
    p.poly(rim, 135)
    p.poly([(0.14 + (x - 0.10) * 0.80, 0.55 + (y - 0.55) * 0.72) for x, y in rim], 185)
    for k in range(-3, 4):
        p.line(curve((0.15, 0.56), (0.35, 0.54 + 0.05 * k), (0.55, 0.52 + 0.07 * k), (0.72, 0.50 + 0.085 * k)), 0.004, 120)
    p.poly(curve((0.62, 0.12), (0.92, 0.20), (0.98, 0.62), (0.66, 0.82)) + curve((0.66, 0.82), (0.86, 0.62), (0.84, 0.32), (0.62, 0.12)), 240)
    p.save("petal", 0.4)


# --- Dream Lantern --------------------------------------------------------------------------
def blossom():
    """One petal off a tree, with the notch in its tip."""
    p = Pic()
    rim = curve((0.14, 0.5), (0.30, 0.18), (0.72, 0.16), (0.88, 0.40)) + [(0.80, 0.50)] + curve((0.88, 0.60), (0.72, 0.84), (0.30, 0.82), (0.14, 0.5))
    p.poly(rim, 190)
    for k in range(-3, 4):
        p.line([(0.20, 0.5), (0.5, 0.5 + 0.055 * k), (0.78, 0.5 + 0.075 * k)], 0.004, 235)
    p.line(rim, 0.008, 255)
    p.save("blossom", 0.5)


def knot():
    """The braided cord, tied in the bow she wears in her hair."""
    p = Pic()
    for s in (-1, 1):
        loop = curve((0.5, 0.44), (0.5 + s * 0.16, 0.12), (0.5 + s * 0.50, 0.22), (0.5 + s * 0.34, 0.44)) + curve((0.5 + s * 0.34, 0.44), (0.5 + s * 0.22, 0.58), (0.5 + s * 0.06, 0.50), (0.5, 0.44))
        tail = curve((0.5, 0.46), (0.5 + s * 0.06, 0.62), (0.5 + s * 0.24, 0.70), (0.5 + s * 0.20, 0.92))
        for path in (loop, tail):
            p.line(path, 0.046, 120)
            for i in range(0, len(path) - 1, 2):   # the braid's chevrons
                (x0, y0), (x1, y1) = path[i], path[i + 1]
                d = math.hypot(x1 - x0, y1 - y0) or 1
                nx, ny, tx, ty = -(y1 - y0) / d, (x1 - x0) / d, (x1 - x0) / d, (y1 - y0) / d
                for k in (-1, 1):
                    p.line([(x0 + tx * 0.012, y0 + ty * 0.012), (x0 + nx * 0.022 * k - tx * 0.008, y0 + ny * 0.022 * k - ty * 0.008)], 0.007, 255)
        for i in range(4):
            p.line([(0.5 + s * 0.20, 0.91), (0.5 + s * (0.17 + 0.022 * i), 0.98)], 0.005, 220)
    p.dot(0.5, 0.45, 0.045, 255)
    p.save("knot", 0.5)


# --- Climber's High -------------------------------------------------------------------------
def guitar():
    """An electric guitar, neck up to the right."""
    p = Ink()
    a = -0.86

    def at(x, y):
        return (0.36 + x * math.cos(a) - y * math.sin(a), 0.66 + x * math.sin(a) + y * math.cos(a))
    body = curve((-0.24, 0.0), (-0.24, 0.20), (-0.08, 0.20), (0.0, 0.12)) + curve((0.0, 0.12), (0.04, 0.10), (0.10, 0.20), (0.17, 0.155)) + curve((0.17, 0.155), (0.17, 0.10), (0.09, 0.06), (0.10, 0.03)) + curve((0.10, -0.03), (0.09, -0.06), (0.14, -0.09), (0.15, -0.125)) + curve((0.15, -0.125), (0.08, -0.16), (0.04, -0.10), (0.0, -0.12)) + curve((0.0, -0.12), (-0.08, -0.20), (-0.24, -0.20), (-0.24, 0.0))
    p.poly([at(*q) for q in body], 150)
    p.line([at(*q) for q in body], 0.012, 255)
    guard = [(-0.12, 0.05), (0.0, 0.085), (0.09, 0.06), (0.09, -0.05), (0.0, -0.085), (-0.10, -0.06)]
    p.poly([at(*q) for q in guard], 225)
    p.poly([at(*q) for q in ((0.06, 0.020), (0.56, 0.015), (0.56, -0.015), (0.06, -0.020))], 235)
    p.poly([at(*q) for q in ((0.55, 0.018), (0.60, 0.042), (0.70, 0.030), (0.70, -0.020), (0.55, -0.018))], 255)
    for i in range(6):
        p.dot(*at(0.59 + 0.018 * i, 0.052), 0.008, 255)
    for i in range(11):
        x = 0.13 + 0.42 * (1 - 0.84 ** i) / (1 - 0.84 ** 11)
        p.line([at(0.68 - x, 0.016), at(0.68 - x, -0.016)], 0.004, 110)
    for x in (-0.085, -0.02, 0.045):
        p.line([at(x, 0.034), at(x, -0.034)], 0.020, 70)
    for x, y in ((-0.13, -0.09), (-0.08, -0.115)):
        p.dot(*at(x, y), 0.014, 255)
    p.save("guitar", 0.5)


def quaver(double=False):
    p = Pic()
    heads = [(0.26, 0.74), (0.68, 0.68)] if double else [(0.40, 0.74)]
    for x, y in heads:
        p.poly([(x + 0.12 * math.cos(a) * math.cos(-0.4) - 0.085 * math.sin(a) * math.sin(-0.4), y + 0.12 * math.cos(a) * math.sin(-0.4) + 0.085 * math.sin(a) * math.cos(-0.4)) for a in [TAU * i / 40 for i in range(40)]], 255)
        p.line([(x + 0.105, y - 0.02), (x + 0.105, y - 0.52)], 0.028, 255)
    if double:
        p.poly([(0.351, 0.20), (0.799, 0.14), (0.799, 0.25), (0.351, 0.31)], 255)
    else:
        taper(p, curve((0.505, 0.23), (0.54, 0.40), (0.76, 0.40), (0.66, 0.62)), 0.10, 0.012, 255)
    p.save("beam" if double else "quaver", 0.6)


def pick():
    p = Pic()
    rim = curve((0.5, 0.88), (0.36, 0.84), (0.10, 0.34), (0.20, 0.22)) + curve((0.20, 0.22), (0.34, 0.10), (0.66, 0.10), (0.80, 0.22)) + curve((0.80, 0.22), (0.90, 0.34), (0.64, 0.84), (0.5, 0.88))
    p.poly(rim, 170)
    p.line(rim, 0.018, 255)
    star = [(0.5 + (0.16 if i % 2 == 0 else 0.07) * math.sin(TAU * i / 10), 0.42 - (0.16 if i % 2 == 0 else 0.07) * math.cos(TAU * i / 10)) for i in range(10)]
    p.poly(star, 255)
    p.save("pick", 0.4)


# --- Run with the Wind ----------------------------------------------------------------------
def runner(f, jersey=False):
    """A long-distance runner in silhouette, facing right, one full stride; or only his jersey."""
    p, ph = Pic(), f / N

    def key(vals, t):
        """Smooth loop through evenly spaced angles."""
        n = len(vals)
        x = (t % 1) * n
        i, s = int(x), x - int(x)
        a, b, c, d = (vals[(i + k) % n] for k in (-1, 0, 1, 2))
        return b + 0.5 * s * (c - a + s * (2 * a - 5 * b + 4 * c - d + s * (3 * (b - c) + d - a)))
    # Degrees from straight down, forward positive. Landing, under the hip, toe-off, recovery.
    thigh = [32, 14, -8, -24, -14, 18, 48, 50]
    knee = [14, 34, 24, 12, 78, 112, 88, 34]
    arm = [-46, -30, 0, 26, 38, 22, -8, -34]

    def limb(x, y, parts, w, v):
        for ln, ang, w0, w1 in parts:
            a = math.radians(ang)
            x1, y1 = x + ln * math.sin(a), y + ln * math.cos(a)
            if jersey and w0 != 0.044:
                break
            taper(p, [(x, y), ((x + x1) / 2, (y + y1) / 2), (x1, y1)], w0 * w, w1 * w, v)
            p.dot(x, y, w0 * w / 2, v)
            p.dot(x1, y1, w1 * w / 2, v)
            x, y = x1, y1
        return x, y
    bob = 0.018 * math.cos(2 * TAU * (ph - 0.42))
    hx, hy = 0.48, 0.50 + bob
    sx, sy = hx + 0.045, hy - 0.215
    for off, v in ((0.5, 150), (0.0, 255)):       # far side first, dimmer
        t = ph + off
        th, kn = key(thigh, t), key(knee, t)
        foot = th - kn + 82 - 26 * max(0, math.sin(TAU * (t - 0.30)))
        limb(hx, hy, [(0.195, th, 0.080, 0.056), (0.195, th - kn, 0.054, 0.030), (0.065, foot, 0.030, 0.022)], 1, v)
        ar = key(arm, t)
        if off:
            limb(sx, sy, [(0.115, ar, 0.042, 0.034), (0.105, ar + 92, 0.032, 0.024)], 1, v)
    taper(p, [(hx, hy + 0.015), (hx + 0.022, hy - 0.11), (sx, sy)], 0.088, 0.105, 255)
    p.dot(sx, sy, 0.045, 255)
    if jersey:
        limb(sx, sy + 0.01, [(0.090, key(arm, ph), 0.044, 0.042)], 1, 255)
        p.save(f"jersey_{f:02d}", 0.05)
        return p.a
    p.line([(sx, sy), (sx + 0.022, sy - 0.07)], 0.036, 255)
    p.dot(sx + 0.034, sy - 0.108, 0.050, 255)
    p.poly([(sx + 0.075, sy - 0.135), (sx + 0.03, sy - 0.172), (sx - 0.02, sy - 0.150), (sx - 0.030, sy - 0.085), (sx + 0.02, sy - 0.07)], 255)
    for i in range(3):                             # hair in the wind
        taper(p, [(sx + 0.02, sy - 0.140 + 0.018 * i), (sx - 0.040, sy - 0.142 + 0.020 * i + 0.006 * math.sin(TAU * ph * 2 + i))], 0.034, 0.006, 255)
    ar = key(arm, ph)
    limb(sx, sy + 0.01, [(0.120, ar, 0.044, 0.034), (0.110, ar + 95, 0.032, 0.024)], 1, 255)
    # Clear the jersey's place, so its own colour shows there.
    only = runner(f, True)
    p.a = story_art.Image.composite(story_art.Image.new("L", p.a.size, 0), p.a, only)
    p.save(f"runner_{f:02d}", 0.12)


def flower(name, petals, notch, wide, heart):
    p = Ink()
    for i in range(petals):
        a = TAU * i / petals

        def at(r, s):
            return (0.5 + r * math.cos(a) - s * math.sin(a), 0.5 + r * math.sin(a) + s * math.cos(a))
        rim = [at(0.05, 0.0)] + [at(0.10 + 0.34 * k / 12, wide * math.sin(math.pi * min(1, 0.15 + 0.62 * k / 12))) for k in range(13)]
        tip = [at(0.44 + 0.03 * (1 - (k / 3 - 1) ** 2) + notch * (1 if k % 2 else -1), wide * 0.68 * (1 - k / 3)) for k in range(1, 6)]
        low = [at(0.10 + 0.34 * k / 12, -wide * math.sin(math.pi * min(1, 0.15 + 0.62 * k / 12))) for k in range(12, -1, -1)]
        p.poly(rim + tip + low, 165 + 35 * (i % 2))
        for k in (-1, 0, 1):
            p.line([at(0.10, 0), at(0.28, wide * 0.40 * k), at(0.41, wide * 0.55 * k)], 0.004, 105)
        p.line(rim + tip + low, 0.007, 245)
    p.dot(0.5, 0.5, heart, 255)
    for i in range(12):
        p.dot(0.5 + heart * 0.75 * math.cos(TAU * i / 12), 0.5 + heart * 0.75 * math.sin(TAU * i / 12), 0.009, 120)
    p.save(name, 0.4)


def dog(f):
    """A curly-tailed dog asleep on the boards, breathing: chin on its paws, one ear twitching."""
    p, ph = Ink(), TAU * f / 8
    up = 0.012 * math.sin(ph)
    # Tail, rolled over the back; then the body, the haunch and the legs.
    p.line([(0.20 + 0.095 * (1 - i / 34) * math.cos(-1.2 - i * 0.20), 0.50 + 0.095 * (1 - i / 34) * math.sin(-1.2 - i * 0.20)) for i in range(26)], 0.060, 205)
    p.poly(curve((0.13, 0.76), (0.10, 0.50 - up), (0.34, 0.46 - up * 1.6), (0.50, 0.50 - up)) + curve((0.50, 0.50 - up), (0.66, 0.50), (0.72, 0.62), (0.70, 0.77)), 185)
    p.poly([(0.25 + 0.125 * math.cos(TAU * i / 40), 0.665 + 0.110 * math.sin(TAU * i / 40)) for i in range(40)], 215)
    p.line([(0.22, 0.765), (0.42, 0.768)], 0.050, 235)
    p.line([(0.60, 0.762), (0.93, 0.766)], 0.050, 235)
    # Head.
    hy = 0.635 + up * 0.4
    p.poly([(0.735 + 0.115 * math.cos(TAU * i / 40), hy + 0.100 * math.sin(TAU * i / 40)) for i in range(40)], 230)
    p.poly(curve((0.78, hy - 0.03), (0.86, hy - 0.02), (0.93, hy + 0.02), (0.925, hy + 0.065)) + curve((0.925, hy + 0.065), (0.88, hy + 0.10), (0.80, hy + 0.10), (0.76, hy + 0.09)), 250)
    twitch = 0.014 * max(0, math.sin(ph * 2 + 1)) ** 4
    for x, v in ((0.665, 205), (0.755, 245)):
        p.poly([(x - 0.045, hy - 0.060), (x + 0.005 - twitch, hy - 0.170), (x + 0.050, hy - 0.070)], v)
        p.poly([(x - 0.018, hy - 0.075), (x + 0.005 - twitch, hy - 0.135), (x + 0.026, hy - 0.080)], 120)
    p.line([(0.775 + 0.010 * k, hy + 0.002 + 0.0035 * (4 - (k - 2) ** 2)) for k in range(5)], 0.009, 15)
    p.dot(0.922, hy + 0.034, 0.017, 15)
    p.line([(0.915, hy + 0.066), (0.865, hy + 0.074)], 0.006, 60)
    for a, b in (((0.36, 0.70), (0.375, 0.60)), ((0.60, 0.74), (0.625, 0.66))):
        p.line([a, b], 0.007, 120)
    p.save(f"dog_{f:02d}", 0.0)


def leaf(f):
    p, r = Pic(), TAU * f / 8
    fold = math.cos(r)
    for s, v in ((-1, 150), (1, 220)):
        w = 0.17 * s * (0.35 + 0.65 * abs(math.cos(r + s * 0.5)))
        p.poly(curve((0.14, 0.5), (0.34, 0.5 + w * 1.5), (0.66, 0.5 + w * 1.4), (0.88, 0.5 - 0.05 * fold)) + [(0.14, 0.5)], v)
    p.line([(0.06, 0.5 + 0.03 * fold), (0.14, 0.5), (0.5, 0.5 - 0.02 * fold), (0.88, 0.5 - 0.05 * fold)], 0.010, 255)
    p.save(f"leaf_{f:02d}", 0.3)


# --- Canaria's Song -------------------------------------------------------------------------
def canary(f):
    """A small songbird flying right, one wingbeat."""
    p, ph = Pic(), TAU * f / N
    lift = math.cos(ph)
    dy = 0.02 * math.sin(ph)
    body = [(0.5 + 0.17 * math.cos(a) * (1 if math.cos(a) > 0 else 1.25), 0.53 + dy + 0.070 * math.sin(a) - 0.02 * math.cos(a)) for a in [TAU * i / 50 for i in range(50)]]
    for k in range(-2, 3):                        # tail
        taper(p, [(0.33, 0.55 + dy), (0.12, 0.58 + dy + 0.022 * k)], 0.03, 0.022, 160)

    def wing(back, v):
        root = (0.51 - 0.02 * back, 0.50 + dy)
        n = 8
        for i in range(n):
            s = i / (n - 1)
            reach = 0.20 + 0.18 * (1 - s) ** 0.7
            a = -(lift * 1.12 + 0.12) + (s - 0.1) * 0.75 * (1 if lift > -0.3 else -0.9)
            back_sweep = 0.10 + 0.20 * s
            tip = (root[0] - back_sweep - 0.03 * back, root[1] + reach * math.sin(a) * (0.94 if back else 1))
            mid = (root[0] + 0.05 - 0.10 * s, root[1] + reach * 0.62 * math.sin(a))
            taper(p, curve(root, mid, mid, tip), 0.052, 0.020, v - 9 * i)
            p.line(curve(root, mid, mid, tip), 0.003, min(255, v + 40))
    wing(1, 130)
    p.poly(body, 225)
    p.dot(0.665, 0.475 + dy, 0.062, 240)
    p.poly([(0.715, 0.455 + dy), (0.775, 0.485 + dy), (0.715, 0.505 + dy)], 255)
    wing(0, 205)
    p.save(f"canary_{f:02d}", 0.45)


def drifter():
    """A small Unknown: a smooth bead with two blades and one eye."""
    p = Ink()
    for s in (-1, 1):
        p.poly(curve((0.5, 0.5 + s * 0.05), (0.62, 0.5 + s * 0.20), (0.80, 0.5 + s * 0.34), (0.95, 0.5 + s * 0.38)) + curve((0.95, 0.5 + s * 0.38), (0.80, 0.5 + s * 0.22), (0.74, 0.5 + s * 0.08), (0.62, 0.5)), 175)
    p.poly([(0.44 + 0.22 * math.cos(a), 0.5 + 0.17 * math.sin(a)) for a in [TAU * i / 50 for i in range(50)]], 225)
    p.poly([(0.42 + 0.17 * math.cos(a), 0.46 + 0.10 * math.sin(a)) for a in [TAU * i / 50 for i in range(50)]], 255)
    p.line([(0.60, 0.40), (0.66, 0.50), (0.60, 0.60)], 0.010, 90)
    p.dot(0.36, 0.5, 0.075, 20)
    p.save("drifter", 0.4)


def feather(f):
    p, r = Pic(), TAU * f / 8
    b = 0.10 * math.sin(r)
    spine = curve((0.10, 0.62), (0.35, 0.56 + b), (0.65, 0.46 - b), (0.92, 0.36))
    for s in (-1, 1):
        edge = []
        for i, (x, y) in enumerate(spine):
            t = i / (len(spine) - 1)
            w = 0.095 * math.sin(math.pi * min(1, max(0, (t - 0.12) / 0.88)) ** 0.75) * (0.55 + 0.45 * abs(math.cos(r + s * 0.6)))
            edge.append((x - 0.25 * w * 0.6, y + s * w))
            if i % 2 and w > 0.01:
                p.line([(x, y), (x - 0.045, y + s * w)], 0.0035, 235)
        p.poly(edge + spine[::-1], 125)
    p.line(spine, 0.007, 255)
    p.save(f"feather_{f:02d}", 0.45)


def clef():
    p = Pic()
    pts = [(0.52, 0.56), (0.44, 0.60), (0.44, 0.50), (0.56, 0.47), (0.62, 0.57), (0.54, 0.67), (0.40, 0.66), (0.33, 0.54), (0.40, 0.42), (0.54, 0.30), (0.60, 0.17), (0.54, 0.07), (0.47, 0.18), (0.49, 0.36), (0.53, 0.60), (0.56, 0.80), (0.50, 0.91), (0.41, 0.87)]
    out = []
    for i in range(len(pts) - 1):
        a, b, c, d = pts[max(i - 1, 0)], pts[i], pts[i + 1], pts[min(i + 2, len(pts) - 1)]
        for j in range(10):
            s = j / 10
            out.append(tuple(b[k] + 0.5 * s * (c[k] - a[k] + s * (2 * a[k] - 5 * b[k] + 4 * c[k] - d[k] + s * (3 * (b[k] - c[k]) + d[k] - a[k]))) for k in (0, 1)))
    p.line(out, 0.030, 255)
    p.dot(0.42, 0.86, 0.040, 255)
    p.save("clef", 0.6)


if __name__ == "__main__":
    into("asphyxia")
    for i in range(8):
        blot(i)
    petal(), rose()
    into("dream-lantern")
    blossom(), knot()
    into("climbers-high")
    guitar(), quaver(), quaver(True), pick()
    into("run-with-the-wind")
    for i in range(N):
        runner(i)
    for i in range(8):
        leaf(i), dog(i)
    flower("cosmos", 8, 0.018, 0.125, 0.055), flower("hydrangea", 4, 0.0, 0.20, 0.028), flower("nanohana", 5, 0.012, 0.15, 0.075)
    into("canarias-song")
    for i in range(N):
        canary(i)
    for i in range(8):
        feather(i)
    quaver(), clef(), drifter(), petal()
