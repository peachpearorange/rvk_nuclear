"""Turn real building footprints into the suburbs east and south of the map, which can only be seen from afar.

usage: python tools/bake_suburbs.py <cache_dir>   (needs: numpy pyarrow pyproj shapely)

Overture Maps publishes OpenStreetMap's buildings in files that can be read a piece at a time.

Output: assets/city/suburbs.bin, for each building
  u8 storeys, u8 1 if the roof is pitched, u8 corners, then i16 x and y of each in eighths of a metre from MID,
  counter-clockwise, y north.
"""
import io, re, struct, sys, urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np, pyarrow as pa, pyarrow.compute as pc, pyarrow.parquet as pq, pyproj, shapely
from shapely.geometry.polygon import orient

LON0, LAT0 = -21.9325, 64.1435
MX0, MY0, MX1, MY1 = -1300, -2100, 2300, 1380  # the map, as in bake_city.py
X0, Y0, X1, Y1 = -1300, -5500, 6500, 2600
MID = ((X0 + X1) / 2, (Y0 + Y1) / 2)
URL = "https://overturemaps-us-west-2.s3.amazonaws.com/"
proj = pyproj.Transformer.from_crs(4326, f"+proj=aeqd +lat_0={LAT0} +lon_0={LON0} +datum=WGS84", always_xy=True)
(W, S), (E, N) = proj.transform(X0, Y0, direction="INVERSE"), proj.transform(X1, Y1, direction="INVERSE")

class Remote(io.RawIOBase):
    """A file on the web, read by the range."""
    def __init__(self, key, size): self.key, self.size, self.pos = key, size, 0
    def seekable(self): return True
    def readable(self): return True
    def tell(self): return self.pos
    def seek(self, o, whence=0):
        self.pos = [0, self.pos, self.size][whence] + o
        return self.pos
    def read(self, n=-1):
        end = self.size if n < 0 else min(self.pos + n, self.size)
        if end <= self.pos: return b""
        r = urllib.request.Request(URL + self.key, headers={"Range": f"bytes={self.pos}-{end - 1}"})
        for left in (2, 1, 0):
            try: data = urllib.request.urlopen(r, timeout=30).read(); break
            except OSError:
                if not left: raise
        self.pos += len(data)
        return data

def fetch():
    ls = lambda q: urllib.request.urlopen(URL + q, timeout=30).read().decode()
    release = re.findall(r"<Prefix>release/(2[^/]+)/", ls("?list-type=2&prefix=release/&delimiter=/"))[-1]
    files = re.findall(r"<Key>([^<]+)</Key>.*?<Size>(\d+)", ls(f"?list-type=2&prefix=release/{release}/theme=buildings/type=building/"))
    def groups(f):
        m = pq.ParquetFile(Remote(f[0], int(f[1]))).metadata
        col = {m.schema.column(i).path: i for i in range(m.num_columns)}
        at = lambda g, c: m.row_group(g).column(col["bbox." + c]).statistics
        return f, [g for g in range(m.num_row_groups) if at(g, "xmin").min < E and at(g, "xmax").max > W and at(g, "ymin").min < N and at(g, "ymax").max > S]
    with ThreadPoolExecutor(24) as p: hits = [h for h in p.map(groups, files) if h[1]]
    parts = []
    for f, g in hits:
        t = pq.ParquetFile(Remote(f[0], int(f[1]))).read_row_groups(g, columns=["geometry", "bbox", "height", "num_floors", "class"])
        b = t["bbox"].combine_chunks()
        lt = lambda c, v: pc.less(b.field(c), v)
        gt = lambda c, v: pc.greater(b.field(c), v)
        parts.append(t.filter(pc.and_(pc.and_(lt("xmin", E), gt("xmax", W)), pc.and_(lt("ymin", N), gt("ymax", S)))))
    print("release", release)
    return pa.concat_tables(parts)

cache = Path(sys.argv[1]) / "suburbs.parquet"
if not cache.exists():
    cache.parent.mkdir(parents=True, exist_ok=True); pq.write_table(fetch(), cache)
t = pq.read_table(cache)
out, count, storeys = b"", 0, []
for wkb, h, n, kind in zip(*(t[c].to_pylist() for c in ("geometry", "height", "num_floors", "class"))):
    p = shapely.transform(shapely.from_wkb(wkb), lambda c: np.column_stack(proj.transform(c[:, 0], c[:, 1])))
    p = max(p.geoms, key=lambda q: q.area) if p.geom_type == "MultiPolygon" else p
    x0, y0, x1, y1 = p.bounds; c = p.centroid
    # On the map itself there are better ones. Sheds and garages are too small to be seen.
    outside = lambda x0, y0, x1, y1: x0 > MX1 + 3 or x1 < MX0 - 3 or y0 > MY1 + 3 or y1 < MY0 - 3
    if not outside(x0, y0, x1, y1) or not (X0 < x0 and x1 < X1 and Y0 < y0 and y1 < Y1): continue
    if not (c.x > MX1 or c.y < MY0) or p.area < (60 if np.hypot(c.x, c.y) < 3500 else 90): continue
    box = p.minimum_rotated_rectangle
    house = p.area < 420
    levels = n or (h and max(1, round((h - 1) / 3.1))) or (2 if house or kind in ("industrial", "warehouse", "retail", "commercial") or p.area > 2500 else 4)
    # Houses become rectangles, so that they can have a ridge.
    pitched = house and levels < 5
    q = orient(box if pitched and p.area > .7 * box.area else p.simplify(1.2))
    ring = list(q.exterior.coords)[:-1]
    if len(ring) > 60 or not outside(*q.bounds): continue
    out += struct.pack("<BBB", int(min(levels, 20)), int(pitched and len(ring) == 4), len(ring)) + np.round((np.array(ring) - MID) * 8).astype("<i2").tobytes()
    count += 1; storeys.append(min(levels, 20))
f = Path(__file__).resolve().parent.parent / "assets/city/suburbs.bin"
f.write_bytes(out)
print(count, "buildings,", len(out), "bytes, storeys", np.bincount(np.array(storeys, int)))
