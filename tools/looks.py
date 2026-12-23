"""Put the looks noted in looks.txt into the baked city.

usage: python tools/looks.py [beyond]   (after bake_city.py; with 'beyond' after the second run, for the buildings that it added)
"""
import json, re, sys
from pathlib import Path

here = Path(__file__).resolve().parent
path = here.parent / "assets/city/city.json"
city = json.loads(path.read_text())
first = city["core"]["buildings"] if "beyond" in sys.argv else 0
# The map outlines Höfðatorg as one, but it is a tower of 19 storeys on a base of 7. The tower comes last, so
# that every other building keeps its number, and keeps its use, which decides what lives there.
base = city["buildings"][15]
if len(base["ring"]) == 11 and not first:
    tower = [[1221.05, 200.56], [1210.67, 172.49], [1206.7, 161.78], [1226.98, 163.17], [1242.78, 201.99]]
    city["buildings"].append({**base, "ring": tower, "base": 11.17, "low": 9.48, "added": True})
    base["ring"] = [[1205.98, 168.16], [1189.86, 167.08], [1192.29, 127.72], [1233.81, 130.28], [1233.0, 143.24], [1223.01, 151.98], [1226.98, 163.17], [1206.7, 161.78]]
    base["low"] = 10.63
# Alþingi without the round hall at the back, which has a roof of its own (src/landmarks.rs).
if not first: city["buildings"][2988]["ring"] = [[-362.25, 350.43], [-356.77, 367.01], [-384.22, 376.07], [-389.7, 359.49]]
last = len(city["buildings"])
def dress(b, words, line):
    look = b["look"] = dict(b.get("look", {}))
    for w in words:
        k, _, v = w.partition("=")
        if re.fullmatch("#[0-9a-f]{6}", w): b["colour"] = w
        elif w in ("iron", "timber"): b["mat"] = "iron"; look["boards"] = w == "timber"
        elif w == "plaster": b["mat"] = "concrete"
        elif w == "flat": b["roof"] = "flat"
        elif k == "roof": b["roof"] = "gable"; look["roof"] = v
        elif k == "lv": b["levels"] = int(v)
        elif k == "dorm": look["dorm"] = int(v)
        elif k in ("trim", "base"): look[k] = v
        elif k in ("low", "top"): look[k] = v.capitalize()
        elif w in ("shop", "bal", "hip", "cornice", "stone"): look[w] = True
        elif w in ("cross", "wide", "ribbon", "slim", "glass", "arch", "blank"): look["win"] = w.capitalize()
        else: raise SystemExit(f"{line}: {w}?")
ring = lambda words: [[float(v) for v in w.split(",")] for w in words]
for line in (here / "looks.txt").read_text().splitlines():
    if not line or line.startswith("# "): continue
    i, *words = line.split()
    if not first <= int(words[0] if i in ("ring", "add") else i) < last: continue
    if i == "ring":  # another outline
        city["buildings"][int(words[0])]["ring"] = ring(words[1:])
    elif i == "add":  # a part of it that is higher or lower: a building of its own, after all the others
        at = words.index(":")
        b = {**city["buildings"][int(words[0])], "ring": ring(words[1:at]), "added": True}
        dress(b, words[at + 1:], line)
        city["buildings"].append(b)
    else: dress(city["buildings"][int(i)], words, line)
path.write_text(json.dumps(city, ensure_ascii=False, separators=(",", ":")))
print(sum("look" in b for b in city["buildings"]), "buildings")
