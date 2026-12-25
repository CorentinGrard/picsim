#!/usr/bin/env python3
"""Prepare what stands on the ground, from IGN open data (Etalab 2.0 licence): trees, buildings, power lines.

    scenery.py download areas/lfnl.json            fetch what is missing into data/raw
    scenery.py build    areas/lfnl.json            write it next to the tiles of terrain.py
    scenery.py woods    areas/lfnl.json            only the map of which trees grow where, part of `build`

Every tree is where the LiDAR HD survey found one, with its height and width. Run `terrain.py build` first:
trees and roofs take their colours from its images. The file format is described in README.md.
"""
import argparse, gzip, io, json, math, os, struct, sys, time, urllib.parse, urllib.request
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor, as_completed
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

from terrain import HALF, ROOT, describe, fetch, read_tile, region_tiles, tile_at, tile_path, write_atomic

# Height of everything above the bare ground.
HEIGHTS = "IGNF_LIDAR-HD_MNH_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93"
WFS = "https://data.geopf.fr/wfs/ows"
WOODS_CREDITS = "Kinds of trees: IGN BD Forêt. Etalab 2.0 open licence."
CREDITS = "Trees, buildings and power lines: IGN LiDAR HD and BD TOPO. Etalab 2.0 open licence."

ZOOM = 16                   # one file covers one tile of this zoom, 440 m wide in France
TOPO_ZOOM = 12              # buildings and lines are asked for by tiles of this zoom
# Layers of the server, what to ask about each thing, and what to sort them by.
TOPO = {"batiment": ("BDTOPO_V3:batiment", "nature,usage_1,construction_legere,hauteur,geometrie", "cleabs"),
        "ligne_electrique": ("BDTOPO_V3:ligne_electrique", "voltage,geometrie", "cleabs"),
        "pylone": ("BDTOPO_V3:pylone", "hauteur,geometrie", "cleabs"),
        "foret": ("LANDCOVER.FORESTINVENTORY.V2:formation_vegetale", "essence,tfv,geom", "id")}
BLOCK = 2048                # pixels per side of one request for heights
# Height samples per tile: 1.7 m apart at LFNL, or 0.9 m where the relief has finer tiles too.
COARSE, FINE = 256, 512
RAW = ROOT / "data" / "raw" / "ign"


# --- Download ----------------------------------------------------------------

def blocks(area):
    """Requests for heights, as (samples per tile, x, y) of their first tile."""
    out = []
    for samples in (COARSE, FINE):
        n = BLOCK // samples
        for region in area["regions"]:
            if region["zoom"] < ZOOM or (samples == FINE and region["zoom"] == ZOOM):
                continue
            f = 2 ** (region["zoom"] - ZOOM)
            x0, y0, x1, y1 = (v / f / n for v in region_tiles(area, region))
            out += [(samples, x * n, y * n) for y in range(math.floor(y0), math.ceil(y1))
                    for x in range(math.floor(x0), math.ceil(x1))]
    return sorted(set(out))


def heights_path(samples, x, y):
    return RAW / "heights" / str(samples) / f"{x}_{y}.npz"


def download_heights(samples, x, y):
    size, n = 2 * HALF / 2 ** ZOOM, BLOCK // samples
    box = (-HALF + x * size, HALF - (y + n) * size, -HALF + (x + n) * size, HALF - y * size)
    metres = np.frombuffer(fetch(HEIGHTS, "image/x-bil;bits=32", box, BLOCK), "<f4").reshape(BLOCK, BLOCK)
    known = np.isfinite(metres) & (metres > 0) & (metres < 200)
    # A quarter of a metre is finer than the survey.
    packed = io.BytesIO()
    np.savez_compressed(packed, quarters=np.round(np.where(known, metres, 0) * 4).clip(0, 255).astype("u1"))
    write_atomic(heights_path(samples, x, y), packed.getvalue())


def topo_path(kind, x, y):
    return RAW / "topo" / kind / f"{x}_{y}.json.gz"


def corner(x, y, zoom):
    n = 2 ** zoom
    return math.degrees(math.atan(math.sinh(math.pi * (1 - 2 * y / n)))), x / n * 360 - 180


def download_topo(kind, x, y):
    (north, west), (south, east) = corner(x, y, TOPO_ZOOM), corner(x + 1, y + 1, TOPO_ZOOM)
    page, found = 2000, []
    layer, properties, order = TOPO[kind]
    while True:
        query = urllib.parse.urlencode({
            "SERVICE": "WFS", "VERSION": "2.0.0", "REQUEST": "GetFeature", "TYPENAMES": layer,
            "PROPERTYNAME": properties, "OUTPUTFORMAT": "application/json", "SRSNAME": "CRS:84",
            "BBOX": f"{west},{south},{east},{north},CRS:84", "SORTBY": order, "COUNT": page,
            "STARTINDEX": len(found)})
        for attempt in range(6):
            try:
                with urllib.request.urlopen(f"{WFS}?{query}", timeout=90) as r:
                    new = json.load(r)["features"]
                break
            except (OSError, ValueError) as e:
                error = e
                time.sleep(2 ** attempt)
        else:
            raise RuntimeError(f"{kind} {x} {y}: {error!r}")
        found += new
        if len(new) < page:
            break
    write_atomic(topo_path(kind, x, y), gzip.compress(json.dumps(found).encode()))


def topo_tiles(area):
    f = 2 ** (ZOOM - TOPO_ZOOM)
    ends = [(x / f, y / f, (x + BLOCK // s) / f, (y + BLOCK // s) / f) for s, x, y in blocks(area)]
    x0, y0 = (math.floor(min(e[i] for e in ends)) for i in (0, 1))
    x1, y1 = (math.ceil(max(e[i] for e in ends)) for i in (2, 3))
    return [(x, y) for y in range(y0, y1) for x in range(x0, x1)]


def download(area, workers):
    jobs = [(download_topo, (kind, x, y)) for kind in TOPO for x, y in topo_tiles(area)
            if not topo_path(kind, x, y).exists()]
    jobs += [(download_heights, b) for b in blocks(area) if not heights_path(*b).exists()]
    print(f"{len(jobs)} requests to make", flush=True)
    start, failed = time.time(), 0
    with ThreadPoolExecutor(workers) as pool:
        futures = {pool.submit(f, *key): (f.__name__, key) for f, key in jobs}
        for i, done in enumerate(as_completed(futures), 1):
            if done.exception():
                failed += 1
                print("FAILED", *futures[done], done.exception(), flush=True)
            if i % 25 == 0 or i == len(jobs):
                print(f"{i}/{len(jobs)} after {time.time() - start:.0f} s", flush=True)
    if failed:
        sys.exit(f"{failed} requests failed. Run the command again to retry them.")


# --- Build -------------------------------------------------------------------

SHORTEST = 2.0              # metres. Vines and bushes lower than this stay flat, as in the image.
TALLEST_TREE = 45.0         # anything higher is a mast or an error
# On a cliff, the height above the ground is partly that of the cliff. Slopes (metres up per metre) and the
# tallest tree to believe there.
CLIFFS = ([0.7, 1.0, 2.0], [TALLEST_TREE, 15.0, 5.0])
SAG = 1500.0                # metres: a cable hangs like a curve of this radius at its lowest point. Estimated.
CABLE_GAP = 4.0             # metres between the three cables. Estimated.


def find_crowns(heights, reach):
    """Splits the canopy into trees. Returns the pixel of each treetop, and the treetop of each pixel.

    Every pixel climbs to the highest one within `reach` pixels, and again, until it stands on a treetop.
    """
    n, m = heights.shape
    p = np.pad(heights, 1, mode="edge").astype("f4")
    rows = p[:-2] + 2 * p[1:-1] + p[2:]
    soft = ((rows[:, :-2] + 2 * rows[:, 1:-1] + rows[:, 2:]) / 16).astype("f8")
    own = np.arange(n * m).reshape(n, m)
    soft += own * 1e-9      # no two alike, so that a flat top has one tree
    highest, up = soft.copy(), own.copy()
    q, index = np.pad(soft, reach, constant_values=-1), np.pad(own, reach)
    for j in range(-reach, reach + 1):
        for i in range(-reach, reach + 1):
            if 0 < i * i + j * j <= reach * reach + 1:
                part = np.s_[reach + j:n + reach + j, reach + i:m + reach + i]
                better = q[part] > highest
                highest[better], up[better] = q[part][better], index[part][better]
    up = up.ravel()
    while True:
        further = up[up]
        if (further == up).all():
            return up
        up = further


def pack_colour(rgb):
    r, g, b = (np.asarray(rgb)[..., i].astype("u4") for i in range(3))
    return ((r * 31 + 127) // 255 << 11 | (g * 63 + 127) // 255 << 5 | (b * 31 + 127) // 255).astype("u2")


def shape_in_pixels(ring, x, y, samples):
    """Corners of a shape in pixels of a block, without the last one, which repeats the first."""
    return [((tx - x) * samples, (ty - y) * samples) for tx, ty in (tile_at(q[1], q[0], ZOOM) for q in ring[:-1])]


def smallest_box(points):
    """The smallest rectangle around some points, turned like one of their sides, its long side first."""
    p = np.array(points)
    best = None
    for side in np.roll(p, -1, 0) - p:
        length = np.hypot(*side)
        if length < 1e-6:
            continue
        along = side / length
        across = np.array([-along[1], along[0]])
        u, v = p @ along, p @ across
        size = (np.ptp(u), np.ptp(v))
        if best is None or size[0] * size[1] < best[0]:
            corners = [along * a + across * b for a, b in
                       [(u.min(), v.min()), (u.max(), v.min()), (u.max(), v.max()), (u.min(), v.max())]]
            best = (size[0] * size[1], corners if size[0] >= size[1] else corners[1:] + corners[:1])
    return best


def area_of(points):
    p = np.array(points)
    q = np.roll(p, -1, 0)
    return abs(np.sum(p[:, 0] * q[:, 1] - p[:, 1] * q[:, 0])) / 2


def shape_roof(points, known, heights, inside, corner):
    """Finds out from the survey whether a roof has two slopes, and which way its ridge goes.

    Returns the corners to use, the height of the edge and that of the ridge."""
    if not len(inside[0]):
        return points, known, known
    values = heights[inside]
    values = values[values > 1.5]
    if len(values) < 3:     # built or pulled down between the surveys
        return points, known, known
    flat = float(np.median(values))
    box = smallest_box(points)
    if len(values) < 8 or box is None or area_of(points) < 0.85 * box[0]:
        return points, flat, flat
    at = np.stack([inside[1] + corner[0] + 0.5, inside[0] + corner[1] + 0.5], 1).astype("f8")
    all_values = heights[inside]
    best = (0.6, None)      # how well two slopes must explain the heights
    for corners in (box[1], box[1][1:] + box[1][:1]):
        a, _, _, d = corners
        across = (at - a) @ (d - a) / max(np.dot(d - a, d - a), 1e-9)
        slope = 1 - np.abs(2 * across - 1)
        # The survey blurs the edge of a roof.
        use = (all_values > 1.5) & (slope > 0.25)
        if use.sum() < 6 or np.ptp(slope[use]) < 0.3 or np.std(all_values[use]) < 0.15:
            continue
        fit = np.corrcoef(slope[use], all_values[use])[0, 1]
        if fit > best[0]:
            gain, edge = np.polyfit(slope[use], all_values[use], 1)
            # Steeper than this is not a roof.
            width = np.hypot(*(d - a))
            best = (fit, (corners, max(edge, 1.5), max(edge, 1.5) + min(gain, 0.6 * width)))
    return best[1] or (points, flat, flat)


def short(values):
    return struct.pack(f"<{len(values)}h", *(int(np.clip(round(v * 8192), -32768, 32767)) for v in values))


def tenths(v):
    return struct.pack("<H", int(np.clip(round(v * 10), 0, 65535)))


def load_topo(kind, x, y, n):
    """Everything of a kind around a block, each once."""
    f = 2 ** (ZOOM - TOPO_ZOOM)
    found = {}
    for ty in range((y - 1) // f, (y + n) // f + 1):
        for tx in range((x - 1) // f, (x + n) // f + 1):
            path = topo_path(kind, tx, ty)
            if path.exists():
                for thing in json.loads(gzip.decompress(path.read_bytes())):
                    found[thing["id"]] = thing
    return found.values()


def build_block(args):
    out, samples, x, y, skip = args
    n = BLOCK // samples
    metre = samples / (2 * HALF / 2 ** ZOOM * math.cos(math.radians(corner(x, y + n / 2, ZOOM)[0])))  # in pixels
    with np.load(heights_path(samples, x, y)) as raw:
        heights = raw["quarters"] / np.float32(4)
    image = Image.new("RGB", (BLOCK, BLOCK))
    present = set()
    relief = np.zeros((n * 128 + 1, n * 128 + 1))
    for j in range(n):
        for i in range(n):
            if tile_path(out, ZOOM, x + i, y + j).exists():
                ground, picture = read_tile(out, ZOOM, x + i, y + j)
                relief[j * 128:j * 128 + 129, i * 128:i * 128 + 129] = ground / 32
                image.paste(picture.convert("RGB").resize((samples, samples), Image.Resampling.BOX), (i * samples, j * samples))
                present.add((x + i, y + j))
    pixels = np.asarray(image)
    files = {t: [[], [], [], []] for t in present - skip}

    # Buildings first, so that roofs don't count as trees.
    roofs = Image.new("1", (BLOCK, BLOCK))
    draw = ImageDraw.Draw(roofs)
    for b in load_topo("batiment", x, y, n):
        for polygon in b["geometry"]["coordinates"]:
            points = shape_in_pixels(polygon[0], x, y, samples)
            px, py = [p[0] for p in points], [p[1] for p in points]
            if max(px) < 0 or max(py) < 0 or min(px) >= BLOCK or min(py) >= BLOCK:
                continue
            draw.polygon(points, fill=1)
            draw.line(points + points[:1], fill=1, width=math.ceil(3 * metre))
            middle = (sum(px) / len(px) / samples, sum(py) / len(py) / samples)
            tile = (x + math.floor(middle[0]), y + math.floor(middle[1]))
            if tile not in files or not 3 <= len(points) <= 255:
                continue
            left, top = max(int(min(px)), 0), max(int(min(py)), 0)
            right, bottom = min(int(max(px)) + 1, BLOCK), min(int(max(py)) + 1, BLOCK)
            own = Image.new("1", (right - left, bottom - top))
            ImageDraw.Draw(own).polygon([(a - left, c - top) for a, c in points], fill=1)
            inside = np.nonzero(np.asarray(own))
            part = np.s_[top:bottom, left:right]
            info = b["properties"]
            points, eaves, ridge = shape_roof(points, info["hauteur"] or 4.0, heights[part], inside, (left, top))
            colour = pixels[part][inside].mean(0) if len(inside[0]) else np.array([150, 120, 100])
            big = area_of(points) > 400 * metre ** 2
            hall = info["nature"].startswith(("Industriel", "Silo")) or info["usage_1"] in ("Agricole", "Industriel")
            kind = 2 if info["nature"] == "Serre" else 1 if hall or (big and eaves < 9) else 0
            files[tile][1].append(
                struct.pack("<BB", len(points), kind) + tenths(eaves) + tenths(ridge)
                + pack_colour(colour).tobytes()
                + short([v for a, c in points for v in (a / samples + x - tile[0], c / samples + y - tile[1])]))

    # Trees.
    trees = np.where(np.asarray(roofs) | (heights > TALLEST_TREE), 0, heights)
    up = find_crowns(trees, 2 if samples == FINE else 1)
    tall = np.flatnonzero(trees.ravel() >= SHORTEST)
    size = np.bincount(up[tall], minlength=up.size)
    tops = np.flatnonzero(size)
    colours = np.stack([np.bincount(up[tall], pixels[..., c].ravel()[tall], up.size)[tops] / size[tops] for c in range(3)], 1)
    radius = np.sqrt(size[tops] / math.pi) / metre
    rows, cols = np.divmod(tops, BLOCK)
    # The middle of the crown says better than its top where the tree stands.
    fx = np.bincount(up[tall], tall % BLOCK + 0.5, up.size)[tops] / size[tops]
    fy = np.bincount(up[tall], tall // BLOCK + 0.5, up.size)[tops] / size[tops]
    record = np.zeros(len(tops), [("x", "<u2"), ("y", "<u2"), ("height", "u1"), ("radius", "u1"), ("colour", "<u2")])
    tx, ty = (np.minimum(f // samples, n - 1).astype(int) for f in (fx, fy))
    record["x"], record["y"] = ((f / samples - t).clip(0, 0.99999) * 65536 for f, t in ((fx, tx), (fy, ty)))
    record["height"] = np.round(trees.ravel()[tops] * 4).clip(0, 255)
    record["radius"] = np.round(radius * 10).clip(6, 255)
    record["colour"] = pack_colour(colours)

    step = samples / metre / 128    # metres between heights of the ground
    slope = np.hypot(*np.gradient(relief[:-1, :-1], step))
    around = np.pad(slope, 1, mode="edge")
    slope = np.max([around[1 + j:n * 128 + 1 + j, 1 + i:n * 128 + 1 + i] for j in (-1, 0, 1) for i in (-1, 0, 1)], 0)
    at = slope[(fy / samples * 128).astype(int).clip(0, n * 128 - 1), (fx / samples * 128).astype(int).clip(0, n * 128 - 1)]
    real = record["height"] / 4 <= np.interp(at, *CLIFFS)
    record, tx, ty = record[real], tx[real], ty[real]
    owner = ty * n + tx
    order = np.argsort(owner, kind="stable")
    ends = np.searchsorted(owner[order], np.arange(n * n + 1))
    for (a, c), f in files.items():
        k = (c - y) * n + a - x
        f[0] = record[order[ends[k]:ends[k + 1]]]

    # Power lines: heights above sea at each support, straight pieces that sag in between.
    def ground_at(tx, ty):
        c, r = ((tx - x) * 128, (ty - y) * 128)
        if not (0 <= c < n * 128 and 0 <= r < n * 128):
            return None
        i, j = int(c), int(r)
        u, v = c - i, r - j
        return ((relief[j, i] * (1 - u) + relief[j, i + 1] * u) * (1 - v)
                + (relief[j + 1, i] * (1 - u) + relief[j + 1, i + 1] * u) * v)

    metres = samples / metre    # per tile
    supports = {}
    for line in load_topo("ligne_electrique", x, y, n):
        path = [(*tile_at(q[1], q[0], ZOOM), q[2]) for q in line["geometry"]["coordinates"]]
        for a, b in zip(path, path[1:]):
            along = np.array([b[0] - a[0], b[1] - a[1]]) * metres
            length = np.hypot(*along)
            if length < 1 or length > 2000:
                continue
            side = np.array([-along[1], along[0]]) / length * CABLE_GAP / metres
            heading = math.atan2(along[0], -along[1])
            for end in (a, b):
                supports.setdefault((round(end[0], 5), round(end[1], 5)), (end, heading))
            count = math.ceil(length / 50)
            at = [i / count for i in range(count + 1)]
            points = [(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t,
                       a[2] + (b[2] - a[2]) * t - length * length * t * (1 - t) / 2 / SAG) for t in at]
            for p, q in zip(points, points[1:]):
                tile = (math.floor((p[0] + q[0]) / 2), math.floor((p[1] + q[1]) / 2))
                low = [ground_at(*e[:2]) for e in (p, q)]
                if tile not in files or None in low:
                    continue
                for k in (-1, 0, 1):
                    shift = side * k
                    ends = [v for e in (p, q) for v in (e[0] + shift[0] - tile[0], e[1] + shift[1] - tile[1])]
                    files[tile][2].append(short(ends) + tenths(p[2] - low[0]) + tenths(q[2] - low[1]))
    for (a, heading) in supports.values():
        tile, low = (math.floor(a[0]), math.floor(a[1])), ground_at(*a[:2])
        if tile in files and low is not None and 5 < a[2] - low < 150:
            turn = int(heading % (2 * math.pi) / (2 * math.pi) * 65536) & 65535
            files[tile][3].append(short([a[0] - tile[0], a[1] - tile[1]]) + tenths(a[2] - low) + struct.pack("<H", turn))

    for (a, c), f in files.items():
        counts = struct.pack("<4I", *(len(part) for part in f))
        body = f[0].tobytes() + b"".join(b"".join(part) for part in f[1:])
        write_atomic(out / "scenery" / str(ZOOM) / str(a) / f"{c}.scenery", b"SSO1" + counts + body)
    return [sum(len(f[i]) for f in files.values()) for i in range(4)], sum(20 + len(f[0]) * 8 for f in files.values())


# What a wood is made of, as `Wood` in scenery.rs reads it.
BROADLEAVED, MIXED_BROADLEAVED, MIXED_CONIFERS, PINES, FIRS = range(1, 6)
WOOD_PIXELS = 512


def wood(kind):
    """From the names of the forest inventory. Conifers that it does not name are taken for pines, the most common."""
    trees, whole = kind["essence"] or "", kind["tfv"] or ""
    if trees == "Mixte":
        return MIXED_CONIFERS if "conifères prépondérants" in whole else MIXED_BROADLEAVED
    if trees in ("NC", "NR", ""):       # heath, meadows and clearings
        return 0
    if trees in ("Sapin, épicéa", "Douglas", "Mélèze") or "autre conifère" in whole:
        return FIRS
    return PINES if trees.startswith("Pin") or trees == "Conifères" else BROADLEAVED


def build_woods(args):
    out, x, y = args
    path = topo_path("foret", x, y)
    if not path.exists():
        return False
    shapes = []
    for thing in json.loads(gzip.decompress(path.read_bytes())):
        kind = wood(thing["properties"])
        for polygon in thing["geometry"]["coordinates"] if kind else []:
            rings = [[((tx - x) * WOOD_PIXELS, (ty - y) * WOOD_PIXELS)
                      for tx, ty in (tile_at(q[1], q[0], TOPO_ZOOM) for q in ring)] for ring in polygon]
            shapes.append((area_of(rings[0]), kind, rings))
    image = Image.new("L", (WOOD_PIXELS, WOOD_PIXELS))
    draw = ImageDraw.Draw(image)
    # The large ones first: whatever fills their holes comes after.
    for _, kind, rings in sorted(shapes, key=lambda s: -s[0]):
        for i, ring in enumerate(rings):
            draw.polygon(ring, fill=0 if i else kind)
    write_atomic(out / "woods" / str(TOPO_ZOOM) / str(x) / f"{y}.woods", image.tobytes())
    return True


def woods(area, workers):
    out = ROOT / "data" / "terrain" / area["name"]
    with ProcessPoolExecutor(workers) as pool:
        made = sum(pool.map(build_woods, [(out, x, y) for x, y in topo_tiles(area)]))
    describe(area, woods_credits=WOODS_CREDITS)
    print(made, "maps of woods")


def build(area, workers):
    woods(area, workers)
    out = ROOT / "data" / "terrain" / area["name"]
    fine = set()
    for samples, x, y in blocks(area):
        if samples == FINE:
            fine |= {(x + i, y + j) for i in range(BLOCK // FINE) for j in range(BLOCK // FINE)}
    jobs = [(out, s, x, y, fine if s == COARSE else set()) for s, x, y in blocks(area)]
    start, totals = time.time(), np.zeros(4, int)
    with ProcessPoolExecutor(workers) as pool:
        for i, (counts, _) in enumerate(pool.map(build_block, jobs), 1):
            totals += counts
            if i % 40 == 0 or i == len(jobs):
                print(f"{i}/{len(jobs)} blocks, {time.time() - start:.0f} s", flush=True)
    describe(area, scenery_credits=CREDITS)
    print("{:,} trees, {:,} buildings, {:,} pieces of cable, {:,} pylons".format(*totals))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["download", "build", "woods"])
    parser.add_argument("area", type=Path)
    parser.add_argument("--workers", type=int, help="parallel requests (default 8) or processes (default: all but two)")
    args = parser.parse_args()
    area = json.loads(args.area.read_text())
    if args.command == "download":
        download(area, args.workers or 8)
    else:
        make = build if args.command == "build" else woods
        make(area, args.workers or max(1, (os.cpu_count() or 4) - 2))


if __name__ == "__main__":
    main()
