#!/usr/bin/env python3
"""Prepare what stands on the ground, from IGN open data (Etalab 2.0 licence): trees, buildings, power lines.

    scenery.py download areas/lfnl.json            fetch what is missing into data/raw
    scenery.py build    areas/lfnl.json            write it next to the tiles of terrain.py
    scenery.py woods    areas/lfnl.json            only the map of which trees grow where, part of `build`
    scenery.py ways     areas/lfnl.json            only roads, water and vineyards, part of `build` (see ways.py)

Every tree is where the LiDAR HD survey found one, with its height and width, and every roof has the shape that the
survey measured. Run `terrain.py build` first: trees and roofs take their colours from its images. The file format is
described in README.md.
"""
import argparse, gzip, io, json, math, os, struct, sys, time, urllib.parse, urllib.request
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor, as_completed
from pathlib import Path

# There is a process for each core already. With threads of their own, they would mostly wait for each other.
for library in ("OMP", "OPENBLAS"):
    os.environ.setdefault(f"{library}_NUM_THREADS", "1")
import numpy as np
from PIL import Image, ImageDraw

import buildings
import photos
from terrain import (HALF, ROOT, describe, fetch, piece, raw, read_area, region_tiles, source, tile_at, tile_path,
                     write_atomic)

# Height of everything above the bare ground.
HEIGHTS = "IGNF_LIDAR-HD_MNH_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93"
WFS = "https://data.geopf.fr/wfs/ows"
# What covers the ground, found by IGN on its aerial images in cells of 20 cm (CoSIA): the newest images first, then
# those that fill its gaps. The server only gives it as a picture, so a colour stands for each class.
COVERS = ("IGNF_COSIA_2024-2026", "IGNF_COSIA_2021-2023")
WOODS_CREDITS = "Kinds of trees: IGN BD Forêt. Etalab 2.0 open licence."
CREDITS = "Trees, buildings and power lines: IGN LiDAR HD, BD TOPO and CoSIA. Etalab 2.0 open licence."

ZOOM = 16                   # one file covers one tile of this zoom, 440 m wide in France
TOPO_ZOOM = 12              # buildings and lines are asked for by tiles of this zoom
# Layers of the server, what to ask about each thing, and what to sort them by.
TOPO = {"bati": ("BDTOPO_V3:batiment", "nature,usage_1,construction_legere,hauteur,nombre_d_etages,"
                     "materiaux_des_murs,materiaux_de_la_toiture,geometrie", "cleabs"),
        "ligne_electrique": ("BDTOPO_V3:ligne_electrique", "voltage,geometrie", "cleabs"),
        "pylone": ("BDTOPO_V3:pylone", "hauteur,geometrie", "cleabs"),
        "foret": ("LANDCOVER.FORESTINVENTORY.V2:formation_vegetale", "essence,tfv,geom", "id"),
        "haie": ("BDTOPO_V3:haie", "geometrie", "cleabs"),
        "route": ("BDTOPO_V3:troncon_de_route", "nature,largeur_de_chaussee,nombre_de_voies,position_par_rapport_au_sol,"
                  "etat_de_l_objet,geometrie", "cleabs"),
        "eau": ("BDTOPO_V3:surface_hydrographique", "nature,persistance,position_par_rapport_au_sol,geometrie", "cleabs"),
        "champ": ("RPG.LATEST:parcelles_graphiques", "code_cultu,geom", "num_parcel")}
# Water shines from much further away than anything else shows.
WIDE = ("eau",)
BLOCK = 2048                # pixels per side of one request for heights
# Height samples per tile: 1.7 m apart at LFNL, or 0.9 m where the relief has finer tiles too.
COARSE, FINE = 256, 512
# Roofs need the finer ones everywhere. They are asked for by squares, this many per tile each way: 80 m wide in France.
SQUARES = 4
SMALLEST_YARD = 9           # square metres: smaller ones are shafts

# Classes of CoSIA, from 1. 0 is not known.
CLASSES = (("building", 0xce7079), ("sealed", 0xa6aab7), ("gravel", 0x987752), ("pool", 0x62d0ff), ("water", 0x3375a1),
           ("snow", 0xe9effe), ("greenhouse", 0xb9e2d4), ("bare", 0xbbb096), ("conifer", 0x126421), ("leafy", 0x4c9129),
           ("shrub", 0xb5c335), ("grass", 0x8cd76a), ("crop", 0xdecf55), ("ploughed", 0xd0a349), ("vine", 0xb08290))
CLASS = {name: i for i, (name, _) in enumerate(CLASSES, 1)}


# --- Download ----------------------------------------------------------------

def blocks(area):
    """Requests for heights, as (samples per tile, x, y) of their first tile. Regions with coarser tiles have none, unless
    they say so."""
    out = []
    for samples in (COARSE, FINE):
        n = BLOCK // samples
        for region in area["regions"]:
            if (region["zoom"] < ZOOM and not region.get("scenery")) or (samples == FINE and region["zoom"] <= ZOOM):
                continue
            f = 2.0 ** (region["zoom"] - ZOOM)
            x0, y0, x1, y1 = (v / f / n for v in region_tiles(area, region))
            out += [(samples, x * n, y * n) for y in range(math.floor(y0), math.ceil(y1))
                    for x in range(math.floor(x0), math.ceil(x1))]
    return sorted(set(out))


def roof_squares(area):
    """Where buildings stand outside the finer blocks: a set of squares, as (column, row), for each block of finer heights."""
    n = BLOCK // FINE * SQUARES
    here = {(x + i, y + j) for s, x, y in blocks(area) if s == COARSE
            for j in range(0, BLOCK // s, BLOCK // FINE) for i in range(0, BLOCK // s, BLOCK // FINE)}
    out = {b: set() for b in here if not heights_path(FINE, *b).exists()}
    for tx, ty in topo_tiles(area):
        for b in json.loads(gzip.decompress(topo_path("bati", tx, ty).read_bytes())):
            for polygon in b["geometry"]["coordinates"]:
                # Corner by corner: numpy is slower for that few.
                corners = [tile_at(q[1], q[0], ZOOM) for q in polygon[0]]
                low, high = ([math.floor(f(c[a] for c in corners) * SQUARES + past) for a in (0, 1)]
                             for f, past in ((min, -0.02), (max, 0.02)))
                for col in range(low[0], high[0] + 1):
                    for row in range(low[1], high[1] + 1):
                        block = out.get((col // n * (n // SQUARES), row // n * (n // SQUARES)))
                        if block is not None:
                            block.add((col % n, row % n))
    return {b: squares for b, squares in out.items() if squares}


def rectangles(squares):
    """The same squares in fewer pieces, as (column, row, columns, rows)."""
    left, out = set(squares), []
    while left:
        col, row = min(left, key=lambda s: s[::-1])
        w = h = 1
        while (col + w, row) in left:
            w += 1
        while all((col + i, row + h) in left for i in range(w)):
            h += 1
        left -= {(col + i, row + j) for i in range(w) for j in range(h)}
        out.append((col, row, w, h))
    return out


def heights_path(samples, x, y):
    return raw() / "heights" / str(samples) / f"{x}_{y}.npz"


def roofs_path(x, y):
    return raw() / "heights" / "roofs" / f"{x}_{y}.npz"


def fetch_heights(samples, x, y, width, height):
    """Heights above the ground in quarters of a metre, which is finer than the survey, from a place in tiles."""
    size = 2 * HALF / 2 ** ZOOM
    box = (-HALF + x * size, HALF - (y + height / samples) * size, -HALF + (x + width / samples) * size, HALF - y * size)
    metres = np.frombuffer(fetch(HEIGHTS, "image/x-bil;bits=32", box, width, height), "<f4").reshape(height, width)
    known = np.isfinite(metres) & (metres > 0) & (metres < 200)
    return np.round(np.where(known, metres, 0) * 4).clip(0, 255).astype("u1")


def download_heights(samples, x, y):
    packed = io.BytesIO()
    np.savez_compressed(packed, quarters=fetch_heights(samples, x, y, BLOCK, BLOCK))
    write_atomic(heights_path(samples, x, y), packed.getvalue())


def download_roofs(x, y, squares):
    """The finer heights of a block, only where there are buildings."""
    side = FINE // SQUARES
    quarters, known = np.zeros((BLOCK, BLOCK), "u1"), np.zeros((BLOCK // side, BLOCK // side), bool)
    for col, row, w, h in rectangles(squares):
        found = fetch_heights(FINE, x + col / SQUARES, y + row / SQUARES, w * side, h * side)
        quarters[row * side:(row + h) * side, col * side:(col + w) * side] = found
        known[row:row + h, col:col + w] = True
    packed = io.BytesIO()
    np.savez_compressed(packed, quarters=quarters, known=known)
    write_atomic(roofs_path(x, y), packed.getvalue())


def cover_path(samples, x, y):
    return raw() / "cover" / str(samples) / f"{x}_{y}.npz"


def classes_of(picture):
    """The class of each pixel of a picture of CoSIA. Between two classes the server mixes their colours: not known."""
    rgba = np.asarray(picture.convert("RGBA")).astype("i2")
    classes = np.zeros(rgba.shape[:2], "u1")
    for i, (_, colour) in enumerate(CLASSES, 1):
        there = np.array([colour >> 16, colour >> 8 & 255, colour & 255], "i2")
        classes[(np.abs(rgba[..., :3] - there) <= 12).all(-1) & (rgba[..., 3] > 0)] = i
    return classes


def download_cover(samples, x, y):
    size, n = 2 * HALF / 2 ** ZOOM, BLOCK // samples
    box = (-HALF + x * size, HALF - (y + n) * size, -HALF + (x + n) * size, HALF - y * size)
    classes = np.zeros((BLOCK, BLOCK), "u1")
    for layer in COVERS:
        found = classes_of(Image.open(io.BytesIO(fetch(layer, "image/png", box, BLOCK))))
        classes = np.where(classes == 0, found, classes)
        if (classes == 0).mean() < 0.15:    # only borders between classes are left
            break
    packed = io.BytesIO()
    np.savez_compressed(packed, classes=classes)
    write_atomic(cover_path(samples, x, y), packed.getvalue())


def topo_path(kind, x, y):
    return raw() / "topo" / kind / f"{x}_{y}.json.gz"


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


def wide_tiles(area):
    """The same squares as `topo_tiles`, for all of the land that one sees."""
    ends = [[v * 2.0 ** (TOPO_ZOOM - r["zoom"]) for v in region_tiles(area, r)] for r in area["regions"]]
    x0, y0 = (math.floor(min(e[i] for e in ends)) for i in (0, 1))
    x1, y1 = (math.ceil(max(e[i] for e in ends)) for i in (2, 3))
    return [(x, y) for y in range(y0, y1) for x in range(x0, x1)]


def download(area, workers):
    if source():
        return source().download_scenery(area, workers)
    get([(download_topo, (kind, x, y)) for kind in TOPO for x, y in (wide_tiles if kind in WIDE else topo_tiles)(area)
         if not topo_path(kind, x, y).exists()], workers)
    get([(download_heights, b) for b in blocks(area) if not heights_path(*b).exists()]
        + [(download_cover, b) for b in blocks(area) if not cover_path(*b).exists()], workers)
    get([(download_roofs, (*b, squares)) for b, squares in sorted(roof_squares(area).items())
         if not roofs_path(*b).exists()], workers)


def get(jobs, workers):
    print(f"{len(jobs)} requests to make", flush=True)
    start, failed = time.time(), 0
    with ThreadPoolExecutor(workers) as pool:
        futures = {pool.submit(f, *key): (f.__name__, key) for f, key in jobs}
        for i, done in enumerate(as_completed(futures), 1):
            if done.exception():
                failed += 1
                name, key = futures[done]
                print("FAILED", name, *key[:3 if name != "download_roofs" else 2], done.exception(), flush=True)
            if i % 25 == 0 or i == len(jobs):
                print(f"{i}/{len(jobs)} after {time.time() - start:.0f} s", flush=True)
    if failed:
        sys.exit(f"{failed} requests failed. Run the command again to retry them.")


# --- Build -------------------------------------------------------------------

SHORTEST = 2.0              # metres. Vines and bushes lower than this stay flat, as in the image.
TALLEST_TREE = 45.0         # anything higher is a mast or an error
# What can stand 2 m high without being a tree, and what a crown is made of: a part of it at least, as grass shows
# between branches, and as the images are of another day than the survey.
BUILT = ("building", "sealed", "gravel", "pool", "greenhouse", "bare", "crop", "ploughed", "vine")
GREEN = ("leafy", "conifer", "shrub")
GREEN_PART = 0.3
# The colour of leaves, where images are too coarse to show single trees. Estimated: satellites see (107, 90, 72) where crowns
# cover the ground at Bitterwasser in Namibia, but red sand still shines through them.
LEAVES = (84, 84, 58)
# Kinds of trees, as `Leaves` in scenery.rs reads them.
LEAFY, CONIFER, SHRUB = 1, 2, 3
# A building that the map lacks: square metres, height, and part of the box around it that it fills. A large one that
# fills less is a row of cabins.
SMALLEST_HOUSE, LARGE_HOUSE, LOWEST_HOUSE = 25.0, 80.0, 1.7
BOXY, LARGE_BOXY = 0.5, 0.7
# On a cliff, the height above the ground is partly that of the cliff. Slopes (metres up per metre) and the
# tallest tree to believe there.
CLIFFS = ([0.7, 1.0, 2.0], [TALLEST_TREE, 15.0, 5.0])
# Hedges. The map only has a line for each, some 3 m from the real one: how far beside it to look, and the lowest leaves
# that count, metres. Bushes stand on every other square of so many to a tile each way, 2.4 m apart in France, and are so
# wide. Those below tall trees have this part of their height, up to so much. Where the survey has nothing, but both the
# map and the images have a hedge, it is so high. The last four are estimated.
HEDGE_REACH, LOWEST_HEDGE, USUAL_HEDGE = 5.0, 0.6, 2.0
BUSHES, BUSH_RADIUS = 256, 1.6
BELOW_TREES = (0.45, 3.0)
SAG = 1500.0                # metres: a cable hangs like a curve of this radius at its lowest point. Estimated.
CABLE_GAP = 4.0             # metres between the three cables. Estimated.


def find_crowns(heights, reach, smooth):
    """Splits the canopy into trees. Returns the pixel of each treetop, and the treetop of each pixel.

    Every pixel climbs to the highest one within `reach` pixels, and again, until it stands on a treetop. The heights are
    smoothed so many times first, or each bough would be a tree.
    """
    n, m = heights.shape
    soft = heights.astype("f4")
    for _ in range(smooth):
        p = np.pad(soft, 1, mode="edge")
        rows = p[:-2] + 2 * p[1:-1] + p[2:]
        soft = (rows[:, :-2] + 2 * rows[:, 1:-1] + rows[:, 2:]) / 16
    soft = soft.astype("f8")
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


def patches(there):
    """The pixels of each patch of a mostly empty picture, as rows and columns."""
    rows, cols = np.nonzero(there)
    if not len(rows):
        return []
    first = np.flatnonzero(np.r_[True, (np.diff(rows) != 0) | (np.diff(cols) != 1)])
    last = np.r_[first[1:], len(rows)] - 1
    parent = list(range(len(first)))

    def top(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    # Runs of pixels that touch one of the row before belong together.
    runs = list(zip(rows[first].tolist(), cols[first].tolist(), cols[last].tolist()))
    above = 0
    for i, (row, start, end) in enumerate(runs):
        while runs[above][0] < row - 1 or (runs[above][0] == row - 1 and runs[above][2] < start):
            above += 1
        j = above
        while runs[j][0] == row - 1 and runs[j][1] <= end:
            parent[top(j)] = top(i)
            j += 1
    groups = {}
    for i in range(len(runs)):
        groups.setdefault(top(i), []).append(np.arange(first[i], last[i] + 1))
    return [(rows[k], cols[k]) for k in (np.concatenate(g) for g in groups.values())]


def hull(points):
    """The corners of the smallest shape without hollows around some points."""
    points = sorted(set(points))

    def half(points):
        out = []
        for p in points:
            while len(out) > 1 and ((out[-1][0] - out[-2][0]) * (p[1] - out[-2][1])
                                    <= (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0])):
                out.pop()
            out.append(p)
        return out[:-1]

    return half(points) + half(points[::-1])


def unmapped(classes, roofs, heights, metre):
    """Buildings that are on the images and in the survey, but not on the map, as boxes."""
    there = (classes == CLASS["building"]) & ~roofs & (heights > LOWEST_HOUSE)
    for rows, cols in patches(there):
        area = len(rows) / metre ** 2
        if area < SMALLEST_HOUSE:
            continue
        corners = [(float(c + i), float(r + j)) for r, c in zip(rows.tolist(), cols.tolist()) for i in (0, 1) for j in (0, 1)]
        size, box = smallest_box(hull(corners))
        # Those that lean out of a mapped roof are thin, or ragged.
        if len(rows) > (BOXY if area < LARGE_HOUSE else LARGE_BOXY) * size and min(math.dist(box[0], box[1]), math.dist(box[1], box[2])) > 3.0 * metre:
            yield [tuple(p) for p in box]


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


def roof_survey(samples, x, y):
    """The finer heights that were fetched for the roofs of a block, and in which squares they are known."""
    if samples == FINE:
        return None, None
    k, n, s = FINE // samples, BLOCK // FINE, BLOCK // FINE * SQUARES
    fine, known = np.zeros((k * BLOCK, k * BLOCK), "f4"), np.zeros((k * s, k * s), bool)
    for j in range(k):
        for i in range(k):
            place = x + i * n, y + j * n
            path = next((p for p in (heights_path(FINE, *place), roofs_path(*place)) if p.exists()), None)
            if path:
                with np.load(path) as raw:
                    fine[j * BLOCK:(j + 1) * BLOCK, i * BLOCK:(i + 1) * BLOCK] = raw["quarters"] / np.float32(4)
                    known[j * s:(j + 1) * s, i * s:(i + 1) * s] = raw["known"] if "known" in raw else True
    return (fine, known) if known.any() else (None, None)


def over(points, heights, leaves, ground):
    """The survey around a shape: places, heights above the ground and above the sea. Those of trees above it are 0.
    `heights` and `leaves` are each a map and the size of its cells."""
    (heights, step), (leaves, coarse) = heights, leaves
    left, top = np.maximum(np.floor(points.min(0) / step).astype(int) - 1, 0)
    right, bottom = np.ceil(points.max(0) / step).astype(int) + 2
    above = heights[top:bottom, left:right]
    rows, cols = np.indices(above.shape)
    px, py = (cols.ravel() + left + 0.5) * step, (rows.ravel() + top + 0.5) * step
    above = np.where(leaves[(py / coarse).astype(int), (px / coarse).astype(int)], 0, above.ravel())
    return px, py, above, above + ground(px, py)


def build_houses(out, samples, x, y, tile, found, heights, classes, relief, files):
    """Shapes and paints the buildings of a block. `tile` is the width of a tile in metres."""
    n = BLOCK // samples

    def ground(east, south):
        c, r = (np.clip(np.asarray(v) / tile * 128, 0, n * 128 - 1e-6) for v in (east, south))
        i, j = c.astype(int), r.astype(int)
        u, v = c - i, r - j
        return ((relief[j, i] * (1 - u) + relief[j, i + 1] * u) * (1 - v)
                + (relief[j + 1, i] * (1 - u) + relief[j + 1, i + 1] * u) * v)

    fine, known = roof_survey(samples, x, y)
    leaves = np.isin(classes, [CLASS[name] for name in GREEN]), tile / samples
    if not found:
        return
    buildings.find_huts(found)
    slate = buildings.slate_is_used(found)
    for b in found:
        use = heights, tile / samples
        if fine is not None:
            low, high = (np.clip(f(0) / tile * SQUARES, 0, len(known) - 1).astype(int) for f in (b.points.min, b.points.max))
            if known[low[1]:high[1] + 1, low[0]:high[0] + 1].all():
                use = fine, tile / FINE
        buildings.shape(b, *over(b.points, use, leaves, ground), use[1], slate)
        buildings.flat_roofs(b, ground)
    found = [b for b in found if b.parts]
    buildings.meet([p for b in found for p in b.parts])
    has = lambda z: any(tile_path(out, z, a << z - ZOOM, c << z - ZOOM).exists() for a, c in files)
    photo = photos.Photo(out, ZOOM, x, y, n, next(z for z in (18, 17, ZOOM) if z == ZOOM or has(z)), tile)
    for b, offset in zip(found, photo.offsets([b.points / tile for b in found])):
        b.offset = offset
        buildings.light_of(b, photo, tile)
    sun = photos.sunshine(list(buildings.pairs(found)))
    for b in found:
        middle = b.points.mean(0) / tile
        own = (x + math.floor(middle[0]), y + math.floor(middle[1]))
        if own not in files:
            continue
        corner = np.array([own[0] - x, own[1] - y]) * tile
        buildings.finish(b, sun)
        # The game knows the ground of this tile only.
        level = lambda east, south: ground(*np.clip((east, south), corner, corner + tile))
        for part in b.parts:
            colour = pack_colour(photos.encoded(part.colour)).tobytes()
            files[own][1].append(buildings.pack(b, part, level, tile, corner, colour))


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


def topo_around(kind, x, y):
    """Everything of a kind on a tile of `TOPO_ZOOM` and those around it."""
    f = 2 ** (ZOOM - TOPO_ZOOM)
    return load_topo(kind, x * f, y * f, f)


def hedge_bushes(lines, heights, green, sure, samples, metre, seed):
    """Fills the hedges of a block with bushes that reach the ground, from their lines in pixels. `green` tells where
    leaves may be, and `sure` where the images show some. Returns their places in pixels, then their heights and radii in metres."""
    if not lines:
        return np.zeros((4, 0))
    zone = Image.new("1", (BLOCK, BLOCK))
    draw = ImageDraw.Draw(zone)
    for line in lines:
        draw.line(line, fill=1, width=max(1, round(2 * HEDGE_REACH * metre)), joint="curve")
    k = samples // BUSHES       # pixels between two bushes
    n = BLOCK // k
    seen = heights >= LOWEST_HEDGE
    there = np.where(np.asarray(zone) & green & (seen | sure), np.where(seen, heights, USUAL_HEDGE), 0)
    high = there.reshape(n, k, n, k).max((1, 3))
    # Nobody sees what is below the middle of a wide row of trees.
    tall = np.pad(high > BELOW_TREES[1], 1)
    inside = np.all([tall[1 + j:n + 1 + j, 1 + i:n + 1 + i] for j in (-1, 0, 1) for i in (-1, 0, 1)], 0)
    rows, cols = np.nonzero((high > 0) & ~inside & (np.indices(high.shape).sum(0) % 2 == 0))
    high = high[rows, cols]
    random = np.random.default_rng(seed).random((3, n, n))[:, rows, cols]
    below = np.minimum(high * BELOW_TREES[0], BELOW_TREES[1])
    return np.stack([(cols + 0.2 + 0.6 * random[0]) * k, (rows + 0.2 + 0.6 * random[1]) * k,
                     np.where(high > BELOW_TREES[1], below, high) * (0.85 + 0.3 * random[2]),
                     BUSH_RADIUS * (0.85 + 0.3 * random[2])])


def build_block(args):
    out, samples, x, y, skip = args
    n = BLOCK // samples
    metre = samples / (2 * HALF / 2 ** ZOOM * math.cos(math.radians(corner(x, y + n / 2, ZOOM)[0])))  # in pixels
    with np.load(heights_path(samples, x, y)) as raw:
        heights = raw["quarters"] / np.float32(4)
    with np.load(cover_path(samples, x, y)) as raw:
        classes = raw["classes"]
    image = Image.new("RGB", (BLOCK, BLOCK))
    present = set()
    relief = np.zeros((n * 128 + 1, n * 128 + 1))
    for j in range(n):
        for i in range(n):
            found = piece(out, ZOOM, x + i, y + j)
            if found:
                ground, picture = found
                relief[j * 128:j * 128 + 129, i * 128:i * 128 + 129] = ground / 32
                image.paste(picture.convert("RGB").resize((samples, samples), Image.Resampling.BOX), (i * samples, j * samples))
                present.add((x + i, y + j))
    pixels = np.asarray(image)
    files = {t: [[], [], [], []] for t in present - skip}

    # Buildings first, so that roofs don't count as trees.
    roofs = Image.new("1", (BLOCK, BLOCK))
    draw = ImageDraw.Draw(roofs)
    found = []

    def add_building(points, info, seams=None):
        px, py = [p[0] for p in points], [p[1] for p in points]
        if max(px) < 0 or max(py) < 0 or min(px) >= BLOCK or min(py) >= BLOCK:
            return
        draw.polygon(points, fill=1)
        draw.line(points + points[:1], fill=1, width=math.ceil(3 * metre))
        if 3 <= len(points) <= buildings.MOST_CORNERS:
            found.append(buildings.Building(np.array(points) / metre, info, seams))

    for b in load_topo("bati", x, y, n):
        for polygon in b["geometry"]["coordinates"]:
            outline, *yards = (shape_in_pixels(ring, x, y, samples) for ring in polygon)
            seams = None
            yards = [y for y in yards if len(y) > 2 and area_of(y) > SMALLEST_YARD * metre ** 2]
            if yards and len(outline) + sum(len(y) + 2 for y in yards) <= buildings.MOST_CORNERS:
                outline, seams = buildings.with_yards(outline, yards)
                outline = [tuple(p) for p in outline.tolist()]
            add_building(outline, b["properties"], seams)
    mapped = len(found)
    for points in unmapped(classes, np.asarray(roofs), heights, metre):
        add_building(points, {})
    # Others than those of this block touch its border: their own block counts them.
    own = [(x + math.floor(px / BLOCK * n), y + math.floor(py / BLOCK * n)) in files
           for px, py in (b.points.mean(0) * metre for b in found)]
    added, houses = sum(own[mapped:]), sum(own)
    build_houses(out, samples, x, y, samples / metre, found, heights, classes, relief, files)

    # Trees.
    built = np.isin(classes, [CLASS[name] for name in BUILT])
    trees = np.where(np.asarray(roofs) | built | (heights > TALLEST_TREE), 0, heights)
    # Over the same distance on the ground for both.
    up = find_crowns(trees, 2, 4) if samples == FINE else find_crowns(trees, 1, 1)
    tall = np.flatnonzero(trees.ravel() >= SHORTEST)
    size = np.bincount(up[tall], minlength=up.size)
    tops = np.flatnonzero(size)
    colours = np.stack([np.bincount(up[tall], pixels[..., c].ravel()[tall], up.size)[tops] / size[tops] for c in range(3)], 1)
    part = {name: np.bincount(up[tall], classes.ravel()[tall] == CLASS[name], up.size)[tops] / size[tops] for name in GREEN}
    if not tile_path(out, ZOOM, x, y).exists():
        # On coarser images, a tree has the colour of the ground around it. Only how bright that is counts, a little.
        light = colours.mean(1, keepdims=True)
        colours = np.array(LEAVES) * (light / max(light.mean(), 1.0)) ** 0.5 if len(light) else colours
    green = sum(part.values()) + np.bincount(up[tall], classes.ravel()[tall] == 0, up.size)[tops] / size[tops]
    leaves = np.where(part["conifer"] > part["leafy"], CONIFER, np.where(part["leafy"] > 0, LEAFY, 0))
    leaves = np.where(part["shrub"] > part["leafy"] + part["conifer"], SHRUB, leaves)
    radius = np.sqrt(size[tops] / math.pi) / metre
    rows, cols = np.divmod(tops, BLOCK)
    # The middle of the crown says better than its top where the tree stands.
    fx = np.bincount(up[tall], tall % BLOCK + 0.5, up.size)[tops] / size[tops]
    fy = np.bincount(up[tall], tall // BLOCK + 0.5, up.size)[tops] / size[tops]
    record = np.zeros(len(tops), [("x", "<u2"), ("y", "<u2"), ("height", "u1"), ("radius", "u1"), ("colour", "<u2"), ("leaves", "u1")])
    tx, ty = (np.minimum(f // samples, n - 1).astype(int) for f in (fx, fy))
    record["x"], record["y"] = ((f / samples - t).clip(0, 0.99999) * 65536 for f, t in ((fx, tx), (fy, ty)))
    record["height"] = np.round(trees.ravel()[tops] * 4).clip(0, 255)
    record["radius"] = np.round(radius * 10).clip(6, 255)
    record["colour"] = pack_colour(colours)
    record["leaves"] = leaves

    step = samples / metre / 128    # metres between heights of the ground
    slope = np.hypot(*np.gradient(relief[:-1, :-1], step))
    around = np.pad(slope, 1, mode="edge")
    slope = np.max([around[1 + j:n * 128 + 1 + j, 1 + i:n * 128 + 1 + i] for j in (-1, 0, 1) for i in (-1, 0, 1)], 0)
    at = slope[(fy / samples * 128).astype(int).clip(0, n * 128 - 1), (fx / samples * 128).astype(int).clip(0, n * 128 - 1)]
    real = (record["height"] / 4 <= np.interp(at, *CLIFFS)) & (green >= GREEN_PART)
    record, tx, ty = record[real], tx[real], ty[real]

    lines = [[((a - x) * samples, (c - y) * samples) for a, c in (tile_at(q[1], q[0], ZOOM) for q in h["geometry"]["coordinates"])]
             for h in load_topo("haie", x, y, n)]
    sure = np.isin(classes, [CLASS[name] for name in GREEN])
    leafy = (sure | (classes == 0)) & ~np.asarray(roofs) & (heights <= TALLEST_TREE)
    fx, fy, high, wide = hedge_bushes(lines, heights, leafy, sure, samples, metre, (x, y))
    bushes = np.zeros(len(fx), record.dtype)
    bx, by = (f // samples for f in (fx, fy))
    bushes["x"], bushes["y"] = ((f / samples - t).clip(0, 0.99999) * 65536 for f, t in ((fx, bx), (fy, by)))
    bushes["height"], bushes["radius"] = np.round(high * 4).clip(1, 255), np.round(wide * 10)
    bushes["colour"] = pack_colour(pixels[fy.astype(int), fx.astype(int)])
    bushes["leaves"] = SHRUB
    record, tx, ty = np.r_[record, bushes], np.r_[tx, bx.astype(int)], np.r_[ty, by.astype(int)]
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
        # Cable cars have other cables than power lines, where the source knows them.
        sides, sag = (line["properties"].get(*fact) for fact in (("sides", (-1, 0, 1)), ("sag", SAG)))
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
                       a[2] + (b[2] - a[2]) * t - length * length * t * (1 - t) / 2 / sag) for t in at]
            for p, q in zip(points, points[1:]):
                tile = (math.floor((p[0] + q[0]) / 2), math.floor((p[1] + q[1]) / 2))
                low = [ground_at(*e[:2]) for e in (p, q)]
                if tile not in files or None in low:
                    continue
                for k in sides:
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
        write_atomic(out / "scenery" / str(ZOOM) / str(a) / f"{c}.scenery", b"SSO3" + counts + body)
    trees, _, cables, pylons = (sum(len(f[i]) for f in files.values()) for i in range(4))
    return [trees, houses, cables, pylons, added]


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


def woods_path(x, y):
    """The same map, ready, from a source that has it as a picture."""
    return raw() / "topo" / "woods" / f"{x}_{y}.npy"


def build_woods(args):
    out, x, y = args
    if woods_path(x, y).exists():
        write_atomic(out / "woods" / str(TOPO_ZOOM) / str(x) / f"{y}.woods", np.load(woods_path(x, y)).tobytes())
        return True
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
    describe(area, woods_credits=getattr(source(), "WOODS_CREDITS", None) if source() else WOODS_CREDITS)
    print(made, "maps of woods")


def lines(area, workers):
    import ways     # which needs this file
    out = ROOT / "data" / "terrain" / area["name"]
    near = set(topo_tiles(area))
    with ProcessPoolExecutor(workers) as pool:
        made = np.array(list(pool.map(ways.build_tile, [(out, x, y, (x, y) in near) for x, y in wide_tiles(area)], chunksize=4)))
    describe(area, ways_credits=getattr(source(), "WAYS_CREDITS", None) if source() else ways.CREDITS)
    print("{:,} outlines of water, {:,} roads and tracks, {:,} vineyards".format(*made.sum(0)))


def build(area, workers):
    woods(area, workers)
    lines(area, workers)
    out = ROOT / "data" / "terrain" / area["name"]
    fine = set()
    for samples, x, y in blocks(area):
        if samples == FINE:
            fine |= {(x + i, y + j) for i in range(BLOCK // FINE) for j in range(BLOCK // FINE)}
    jobs = [(out, s, x, y, fine if s == COARSE else set()) for s, x, y in blocks(area)]
    start, totals = time.time(), np.zeros(5, int)
    with ProcessPoolExecutor(workers) as pool:
        for i, counts in enumerate(pool.map(build_block, jobs), 1):
            totals += counts
            if i % 40 == 0 or i == len(jobs):
                print(f"{i}/{len(jobs)} blocks, {time.time() - start:.0f} s", flush=True)
    describe(area, scenery_credits=source().SCENERY_CREDITS if source() else CREDITS)
    print("{:,} trees, {:,} buildings, {:,} pieces of cable, {:,} pylons. {:,} of the buildings are not on the map.".format(*totals))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["download", "build", "woods", "ways"])
    parser.add_argument("area", type=Path)
    parser.add_argument("--workers", type=int, help="parallel requests (default 8) or processes (default: all but two)")
    args = parser.parse_args()
    area = read_area(args.area)
    if args.command == "download":
        download(area, args.workers or 8)
    else:
        make = {"build": build, "woods": woods, "ways": lines}[args.command]
        make(area, args.workers or max(1, (os.cpu_count() or 4) - 2))


if __name__ == "__main__":
    main()
