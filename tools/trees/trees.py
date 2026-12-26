#!/usr/bin/env python3
"""Make the pictures of trees that the game shows, from scanned trees that PolyHaven.com gives to the public domain (CC0 1.0).

    trees.py download [name...]     fetch what is missing into data/raw/trees, about 500 MB
    trees.py shoot                  take their pictures with Godot, and write game/trees

A tree that isn't there yet leaves its place empty.

The scanned trees have millions of triangles, far too many to draw a wood. So each is photographed once, from all around
and from several heights, and the game shows on two triangles the picture taken from where the camera is. Close to the
camera, it shows pictures of slices of the tree instead, each at its place.
"""
import json, os, subprocess, sys, tempfile, time, urllib.request
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent.parent
RAW = ROOT / "data/raw/trees"
OUT = ROOT / "game/trees"
# Which trees of each file: some hold several.
MODELS = {
    "searsia_lucida": None, "othonna_cerarioides": ["othonna_cerarioides_a", "othonna_cerarioides_b"],
    "searsia_burchellii": ["searsia_burchellii_large_LOD0"], "fir_tree_01": ["fir_tree_01_b_LOD0", "fir_tree_01_c_LOD0"], "island_tree_01": None,
    "island_tree_02": None, "tree_small_02": None, "pine_tree_01": ["pine_tree_01_b_LOD0"],
}
NEEDED = ("POSITION", "NORMAL", "TEXCOORD_0")
PIECE = 2 << 20             # bytes asked for at once
AT_ONCE = 12
# Those in the game, by their place in both files: two beside each other, in rows from the top. `tree_photo.gdshader`
# chooses among them by these places.
PLACES = ["searsia_lucida_a_LOD0", "othonna_cerarioides_a", "island_tree_01_LOD0", "island_tree_02_LOD0", "tree_small_02_LOD0",
          "searsia_burchellii_large_LOD0", "pine_tree_01_b_LOD0", "fir_tree_01_b_LOD0"]
TURNS, CLIMBS = 8, (0, 22.5, 45, 75)
TAKEN, CELL, EDGE = 1024, 256, 8    # pixels a side: as photographed, in the game, and left empty around it there
# Close to the camera, slices of the tree give it depth: seen from the south, from the east and from above.
SLICES, SLICE = (5, 5, 6), 512
USUAL = 0.35                        # brightness of the average leaf in the game's picture, out of 1


def fetch(url, start=None, end=None):
    """The file, or its bytes from `start` to `end`. The server is slow, and sometimes stops."""
    headers = {"User-Agent": "Mozilla/5.0"} | ({} if start is None else {"Range": f"bytes={start}-{end - 1}"})
    for attempt in range(6):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=60) as r:
                data = r.read()
            if start is None or len(data) == end - start:
                return data
        except OSError:
            pass
        time.sleep(2 ** attempt)
    raise RuntimeError(f"cannot fetch {url} from {start or 0}")


def download(name):
    """Writes the wanted trees alone, as `<name>.gltf` and `<name>.bin`, with the pictures of their leaves and bark."""
    folder = RAW / name
    if (folder / f"{name}.gltf").exists():
        return
    folder.mkdir(parents=True, exist_ok=True)
    files = json.loads(fetch(f"https://api.polyhaven.com/files/{name}"))
    info = files["gltf"]["1k"]["gltf"]
    whole = json.loads(fetch(info["url"]))
    nodes = [n for n in whole["nodes"] if "mesh" in n and (MODELS[name] is None or n["name"] in MODELS[name])]
    accessors, views, ranges, size = [], [], [], 0

    def keep(i):
        nonlocal size
        accessor = dict(whole["accessors"][i])
        view = whole["bufferViews"][accessor["bufferView"]]
        ranges.append((view.get("byteOffset", 0), view["byteLength"]))
        views.append(view | {"buffer": 0, "byteOffset": size})
        size += (view["byteLength"] + 3) // 4 * 4
        accessors.append(accessor | {"bufferView": len(views) - 1})
        return len(accessors) - 1

    meshes = [{"name": n["name"], "primitives": [
        {"material": p["material"], "indices": keep(p["indices"]),
         "attributes": {k: keep(v) for k, v in p["attributes"].items() if k in NEEDED}}
        for p in whole["meshes"][n["mesh"]]["primitives"]]} for n in nodes]

    # Large files come in pieces, kept until all are there.
    [buffer] = [f["url"] for path, f in info["include"].items() if path.endswith(".bin")]
    pieces = [(s, min(s + PIECE, start + n)) for start, n in ranges for s in range(start, start + n, PIECE)]
    parts = folder / "parts"
    parts.mkdir(exist_ok=True)

    def piece(p):
        path = parts / f"{p[0]}-{p[1]}"
        if not path.exists():
            data = fetch(buffer, *p)
            path.with_suffix(".new").write_bytes(data)
            path.with_suffix(".new").replace(path)
        return path

    pictures = {f"{key}.jpg": kinds["1k"].get("jpg") or kinds["1k"].get("png") for key, kinds in files.items()
                if isinstance(kinds, dict) and "1k" in kinds and key.lower().endswith(("diff", "diffuse", "alpha"))}
    with ThreadPoolExecutor(AT_ONCE) as pool:
        got = pool.map(lambda p: (folder / p[0]).write_bytes(fetch(p[1]["url"])), pictures.items())
        paths = dict(zip(pieces, pool.map(piece, pieces)))
        list(got)
    with open(folder / f"{name}.bin", "wb") as f:
        for start, n in ranges:
            f.write(b"".join(paths[p].read_bytes() for p in pieces if start <= p[0] < start + n).ljust((n + 3) // 4 * 4, b"\0"))
    whole |= {"meshes": meshes, "accessors": accessors, "bufferViews": views,
              "buffers": [{"uri": f"{name}.bin", "byteLength": size}],
              "nodes": [{k: v for k, v in n.items() if k != "children"} | {"mesh": i} for i, n in enumerate(nodes)],
              "scenes": [{"nodes": list(range(len(nodes)))}], "scene": 0}
    (folder / f"{name}.gltf").write_text(json.dumps(whole))
    for path in parts.iterdir():
        path.unlink()
    parts.rmdir()
    print(f"{name}: {len(nodes)} trees, {size / 1e6:.0f} MB, {', '.join(pictures)}", flush=True)


def blurred(a, reach):
    """The average over a square, twice, which is close to a round blur."""
    for axis in (0, 1, 0, 1):
        pad = [(reach + 1, reach) if i == axis else (0, 0) for i in range(a.ndim)]
        sums = np.cumsum(np.pad(a, pad, mode="edge"), axis=axis, dtype="f8")
        n = a.shape[axis]
        a = ((np.take(sums, range(2 * reach + 1, 2 * reach + 1 + n), axis) - np.take(sums, range(n), axis)) / (2 * reach + 1)).astype("f4")
    return a


def linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def screen(c):
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 0) ** (1 / 2.4) - 0.055)


def smaller(a, side):
    n = a.shape[0] // side
    return a.reshape(side, n, side, n, -1).mean((1, 3))


def picture(colour, shape, cell):
    """One picture as the game needs it: light, how much is covered, facing and nearness, all of `cell` pixels a side."""
    there = colour[..., 3:].astype("f4") / 255
    light, shape = linear(colour[..., :3].astype("f4") / 255), shape[..., :3].astype("f4") / 255
    # What lies deeper than the leaves around it gets less of the sky.
    near = shape[..., 2:] * there
    around = blurred(near, TAKEN // 24) / np.maximum(blurred(there, TAKEN // 24), 1e-3)
    light *= 1 - 0.75 * np.clip((around - shape[..., 2:]) * 9, 0, 1)
    side = cell - 2 * EDGE
    size = side * (TAKEN // side)
    pixels = np.concatenate([light * there, there, shape * there], -1)
    # To a multiple of the small side, by leaving out a line now and then.
    lines = (np.arange(size) * TAKEN / size).astype(int)
    small = smaller(pixels[lines][:, lines], side)
    return np.pad(small, ((EDGE, EDGE), (EDGE, EDGE), (0, 0)))


def greenness(light):
    """0 for bark, 1 for leaves."""
    return np.clip((light[..., 1:2] / np.maximum(light[..., [0, 2]].max(-1, keepdims=True), 1e-4) - 0.98) / 0.12, 0, 1)


def usual_leaf(whole):
    """The average colour of the leaves, without the bark."""
    weight = greenness(whole[..., :3]) * whole[..., 3:4]
    return (whole[..., :3] / np.maximum(whole[..., 3:4], 0.01) * weight).sum((0, 1)) / weight.sum()


def for_game(whole, usual):
    """Colours and how much is covered, then the facing, half as large, both from 0 to 255."""
    there = whole[..., 3:4]
    # Its own colour stays only as differences: the aerial image says how green each tree is. Around the leaves too, or a
    # dark line would show there.
    light = np.where(there > 0.01, whole[..., :3] / np.maximum(there, 0.01), usual) / usual.mean()
    light = light * (1 - 0.75) + 0.75 * light.mean(-1, keepdims=True)
    # The game colours all of it like the leaves, so pale bark would shine.
    light *= 1 - 0.55 * (1 - greenness(np.where(there > 0.01, whole[..., :3], usual)))
    h, w = there.shape[:2]
    facing = np.where(there > 0.01, whole[..., 4:] / np.maximum(there, 0.01), 0.5)
    both = np.concatenate([screen(light * USUAL), there], -1), facing.reshape(h // 2, 2, w // 2, 2, 3).mean((1, 3))
    return [(a.clip(0, 1) * 255 + 0.5).astype("u1") for a in both]


def kept(name, tree):
    return RAW / name / f"{tree}.npy"


@contextmanager
def screen_for_godot():
    """An invisible screen, by its name. `xvfb-run` for each tree would sometimes give two the same one."""
    server = subprocess.Popen(["Xvfb", "-displayfd", "1", "-screen", "0", "640x480x24"], stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, text=True)
    try:
        yield ":" + server.stdout.readline().strip()
    finally:
        server.terminate()
        server.wait()


def photograph(name, trees, display):
    """The pictures of some trees of a file, kept in `<tree>.npy` until the way to take them changes."""
    here = Path(__file__).parent
    model = RAW / name / f"{name}.gltf"
    newest = max(f.stat().st_mtime for f in (model, here / "shoot.gd"))
    trees = [t for t in trees if not kept(name, t).exists() or kept(name, t).stat().st_mtime < newest]
    if not trees:
        return
    with tempfile.TemporaryDirectory(dir=RAW) as folder:
        done = subprocess.run(["godot", "--path", str(here), "--resolution", "64x64", "--", str(model.parent), folder,
                               str(TAKEN), str(TURNS), ",".join(map(str, CLIMBS)), ",".join(trees), ",".join(map(str, SLICES))],
                              capture_output=True, text=True, env=os.environ | {"DISPLAY": display, "WAYLAND_DISPLAY": ""})
        said = done.stdout + done.stderr
        # Written last. Godot also calls some of what it says as it closes an error.
        if not Path(folder, "sizes.json").exists() or any(e in said for e in ("SCRIPT ERROR", "SHADER ERROR", "picture")):
            raise RuntimeError(said)

        def pictures(what, cell):
            both = [np.fromfile(Path(folder, f"{what}.{kind}"), "u1").reshape(-1, TAKEN, TAKEN, 4) for kind in ("colour", "shape")]
            return [picture(*pair, cell) for pair in zip(*both)]

        for tree in trees:
            whole = [np.concatenate(pictures(f"{tree}_{c:g}", CELL), 1) for c in CLIMBS]
            # Eight slices in each row take the place of 16 turns.
            slices = pictures(f"{tree}_slices", SLICE)
            whole += [np.concatenate(row, 1) for row in (slices[:8], slices[8:])]
            with open(kept(name, tree), "wb") as f:
                for part in whole:
                    np.save(f, part.astype("f2"))
        print(name, Path(folder, "sizes.json").read_text(), flush=True)


def shoot():
    files = {}
    for tree in PLACES:
        name = max((m for m in MODELS if tree.startswith(m)), key=len)
        if (RAW / name / f"{name}.gltf").exists():
            files.setdefault(name, []).append(tree)
        else:
            print(name, "is missing")
    with screen_for_godot() as display, ThreadPoolExecutor(3) as pool:
        list(pool.map(photograph, files, files.values(), [display] * len(files)))
    # Trees two beside each other for the photographs, and below each other for the slices.
    sheets = {"colours": np.zeros((4 * 4 * CELL, 2 * TURNS * CELL, 4), "u1"),
              "shapes": np.full((4 * 4 * CELL // 2, 2 * TURNS * CELL // 2, 3), 128, "u1"),
              "slices": np.zeros((8 * 2 * SLICE, 8 * SLICE, 4), "u1"),
              "slice_shapes": np.full((8 * 2 * SLICE // 2, 8 * SLICE // 2, 3), 128, "u1")}
    for name, trees in files.items():
        for tree in trees:
            place = PLACES.index(tree)
            with open(kept(name, tree), "rb") as f:
                rows = [np.load(f).astype("f4") for _ in range(len(CLIMBS) + 2)]
            views, slices = np.concatenate(rows[:-2], 0), np.concatenate(rows[-2:], 0)
            usual = usual_leaf(views)
            for (sheet, whole), part in zip(sheets.items(), for_game(views, usual) + for_game(slices, usual)):
                h, w = part.shape[:2]
                y, x = (place * h, 0) if "slice" in sheet else (place // 2 * h, place % 2 * w)
                whole[y:y + h, x:x + w] = part
    OUT.mkdir(exist_ok=True)
    with ThreadPoolExecutor() as pool:
        list(pool.map(lambda s: Image.fromarray(s[1]).save(OUT / f"{s[0]}.webp", quality=90, exact=True, method=4), sheets.items()))


if __name__ == "__main__":
    what, names = sys.argv[1] if len(sys.argv) > 1 else "", sys.argv[2:]
    if what == "download":
        for name in names or MODELS:
            download(name)
    elif what == "shoot":
        shoot()
    else:
        sys.exit(__doc__)
