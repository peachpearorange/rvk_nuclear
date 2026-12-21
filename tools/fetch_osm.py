"""Download OpenStreetMap data for central Reykjavik. usage: python tools/fetch_osm.py <out_dir>"""
import subprocess, sys
from concurrent.futures import ThreadPoolExecutor
W, S, E, N = -21.960, 64.1310, -21.905, 64.1560
NX = NY = 5  # the OSM API caps nodes per request, so fetch a grid of small boxes

def go(ij):
    i, j = ij
    b = f"{W+(E-W)*i/NX:.5f},{S+(N-S)*j/NY:.5f},{W+(E-W)*(i+1)/NX:.5f},{S+(N-S)*(j+1)/NY:.5f}"
    subprocess.run(["curl", "-sf", "-m", "90", "-o", f"{sys.argv[1]}/t{i}{j}.osm",
                    f"https://api.openstreetmap.org/api/0.6/map?bbox={b}"], check=True)

with ThreadPoolExecutor(2) as p:
    list(p.map(go, [(i, j) for i in range(NX) for j in range(NY)]))
