"""Turn a public elevation model into what stands on the horizon: Esja, Akrafjall, Skarðsheiði, Reykjanes.

usage: python tools/bake_land.py <cache_dir>   (needs: numpy scipy pillow)

Output: assets/city/land.bin
  u16 directions, u16 rows, f32 distance of each row in metres, then i16 heights in half metres, row by row.
  Direction 0 is north and they run clockwise. Heights are lowered by the curve of the Earth; the sea is -6.
"""
import math, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np
from PIL import Image
from scipy import ndimage

LON0, LAT0, Z, FAR = -21.9325, 64.1435, 11, 45000  # the same origin as bake_city.py
AROUND = 1024
# Close together where Esja rises.
ROWS = np.r_[np.geomspace(1350, 6000, 16, endpoint=False), np.linspace(6000, 17000, 44, endpoint=False), np.geomspace(17000, FAR, 14)]
cache = Path(sys.argv[1]); cache.mkdir(parents=True, exist_ok=True)

def tile(lon, lat):
    n = 2 ** Z
    return (lon + 180) / 360 * n, (1 - np.arcsinh(np.tan(np.radians(lat))) / math.pi) / 2 * n
KX, KY = 111412.8 * math.cos(math.radians(LAT0)) - 93.5 * math.cos(math.radians(3 * LAT0)), 111132.9 - 559.8 * math.cos(math.radians(2 * LAT0))
(x0, y0), (x1, y1) = [[int(c) for c in tile(LON0 + s * 1.02 * FAR / KX, LAT0 - s * 1.02 * FAR / KY)] for s in (-1, 1)]
def get(t):
    f = cache / f"{t[0]}_{t[1]}.png"
    if not f.exists():
        subprocess.run(["curl", "-sSf", "--retry", "3", "-m", "60", "-o", f, f"https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{Z}/{t[0]}/{t[1]}.png"], check=True)
tiles = [(x, y) for x in range(x0, x1 + 1) for y in range(y0, y1 + 1)]
with ThreadPoolExecutor(8) as p: list(p.map(get, tiles))
H = np.zeros(((y1 - y0 + 1) * 256, (x1 - x0 + 1) * 256), "f4")
for x, y in tiles:
    a = np.array(Image.open(cache / f"{x}_{y}.png").convert("RGB")).astype("f4")
    H[(y - y0) * 256:(y - y0 + 1) * 256, (x - x0) * 256:(x - x0 + 1) * 256] = a @ [256, 1, 1 / 256] - 32768

# Inland heights are above the ellipsoid, 66 m under the sea here. A strip along the shore is right already.
H = np.maximum(H - 66, np.minimum(H, 4))
H = ndimage.median_filter(H, 3)
# Around the fjords the model is also strewn with needles hundreds of metres high.
low = ndimage.grey_opening(H, 25)
yy, xx = np.indices(H.shape, "f4")
ox, oy = tile(LON0, LAT0)
near = np.hypot(xx - (ox - x0) * 256, yy - (oy - y0) * 256) * 2 * KX * 180 / 2 ** Z / 256 < 10600
H = np.where((low < 20) & (H > low + 25) | near & (H > low + 60), low, H)
low = ndimage.grey_opening(H, 61)
H = np.where((low < 12) & (H > low + 60), low, H)
# The sea is full of specks; anything smaller than an islet is one.
land = ndimage.binary_opening(H > 1.5)
label, n = ndimage.label(land)
land = np.isin(label, 1 + np.flatnonzero(ndimage.sum(land, label, range(1, n + 1)) > 150))

a, r = np.meshgrid(np.arange(AROUND) / AROUND * 2 * math.pi, ROWS)
tx, ty = tile(LON0 + r * np.sin(a) / KX, LAT0 + r * np.cos(a) / KY)
at = [(ty - y0) * 256 - .5, (tx - x0) * 256 - .5]
h = ndimage.map_coordinates(np.where(land, H, 0), at, order=1)
h = np.where(ndimage.map_coordinates(land.astype("f4"), at, order=1) > .5, np.maximum(h, 1.5) - .87 * r ** 2 / 12742000, -6)
out = Path(__file__).resolve().parent.parent / "assets/city/land.bin"
out.write_bytes(np.array(h.T.shape, "<u2").tobytes() + ROWS.astype("<f4").tobytes() + np.round(h * 2).astype("<i2").tobytes())
print(out.stat().st_size, "bytes, highest", h.max(), f"{(h > -6).mean():.0%} land")
