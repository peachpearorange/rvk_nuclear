"""Build the game's animated characters from CC0/CC-BY sources.

usage: python tools/pack_characters.py <kenney_dir> <Fox.glb> <RobotExpressive.glb>   (needs: pillow numpy)

Kenney ships the body and each animation as separate .glb files on one shared rig;
this merges them, then embeds a skin texture per character.
"""
import io, json, struct, sys
from pathlib import Path
import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parent.parent / "assets/models"
KEN = Path(sys.argv[1])

def load(p):
    b = Path(p).read_bytes(); n = struct.unpack("<I", b[12:16])[0]
    return json.loads(b[20:20 + n]), bytearray(b[28 + n:])

def save(g, blob, name):
    while len(blob) % 4: blob.append(0)
    g["buffers"] = [{"byteLength": len(blob)}]
    j = json.dumps(g, separators=(",", ":")).encode(); j += b" " * (-len(j) % 4)
    (OUT / name).write_bytes(struct.pack("<IIIII", 0x46546C67, 2, 28 + len(j) + len(blob), len(j), 0x4E4F534A) + j + struct.pack("<II", len(blob), 0x004E4942) + blob)
    print(name, (OUT / name).stat().st_size // 1024, "KB", [a["name"] for a in g["animations"]])

def add_bytes(g, blob, d):
    while len(blob) % 4: blob.append(0)
    g["bufferViews"].append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(d)}); blob += d
    return len(g["bufferViews"]) - 1

def set_texture(g, blob, im):
    b = io.BytesIO(); im.convert("RGB").save(b, "JPEG", quality=88)
    g["images"] = [{"bufferView": add_bytes(g, blob, b.getvalue()), "mimeType": "image/jpeg"}]
    g["textures"] = [{"source": 0}]
    for m in g["materials"]:
        m["pbrMetallicRoughness"] = {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": .95}

def merge_anim(g, blob, path, name):
    a, ab = load(path)
    idx = {n.get("name"): i for i, n in enumerate(g["nodes"])}
    anim = next(x for x in a["animations"] if "Targeting" not in x["name"])
    remap = {}
    def acc(i):
        if i not in remap:
            c = dict(a["accessors"][i]); v = a["bufferViews"][c["bufferView"]]
            size = {5126: 4}[c["componentType"]] * {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[c["type"]] * c["count"]
            o = v.get("byteOffset", 0) + c.get("byteOffset", 0)
            c["bufferView"] = add_bytes(g, blob, ab[o:o + size]); c.pop("byteOffset", None)
            g["accessors"].append(c); remap[i] = len(g["accessors"]) - 1
        return remap[i]
    g.setdefault("animations", []).append({
        "name": name,
        "samplers": [{**s, "input": acc(s["input"]), "output": acc(s["output"])} for s in anim["samplers"]],
        "channels": [{**c, "target": {**c["target"], "node": idx[a["nodes"][c["target"]["node"]]["name"]]}} for c in anim["channels"]]})

def skin(name, tint=(1, 1, 1), sat=1., blotch=0., seed=1):
    a = np.asarray(Image.open(KEN / f"Skins/{name}.png").convert("RGB").resize((512, 512))).astype("f4") / 255
    grey = a.mean(2, keepdims=True); a = (grey + (a - grey) * sat) * np.array(tint)
    r = np.random.default_rng(seed)  # dirt at a few scales
    n = sum(np.asarray(Image.fromarray((r.random((s, s)) * 255).astype("u1")).resize((512, 512), Image.BICUBIC)).astype("f4") / 255 * w for s, w in ((12, .5), (40, .3), (128, .2)))
    a = a * (1 - blotch * np.clip((n - .42) * 4, 0, 1))[..., None]
    return Image.fromarray((np.clip(a, 0, 1) * 255).astype("u1"))

for out, body, tex in (
    ("survivor_m.glb", "large", skin("adventurer", (1.15, 1.08, 1.0), .7, .45, 1)),
    ("survivor_f.glb", "feminine", skin("skater-feminine", (1.15, 1.08, 1.0), .65, .45, 2)),
    ("raider.glb", "large", skin("criminal-masculine", (.62, .47, .36), .5, .65, 3)),
    ("ember.glb", "feminine", skin("cyborg-feminine", (1.0, .95, .7), .35, .5, 5)),
    ("draugur.glb", "large", skin("skater-masculine", (1.0, 1.15, .85), .25, .6, 4)),
):
    g, blob = load(KEN / f"Models/GLB format/character-{body}.glb")
    for a in ("idle", "walk", "run", "attack", "shoot", "death"): merge_anim(g, blob, KEN / f"Animations/GLB format/{a}.glb", a)
    set_texture(g, blob, tex); save(g, blob, out)

# Mutated arctic fox: mangy, sickly tint.
g, blob = load(sys.argv[2])
v = g["bufferViews"][g["images"][0]["bufferView"]]
im = Image.open(io.BytesIO(bytes(blob[v["byteOffset"]:v["byteOffset"] + v["byteLength"]]))).convert("RGB").resize((512, 512))
a = np.asarray(im).astype("f4") / 255; grey = a.mean(2, keepdims=True)
r = np.random.default_rng(7); n = np.asarray(Image.fromarray((r.random((24, 24)) * 255).astype("u1")).resize((512, 512), Image.BICUBIC)).astype("f4")[..., None] / 255
a = np.where(n > .62, np.array([.55, .25, .22]) * (.5 + grey), grey * np.array([.85, .9, .78]))
set_texture(g, blob, Image.fromarray((np.clip(a, 0, 1) * 255).astype("u1"))); save(g, blob, "fox.glb")

# Service robot: repaint from toy yellow to weathered security grey-green.
g, blob = load(sys.argv[3])
for m in g["materials"]:
    c = m["pbrMetallicRoughness"].get("baseColorFactor", [1, 1, 1, 1]); print(m["name"], [round(x, 2) for x in c])
    y = sum(c[:3]) / 3
    m["pbrMetallicRoughness"].update(baseColorFactor=[y * .5 + .04, y * .52 + .04, y * .42 + .03, 1] if y > .1 else [.02, .02, .02, 1], metallicFactor=.5, roughnessFactor=.6)
# The hands' skin weights add up to more than 1. three.js normalises on load, Bevy does not.
for m in g["meshes"]:
    for p in m["primitives"]:
        if "WEIGHTS_0" in p["attributes"]:
            a = g["accessors"][p["attributes"]["WEIGHTS_0"]]; v = g["bufferViews"][a["bufferView"]]
            o = v.get("byteOffset", 0) + a.get("byteOffset", 0); stride = v.get("byteStride", 16)
            for k in range(a["count"]):
                w = np.frombuffer(bytes(blob[o + k * stride:o + k * stride + 16]), "<f4")
                blob[o + k * stride:o + k * stride + 16] = (w / w.sum()).astype("<f4").tobytes()
save(g, blob, "robot.glb")
