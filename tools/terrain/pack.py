#!/usr/bin/env python3
"""Pack prepared terrain into squares, the form in which players get it.

    pack.py build areas/lfnl.json            write squares into data/terrain/<name>-squares
    pack.py check areas/lfnl.json            compare them with what they were made from

Run `terrain.py` and `scenery.py` first. A square is a tile of zoom 9 of the grid that online maps use, about 55 km wide
in France, so squares have the same names all over the world. Each has a few files, one for each kind of thing, in the
open form of PMTiles 3 (https://github.com/protomaps/PMTiles). README.md describes what is in them. Of each square there
is also a coarse form, whose names have `far` in them, for whoever only sees it from afar. The last file of each form,
`about.json`, says who made it and which files belong to it, so that one that is missing or old can be told.
"""
import argparse, gzip, hashlib, io, json, math, os, shutil, struct, sys, time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

import terrain as t

SQUARE = 9
EVERYWHERE = 15             # finest zoom of images and relief away from airfields
FAR, NEAR, NEAREST = 12, 16, 18  # zooms at which IGN was asked, see `regions` in the area file. `NEAR` may be coarser
QUALITY = 70                # of WebP
COVER = 12                  # zoom of land cover, woods and ways
SCENERY = 16
WEBP, OTHER = 4, 0          # kinds of tiles in PMTiles
PLAIN, ZIPPED = 1, 2        # how they are packed
# Which lines of `tileset.json` name the sources of each kind.
SOURCES = {
    "images": ["credits", "world_credits"], "relief": ["credits", "world_credits"], "cover": ["land_credits", "woods_credits", "ways_credits"],
    "scenery": ["scenery_credits"],
}


# --- PMTiles -----------------------------------------------------------------

def number(z, x, y):
    """Number of a tile among those of the whole world, along a Hilbert curve."""
    total = (4 ** z - 1) // 3
    for bit in range(z - 1, -1, -1):
        s = 1 << bit
        right, down = int(x & s > 0), int(y & s > 0)
        total += s * s * ((3 * right) ^ down)
        x, y = x & (s - 1), y & (s - 1)
        if not down:
            if right:
                x, y = s - 1 - x, s - 1 - y
            x, y = y, x
    return total


def varint(value):
    out = bytearray()
    while value > 127:
        out.append(value & 127 | 128)
        value >>= 7
    out.append(value)
    return bytes(out)


def zipped(data):
    # The same bytes each time, so that the same land gives the same file.
    return gzip.compress(data, 9, mtime=0)


def listed(entries):
    """A list of tiles: (number of the first, offset, length, how many alike, or 0 for a list within the list)."""
    out, last, end = [varint(len(entries))], 0, None
    for n, *_ in entries:
        out.append(varint(n - last))
        last = n
    out += [varint(alike) for *_, alike in entries] + [varint(length) for _, _, length, _ in entries]
    for _, offset, length, _ in entries:
        out.append(varint(0 if offset == end else offset + 1))
        end = offset + length
    return zipped(b"".join(out))


def write_pack(path, tiles, kind, packing, about):
    """`tiles` maps (zoom, x, y) to bytes. Tiles with the same bytes are only kept once."""
    order = sorted((number(*key), key) for key in tiles)
    entries, blobs, where, end = [], [], {}, 0
    for n, key in order:
        blob = tiles[key]
        name = hashlib.sha256(blob).digest()
        if name not in where:
            where[name] = end
            blobs.append(blob)
            end += len(blob)
        if entries and entries[-1][1] == where[name] and entries[-1][0] + entries[-1][3] == n:
            entries[-1][3] += 1
        else:
            entries.append([n, where[name], len(blob), 1])
    root, leaves, size = listed(entries), b"", 4096
    # A reader gets the head and the first list in its first 16 KiB.
    while len(root) > 16384 - 127:
        parts, leaves = [], b""
        for i in range(0, len(entries), size):
            leaf = listed(entries[i:i + size])
            parts.append([entries[i][0], len(leaves), len(leaf), 0])
            leaves += leaf
        root, size = listed(parts), size * 2
    text = zipped(json.dumps(about, separators=(",", ":"), ensure_ascii=False).encode())
    zooms = [key[0] for key in tiles]
    top = min(key for key in tiles)
    k = 2 ** top[0]
    west, east = (360 * (top[1] + i) / k - 180 for i in (0, 1))
    north, south = (math.degrees(math.atan(math.sinh(math.pi * (1 - 2 * (top[2] + i) / k)))) for i in (0, 1))
    e7 = lambda *degrees: struct.pack("<2i", *(round(d * 1e7) for d in degrees))
    at = [127, 127 + len(root), 127 + len(root) + len(text), 127 + len(root) + len(text) + len(leaves)]
    head = struct.pack("<7sB11Q6B", b"PMTiles", 3, at[0], len(root), at[1], len(text), at[2], len(leaves), at[3], end,
                       len(order), len(entries), len(blobs), 1, ZIPPED, packing, kind, min(zooms), max(zooms))
    head += e7(west, south) + e7(east, north) + bytes([min(zooms)]) + e7((west + east) / 2, (south + north) / 2)
    assert len(head) == 127
    t.write_atomic(path, b"".join([head, root, text, leaves, *blobs]))


# --- What is in the squares --------------------------------------------------

def finer_tiles(area):
    """The finer zooms around the airfield: zoom, how much coarser the tiles are that make up the place, their range."""
    out = []
    for region in area.get("around_airfields", []):
        align = region["zoom"] - 2
        x0, y0, x1, y1 = t.region_tiles(area, {**region, "zoom": align, "align": align})
        out.append((region["zoom"], align, (x0, y0, x1, y1)))
    return out


def near_zoom(area):
    """The finest zoom that is there for whole squares."""
    return max(region["zoom"] for region in area["regions"] if region["zoom"] <= NEAR)


def is_wanted(finer, z, x, y):
    if z <= EVERYWHERE:
        return True
    return any(z <= zoom and z >= align and x0 <= x >> (z - align) < x1 and y0 <= y >> (z - align) < y1
               for zoom, align, (x0, y0, x1, y1) in finer)


def webp(image):
    # WebP keeps colours at half the sharpness, and roofs would lose a quarter of theirs to the street. Sharper colours
    # before make up for it, for 3 % more bytes.
    light, blue, red = image.convert("YCbCr").split()
    sharper = ImageFilter.UnsharpMask(radius=2, percent=100, threshold=0)
    out = io.BytesIO()
    Image.merge("YCbCr", (light, blue.filter(sharper), red.filter(sharper))).convert("RGB").save(out, "WEBP", quality=QUALITY, method=6)
    return out.getvalue()


def finer_blocks(x, y):
    """The blocks of zoom `NEAREST` in one of zoom `NEAR`."""
    k = 2 ** (NEAREST - NEAR)
    return [(x * k + i * t.META, y * k + j * t.META) for j in range(k) for i in range(k)]


def is_there(z, x, y):
    # Where the finer ones cover all of it, IGN was not asked for the coarser one.
    return t.raw_paths(z, x, y)[0].exists() or z == NEAR and all(is_there(NEAREST, *at) for at in finer_blocks(x, y))


def original(z, x, y):
    """A block of 8 x 8 tiles as it came from IGN."""
    image, relief = t.raw_paths(z, x, y)
    if image.exists():
        return t.paint_sea(Image.open(image).convert("RGB"), np.load(relief))
    size = t.META * t.PIXELS
    whole, k = Image.new("RGB", (size, size)), 2 ** (NEAREST - NEAR)
    for i, at in enumerate(finer_blocks(x, y)):
        whole.paste(smaller(original(NEAREST, *at), k), (i % k * size // k, i // k * size // k))
    return whole


def smaller(image, times):
    return image.resize((image.width // times, image.height // times), Image.Resampling.BOX)


def cut(image, z, x, y, wanted=lambda *key: True, each=map):
    """The tiles of an image whose first one is `x`, `y`."""
    n = t.PIXELS
    parts = {(z, x + i, y + j): image.crop((i * n, j * n, (i + 1) * n, (j + 1) * n))
             for j in range(image.height // n) for i in range(image.width // n) if wanted(z, x + i, y + j)}
    return dict(zip(parts, each(webp, parts.values())))


def block_of_images(args):
    """What one block shows, at its own zoom and coarser. Also what is left of it at zoom `FAR`."""
    z, x, y, finer = args
    whole = original(z, x, y)
    wanted = lambda *key: is_wanted(finer, *key)
    tiles = cut(whole, z, x, y, wanted)
    for up in range(1, z - (NEAR if z == NEAREST else FAR)):
        tiles |= cut(smaller(whole, 2 ** up), z - up, x >> up, y >> up, wanted)
    return tiles, None if z == NEAREST else (x, y, np.asarray(smaller(whole, 2 ** (z - FAR))))


def images(square, finer, pool, near):
    x, y = square
    blocks = lambda z: ((x * k + i, y * k + j) for k in [2 ** (z - SQUARE)] for j in range(0, k, t.META)
                        for i in range(0, k, t.META) if is_there(z, x * k + i, y * k + j))
    jobs = [(near, *at, finer) for at in blocks(near)]
    jobs += [(NEAREST, *at, finer) for at in blocks(NEAREST)
             if any(is_wanted(finer, NEAREST, at[0] + i, at[1] + j) for i in range(t.META) for j in range(t.META))]
    k = 2 ** (FAR - SQUARE)
    # Where finer blocks cover the whole square, there is no other.
    far = np.array(original(FAR, x * k, y * k)) if is_there(FAR, x * k, y * k) else np.zeros((t.META * t.PIXELS, t.META * t.PIXELS, 3), "u1")
    tiles = {}
    for more, shown in pool.map(block_of_images, jobs):
        tiles |= more
        if shown:
            bx, by, pixels = shown
            size, scale = len(pixels), 2 ** (near - FAR)
            left, top = (bx - x * k * scale) * t.PIXELS // scale, (by - y * k * scale) * t.PIXELS // scale
            far[top:top + size, left:left + size] = pixels
    whole = Image.fromarray(far)
    for up in range(FAR - SQUARE + 1):
        tiles |= cut(smaller(whole, 2 ** up) if up else whole, FAR - up, x * k >> up, y * k >> up, each=pool.map)
    return tiles


def step_of(zoom, near=NEAR):
    """Heights are kept in steps of 2^-step metres: finer where wheels roll."""
    return 5 if zoom > NEAR or zoom == near < EVERYWHERE else 4 if zoom >= EVERYWHERE else 3


def pack_relief(heights, step):
    """Of each height, what its neighbours in the north and in the west don't tell. `heights` as in `terrain.py`."""
    drop = t.MAX_SHIFT - step
    h = (heights + (1 << drop >> 1)) >> drop
    e = h.copy()
    e[1:, 1:] = h[1:, 1:] - h[:-1, 1:] - h[1:, :-1] + h[:-1, :-1]
    e[0, 1:], e[1:, 0], e[0, 0] = np.diff(h[0]), np.diff(h[:, 0]), 0
    folded = (e << 1) ^ (e >> 63)
    assert folded.max() < 65536, "too steep"
    halves = folded.astype("<u2").view("u1").reshape(-1, 2)
    head = struct.pack("<4sBBHi", b"SSR1", step, 0, len(h), int(h[0, 0]))
    return zipped(head + halves[:, 0].tobytes() + halves[:, 1].tobytes())


def unpack_relief(data):
    """Heights in metres, as the game reads them."""
    data = gzip.decompress(data)
    _, step, _, grid, first = struct.unpack_from("<4sBBHi", data)
    low, high = np.frombuffer(data, "u1", 2 * grid * grid, 12).reshape(2, grid, grid).astype(np.int64)
    folded = low + 256 * high
    e = (folded >> 1) ^ -(folded & 1)
    e[0, 0] = first
    return e.cumsum(0).cumsum(1) / 2 ** step


def block_of_relief(args):
    source, keys, near = args
    out = {}
    for key in keys:
        heights, _ = t.read_tile(source, *key)
        lowest, highest = (int(v) / 2 ** t.MAX_SHIFT for v in (heights.min(), heights.max()))
        out[key] = pack_relief(heights, step_of(key[0], near)), (math.floor(lowest), math.ceil(highest))
    return out


def within(source, folder, end, square, zooms):
    """The files of a square, by zoom, x and y."""
    x, y = square
    for z in zooms:
        k = 2 ** (z - SQUARE)
        for column in range(x * k, (x + 1) * k):
            place = source / folder / str(z) / str(column)
            if place.is_dir():
                for file in place.iterdir():
                    row = int(file.stem)
                    if file.suffix == end and y * k <= row < (y + 1) * k:
                        yield (z, column, row), file


def relief(source, square, finer, pool, near):
    keys = [key for key, _ in within(source, "", ".tile", square, range(SQUARE, NEAREST + 1)) if is_wanted(finer, *key)]
    parts = [(source, keys[i:i + 64], near) for i in range(0, len(keys), 64)]
    return {key: value for part in pool.map(block_of_relief, parts) for key, value in part.items()}


def cover(source, square):
    parts = [dict(within(source, kind, f".{kind}", square, [COVER])) for kind in ("land", "woods", "ways")]
    out = {}
    for key in sorted(set().union(*parts)):
        texts = [part[key].read_bytes() if key in part else b"" for part in parts]
        out[key] = zipped(b"".join(struct.pack("<I", len(text)) + text for text in texts))
    return out


def scenery(source, square):
    return {key: zipped(file.read_bytes()) for key, file in within(source, "scenery", ".scenery", square, [SCENERY])}


def landmarks(source):
    """The lines of OpenStreetMap by square: each is where its first place is."""
    file = source / "landmarks.csv"
    lines = file.read_text(encoding="utf-8").splitlines() if file.exists() else []
    notes = [line for line in lines if line.startswith("#")]
    first = {"windsock": 1, "line": 1, "runway": 4}
    out = {}
    for line in lines:
        words = line.split(",")
        if line and not line.startswith("#"):
            at = first.get(words[0], 2)
            x, y = t.tile_at(float(words[at]), float(words[at + 1]), SQUARE)
            out.setdefault((int(x), int(y)), list(notes)).append(line)
    return out


# --- Commands ----------------------------------------------------------------

def folders(area):
    base = t.ROOT / "data" / "terrain"
    return base / area["name"], base / f"{area['name']}-squares"


def squares_of(source):
    return sorted((int(x.name), int(y.stem)) for x in (source / str(SQUARE)).iterdir() for y in x.iterdir())


def about(info, square, near, files):
    """What the game must know of a square: who made it, the airfields that somebody measured, and its files, each with its
    length and its SHA-256."""
    out = {"credits": [text for key, text in info.items() if key.endswith("credits") and key != "chart_credits"]}
    # Only tiles of France were built before they said so themselves.
    out["chart"] = info.get("chart_credits", t.CHART_CREDITS)
    if near and is_home(info, square):
        out["airfields"] = [{"title": info["title"], "start": info["start"], "runways": info.get("runways", [])}]
    ends = lambda file: file.name.split(".far.")[-1] if not near else file.name.split(".", 1)[1]
    out["files"] = {ends(file): [file.stat().st_size, hashlib.sha256(file.read_bytes()).hexdigest()] for file in files}
    return out


def is_home(info, square):
    """Whether the flights of the area start there."""
    return tuple(int(v) for v in t.tile_at(info["start"]["lat"], info["start"]["lon"], SQUARE)) == square


def build(area, workers, only):
    source, out = folders(area)
    info = json.loads((source / "tileset.json").read_text(encoding="utf-8"))
    finer, near = finer_tiles(area), near_zoom(area)
    out.mkdir(parents=True, exist_ok=True)
    marks = landmarks(source)
    start, sizes = time.time(), {}
    with ProcessPoolExecutor(workers) as pool:
        for square in squares_of(source):
            name = f"{SQUARE}-{square[0]}-{square[1]}"
            if only and name not in only:
                continue
            for old in out.glob(f"{name}.*"):
                old.unlink()
            heights = relief(source, square, finer, pool, near)
            shown = images(square, finer, pool, near)
            grounds, things = cover(source, square), scenery(source, square)
            told = []
            # Whole, if there is more than what one sees from afar, and coarse in any case.
            forms = [("", NEAREST)] if things or any(key[0] > FAR for key in shown) else []
            for form, finest in [*forms, (".far", FAR)]:
                some = sorted((key for key in heights if key[0] <= finest), key=lambda key: number(*key))
                ranges = [n for key in some for n in heights[key][1]]
                kinds = {
                    "images": ({key: tile for key, tile in shown.items() if key[0] <= finest}, WEBP, PLAIN, {}),
                    "relief": ({key: heights[key][0] for key in some}, OTHER, ZIPPED, {"heights": ranges}),
                    "cover": (grounds, OTHER, ZIPPED, {}),
                    "scenery": ({} if form else things, OTHER, ZIPPED, {}),
                }
                files = []
                for kind, (tiles, of, packing, more) in kinds.items():
                    path = out / f"{name}{form}.{kind}.pmtiles"
                    if tiles:
                        credits = " ".join(info[key] for key in SOURCES[kind] if key in info)
                        write_pack(path, tiles, of, packing, {"name": kind, "attribution": credits, **more})
                        files.append(path)
                        sizes[f"{form[1:]} {kind}".strip()] = sizes.get(f"{form[1:]} {kind}".strip(), 0) + path.stat().st_size
                        told.append(f"{form[1:]} {kind} {path.stat().st_size / 1e6:.1f}".strip())
                if not form and square in marks:
                    files.append(out / f"{name}.landmarks.csv")
                    t.write_atomic(files[-1], ("\n".join(marks[square]) + "\n").encode())
                if not form and is_home(info, square) and (source / "map.xcm").exists():
                    files.append(out / f"{name}.map.xcm")
                    shutil.copy2(source / "map.xcm", files[-1])
                t.write_atomic(out / f"{name}{form}.about.json", json.dumps(about(info, square, not form, files), ensure_ascii=False).encode())
            print(f"{name}: {', '.join(told)} MB, after {time.time() - start:.0f} s", flush=True)
    # Of older versions of this program.
    for old in ("tileset.json", "map.xcm"):
        (out / old).unlink(missing_ok=True)
    print(", ".join(f"{kind} {size / 1e6:.0f} MB" for kind, size in sizes.items()), "in", out)


def read_pack(path):
    """All tiles of a file that `write_pack` wrote, still packed, and what it says about them."""
    data = path.read_bytes()
    fields = struct.unpack_from("<7sB11Q6B", data)
    root, root_size, text, text_size, leaves, _, tiles = fields[2:9]
    out = {}

    def read(at, size):
        rest = io.BytesIO(gzip.decompress(data[at:at + size]))

        def one():
            value = shift = 0
            while True:
                byte = rest.read(1)[0]
                value |= (byte & 127) << shift
                shift += 7
                if byte < 128:
                    return value
        n = one()
        steps, alike, lengths, offsets = ([one() for _ in range(n)] for _ in range(4))
        first = end = 0
        for i in range(n):
            first += steps[i]
            offset = end if offsets[i] == 0 and i else offsets[i] - 1
            end = offset + lengths[i]
            if not alike[i]:
                read(leaves + offset, lengths[i])
            for j in range(alike[i]):
                out[first + j] = data[tiles + offset:tiles + end]
    read(root, root_size)
    return out, json.loads(gzip.decompress(data[text:text + text_size]))


def check(area):
    source, out = folders(area)
    finer, near = finer_tiles(area), near_zoom(area)
    worst, counts = {}, {}
    names = [(square, form) for square in squares_of(source) for form in ("", ".far")]
    for square, form in names:
        name = out / f"{SQUARE}-{square[0]}-{square[1]}{form}"
        if not name.with_name(f"{name.name}.about.json").exists():
            assert not form and not scenery(source, square), f"{name} is missing"
            continue
        tiles, about = read_pack(name.with_name(f"{name.name}.relief.pmtiles"))
        order = sorted(tiles)
        for key, _ in within(source, "", ".tile", square, range(SQUARE, NEAREST + 1)):
            if not is_wanted(finer, *key) or form and key[0] > FAR:
                assert number(*key) not in tiles, key
                continue
            heights = t.read_tile(source, *key)[0] / 2 ** t.MAX_SHIFT
            packed = unpack_relief(tiles[number(*key)])
            worst[key[0]] = max(worst.get(key[0], 0), float(np.abs(packed - heights).max()))
            place = 2 * order.index(number(*key)) if key[0] < 13 else None
            if place is not None:
                assert about["heights"][place] <= heights.min() and heights.max() <= about["heights"][place + 1], key
        counts["relief"] = counts.get("relief", 0) + len(tiles)
        shown, _ = read_pack(name.with_name(f"{name.name}.images.pmtiles"))
        assert set(shown) == set(tiles), f"{name}: images and relief of different tiles"
        for kind, wanted in (("cover", cover(source, square)), ("scenery", {} if form else scenery(source, square))):
            path = name.with_name(f"{name.name}.{kind}.pmtiles")
            found = read_pack(path)[0] if path.exists() else {}
            assert found == {number(*key): tile for key, tile in wanted.items()}, f"{path} differs"
            counts[kind] = counts.get(kind, 0) + len(found)
    for zoom, off in sorted(worst.items()):
        assert off <= 0.5 / 2 ** step_of(zoom, near) + 1e-9, f"zoom {zoom}: {off} m off"
    print("ok:", ", ".join(f"{n} tiles of {kind}" for kind, n in counts.items()),
          "- heights at most", ", ".join(f"{100 * off:.0f} cm off at zoom {z}" for z, off in sorted(worst.items())))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["build", "check"])
    parser.add_argument("area", type=Path)
    parser.add_argument("--workers", type=int, help="processes (default: all but two)")
    parser.add_argument("--only", nargs="+", metavar="SQUARE", help="build only these, such as 9-261-186")
    args = parser.parse_args()
    area = t.read_area(args.area)
    if args.command == "build":
        build(area, args.workers or max(1, (os.cpu_count() or 4) - 2), args.only)
    else:
        check(area)


if __name__ == "__main__":
    sys.exit(main())
