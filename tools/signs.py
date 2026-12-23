"""Find out from OpenStreetMap what is really in each building, and put it in the baked city as signs.

usage: python tools/signs.py <osm_dir>   (after bake_city.py and looks.py; needs: pyproj shapely)

Each building gets "signs": [[words, x, y], ...], where x and y say which part of the front it belongs to.
"""
import collections, glob, json, sys
import xml.etree.ElementTree as ET
from pathlib import Path
import pyproj
from shapely.geometry import Point, Polygon
from shapely.strtree import STRtree

SIGNS = {
    "amenity": {"cafe": "KAFFI", "restaurant": "VEITINGAR", "fast_food": "SKYNDIBITI", "bar": "BAR", "pub": "KRÁ", "nightclub": "DANS", "ice_cream": "ÍS",
                "pharmacy": "APÓTEK", "bank": "BANKI", "cinema": "BÍÓ", "theatre": "LEIKHÚS", "library": "BÓKASAFN", "post_office": "PÓSTUR",
                "dentist": "TANNLÆKNIR", "doctors": "LÆKNIR", "clinic": "LÆKNAR", "food_court": "MATHÖLL", "kindergarten": "LEIKSKÓLI"},
    "tourism": {"hotel": "HÓTEL", "guest_house": "GISTING", "hostel": "GISTING", "museum": "SAFN", "gallery": "GALLERÍ"},
    "craft": {"shoemaker": "SKÓSMIÐUR", "upholsterer": "BÓLSTRUN", "jeweller": "GULLSMIÐUR", "tailor": "KLÆÐSKERI", "photographer": "LJÓSMYNDIR"},
    "shop": {"clothes": "FÖT", "fashion_accessories": "FÖT", "boutique": "FÖT", "gift": "MINJAGRIPIR", "convenience": "MATVÖRUR", "supermarket": "MATVÖRUR", "general": "VERSLUN",
             "hairdresser": "HÁRSTOFA", "beauty": "SNYRTISTOFA", "jewelry": "SKARTGRIPIR", "watches": "ÚRSMIÐUR", "books": "BÓKABÚÐ", "bakery": "BAKARÍ",
             "pastry": "BAKARÍ", "music": "PLÖTUR", "tattoo": "HÚÐFLÚR", "optician": "GLERAUGU", "florist": "BLÓM", "shoes": "SKÓR", "alcohol": "VÍNBÚÐ",
             "wool": "ULL", "bicycle": "HJÓL", "toys": "LEIKFÖNG", "furniture": "HÚSGÖGN", "electronics": "RAFTÆKI", "travel_agency": "FERÐIR", "art": "GALLERÍ",
             "cheese": "OSTAR", "chemist": "APÓTEK", "seafood": "FISKUR", "butcher": "KJÖT", "confectionery": "SÆLGÆTI", "chocolate": "SÆLGÆTI",
             "photo": "LJÓSMYNDIR", "perfumery": "ILMVÖTN", "houseware": "BÚSÁHÖLD", "interior_decoration": "BÚSÁHÖLD", "outdoor": "ÚTIVIST", "sports": "ÍÞRÓTTIR",
             "stationery": "RITFÖNG", "car_repair": "VERKSTÆÐI", "hardware": "JÁRNVÖRUR", "antiques": "FORNMUNIR", "second_hand": "NOTAÐ OG NÝTT", "kiosk": "SJOPPA",
             "laundry": "ÞVOTTUR", "fabric": "VEFNAÐUR", "tea": "TE", "coffee": "KAFFI", "video_games": "LEIKTÆKI"},
}
FOOD = [("hot_dog", "PYLSUR"), ("fish", "FISKUR"), ("seafood", "FISKUR"), ("pizza", "PIZZUR"), ("burger", "HAMBORGARAR")]

def words(t):
    for k, of in SIGNS.items():
        if t.get(k) in of:
            dish = t.get("cuisine", "") if t[k] in ("restaurant", "fast_food") else ""
            return next((w for c, w in FOOD if c in dish.split(";")), of[t[k]])
    return "VERSLUN" if t.get("shop") == "yes" else None

path = Path(__file__).resolve().parent.parent / "assets/city/city.json"
city = json.loads(path.read_text())
# As in bake_city.py.
proj = pyproj.Transformer.from_crs(4326, pyproj.CRS.from_proj4("+proj=aeqd +lat_0=64.1435 +lon_0=-21.9325 +datum=WGS84"), always_xy=True)
nodes, found = {}, {}
for f in sorted(glob.glob(sys.argv[1] + "/*.osm")):
    root = ET.parse(f).getroot()
    for e in root.iter("node"): nodes[e.get("id")] = (float(e.get("lon")), float(e.get("lat")))
    for e in root:
        w = words({t.get("k"): t.get("v") for t in e.findall("tag")})
        if w and e.tag == "node": found[e.get("id")] = (w, [e.get("id")])
        elif w and e.tag == "way": found["w" + e.get("id")] = (w, [n.get("ref") for n in e.findall("nd")])
polys = [Polygon(b["ring"]).buffer(0) for b in city["buildings"]]
tree = STRtree(polys)
for b in city["buildings"]: b.pop("signs", None)
lost, count = 0, collections.Counter()
for w, refs in found.values():
    at = [proj.transform(*nodes[n]) for n in refs if n in nodes]
    p = Polygon(at).centroid if len(at) > 3 else Point(at[0])
    i = int(tree.nearest(p))
    if polys[i].distance(p) > 4: lost += 1; continue
    s = city["buildings"][i].setdefault("signs", [])
    if all(w != q[0] for q in s): s.append([w, round(p.x, 1), round(p.y, 1)]); count[w] += 1
path.write_text(json.dumps(city, ensure_ascii=False, separators=(",", ":")))
print(sum("signs" in b for b in city["buildings"]), "buildings", sum(count.values()), "signs;", lost, "in no building", count.most_common())
