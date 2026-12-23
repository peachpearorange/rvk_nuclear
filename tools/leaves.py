"""Draws the sheet of leaves that trees are made of.

usage: python tools/leaves.py   (writes assets/textures/leaves.png)
Top: birch and poplar, willow; both grey, the tree gives the colour. Bottom: rowan with berries, spruce, lupin in seed and in flower.
Every sprig grows from the middle of the lower edge of its piece.
"""
import math, random
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt

random.seed(4)
K = 3  # drawn larger, then shrunk
sheet = Image.new("RGBA", (1024 * K, 1024 * K))
draw = ImageDraw.Draw(sheet)

class Piece:
    def __init__(self, x, y, w, h): self.x, self.y, self.w, self.h = x, y, w, h
    def at(self, p): return ((self.x + self.w / 2 + p[0]) * K, (self.y + self.h - 4 - p[1]) * K)
    def poly(self, pts, c): draw.polygon([self.at(p) for p in pts], fill=(*c, 255))
    def line(self, a, b, w, c): draw.line([self.at(a), self.at(b)], fill=(*c, 255), width=round(w * K))
    def leaf(self, o, a, l, w, c, teeth=0, fat=.4):
        """From o in direction a (radians from up), l long and w wide, widest at `fat` of the way."""
        d, s = (math.sin(a), math.cos(a)), (math.cos(a), -math.sin(a))
        n = 16
        side = lambda k: [(o[0] + d[0] * l * t + s[0] * k * b, o[1] + d[1] * l * t + s[1] * k * b) for t, b in [(i / n, w / 2 * (math.sin(math.pi * (i / n) ** (math.log(.5) / math.log(fat))) ** .8) * (1 - teeth * (i % 2))) for i in range(n + 1)]]
        L, R = side(1), side(-1)
        dark = tuple(int(v * .82) for v in c)
        self.poly(L + R[::-1], c); self.poly(R + [o], dark)
        self.line(o, (o[0] + d[0] * l * .93, o[1] + d[1] * l * .93), 1.3, tuple(int(v * .68) for v in c))

def shade(c, lo=.72, hi=1.08):
    k = random.uniform(lo, hi); return tuple(min(255, int(v * k)) for v in c)
def twig(p, a, l, c, steps=9, bend=.0):
    """A crooked twig; gives points along it with their direction."""
    x, y = p; out = []
    for i in range(steps):
        out.append((x, y, a)); a += bend + random.uniform(-.09, .09)
        n = (x + math.sin(a) * l / steps, y + math.cos(a) * l / steps); q.line((x, y), n, 3.4 * (1 - i / steps) + 1.2, c); x, y = n
    return out + [(x, y, a)]
def sprig(leaf, every, more=1):
    """A twig that forks, with leaves on all of it."""
    pts = twig((0, 0), 0, 400, (120, 110, 100), 12)
    ends = [pts]
    for i, s in ((2, -1), (3, 1), (5, -1), (6, 1), (8, -1), (9, 1)):
        x, y, a = pts[i]; ends.append(twig((x, y), a + s * random.uniform(.75, 1.05), 235 - i * 13, (120, 110, 100), 7, -s * .04))
    for t in ends:
        for (x, y, a), (x2, y2, _) in zip(t[1:], t[2:] + t[-1:]):
            for s in (-1, 1):
                for m in range(more):
                    if random.random() < every: leaf((x + (x2 - x) * m / more, y + (y2 - y) * m / more), a + s * random.uniform(.5, 1.35))
        leaf(t[-1][:2], t[-1][2])

q = Piece(0, 0, 512, 512)
sprig(lambda o, a: q.leaf(o, a, random.uniform(27, 42), random.uniform(20, 29), shade((235, 235, 225), .6), .12, .36), .85, 2)
q = Piece(512, 0, 512, 512)
sprig(lambda o, a: q.leaf(o, a * .9, random.uniform(62, 92), random.uniform(17, 23), shade((235, 235, 228)), 0, .45), 1)

q = Piece(0, 512, 512, 512)
def feather(o, a, l):
    c = shade((98, 118, 60), .75, 1.12); d = (math.sin(a), math.cos(a))
    if random.random() < .04: c = shade((168, 110, 48))
    q.line(o, (o[0] + d[0] * l, o[1] + d[1] * l), 2, (90, 80, 50))
    for i in range(1, 7):
        for s in (-1, 1): q.leaf((o[0] + d[0] * l * i / 6.6, o[1] + d[1] * l * i / 6.6), a + s * 1.05, l * .36, l * .125, c, .12)
    q.leaf((o[0] + d[0] * l, o[1] + d[1] * l), a, l * .33, l * .12, c, .12)
pts = twig((0, 0), 0, 300, (95, 85, 75), 8)
for i, (x, y, a) in enumerate(pts[1:]):
    for s in (-1, 1): feather((x, y), a + s * random.uniform(.6, 1.35), random.uniform(120, 165))
feather(pts[-1][:2], 0, 140)
for x, y in ((-95, 250), (80, 330), (10, 190), (120, 170)):
    for _ in range(34):
        r, a = 38 * math.sqrt(random.random()), random.uniform(0, 6.3); cx, cy = q.at((x + r * math.cos(a), y + r * .7 * math.sin(a))); b = 6.5 * K
        draw.ellipse([cx - b, cy - b, cx + b, cy + b], fill=(*shade((196, 44, 24), .7, 1.1), 255)); draw.ellipse([cx - b * .4, cy - b * .6, cx, cy - b * .2], fill=(235, 120, 90, 255))

q = Piece(512, 512, 256, 512)
def needles(o, a, l, n):
    d = (math.sin(a), math.cos(a)); q.line(o, (o[0] + d[0] * l, o[1] + d[1] * l), 3, (125, 95, 75))
    for i in range(n):
        t = i / n
        for s in (-1, 1):
            b = a + s * random.uniform(.45, .95); p = (o[0] + d[0] * l * t, o[1] + d[1] * l * t); m = random.uniform(15, 22) * (1 - .35 * t)
            q.line(p, (p[0] + math.sin(b) * m, p[1] + math.cos(b) * m), 2.4, shade((225, 232, 222), .6, 1.1))
for i in range(13):
    y = 25 + i * 34; w = 128 * math.sin(math.pi * min(1, (i + 3.2) / 16.5)) ** .8
    for s in (-1, 1): needles((0, y + s * 7), s * random.uniform(.85, 1.02), w, 24)
needles((0, 0), 0, 480, 90)

def whorl(o, r):
    for i in range(9):
        a = -2.0 + i * .5 + random.uniform(-.1, .1); q.leaf(o, a, r * random.uniform(.8, 1.05), r * .24, shade((104, 122, 72), .7, 1.1), 0, .62)
def spike(x, top, long, c):
    q.line((x * .3, 30), (x, top), 3, (110, 100, 66))
    for i in range(16):
        for s in (-1, 0, 1): q.leaf((x + s * 2, top - 6 - i / 16 * long), s * .8, 5 + 5 * min(1, i / 7) * (1.5 if c[2] > 99 else 1), 4.5, shade(c))
for y, bloom in ((512, False), (768, True)):
    q = Piece(768, y, 256, 256)
    for x, y, r in ((-78, 50, 48), (80, 58, 48), (-48, 92, 50), (50, 100, 48), (0, 66, 52)):
        q.line((0, 6), (x, y), 3, (92, 100, 62)); whorl((x, y), r)
    for x, top in ((4, 246), (-44, 200), (48, 208)): spike(x, top, 92 if bloom and x == 4 else 72, (112, 92, 186) if bloom and x == 4 else (118, 102, 76))

px = np.asarray(sheet.resize((1024, 1024), Image.BOX)).astype(float)
big = np.asarray(sheet).astype(float); a = big[..., 3:] / 255
# The colour beside a leaf carries on past its edge, or there would be dark rims.
rgb = (big[..., :3] * a).reshape(1024, K, 1024, K, 3).sum((1, 3)); w = a.reshape(1024, K, 1024, K, 1).sum((1, 3))
rgb /= np.maximum(w, 1e-6); near = distance_transform_edt(w[..., 0] == 0, return_distances=False, return_indices=True)
out = np.dstack([rgb[near[0], near[1]], px[..., 3]]).round().astype(np.uint8)
path = Path(__file__).resolve().parent.parent / "assets/textures/leaves.png"
Image.fromarray(out, "RGBA").save(path, optimize=True)
for n, (x, y, w, h) in dict(leaf=(0, 0, 512, 512), willow=(512, 0, 512, 512), rowan=(0, 512, 512, 512), spruce=(512, 512, 256, 512), lupin=(768, 512, 256, 256)).items():
    print(n, "covers %.2f" % (out[y:y + h, x:x + w, 3].mean() / 255))
print(path.stat().st_size // 1024, "KB")
