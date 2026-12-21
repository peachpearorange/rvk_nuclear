"""Download CC0 models/textures from Poly Haven and pack them small enough for a game.

usage: python tools/fetch_assets.py <cache_dir> [details]      (needs: pillow numpy; "details" = only that list)

Models become single .glb files with JPEG textures shrunk to a per-model size.
Outputs are committed, so this only needs re-running to change the asset list.
"""
import io, json, struct, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np
from PIL import Image

CACHE = Path(sys.argv[1]); CACHE.mkdir(parents=True, exist_ok=True)
OUT = Path(__file__).resolve().parent.parent / "assets"

JUNK = """can_rusted alarm_clock_01 boombox plastic_bottle_gallon ammo_box medical_box long_life_food
russian_food_cans_01 circuit_board adjustable_wrench classic_laptop Camera_01 lightbulb_01
portable_cassette_player medical_tape Drill_01 metal_jerrycan lubricant_spray brass_pot_01 gamepad
modified_thermos vintage_microwave propane_tank rubber_duck_toy""".split()
PROPS = """metal_tool_chest old_military_crate wooden_crate_01 metal_trash_can painted_wooden_cabinet
ArmChair_01 Sofa_01 WoodenTable_01 Shelf_01 metal_office_desk painted_wooden_chair_01 electric_stove
Television_01 wooden_bookshelf_worn covered_car Barrel_01 barrel_03 old_tyre trashbag tool_cart
steel_frame_shelves_01""".split()
DETAILS = """stone_fire_pit horse_head barrel_stove vintage_day_bed plastic_monobloc_chair_01 lifebuoy hand_truck
compost_bag_02 cement_bag planter_box_01 wooden_lantern_01 utility_box_01 plastic_jerrycan spray_paint_bottles
rusted_spade_01 wooden_bucket_01 vintage_suitcase wheelchair_01 portable_generator
rusted_wheel_rim_01 plastic_crate_02 ocean_buoy garden_gnome cardboard_box_01 clipboard""".split()
WEAPONS = "service_pistol bolt_action_rifle_7_62 crowbar_01".split()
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

def pack(name, size):
    files = json.loads(get(f"https://api.polyhaven.com/files/{name}"))
    entry = files["gltf"]["1k"]["gltf"]
    g = json.loads(get(entry["url"]))
    inc = {k: v["url"] for k, v in entry["include"].items()}
    blob = bytearray(get(inc[g["buffers"][0]["uri"]]))
    drop = [i for i, n in enumerate(g["nodes"]) if any(w in n.get("name", "") for w in ("magazine_", "_bullet", "pistol_pistol_b", "slide_b", "hammer_b", "trigger_b", "bolt_b"))]
    for s in g["scenes"]: s["nodes"] = [n for n in s["nodes"] if n not in drop]
    # Emissive/specular extras are not needed; keep base colour, normal and ARM maps.
    for im in g.get("images", []):
        d = jpeg(get(inc[im.pop("uri")]), size)
        while len(blob) % 4: blob.append(0)
        g["bufferViews"].append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(d)})
        im["bufferView"] = len(g["bufferViews"]) - 1; im["mimeType"] = "image/jpeg"
        blob += d
    while len(blob) % 4: blob.append(0)
    g["buffers"] = [{"byteLength": len(blob)}]
    j = json.dumps(g, separators=(",", ":")).encode(); j += b" " * (-len(j) % 4)
    p = OUT / "models" / f"{name.lower()}.glb"
    p.write_bytes(struct.pack("<III", 0x46546C67, 2, 28 + len(j) + len(blob))
                  + struct.pack("<II", len(j), 0x4E4F534A) + j + struct.pack("<II", len(blob), 0x004E4942) + blob)
    # World-space bounds, so the game knows how big each prop is.
    pos = [g["accessors"][pr["attributes"]["POSITION"]] for m in g["meshes"] for pr in m["primitives"]]
    lo = [min(a["min"][i] for a in pos) for i in range(3)]; hi = [max(a["max"][i] for a in pos) for i in range(3)]
    print(f"{name:28} {p.stat().st_size//1024:5} KB  {[round(v,2) for v in lo]} {[round(v,2) for v in hi]} nodes={len(g['nodes'])}", flush=True)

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

for d in ("models", "textures"): (OUT / d).mkdir(parents=True, exist_ok=True)
with ThreadPoolExecutor(6) as ex:
    list(ex.map(lambda n: pack(n, 256), DETAILS))
    if sys.argv[2:] == ["details"]: sys.exit()
    list(ex.map(lambda n: pack(n, 256), JUNK))
    list(ex.map(lambda n: pack(n, 512), PROPS + WEAPONS))
    list(ex.map(tex, TEXTURES.items()))
