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
def lily(f):
    """A red spider lily opening: thin petals that curl right back, and long stamens."""
    p, u = Pic(), (f + 1) / N
    o = 1 - (1 - u) ** 2
    cx, cy = 0.5, 0.56
    for i in range(12):
        # Each petal leaves the heart steeply, then rolls outward and back on itself.
        side = (i - 5.5) / 5.5
        way = 1 if side > 0 else -1
        a = -math.pi / 2 + side * (0.25 + 0.95 * o)
        own = random.Random(i * 7 + 2).random()
        ln, curl = (0.17 + 0.30 * o) * (0.72 + 0.42 * own), way * o * (3.0 + 2.2 * ((i * 5) % 12) / 12)
        x, y, pts = cx, cy, [(cx, cy)]
        for k in range(30):
            s = (k + 0.5) / 30
            b = a + curl * s ** 2.3
            x, y = x + ln / 30 * math.cos(b), y + ln / 30 * math.sin(b)
            pts.append((x, y))
        taper(p, pts[:16], 0.010, 0.030, 135)
        taper(p, pts[15:], 0.030, 0.004, 185)
        p.line(pts, 0.003, 255)
    for i in range(14):
        side = (i - 6.5) / 6.5
        ln = 0.42 * o * (0.8 + 0.2 * math.cos(i * 2.1))
        a = -math.pi / 2 + side * 1.35 * (0.3 + 0.7 * o)
        end = (cx + math.cos(a) * ln, cy + math.sin(a) * ln * 0.85 - 0.05 * o * abs(side))
        pts = curve((cx, cy), (cx + math.cos(a) * ln * 0.6, cy + math.sin(a) * ln * 0.3), (cx + math.cos(a) * ln * 0.95, cy + math.sin(a) * ln * 0.6), end)
        p.line(pts, 0.0035, 220)
        if o > 0.4:
            p.dot(end[0], end[1], 0.008, 255)
    taper(p, curve((cx, cy), (cx + 0.01, 0.7), (cx - 0.015, 0.85), (cx, 0.99)), 0.014, 0.010, 130)
    p.save(f"lily_{f:02d}", 0.6)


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
    p = Pic()
    pts = curve((0.12, 0.62), (0.35, 0.25), (0.7, 0.25), (0.88, 0.55))
    taper(p, pts[:13], 0.02, 0.20, 170)
    taper(p, pts[12:], 0.20, 0.01, 200)
    p.line(pts, 0.008, 255)
    p.save("petal", 0.5)


# --- Dream Lantern --------------------------------------------------------------------------
def lantern():
    p = Pic()
    for i in range(24):
        y0, y1 = 0.2 + 0.56 * i / 24, 0.2 + 0.56 * (i + 1) / 24
        w = [0.14 + 0.13 * math.sin(math.pi * (y - 0.2) / 0.56) ** 0.6 for y in (y0, y1)]
        v = 90 + 130 * (i / 24) ** 1.5
        p.poly([(0.5 - w[0], y0), (0.5 + w[0], y0), (0.5 + w[1], y1 + 0.003), (0.5 - w[1], y1 + 0.003)], v)
    for i in range(1, 9):
        y = 0.2 + 0.56 * i / 9
        w = 0.14 + 0.13 * math.sin(math.pi * (y - 0.2) / 0.56) ** 0.6
        p.line([(0.5 + w * k / 10, y + 0.018 * (1 - (k / 10) ** 2)) for k in range(-10, 11)], 0.006, 245)
    for y, w in ((0.185, 0.15), (0.775, 0.15)):
        p.poly([(0.5 - w, y - 0.018), (0.5 + w, y - 0.018), (0.5 + w, y + 0.018), (0.5 - w, y + 0.018)], 255)
    p.line([(0.5, 0.17), (0.5, 0.07)], 0.008, 220)
    for i in range(5):
        p.line([(0.46 + 0.02 * i, 0.80), (0.45 + 0.025 * i, 0.93)], 0.006, 200)
    p.save("lantern", 0.6)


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
def plane(f):
    """A paper plane flying right, rolling once."""
    p, r = Pic(), TAU * f / N
    pts3 = {"nose": (0.44, 0, 0), "l": (-0.34, 0.30, 0.03), "r": (-0.34, -0.30, 0.03), "keel": (-0.32, 0, -0.14), "in_l": (-0.36, 0.05, 0.03), "in_r": (-0.36, -0.05, 0.03)}

    def at(n):
        x, y, z = pts3[n]
        y, z = y * math.cos(r) - z * math.sin(r), y * math.sin(r) + z * math.cos(r)
        return 0.5 + x * 0.98 + y * 0.10, 0.5 - z * 0.92 - y * 0.42
    for a, b, v in (("in_l", "keel", 110), ("in_r", "keel", 140), ("l", "in_l", 215), ("r", "in_r", 175)):
        p.poly([at("nose"), at(a), at(b)], v)
    for a in ("l", "r", "keel", "in_l", "in_r"):
        p.line([at("nose"), at(a)], 0.006, 255)
    for a, b in (("l", "in_l"), ("r", "in_r"), ("in_l", "keel"), ("in_r", "keel")):
        p.line([at(a), at(b)], 0.006, 255)
    p.save(f"plane_{f:02d}", 0.35)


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
def runner(f):
    """A long-distance runner in silhouette, facing right, one full stride."""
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
    p.line([(sx, sy), (sx + 0.022, sy - 0.07)], 0.036, 255)
    p.dot(sx + 0.034, sy - 0.108, 0.050, 255)
    p.poly([(sx + 0.075, sy - 0.135), (sx + 0.03, sy - 0.172), (sx - 0.02, sy - 0.150), (sx - 0.030, sy - 0.085), (sx + 0.02, sy - 0.07)], 255)
    for i in range(3):                             # hair in the wind
        taper(p, [(sx + 0.02, sy - 0.140 + 0.018 * i), (sx - 0.040, sy - 0.142 + 0.020 * i + 0.006 * math.sin(TAU * ph * 2 + i))], 0.034, 0.006, 255)
    ar = key(arm, ph)
    limb(sx, sy + 0.01, [(0.120, ar, 0.044, 0.034), (0.110, ar + 95, 0.032, 0.024)], 1, 255)
    # The relay sash, shoulder to hip, its end streaming behind.
    tail = [(hx - 0.045 - 0.20 * s, hy - 0.03 + 0.05 * s + 0.030 * s * math.sin(9 * s - TAU * ph * 2)) for s in [i / 16 for i in range(17)]]
    taper(p, tail, 0.022, 0.012, 200)
    p.save(f"runner_{f:02d}", 0.12)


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
    for i in range(N):
        lily(i)
    for i in range(8):
        blot(i)
    petal()
    into("dream-lantern")
    lantern(), knot()
    into("climbers-high")
    for i in range(N):
        plane(i)
    quaver(), quaver(True), pick()
    into("run-with-the-wind")
    for i in range(N):
        runner(i)
    for i in range(8):
        leaf(i)
    into("canarias-song")
    for i in range(N):
        canary(i)
    for i in range(8):
        feather(i)
    quaver(), clef()
