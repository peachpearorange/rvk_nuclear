"""Download CC0 textures from Poly Haven and pack them small enough for a game.

usage: python tools/fetch_assets.py <cache_dir>      (needs: pillow numpy)

Outputs are committed, so this only needs re-running to change the asset list.
"""
import io, json, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np
from PIL import Image

CACHE = Path(sys.argv[1]); CACHE.mkdir(parents=True, exist_ok=True)
OUT = Path(__file__).resolve().parent.parent / "assets"

TEXTURES = {  # game name -> Poly Haven id
    "plaster": "white_plaster_02", "concrete": "concrete_wall_007", "iron": "corrugated_iron_02",
    "rust": "rusty_metal_02", "asphalt": "cracked_concrete", "road": "asphalt_02",
    "ground": "brown_mud_dry", "rubble": "concrete_debris", "planks": "weathered_brown_planks",
    "floor": "concrete_floor_damaged_01",
}

def get(url):
    p = CACHE / url.split("//")[1].replace("/", "_")
    if not p.exists():
        subprocess.run(["curl", "-sfL", "-m", "120", "-A", "asset-fetch/1.0", "-o", str(p) + ".part", url], check=True)
        Path(str(p) + ".part").rename(p)
    return p.read_bytes()

def jpeg(data, size, quality=82):
    im = Image.open(io.BytesIO(data)).convert("RGB")
    im.thumbnail((size, size), Image.LANCZOS)
    b = io.BytesIO(); im.save(b, "JPEG", quality=quality); return b.getvalue()

TINTED = {"plaster", "iron", "concrete", "planks", "floor", "rust"}  # coloured in-game by vertex tints

def neutral(data):
    """Mostly-grey version with a fixed average brightness, so tints come out as chosen."""
    a = (np.asarray(Image.open(io.BytesIO(data)).convert("RGB")).astype("f4") / 255) ** 2.2
    g = a.mean(2, keepdims=True); a = g + (a - g) * .35
    a = np.clip(a * .42 / a.mean(), 0, 1) ** (1 / 2.2)
    b = io.BytesIO(); Image.fromarray((a * 255).astype("u1")).save(b, "PNG"); return b.getvalue()

def tex(item):
    out, name = item
    files = json.loads(get(f"https://api.polyhaven.com/files/{name}"))
    for key, suffix in (("Diffuse", "col"), ("nor_gl", "nor")):
        (OUT / "textures" / f"{out}_{suffix}.jpg").write_bytes(jpeg((neutral if key == "Diffuse" and out in TINTED else bytes)(get(files[key]["1k"]["jpg"]["url"])), 1024 if suffix == "col" else 512, 78))

(OUT / "textures").mkdir(parents=True, exist_ok=True)
with ThreadPoolExecutor(6) as ex:
    list(ex.map(tex, TEXTURES.items()))
