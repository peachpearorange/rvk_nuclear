"""Put the looks noted in looks.txt into the baked city.

usage: python tools/looks.py   (after bake_city.py)
"""
import json, re
from pathlib import Path

here = Path(__file__).resolve().parent
path = here.parent / "assets/city/city.json"
city = json.loads(path.read_text())
for line in (here / "looks.txt").read_text().splitlines():
    if not line or line.startswith("# "): continue
    i, *words = line.split()
    b = city["buildings"][int(i)]
    look = b["look"] = {}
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
        elif w in ("shop", "bal"): look[w] = True
        elif w in ("cross", "wide", "ribbon", "slim", "glass"): look["win"] = w.capitalize()
        else: raise SystemExit(f"{line}: {w}?")
path.write_text(json.dumps(city, ensure_ascii=False, separators=(",", ":")))
print(sum("look" in b for b in city["buildings"]), "buildings")
