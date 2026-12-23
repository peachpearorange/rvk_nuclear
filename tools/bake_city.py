"""Turn OpenStreetMap + ArcticDEM into the compact city files the game embeds.

usage: python tools/bake_city.py <osm_dir> <dsm.npy or 'fetch'>   (needs: numpy scipy shapely pyproj pillow rasterio)

ArcticDEM is a 2 m *surface* model, so it includes rooftops. Masking out the building
footprints and trees and interpolating gives bare ground; roof minus ground gives building height
wherever OSM has no height/levels tag.

Outputs: assets/city/city.json  buildings, roads, water, trees, places
         assets/city/terrain.bin  i16 centimetres, row 0 = south
         assets/city/ground.png   R=road G=paved B=green, row 0 = north
Local frame: x = metres east, y = metres north of the origin.
"""
import glob, json, math, sys
import xml.etree.ElementTree as ET
from pathlib import Path
import numpy as np, pyproj
from PIL import Image, ImageDraw
from scipy import ndimage
from shapely import contains_xy
from shapely.geometry import LineString, Point, Polygon, box
from shapely.ops import linemerge, polygonize, split, unary_union
from shapely.strtree import STRtree

LON0, LAT0 = -21.9325, 64.1435
HX, HY, STEP = 1300, 1380, 5          # half extents, terrain grid spacing
DHX, DHY, DSTEP = 1400, 1500, 2       # DSM raster extents
OUT = Path(__file__).resolve().parent.parent / "assets/city"; OUT.mkdir(parents=True, exist_ok=True)
aeqd = pyproj.CRS.from_proj4(f"+proj=aeqd +lat_0={LAT0} +lon_0={LON0} +datum=WGS84")
proj = pyproj.Transformer.from_crs(4326, aeqd, always_xy=True)
world = box(-HX, -HY, HX, HY)

def fetch_dsm():
    import rasterio
    from rasterio.windows import from_bounds
    g = pyproj.Transformer.from_crs(aeqd, 3413, always_xy=True)
    c = np.array([g.transform(x, y) for x in (-DHX, DHX) for y in (-DHY, DHY)])
    (x0, y0), (x1, y1) = c.min(0) - 20, c.max(0) + 20
    with rasterio.open("https://pgc-opendata-dems.s3.us-west-2.amazonaws.com/arcticdem/mosaics/v4.1/2m/14_52/14_52_2_1_2m_v4.1_dem.tif") as d:
        w = from_bounds(x0, y0, x1, y1, d.transform); a = d.read(1, window=w); T = d.window_transform(w)
    X, Y = np.meshgrid(np.arange(-DHX, DHX + 1, DSTEP), np.arange(-DHY, DHY + 1, DSTEP))
    gx, gy = g.transform(X.ravel(), Y.ravel()); ci, ri = ~T * (np.array(gx), np.array(gy))
    return ndimage.map_coordinates(a, [ri - .5, ci - .5], order=1).reshape(X.shape)

dsm = fetch_dsm() if sys.argv[2] == "fetch" else np.load(sys.argv[2])

# ---------------------------------------------------------------- OSM parsing
nodes, ntags, ways, rels = {}, {}, {}, {}
for f in glob.glob(sys.argv[1] + "/*.osm"):
    for e in ET.parse(f).getroot():
        tags = {t.get("k"): t.get("v") for t in e.findall("tag")}
        if e.tag == "node":
            nodes[e.get("id")] = (float(e.get("lon")), float(e.get("lat")))
            if tags: ntags[e.get("id")] = tags
        elif e.tag == "way": ways[e.get("id")] = ([n.get("ref") for n in e.findall("nd")], tags)
        elif e.tag == "relation": rels[e.get("id")] = ([(m.get("type"), m.get("ref"), m.get("role")) for m in e.findall("member")], tags)
ids = list(nodes); P = dict(zip(ids, zip(*proj.transform([nodes[i][0] for i in ids], [nodes[i][1] for i in ids]))))
pts = lambda w: [P[n] for n in ways[w][0] if n in P]

def polys(want):
    """All (polygon, tags) from closed ways and multipolygon relations matching want(tags)."""
    out, used = [], set()
    for members, t in rels.values():
        if t.get("type") != "multipolygon" or not want(t): continue
        ring = lambda role: list(polygonize(unary_union([LineString(pts(r)) for ty, r, ro in members if ty == "way" and ro == role and r in ways and len(pts(r)) > 1] or [LineString()])))
        holes = unary_union(ring("inner"))
        used.update(r for ty, r, ro in members if ro == "outer")
        out += [(p.difference(holes), t) for p in ring("outer")]
    for w, (n, t) in ways.items():
        if w not in used and want(t) and len(n) > 3 and n[0] == n[-1]: out.append((Polygon(pts(w)).buffer(0), t))
    return [(q, t) for p, t in out for q in (p.geoms if hasattr(p, "geoms") else [p]) if q.area > 1]

# ---------------------------------------------------------------- land and sea
coast = [LineString(pts(w)) for w, (n, t) in ways.items() if t.get("natural") == "coastline"]
bigbox = box(-HX - 40, -HY - 40, HX + 40, HY + 40)
cut = unary_union([bigbox.boundary] + [c.intersection(bigbox) for c in coast])
votes = {}
cells = list(polygonize(cut)); tree = STRtree(cells)
for c in coast:  # OSM coastlines run with land on their left
    for (ax, ay), (bx, by) in zip(c.coords, c.coords[1:]):
        L = math.hypot(bx - ax, by - ay)
        if L < 1: continue
        mx, my, nx, ny = (ax + bx) / 2, (ay + by) / 2, -(by - ay) / L, (bx - ax) / L
        for s in (1, -1):
            for i in tree.query(Point(mx + s * nx * .3, my + s * ny * .3), "within"): votes[i] = votes.get(i, 0) + s * L
sea = unary_union([c for i, c in enumerate(cells) if votes.get(i, 1) < 0])
print("sea fraction", round(sea.area / bigbox.area, 3))
water = [(p, t) for p, t in polys(lambda t: t.get("natural") == "water") if p.area > 400]

# ---------------------------------------------------------------- ground from the surface model
def raster(geoms, hx, hy, step, w, h):
    im = Image.new("L", (w, h)); d = ImageDraw.Draw(im); f = lambda c: [((x + hx) / step, (y + hy) / step) for x, y in c]
    for g in geoms:
        for p in getattr(g, "geoms", [g]):
            if p.geom_type != "Polygon": continue
            d.polygon(f(p.exterior.coords), fill=1)
            for i in p.interiors: d.polygon(f(i.coords), fill=0)
    return np.array(im) > 0
isb = lambda t: t.get("building", "no") not in ("no", "roof", "construction", "greenhouse", "ruins") and t.get("location") != "underground"
raw = [(p, t) for p, t in polys(isb) if world.buffer(-12).contains(p) and p.area > 12]
H, W = dsm.shape
seaR = raster([sea], DHX, DHY, DSTEP, W, H)
datum = float(np.median(dsm[seaR])); dsm = dsm - datum; print("sea datum", datum)
# Bare ground: hide the houses, the woods and whatever else stands up from its surroundings, and stretch
# the ground seen round each gap across it.
DISC = lambda r: np.hypot(*np.mgrid[-r:r + 1, -r:r + 1]) <= r
def fill(a, gap):
    f = a[tuple(ndimage.distance_transform_edt(gap, return_distances=False, return_indices=True))]
    for s in (12, 6, 3, 1.5):
        for _ in range(6): f = np.where(gap, ndimage.gaussian_filter(f, s, truncate=2.5), a)
    return f
woods = [p for p, t in polys(lambda t: t.get("natural") == "wood" or t.get("landuse") in ("forest", "cemetery"))]
pit = Point(2, 730).buffer(130)  # Harpa was a hole in the ground when this was surveyed
hide = raster([p.buffer(6) for p, _ in raw] + woods + [pit] + [p.buffer(20) for p, _ in water], DHX, DHY, DSTEP, W, H)
# Bushes hang over the shores of the lakes, so there it is the water that says how high the ground is.
bare = dsm.copy()
for p, _ in water:
    m = raster([p], DHX, DHY, DSTEP, W, H)
    if not m.any(): continue
    m, level = raster([p.buffer(5)], DHX, DHY, DSTEP, W, H), max(float(np.percentile(dsm[m], 25)), .6)
    bare[m] = level + .4; hide &= ~m
g = fill(bare, hide)
for r in range(2, 15, 3): hide |= g - ndimage.grey_opening(g, footprint=DISC(r)) > .12 * r + .3
g = ndimage.gaussian_filter(fill(bare, ndimage.binary_dilation(hide)), 2)
# In the packed old town only blurred slivers show between the roofs. There take the low envelope over
# ~90 m, which cuts into the edges of hills, raised to meet the open ground around it.
low = ndimage.gaussian_filter(ndimage.percentile_filter(dsm[::3, ::3], 12, size=15), 2.5)
low = ndimage.zoom(low, (H / low.shape[0], W / low.shape[1]), order=1)
seen = ndimage.binary_opening(~hide, DISC(4))
low += ndimage.gaussian_filter(fill(g - low, ~seen), 6)
ground = low + (g - low) * ndimage.gaussian_filter(np.clip((ndimage.gaussian_filter(seen.astype(float), 12) - .2) / .3, 0, 1), 4)
def at(arr, x, y): return ndimage.map_coordinates(arr, [(np.asarray(y) + DHY) / DSTEP, (np.asarray(x) + DHX) / DSTEP], order=1)

gx, gy = np.arange(-HX, HX + 1, STEP), np.arange(-HY, HY + 1, STEP); GX, GY = np.meshgrid(gx, gy)
T = np.maximum(at(ground, GX.ravel(), GY.ravel()).reshape(GX.shape), 1.2)
inside = contains_xy(sea, GX, GY); depth = ndimage.distance_transform_edt(inside) * STEP
T = np.where(inside, np.maximum(-.8 - depth * .12, -9), T)
lakes = []
for p, t in water:
    m = contains_xy(p, GX, GY)
    if not m.any(): continue
    level = max(float(np.percentile(at(dsm, GX[m], GY[m]), 25)), .6)
    d = ndimage.distance_transform_edt(m) * STEP; T = np.where(m, level - .5 - np.minimum(d * .06, 1.2), T)
    p = p.intersection(world).simplify(1)
    lakes += [{"level": round(level, 2), "ring": [[round(v, 1) for v in c] for c in q.exterior.coords[:-1]]} for q in getattr(p, "geoms", [p]) if not q.is_empty]
(OUT / "terrain.bin").write_bytes((T * 100).round().astype("<i2").tobytes())

# ---------------------------------------------------------------- buildings
USE = [("medical", {"hospital", "clinic", "doctors", "pharmacy", "dentist", "chemist"}),
       ("food", {"restaurant", "cafe", "fast_food", "supermarket", "convenience", "bakery", "food_court", "ice_cream"}),
       ("bar", {"bar", "pub", "nightclub", "alcohol"}), ("police", {"police", "courthouse", "prison", "fire_station", "embassy"}),
       ("school", {"school", "university", "college", "kindergarten", "library"}), ("church", {"church", "place_of_worship", "chapel", "cathedral"}),
       ("hotel", {"hotel", "hostel", "guest_house"}),
       ("workshop", {"industrial", "warehouse", "garage", "garages", "hardware", "car_repair", "fuel", "hangar", "electronics", "doityourself", "computer"}),
       ("shop", {"clothes", "books", "gift", "retail", "commercial", "jewelry", "hairdresser", "marketplace"}),
       ("office", {"office", "government", "bank", "public", "civic", "museum", "theatre", "arts_centre", "company"})]
def use(t):
    vals = {t.get(k) for k in ("amenity", "shop", "office", "tourism", "building", "industrial", "craft")} | ({"clothes"} if "shop" in t else set()) | ({"office"} if "office" in t else set())
    return next((u for u, s in USE if vals & s), None)
def num(s):
    try: return float(str(s).replace("m", "").replace(",", ".").split(";")[0])
    except ValueError: return None
poi = [(P[i], use(t)) for i, t in ntags.items() if use(t)]
ptree = STRtree([Point(p) for p, _ in poi])

def simple_parts(p):
    """No holes in the game data: courtyards are kept by slicing the footprint through them."""
    p = Polygon(p.exterior, [h for h in p.interiors if Polygon(h).area > 60]).simplify(.35)
    if not p.interiors: return [p]
    c = Polygon(p.interiors[0]).centroid; x0, y0, x1, y1 = p.bounds
    line = LineString([(c.x, y0 - 9), (c.x, y1 + 9)]) if x1 - x0 > y1 - y0 else LineString([(x0 - 9, c.y), (x1 + 9, c.y)])
    return [r for q in split(p, line).geoms for r in simple_parts(q)]

def dsm_height(p):
    q = p.buffer(-1.5); q = p if q.area < 20 else q; x0, y0, x1, y1 = q.bounds
    X, Y = np.meshgrid(np.arange(x0, x1, 1.5), np.arange(y0, y1, 1.5)); m = contains_xy(q, X, Y)
    if not m.any(): return 0
    return float(np.percentile(at(dsm, X[m], Y[m]) - at(ground, X[m], Y[m]), 80))
# ArcticDEM resolves big free-standing buildings but blurs rows of small houses together (and predates
# some new blocks), so it is only trusted for large footprints with a clear signal. Everything else
# takes the typical level count of the nearest tagged buildings of similar size.
tagged = [(p.centroid.x, p.centroid.y, math.log(p.area), num(t.get("building:levels"))) for p, t in raw if num(t.get("building:levels")) and p.area > 35]
TA = np.array(tagged)
def neighbour_levels(p):
    d = np.hypot(TA[:, 0] - p.centroid.x, TA[:, 1] - p.centroid.y) / 100 + 3 * abs(TA[:, 2] - math.log(p.area))
    return float(np.median(TA[np.argsort(d)[:7], 3]))

B, src = [], {"tag": 0, "dsm": 0, "neighbours": 0}
for p, t in raw:
    lv, h, d = num(t.get("building:levels")), num(t.get("height")), dsm_height(p)
    small = t.get("building") in ("garage", "garages", "shed", "hut", "service") or p.area < 35
    if lv or h: how, levels = "tag", lv or max(1, round((h - 1) / 3.1))
    elif small: how, levels = "neighbours", 1
    elif p.area > 250 and d > 5: how, levels = "dsm", round(d * 1.1 / 3.1)
    else: how, levels = "neighbours", neighbour_levels(p)
    src[how] += 1
    u = [poi[i][1] for i in ptree.query(p, "contains")]
    year = num((t.get("start_date") or "")[:4])
    mat = t.get("building:material", "")
    mat = "glass" if "glass" in mat else "iron" if ("metal" in mat or "wood" in mat or "timber" in mat) else "concrete" if mat else \
          "iron" if (year and year < 1928) or (not year and p.area < 160 and levels <= 3) else "concrete"
    rs = t.get("roof:shape")
    roof = "flat" if rs == "flat" or levels > 5 else "gable" if rs or (p.area < 420 and levels <= 4 and not small) else "flat"
    cat = use(t) or (max(sorted(set(u)), key=u.count) if u else "home")
    keep = t.get("name") if cat in ("church", "medical", "police", "school") or t.get("tourism") in ("museum", "attraction", "gallery") or t.get("historic") or t.get("wikidata") else None
    for q in simple_parts(p):
        if q.geom_type != "Polygon" or q.area < 12: continue
        ring = list(q.exterior.coords[:-1])
        if not q.exterior.is_ccw: ring.reverse()
        gz = at(ground, *zip(*ring))
        B.append({"ring": [[round(x, 2), round(y, 2)] for x, y in ring], "levels": int(min(max(levels, 1), 20)), "roof": roof, "mat": mat, "use": cat,
                  "base": round(float(np.max(gz)), 2), "low": round(float(np.min(gz)), 2), **({"name": keep} if keep else {}), **({"colour": t["building:colour"]} if "building:colour" in t else {}),
                  **({"look": {"hip": True}} if roof == "gable" and rs in ("hipped", "half-hipped", "pyramidal") and q.area > .85 * q.minimum_rotated_rectangle.area else {})})
print("buildings", len(B), "height source", src, "levels", np.bincount([b["levels"] for b in B]))

# ---------------------------------------------------------------- roads and ground cover
RW = {"motorway": 11, "trunk": 11, "primary": 10, "secondary": 9, "tertiary": 8, "residential": 6.5, "unclassified": 6.5, "living_street": 5.5, "service": 4, "pedestrian": 6, "taxiway": 16, "runway": 45}
FOOT = {"footway": 2, "path": 1.8, "cycleway": 2.4, "steps": 2}
R, px = [], 1.25; mw, mh = int(2 * HX / px), int(2 * HY / px)
layers = [Image.new("L", (mw, mh)) for _ in range(3)]; draw = [ImageDraw.Draw(l) for l in layers]
tp = lambda c: [((x + HX) / px, (HY - y) / px) for x, y in c]
def fill(i, p): [draw[i].polygon(tp(q.exterior.coords), fill=255) for q in getattr(p, "geoms", [p]) if q.geom_type == "Polygon"]
def stroke(i, c, w):
    c = tp(c); draw[i].line(c, fill=255, width=max(1, round(w / px)), joint="curve")
    r = w / px / 2; [draw[i].ellipse((x - r, y - r, x + r, y + r), fill=255) for x, y in c]
GREEN = {"park", "grass", "garden", "pitch", "meadow", "cemetery", "grassland", "scrub", "wood", "forest", "recreation_ground", "village_green", "heath", "flowerbed"}
for p, t in polys(lambda t: {t.get("leisure"), t.get("landuse"), t.get("natural")} & GREEN): fill(2, p)
for p, t in polys(lambda t: t.get("amenity") == "parking" or t.get("aeroway") == "apron" or (t.get("area") == "yes" and "highway" in t) or t.get("place") == "square"): fill(1, p)
# The map only says that Austurvöllur is a square. The lawn, and the paving round the statue, are from an aerial photo.
for i, v in ((1, 0), (2, 255)): draw[i].polygon(tp([(-377, 449), (-312, 425), (-330, 376), (-393, 403)]), fill=v)
fill(1, Point(-352, 410).buffer(6))
for w, (n, t) in ways.items():
    c = pts(w); kind = (t.get("highway") or t.get("aeroway") or "").replace("_link", "")
    if len(c) < 2 or t.get("tunnel") == "yes" or t.get("area") == "yes": continue
    if kind in RW: stroke(1, c, RW[kind] + (4 if RW[kind] in range(5, 12) or RW[kind] == 6.5 else 1))
    if kind in FOOT: stroke(1, c, FOOT[kind])
for w, (n, t) in ways.items():
    c = pts(w); kind = (t.get("highway") or t.get("aeroway") or "").replace("_link", "")
    if len(c) < 2 or t.get("tunnel") == "yes" or t.get("area") == "yes" or kind not in RW: continue
    stroke(0, c, RW[kind])
    if kind not in ("service", "runway", "taxiway"):
        for g in getattr(LineString(c).intersection(world), "geoms", [LineString(c).intersection(world)]):
            if not g.is_empty and g.length > 8: R.append({"w": RW[kind], "pts": [[round(v, 1) for v in q] for q in g.simplify(.5).coords]})
img = Image.merge("RGB", [l.resize((mw // 1, mh // 1)) for l in layers]); img.save(OUT / "ground.png", optimize=True)
trees = [[round(v, 1) for v in P[i]] for i, t in ntags.items() if t.get("natural") == "tree" and world.contains(Point(P[i]))]
parks = [[[round(v, 1) for v in c] for c in p.simplify(1).exterior.coords[:-1]] for p, t in polys(lambda t: t.get("leisure") in ("park", "garden") or t.get("landuse") == "cemetery") if p.area > 500 and world.contains(p)]

# ---------------------------------------------------------------- statues, benches and the like
walks = [LineString(pts(w)) for w, (n, t) in ways.items() if "highway" in t and len(pts(w)) > 1]; wtree = STRtree(walks)
def turn(x, y, t):
    """Which way it looks, in degrees east of north: as tagged, or towards the nearest path."""
    try: return round(float(t["direction"]))
    except (KeyError, ValueError): pass
    p = Point(x, y); l = walks[wtree.nearest(p)]; q = l.interpolate(l.project(p))
    if q.distance(p) > .5: return round(math.degrees(math.atan2(q.x - x, q.y - y)))
    a = l.interpolate(max(l.project(p) - 1, 0)); b = l.interpolate(l.project(p) + 1)
    return round(math.degrees(math.atan2(b.x - a.x, b.y - a.y))) + 90
FLAT = {"mural", "painting", "land_art", "street_art", "plaque", "relief", "mosaic"}
MADE = {"Sólfar", "Sæmundur á selnum"}  # by hand, elsewhere
def thing(t):
    art = t.get("memorial") if t.get("memorial") in ("statue", "bust", "stele", "obelisk", "stone", "plaque") else t.get("artwork_type")
    if t.get("tourism") == "artwork" or t.get("historic") in ("memorial", "monument"):
        if art in FLAT or t.get("name") in MADE: return None
        return {"statue": "statue", "bust": "bust", "stele": "stone", "stone": "stone", "obelisk": "stone"}.get(art, "sculpture")
    return "bench" if t.get("amenity") == "bench" else "flag" if t.get("man_made") == "flagpole" else None
things = []
for (x, y), t in [(P[i], t) for i, t in ntags.items()] + [(LineString(pts(w)).centroid.coords[0], t) for w, (n, t) in ways.items() if len(pts(w)) > 1]:
    if thing(t) and world.contains(Point(x, y)):
        things.append({"kind": thing(t), "at": [round(x, 1), round(y, 1)], "turn": turn(x, y, t), **({"name": t["name"]} if "name" in t and thing(t) not in ("bench", "flag") else {})})
hedges = [[[round(v, 1) for v in q] for q in pts(w)] for w, (n, t) in ways.items() if t.get("barrier") == "hedge" and len(pts(w)) > 1 and world.contains(LineString(pts(w)))]

PLACES = {"Hallgrímskirkja": (64.14175, -21.92665), "Harpa": (64.15035, -21.93245), "Sólfar": (64.14764, -21.92233), "Tjörnin": (64.1443, -21.9430),
          "Alþingishúsið": (64.14675, -21.94025), "Lækjartorg": (64.14765, -21.93655), "Arnarhóll": (64.14805, -21.93320), "Hlemmur": (64.14325, -21.91480),
          "Landspítali": (64.13760, -21.92530), "BSÍ": (64.13765, -21.93445), "Grandi": (64.15430, -21.94930), "Þjóðminjasafn": (64.14175, -21.94850),
          "Austurvöllur": (64.14735, -21.94005), "Klambratún": (64.13790, -21.91350), "Háskóli Íslands": (64.14060, -21.94950), "Hólavallagarður": (64.14740, -21.94830),
          "Laugavegur": (64.14470, -21.92340), "Ingólfstorg": (64.14865, -21.94140), "Reykjavíkurflugvöllur": (64.13450, -21.94100)}
places = {n: [round(v, 1) for v in proj.transform(lo, la)] for n, (la, lo) in PLACES.items()}
json.dump({"half": [HX, HY], "step": STEP, "buildings": B, "roads": R, "lakes": lakes, "trees": trees, "parks": parks, "places": places, "things": things, "hedges": hedges},
          open(OUT / "city.json", "w"), ensure_ascii=False, separators=(",", ":"))
from collections import Counter
print(Counter(t["kind"] for t in things), len(hedges), "hedges")
print("roads", len(R), "lakes", len(lakes), "trees", len(trees), "parks", len(parks), "terrain", T.shape, round(T.min(), 1), round(T.max(), 1))
print({f.name: f.stat().st_size // 1024 for f in OUT.iterdir()})
print({n: (p, round(float(at(ground, *[[v] for v in p])[0]), 1)) for n, p in places.items()})
