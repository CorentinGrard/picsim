#!/usr/bin/env python3
"""The map of the flight computer: heights, water, main roads and towns, from the terrain that the game shows.

    computer_map.py download tools/terrain/areas/lfnl.json     main roads and towns, about 21 MB around LFNL
    computer_map.py build    tools/terrain/areas/lfnl.json     data/terrain/<name>/map.xcm

XCSoar reads it as one of its own maps: a zip file with a picture of the heights and with shapes. Airfields are not in it: the
game adds them when it starts XCSoar, because they come from OpenStreetMap, which has another licence.
"""

import gzip
import io
import json
import math
import struct
import sys
import time
import urllib.parse
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image

import scenery
import terrain
import ways

ROOT = terrain.ROOT
# Written into the map. The game says the same in `CREDITS` of main.gd.
SOURCES = "Relief, water, roads and towns: IGN RGE ALTI, BD TOPO and ADMIN EXPRESS. Etalab 2.0 open licence."
STEP = 1 / 600                  # degrees between two heights: 185 m southwards
BLOCK = 256                     # pixels per side of one part of the picture, which is read alone
WATER, UNKNOWN = -30001, -32768 # what stands for the height of water, and where there is none
STRAIGHT = 25.0                 # metres that a corner may be off when a line is made simpler
SMALLEST_WATER = 40_000.0       # square metres
SHORTEST_ROAD = 60.0            # metres: shorter ones only join others at crossings
ROADS = ("BDTOPO_V3:troncon_de_route", "importance,geometrie", "importance IN ('1','2','3') AND fictif=false")
TOWNS = ("ADMINEXPRESS-COG-CARTO.LATEST:chef_lieu_de_commune", "nom_officiel,code_insee_de_la_commune,geometrie", "")
PEOPLE = ("BDTOPO_V3:commune", "code_insee,population", "")
# Shapes in the order in which they are drawn: how far one sees when they appear, kilometres, which column is written beside
# them, their colour, how wide a line is, and from where on the words are shown, and shown larger.
LAYERS = {
    "water_area": "100,,,85,160,255,1,100,0", "roadbig_line": "60,,,240,64,64,3,60,0", "roadmedium_line": "25,,,240,64,64,2,25,0",
    "roadsmall_line": "8,,,240,64,64,1,8,0", "city_point": "100,,1,223,223,0,1,100,30", "town_point": "25,,1,223,223,0,1,25,5",
    "village_point": "8,,1,223,223,0,1,8,0"}
LARGE = {"city_point": 25_000, "town_point": 3_000, "village_point": 0}     # people
NAME_LENGTH = 40


def extent(area):
    """The tiles of the coarsest level that hold all of it, and its corners: west, south, east, north."""
    n = 2 ** scenery.TOPO_ZOOM
    tiles = scenery.wide_tiles(area)
    x0, x1 = min(t[0] for t in tiles), max(t[0] for t in tiles) + 1
    y0, y1 = min(t[1] for t in tiles), max(t[1] for t in tiles) + 1
    north, south = (scenery.corner(0, y, scenery.TOPO_ZOOM)[0] for y in (y0, y1))
    return tiles, (x0 / n * 360 - 180, south, x1 / n * 360 - 180, north)


# --- Download ----------------------------------------------------------------

def ask(layer, box, count, start=0):
    name, properties, only = layer
    geometry = "geometrie"
    where = f"BBOX({geometry},{','.join(f'{v:.5f}' for v in box)},'CRS:84')" + (f" AND {only}" if only else "")
    query = urllib.parse.urlencode({
        "SERVICE": "WFS", "VERSION": "2.0.0", "REQUEST": "GetFeature", "TYPENAMES": name, "PROPERTYNAME": properties,
        "OUTPUTFORMAT": "application/json", "SRSNAME": "CRS:84", "CQL_FILTER": where, "SORTBY": "cleabs",
        "COUNT": count, "STARTINDEX": start})
    for attempt in range(6):
        try:
            with urllib.request.urlopen(f"{scenery.WFS}?{query}", timeout=120) as r:
                return json.load(r)["features"]
        except (OSError, ValueError) as e:
            error = e
            time.sleep(2 ** attempt)
    raise RuntimeError(f"{name} {box}: {error!r}")


def raw_path(kind, i, j):
    return terrain.raw() / "computer" / f"{kind}_{i}_{j}.json.gz"


def pieces(area):
    """Squares of half a degree, by their number from the corner of the world."""
    west, south, east, north = extent(area)[1]
    return [(i, j) for j in range(math.floor(south * 2), math.ceil(north * 2))
            for i in range(math.floor(west * 2), math.ceil(east * 2))]


def download_piece(kind, i, j):
    layer, found, page = {"roads": ROADS, "towns": TOWNS, "people": PEOPLE}[kind], [], 5000
    while True:
        new = ask(layer, (i / 2, j / 2, (i + 1) / 2, (j + 1) / 2), page, len(found))
        found += new
        if len(new) < page:
            break
    for f in found:
        if kind == "people":
            del f["geometry"]
    terrain.write_atomic(raw_path(kind, i, j), gzip.compress(json.dumps(found).encode()))


def download(area):
    if terrain.source():
        return print("Nothing to do: scenery.py fetched it already.")
    scenery.get([(download_piece, (kind, i, j)) for kind in ("roads", "towns", "people") for i, j in pieces(area)
                 if not raw_path(kind, i, j).exists()], 6)


def kept(area, kind):
    """What was downloaded, each thing once: those on a border are in several pieces."""
    if terrain.source():
        return terrain.source().computer(area, kind)
    found = {}
    for piece in pieces(area):
        for f in json.loads(gzip.decompress(raw_path(kind, *piece).read_bytes())):
            found[f["id"]] = f
    return list(found.values())


# --- Heights -----------------------------------------------------------------

def heights(area, out):
    """Rows from north to south, metres, with `WATER` on the sea, and the place of the first one."""
    tiles, (west, south, east, north) = extent(area)
    # Whole blocks: nothing is known at the end of the last ones.
    cols, rows = (math.ceil((b - a) / STEP / BLOCK) * BLOCK for a, b in ((west, east), (south, north)))
    n = 2 ** scenery.TOPO_ZOOM
    x = (np.arange(cols) * STEP + west + STEP / 2 + 180) / 360 * n
    lat = np.radians(north - STEP / 2 - np.arange(rows) * STEP)
    y = (1 - np.arcsinh(np.tan(lat)) / math.pi) / 2 * n
    metres = np.full((rows, cols), float(UNKNOWN))
    sea = np.zeros((rows, cols), bool)
    side = terrain.GRID - 1
    for tx, ty in tiles:
        c, r = np.flatnonzero(np.floor(x) == tx), np.flatnonzero(np.floor(y) == ty)
        if not len(c) or not len(r):
            continue
        relief = terrain.read_tile(out, scenery.TOPO_ZOOM, tx, ty)[0] / 2 ** terrain.MAX_SHIFT
        u, v = (x[c] - tx) * side, (y[r] - ty) * side
        i, j = np.minimum(u.astype(int), side - 1), np.minimum(v.astype(int), side - 1)
        fu, fv = u - i, (v - j)[:, None]
        square = relief[np.ix_(j, i)] * (1 - fu) + relief[np.ix_(j, i + 1)] * fu
        below = relief[np.ix_(j + 1, i)] * (1 - fu) + relief[np.ix_(j + 1, i + 1)] * fu
        metres[np.ix_(r, c)] = square * (1 - fv) + below * fv
        land = np.frombuffer((out / "land" / str(terrain.LAND_ZOOM) / str(tx) / f"{ty}.land").read_bytes(), "u1")
        land = land.reshape(terrain.LAND_PIXELS, terrain.LAND_PIXELS)
        pixel = [((p * terrain.LAND_PIXELS).astype(int)) for p in ((x[c] - tx), (y[r] - ty))]
        # Lakes are shapes, which are sharper.
        sea[np.ix_(r, c)] = np.isin(land[np.ix_(pixel[1], pixel[0])], ways.SEA) & (metres[np.ix_(r, c)] < 1.0)
    return (np.where(sea, WATER, np.round(metres)).astype(int) & 0xffff).astype("<u2"), (west + STEP / 2, north - STEP / 2)


def picture_of(rows):
    """The heights as one JPEG 2000 picture without loss, in blocks. Pillow 12 mixes up such blocks if they have 16 bits, so it
    makes a picture of each, and these are joined. Nothing in a block depends on where it is, as its side is a power of 2."""
    blocks = []
    for top in range(0, len(rows), BLOCK):
        for left in range(0, rows.shape[1], BLOCK):
            made = io.BytesIO()
            Image.fromarray(rows[top:top + BLOCK, left:left + BLOCK]).save(made, "JPEG2000", irreversible=False, num_resolutions=5)
            blocks.append(made.getvalue())
    head, _, first = blocks[0].partition(b"\xff\x4f\xff\x51")
    start = lambda stream: stream.index(b"\xff\x90\x00\x0a")
    whole = bytearray(b"\xff\x4f\xff\x51" + first[:start(first)])
    # Size of the picture. That of the blocks is already right.
    struct.pack_into(">2I", whole, 8, rows.shape[1], len(rows))
    for i, block in enumerate(blocks):
        stream = block[len(head):]
        part = bytearray(stream[start(stream):-2])
        struct.pack_into(">H", part, 4, i)
        assert struct.unpack_from(">I", part, 6)[0] in (0, len(part)), "a block in several parts"
        struct.pack_into(">I", part, 6, len(part))
        whole += part
    whole += b"\xff\xd9"
    head = bytearray(head)
    struct.pack_into(">2I", head, head.index(b"ihdr") + 4, len(rows), rows.shape[1])
    struct.pack_into(">I", head, len(head) - 8, len(whole) + 8)
    assert head[-4:] == b"jp2c"
    return bytes(head + whole)


# --- Shapes ------------------------------------------------------------------

def shapes_file(kind, lines):
    """The two files of a shapefile that hold places. `lines` has the pieces of each shape, degrees eastwards and northwards."""
    if kind == 1:
        records = [struct.pack("<i2d", 1, *line[0][0]) for line in lines]
    else:
        records = []
        for parts in lines:
            points = np.concatenate(parts)
            starts = np.cumsum([0] + [len(p) for p in parts[:-1]])
            records.append(struct.pack("<i4d2i", kind, *points.min(0), *points.max(0), len(parts), len(points))
                           + starts.astype("<i4").tobytes() + points.astype("<f8").tobytes())
    every = np.concatenate([p for parts in lines for p in parts])
    box = struct.pack("<8d", *every.min(0), *every.max(0), 0, 0, 0, 0)
    head = lambda size: struct.pack(">7i", 9994, 0, 0, 0, 0, 0, size // 2) + struct.pack("<2i", 1000, kind) + box
    body, index = b"", b""
    at = 100
    parts = []
    for i, record in enumerate(records, 1):
        parts.append(struct.pack(">2i", i, len(record) // 2) + record)
        index += struct.pack(">2i", at // 2, len(record) // 2)
        at += len(record) + 8
    body = b"".join(parts)
    return head(at) + body, head(100 + len(index)) + index


def names_file(names):
    """The table beside the shapes. XCSoar wants one even where nothing has a name."""
    width = NAME_LENGTH if names[0] else 1
    head = struct.pack("<4B I 2H 20x", 3, 126, 1, 1, len(names), 65, 1 + width)
    column = struct.pack("<11sc4xBB14x", b"NAME", b"C", width, 0)
    rows = b""
    for name in names:
        text = name.encode()
        while len(text) > width:
            name = name[:-1]
            text = name.encode()
        rows += b" " + text.ljust(width)
    return head + column + b"\r" + rows + b"\x1a"


def metres_of(points, lat):
    return points * [111_320.0 * math.cos(math.radians(lat)), 110_950.0]


def simpler(line, ring=False):
    flat = metres_of(line, line[0][1])
    left = (ways.simpler_ring if ring else ways.simpler)(flat, STRAIGHT)
    return left / [111_320.0 * math.cos(math.radians(line[0][1])), 110_950.0]


def water(area, out):
    """Lakes and wide rivers, from the files that the game draws them with. Each tile brings its own part."""
    n, found = 2 ** ways.ZOOM, []
    for x, y in extent(area)[0]:
        path = out / "ways" / str(ways.ZOOM) / str(x) / f"{y}.ways"
        if not path.exists():
            continue
        data = path.read_bytes()
        at = 16
        for _ in range(struct.unpack_from("<I", data, 4)[0]):
            count = struct.unpack_from("<H", data, at)[0]
            whole = np.frombuffer(data, "<u2", 2 * count, at + 2).reshape(-1, 2)
            at += 2 + 4 * count
            part = whole / ways.FULL * (1 + 2 * ways.MARGIN) - ways.MARGIN
            lon = (x + part[:, 0]) / n * 360 - 180
            lat = np.degrees(np.arctan(np.sinh(math.pi * (1 - 2 * (y + part[:, 1]) / n))))
            ring = np.stack([lon, lat], 1)
            flat = metres_of(ring - ring[0], lat[0])
            surface = abs(ways.turned(flat))
            if surface > SMALLEST_WATER:
                ring = simpler(ring, True)
                if len(ring) >= 3:
                    # They go around clockwise.
                    if ways.turned(ring) > 0:
                        ring = ring[::-1]
                    found.append([np.concatenate([ring, ring[:1]])])
    return found


def joined(lines):
    """Longer lines from pieces that follow each other, so that they can be made simpler."""
    ends, left = {}, {i: line for i, line in enumerate(lines)}
    key = lambda p: (round(p[0], 6), round(p[1], 6))
    for i, line in left.items():
        for end in (0, -1):
            ends.setdefault(key(line[end]), []).append(i)
    out = []
    while left:
        _, line = left.popitem()
        for _ in range(2):
            while True:
                there = ends[key(line[-1])]
                following = [i for i in there if i in left]
                if len(there) != 2 or not following:
                    break
                more = left.pop(following[0])
                line = np.concatenate([line, (more if key(more[0]) == key(line[-1]) else more[::-1])[1:]])
            line = line[::-1]
        out.append(line)
    return out


def roads(area):
    names = {"1": "roadbig_line", "2": "roadmedium_line", "3": "roadsmall_line"}
    found = {name: [] for name in names.values()}
    for f in kept(area, "roads"):
        shape = f["geometry"]
        for line in [shape["coordinates"]] if shape["type"] == "LineString" else shape["coordinates"]:
            found[names[f["properties"]["importance"]]].append(np.asarray(line, float)[:, :2])
    long = lambda line: np.hypot(*np.diff(metres_of(line, line[0][1]), axis=0).T).sum() > SHORTEST_ROAD
    return {name: [[simpler(line)] for line in joined(lines) if long(line)] for name, lines in found.items() if lines}


def towns(area):
    people = {f["properties"]["code_insee"]: f["properties"]["population"] or 0 for f in kept(area, "people")}
    found = {name: [] for name in LARGE}
    for f in kept(area, "towns"):
        p = f["properties"]
        size = people.get(p["code_insee_de_la_commune"], 0)
        name = next(name for name, least in LARGE.items() if size >= least)
        found[name].append((size, p["nom_officiel"], [np.asarray([f["geometry"]["coordinates"][:2]], float)]))
    # The largest first: a name is only written where there is still room.
    return {name: sorted(places, key=lambda t: (-t[0], t[1])) for name, places in found.items() if places}


def build(area):
    out = ROOT / "data" / "terrain" / area["name"]
    rows, first = heights(area, out)
    picture = picture_of(rows)
    assert np.array_equal(np.asarray(Image.open(io.BytesIO(picture))), rows), "the picture of the heights is wrong"
    files = {"terrain.jp2": picture, "terrain.j2w": "".join(f"{v:.10f}\n" for v in (STEP, 0, 0, -STEP, *first))}
    shown = {}
    lines = {"water_area": water(area, out), **roads(area)}
    for name, shapes in lines.items():
        shown[name] = (5 if name.endswith("area") else 3, shapes, [""] * len(shapes))
    for name, places in towns(area).items():
        shown[name] = (1, [p[2] for p in places], [p[1] for p in places])
    for name, (kind, shapes, names) in shown.items():
        files[name + ".shp"], files[name + ".shx"] = shapes_file(kind, shapes)
        files[name + ".dbf"] = names_file(names)
    files["topology.tpl"] = "* filename, range, icon, label_index, r, g, b, pen_width, label_range, label_important_range\n" \
        + "".join(f"{name},{how}\n" for name, how in LAYERS.items() if name in shown)
    from_where = terrain.source()
    sources = f"{from_where.CREDITS}\n{from_where.COMPUTER_SOURCES}\n{getattr(from_where, 'AROUND', '')}" if from_where else SOURCES
    files["info.txt"] = f"map name: {area['title']}\ngenerator: tools/terrain/computer_map.py of PicSim\n{sources}\n{terrain.LAND_CREDITS}\n"
    made = io.BytesIO()
    with zipfile.ZipFile(made, "w") as z:
        for name, content in files.items():
            # XCSoar reads heights in pieces, which a compressed file would make slow.
            packed = zipfile.ZIP_STORED if name.startswith("terrain.jp2") else zipfile.ZIP_DEFLATED
            entry = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            z.writestr(entry, content, packed)
    terrain.write_atomic(out / "map.xcm", made.getvalue())
    print(f"{out / 'map.xcm'}: {len(made.getvalue()) / 1e6:.1f} MB, {rows.shape[1]} × {rows.shape[0]} heights ({len(files['terrain.jp2']) / 1e6:.1f} MB)")
    for name, (_, shapes, _) in shown.items():
        print(f"  {name}: {len(shapes)} shapes, {sum(len(p) for s in shapes for p in s)} points, {len(files[name + '.shp']) / 1e6:.1f} MB")


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in ("download", "build"):
        sys.exit(__doc__)
    area = terrain.read_area(Path(sys.argv[2]))
    {"download": download, "build": build}[sys.argv[1]](area)


if __name__ == "__main__":
    main()
