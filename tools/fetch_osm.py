"""Download OpenStreetMap data for central Reykjavik. usage: python tools/fetch_osm.py <out_dir> [beyond]
With 'beyond' it is the strips east and south of the old map; give those another directory."""
import subprocess, sys
from concurrent.futures import ThreadPoolExecutor
W, S, E, N = -21.960, 64.1310, -21.905, 64.1560
# The OSM API caps nodes per request, so fetch grids of small boxes.
GRIDS = [("t", W, S, E, N, 5, 5)]
if "beyond" in sys.argv: GRIDS = [("u", E, S, -21.8831, N, 4, 5), ("v", W, 64.1236, -21.8831, S, 7, 3)]

def go(q):
    (name, W, S, E, N, NX, NY), i, j = q
    b = f"{W+(E-W)*i/NX:.5f},{S+(N-S)*j/NY:.5f},{W+(E-W)*(i+1)/NX:.5f},{S+(N-S)*(j+1)/NY:.5f}"
    subprocess.run(["curl", "-sf", "-m", "90", "-o", f"{sys.argv[1]}/{name}{i}{j}.osm",
                    f"https://api.openstreetmap.org/api/0.6/map?bbox={b}"], check=True)

with ThreadPoolExecutor(2) as p:
    list(p.map(go, [(g, i, j) for g in GRIDS for i in range(g[5]) for j in range(g[6])]))
