"""Turn a public elevation model into what stands on the horizon: Esja, Akrafjall, Skarðsheiði, Reykjanes.

usage: python tools/bake_land.py <cache_dir>   (needs: numpy scipy pillow)

Output: assets/city/land.bin
  A ring: u16 directions, u16 rows, f32 distance of each row in metres, then i16 heights in half metres, row by row.
  Direction 0 is north and they run clockwise.
  Esja, finer: u16 first direction, u16 directions, u16 first row, u16 rows, all counted in squares of the ring,
  u16 parts per direction, u16 parts per row, then heights likewise. -32768 can't be seen from the city.
  Heights are lowered by the curve of the Earth and raised RAISE times far away; the sea is -6.
"""
import math, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np
from PIL import Image
from scipy import ndimage

LON0, LAT0, FAR = -21.9325, 64.1435, 45000  # the same origin as bake_city.py
AROUND = 1024
ROWS = np.r_[np.geomspace(1350, 6000, 16, endpoint=False), np.arange(6000, 28000, 400), np.geomspace(28000, FAR, 20)]
# Esja, in directions and rows of the ring, and how finely it is split.
D0, D1, R0, R1, PER_D, PER_R = 24, 216, 26, 71, 3, 8
# A screen shows a wide view on a small surface, so mountains look half as high as they do to someone standing there.
RAISE = 1.6
cache = Path(sys.argv[1]); cache.mkdir(parents=True, exist_ok=True)
KX, KY = 111412.8 * math.cos(math.radians(LAT0)) - 93.5 * math.cos(math.radians(3 * LAT0)), 111132.9 - 559.8 * math.cos(math.radians(2 * LAT0))

# Copernicus DEM GLO-30: a pixel is 2" by 1", and here heights are above the sea.
def get(t):
    name = f"Copernicus_DSM_COG_10_N{t[0]}_00_W0{t[1]}_00_DEM"
    f = cache / f"{name}.tif"
    if not f.exists():
        subprocess.run(["curl", "-sSf", "--retry", "3", "-m", "300", "-o", f, f"https://copernicus-dem-30m.s3.amazonaws.com/{name}/{name}.tif"], check=True)
    return np.array(Image.open(f)).astype("f4")
with ThreadPoolExecutor(4) as p: a, b, c, d = p.map(get, [(64, 23), (64, 22), (63, 23), (63, 22)])
H = np.block([[a, b], [c, d]])
def pixel(x, y): return (65 - LAT0 - y / KY) * 3600 - .5, (x / KX + LON0 + 23) * 1800 - .5
yy, xx = np.indices(H.shape, "f4")
r = np.hypot((xx / 1800 - 23 - LON0) * KX, (65 - LAT0 - yy / 3600) * KY)
# The model has roofs in it. The suburbs stand on the ground.
H = np.where(r < 9000, ndimage.grey_opening(H, (5, 3)), H)
# Anything smaller than an islet is noise.
label, n = ndimage.label(H > 1)
land = np.isin(label, 1 + np.flatnonzero(ndimage.sum(H > 1, label, range(1, n + 1)) > 100))
far = np.clip((r - 6000) / 5000, 0, 1)
H = np.where(land, np.maximum(H, 1.5) * (1 + (RAISE - 1) * far * far * (3 - 2 * far)) - .87 * r ** 2 / 12742000, -6).astype("f4")
def height(x, y): return ndimage.map_coordinates(H, pixel(x, y), order=1)

a, r = np.meshgrid(np.arange(AROUND) / AROUND * 2 * math.pi, ROWS)
ring = height(r * np.sin(a), r * np.cos(a))
def split(v, n): return np.r_[(v[:-1, None] + (v[1:] - v[:-1])[:, None] * np.arange(n) / n).ravel(), v[-1]]
a, r = np.meshgrid(split(np.arange(D0, D1 + 1.), PER_D) / AROUND * 2 * math.pi, split(ROWS[R0:R1 + 1], PER_R))
x, y = r * np.sin(a), r * np.cos(a)
esja = height(x, y)
# Its rim lies along the edges of the ring's squares.
for part, whole, n in [(esja[0], ring[R0, D0:D1 + 1], PER_D), (esja[-1], ring[R1, D0:D1 + 1], PER_D), (esja[:, 0], ring[R0:R1 + 1, D0], PER_R), (esja[:, -1], ring[R0:R1 + 1, D1], PER_R)]:
    part[:] = split(whole, n)
# What can be seen from high up anywhere in the city.
seen = np.zeros(esja.shape, bool)
for ex in (-2000, 0, 2000):
    for ey in (-2000, 0, 2000):
        clear = np.full(esja.shape, np.inf)
        for t in np.linspace(.3, .995, 140):
            clear = np.minimum(clear, 120 + (esja - 120) * t - height(ex + (x - ex) * t, ey + (y - ey) * t))
        seen |= clear > -15
seen = ndimage.binary_dilation(seen, iterations=3)
seen[[0, -1]] = seen[:, [0, -1]] = True
half = lambda h: np.round(h * 2).astype("<i2")
out = Path(__file__).resolve().parent.parent / "assets/city/land.bin"
out.write_bytes(np.array([AROUND, len(ROWS)], "<u2").tobytes() + ROWS.astype("<f4").tobytes() + half(ring).tobytes()
    + np.array([D0, D1 - D0, R0, R1 - R0, PER_D, PER_R], "<u2").tobytes() + np.where(seen, half(esja), -32768).astype("<i2").tobytes())
print(out.stat().st_size, "bytes,", len(ROWS), "rows, Esja", ROWS[R0], "to", ROWS[R1], "m", esja.shape, "highest", esja.max(), f"{seen.mean():.0%} seen")
