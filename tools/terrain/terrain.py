#!/usr/bin/env python3
"""Prepare terrain for the simulator from open data: of IGN in France, or of the `source` that the area file names.

    terrain.py plan     areas/lfnl.json            show what would be downloaded
    terrain.py download areas/lfnl.json            fetch what is missing into data/raw
    terrain.py build    areas/lfnl.json            write tiles into data/terrain/<name>
    terrain.py land     areas/lfnl.json            add land cover, which decides where thermals start
    terrain.py describe areas/lfnl.json            only refresh the start and the runways

Tiles follow the world-wide Web Mercator grid used by online maps (zoom, x, y),
so every area shares one numbering. The file format is described in README.md.
"""
import argparse, importlib, io, json, math, os, struct, sys, time
import urllib.error, urllib.parse, urllib.request
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor, as_completed
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
WMS = "https://data.geopf.fr/wms-r/wms"
IMAGES = "HR.ORTHOIMAGERY.ORTHOPHOTOS"
# Tried in order: the second fills the holes left by the first. What is left is sea.
RELIEF = ["IGNF_LIDAR-HD_MNT_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93", "ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES"]
CREDITS = "Relief: IGN LiDAR HD and RGE ALTI. Images: IGN BD ORTHO. Etalab 2.0 open licence."
CHART_CREDITS = "Relief: IGN. Airfields: © OpenStreetMap contributors"
# Land cover of the whole world, 10 m, CC BY 4.0. Files cover 3 x 3 degrees and can be read in part.
LAND = "https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/ESA_WorldCover_10m_2021_v200_{}_Map.tif"
LAND_CREDITS = ("Land cover: © ESA WorldCover project 2021, contains modified Copernicus Sentinel data (2021) "
                "processed by the ESA WorldCover consortium, CC BY 4.0.")
LAND_ZOOM = 12
LAND_PIXELS = 256           # about 28 m each in France

HALF = 6378137.0 * math.pi  # half the width of the Web Mercator square, in its own metres
META = 8                    # one request covers META x META tiles
GRID = 129                  # relief samples per tile side, both edges included
PIXELS = 512                # image pixels per tile side
MAX_SHIFT = 5               # finest relief step is 2^-5 m, about 3 cm
SEA = (38, 66, 84)          # colour given to the sea where there is no image


def read_area(path):
    """What an area file says. Also remembers its source, for the processes that work on it too."""
    area = json.loads(path.read_text(encoding="utf-8"))
    os.environ["TERRAIN_SOURCE"] = area.get("source", "ign")
    return area


def raw():
    """Where the things from the source of this area are kept."""
    return ROOT / "data" / "raw" / os.environ.get("TERRAIN_SOURCE", "ign")


def source():
    """The file beside this one that knows the source, or nothing for IGN, which this one knows."""
    name = os.environ.get("TERRAIN_SOURCE", "ign")
    return None if name == "ign" else importlib.import_module(name)


# --- Tile grid ---------------------------------------------------------------

def tile_at(lat, lon, zoom):
    n = 2 ** zoom
    x = (lon + 180) / 360 * n
    y = (1 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2 * n
    return x, y


def align_of(region):
    """The zoom whose whole tiles a region is made of."""
    return int(region["square"].split("-")[0]) if "square" in region else region["align"]


def region_tiles(area, region):
    """Tile range (x0, y0, x1, y1), end excluded: the square that a region names, or so far around the start, widened
    to whole tiles of the `align` zoom."""
    if "square" in region:
        z, x, y = map(int, region["square"].split("-"))
        k = 2 ** (region["zoom"] - z)
        return x * k, y * k, (x + 1) * k, (y + 1) * k
    lat, lon = area["start"]["lat"], area["start"]["lon"]
    x, y = tile_at(lat, lon, region["align"])
    width_km = 2 * HALF * math.cos(math.radians(lat)) / 2 ** region["align"] / 1000
    r = region["half_width_km"] / width_km
    k = 2 ** (region["zoom"] - region["align"])
    return tuple(v * k for v in (math.floor(x - r), math.floor(y - r), math.ceil(x + r), math.ceil(y + r)))


def metatiles(area):
    """Every request needed, as (zoom, x, y) of its top-left tile, finest region first."""
    covered, out = [], []
    for region in sorted(area["regions"], key=lambda r: -r["zoom"]):
        x0, y0, x1, y1 = region_tiles(area, region)
        z = region["zoom"]
        assert 2 ** (z - align_of(region)) % META == 0, "align must leave whole requests"
        for y in range(y0, y1, META):
            for x in range(x0, x1, META):
                inside = lambda f, c: x * f >= c[0] and y * f >= c[1] and (x + META) * f <= c[2] and (y + META) * f <= c[3]
                if not any(inside(2 ** (cz - z), c) for cz, c in covered if cz > z):  # else a finer region covers all of it
                    out.append((z, x, y))
        covered.append((z, (x0, y0, x1, y1)))
    return out


# --- Download ----------------------------------------------------------------

def fetch(layer, fmt, box, width, height=None):
    query = urllib.parse.urlencode({
        "SERVICE": "WMS", "VERSION": "1.3.0", "REQUEST": "GetMap", "LAYERS": layer, "STYLES": "",
        "CRS": "EPSG:3857", "BBOX": ",".join(f"{v:.6f}" for v in box), "WIDTH": width, "HEIGHT": height or width,
        "FORMAT": fmt})
    for attempt in range(6):
        try:
            with urllib.request.urlopen(f"{WMS}?{query}", timeout=60) as r:
                kind, body = r.headers.get("Content-Type", ""), r.read()
            if kind.startswith(fmt.split(";")[0]):
                return body
            error = f"unexpected {kind}: {body[:200]!r}"
        except (urllib.error.URLError, TimeoutError, ConnectionError) as e:
            if isinstance(e, urllib.error.HTTPError) and e.code not in (429, 500, 502, 503, 504):
                raise
            error = repr(e)
        time.sleep(2 ** attempt)
    raise RuntimeError(f"{layer} {box}: {error}")


def write_atomic(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(f"{path.name}.{os.getpid()}.part")
    tmp.write_bytes(data)
    tmp.replace(path)


def raw_paths(z, x, y):
    base = raw() / str(z)
    return base / f"{x}_{y}.jpg", base / f"{x}_{y}.npy"


def download_image(z, x, y):
    size = 2 * HALF / 2 ** z
    box = (-HALF + x * size, HALF - (y + META) * size, -HALF + (x + META) * size, HALF - y * size)
    write_atomic(raw_paths(z, x, y)[0], fetch(IMAGES, "image/jpeg", box, META * PIXELS))


def download_relief(z, x, y):
    # Samples sit on tile edges, so the box is half a step wider than the tiles.
    size = 2 * HALF / 2 ** z
    half = size / (GRID - 1) / 2
    box = (-HALF + x * size - half, HALF - (y + META) * size - half,
           -HALF + (x + META) * size + half, HALF - y * size + half)
    n = META * (GRID - 1) + 1
    relief = np.full((n, n), np.nan, "<f4")
    for layer in RELIEF:
        data = np.frombuffer(fetch(layer, "image/x-bil;bits=32", box, n), "<f4").reshape(n, n)
        good = np.isfinite(data) & (data > -50) & (data < 9000)
        # Resampling smears "no data" into its neighbours: distrust them too.
        for _ in range(2):
            p = np.pad(good, 1, mode="edge")
            good = good & p[:-2, 1:-1] & p[2:, 1:-1] & p[1:-1, :-2] & p[1:-1, 2:]
        relief = np.where(np.isnan(relief) & good, data, relief)
        if not np.isnan(relief).any():
            break
    buffer = io.BytesIO()
    np.save(buffer, np.nan_to_num(relief, nan=0.0).astype("<f4"))
    write_atomic(raw_paths(z, x, y)[1], buffer.getvalue())


def download(area, workers):
    if source():
        return source().download(area, workers)
    jobs = []
    for key in metatiles(area):
        image, relief = raw_paths(*key)
        if not image.exists():
            jobs.append((download_image, key))
        if not relief.exists():
            jobs.append((download_relief, key))
    print(f"{len(jobs)} requests to make", flush=True)
    start, failed = time.time(), 0
    with ThreadPoolExecutor(workers) as pool:
        futures = {pool.submit(f, *key): (f.__name__, key) for f, key in jobs}
        for i, done in enumerate(as_completed(futures), 1):
            if done.exception():
                failed += 1
                print("FAILED", *futures[done], done.exception(), flush=True)
            if i % 50 == 0 or i == len(jobs):
                print(f"{i}/{len(jobs)} after {time.time() - start:.0f} s", flush=True)
    if failed:
        sys.exit(f"{failed} requests failed. Run the command again to retry them.")


# --- Build -------------------------------------------------------------------

def tile_path(out, z, x, y):
    return out / str(z) / str(x) / f"{y}.tile"


def write_tile(out, z, x, y, heights, image):
    """`heights` are integers in 2^-MAX_SHIFT m, so neighbours agree exactly on shared edges."""
    base, shift = int(heights.min()), MAX_SHIFT
    top = int(heights.max())
    while (top - base) >> (MAX_SHIFT - shift) > 65535:
        shift -= 1
    packed = ((heights - base) >> (MAX_SHIFT - shift)).astype("<u2")
    jpeg = io.BytesIO()
    image.save(jpeg, "JPEG", quality=88, subsampling="4:2:0")
    head = struct.pack("<4sBBHiIII", b"SST1", z, shift, GRID, base, x, y, jpeg.tell())
    write_atomic(tile_path(out, z, x, y), head + packed.tobytes() + jpeg.getvalue())
    return z, x, y, base / 2 ** MAX_SHIFT, top / 2 ** MAX_SHIFT


def read_tile(out, z, x, y):
    data = tile_path(out, z, x, y).read_bytes()
    _, _, shift, grid, base, _, _, size = struct.unpack_from("<4sBBHiIII", data)
    packed = np.frombuffer(data, "<u2", grid * grid, 24).reshape(grid, grid).astype(np.int64)
    return (packed << (MAX_SHIFT - shift)) + base, Image.open(io.BytesIO(data[-size:]))


def piece(out, z, x, y):
    """The same as `read_tile`. Where there is no tile that fine, it is cut out of a coarser one. Nothing without any."""
    up = next((up for up in range(z + 1) if tile_path(out, z - up, x >> up, y >> up).exists()), None)
    if up is None:
        return None
    heights, image = read_tile(out, z - up, x >> up, y >> up)
    if up == 0:
        return heights, image
    i, j = x % 2 ** up, y % 2 ** up
    side = PIXELS / 2 ** up
    image = image.convert("RGB").resize((PIXELS, PIXELS), Image.Resampling.BICUBIC, (i * side, j * side, (i + 1) * side, (j + 1) * side))
    (row, down), (col, right) = (np.divmod((k * (GRID - 1) + np.arange(GRID)) / 2 ** up, 1) for k in (j, i))
    row, col, down = row.astype(int), col.astype(int), down[:, None]
    after = lambda k: np.minimum(k + 1, GRID - 1)
    north, south = (heights[r][:, col] * (1 - right) + heights[r][:, after(col)] * right for r in (row, after(row)))
    return np.round(north * (1 - down) + south * down).astype(np.int64), image


def paint_sea(image, relief):
    """Missing images are white. Colour them where the relief is missing too, which means sea."""
    n = META * (GRID - 1)
    sea = relief[:n, :n] == 0
    if not sea.any():
        return image
    pixels = np.array(image)
    scale = META * PIXELS // n
    blank = (pixels.min(axis=2) >= 250) & sea.repeat(scale, 0).repeat(scale, 1)
    pixels[blank] = SEA
    return Image.fromarray(pixels)


def split_metatile(args):
    out, z, x, y, skip = args
    image_path, relief_path = raw_paths(z, x, y)
    metres = np.load(relief_path)
    image = paint_sea(Image.open(image_path).convert("RGB"), metres)
    relief = np.round(metres.astype(np.float64) * 2 ** MAX_SHIFT).astype(np.int64)
    done = []
    for j in range(META):
        for i in range(META):
            if (x + i, y + j) in skip:
                continue
            r, c = j * (GRID - 1), i * (GRID - 1)
            done.append(write_tile(out, z, x + i, y + j, relief[r:r + GRID, c:c + GRID],
                                   image.crop((i * PIXELS, j * PIXELS, (i + 1) * PIXELS, (j + 1) * PIXELS))))
    return done


def merge_children(args):
    out, z, x, y = args
    n = GRID - 1
    heights = np.zeros((2 * n + 1, 2 * n + 1), np.int64)
    image = Image.new("RGB", (2 * PIXELS, 2 * PIXELS))
    for j in range(2):
        for i in range(2):
            h, img = read_tile(out, z + 1, 2 * x + i, 2 * y + j)
            heights[j * n:j * n + GRID, i * n:i * n + GRID] = h
            image.paste(img, (i * PIXELS, j * PIXELS))
    return write_tile(out, z, x, y, heights[::2, ::2], image.resize((PIXELS, PIXELS), Image.Resampling.BOX))


def build(area, workers):
    out = ROOT / "data" / "terrain" / area["name"]
    tiles = {}
    by_zoom = {}
    for key in metatiles(area):
        by_zoom.setdefault(key[0], []).append(key)
    root = min(align_of(r) for r in area["regions"])
    start = time.time()
    with ProcessPoolExecutor(workers) as pool:
        for z in range(max(by_zoom), root - 1, -1):
            parents = {(x // 2, y // 2) for (tz, x, y) in tiles if tz == z + 1}
            for t in pool.map(merge_children, [(out, z, x, y) for x, y in parents], chunksize=8):
                tiles[t[:3]] = t
            for done in pool.map(split_metatile, [(out, *key, parents) for key in by_zoom.get(z, [])]):
                for t in done:
                    tiles[t[:3]] = t
            print(f"zoom {z}: {sum(k[0] == z for k in tiles)} tiles, {time.time() - start:.0f} s", flush=True)
    records = b"".join(struct.pack("<IIIff", *t) for t in sorted(tiles.values()))
    write_atomic(out / "index.bin", b"SSI1" + struct.pack("<I", len(tiles)) + records)
    # What fills in beyond the border of a country has a source of its own.
    around = {"world_credits": source().AROUND} if hasattr(source(), "AROUND") else {}
    around["chart_credits"] = source().CHART_CREDITS if source() else CHART_CREDITS
    describe(area, root_zoom=root, credits=source().CREDITS if source() else CREDITS, built=time.strftime("%Y-%m-%d"), **around)
    print(f"{len(tiles)} tiles in {out}")


def describe(area, **more):
    """Writes what the simulator should know besides the tiles, keeping what it knew already."""
    out = ROOT / "data" / "terrain" / area["name"]
    file = out / "tileset.json"
    info = json.loads(file.read_text()) if file.exists() else {}
    info.update({k: area[k] for k in ("name", "title", "start")}, runways=area.get("runways", []))
    info.update({key: value for key, value in more.items() if value is not None})
    if (out / "land").exists():
        info["land_credits"] = LAND_CREDITS
    write_atomic(file, json.dumps(info, indent=2, ensure_ascii=False).encode())


def land(area):
    """Writes one byte per pixel, the WorldCover class, in the same tile grid as the relief."""
    from osgeo import gdal
    gdal.UseExceptions()
    out = ROOT / "data" / "terrain" / area["name"]
    corners = []
    for region in area["regions"]:
        x0, y0, x1, y1 = region_tiles(area, region)
        f = 2.0 ** (LAND_ZOOM - region["zoom"])
        corners.append((x0 * f, y0 * f, x1 * f, y1 * f))
    x0, y0 = (math.floor(min(c[i] for c in corners)) for i in (0, 1))
    x1, y1 = (math.ceil(max(c[i] for c in corners)) for i in (2, 3))
    n = 2 ** LAND_ZOOM
    lat = lambda y: math.degrees(math.atan(math.sinh(math.pi * (1 - 2 * y / n))))
    lon = lambda x: x / n * 360 - 180
    names = [f"{'NS'[a < 0]}{abs(a):02d}{'EW'[o < 0]}{abs(o):03d}"
             for a in range(math.floor(lat(y1) / 3) * 3, math.ceil(lat(y0) / 3) * 3, 3)
             for o in range(math.floor(lon(x0) / 3) * 3, math.ceil(lon(x1) / 3) * 3, 3)]
    sources = []
    for name in names:
        try:
            sources.append(gdal.Open("/vsicurl/" + LAND.format(name)))
        except RuntimeError:
            print(f"{name}: no file, taken as sea")
    size = 2 * HALF / n
    box = (-HALF + x0 * size, HALF - y1 * size, -HALF + x1 * size, HALF - y0 * size)
    whole = gdal.Warp("", sources, format="MEM", dstSRS="EPSG:3857", outputBounds=box, resampleAlg="mode",
                      width=(x1 - x0) * LAND_PIXELS, height=(y1 - y0) * LAND_PIXELS, multithread=True).ReadAsArray()
    for y in range(y0, y1):
        for x in range(x0, x1):
            r, c = (y - y0) * LAND_PIXELS, (x - x0) * LAND_PIXELS
            write_atomic(out / "land" / str(LAND_ZOOM) / str(x) / f"{y}.land",
                         whole[r:r + LAND_PIXELS, c:c + LAND_PIXELS].astype("u1").tobytes())
    describe(area)
    kinds, counts = np.unique(whole, return_counts=True)
    print(f"{(x1 - x0) * (y1 - y0)} land tiles; share of each class:",
          ", ".join(f"{k}: {100 * v / whole.size:.1f}%" for k, v in zip(kinds, counts)))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["plan", "download", "build", "land", "describe"])
    parser.add_argument("area", type=Path)
    parser.add_argument("--workers", type=int, help="parallel requests (default 8) or processes (default: all but two)")
    args = parser.parse_args()
    area = read_area(args.area)
    if args.command == "plan":
        keys = metatiles(area)
        for z in sorted({k[0] for k in keys}):
            n = sum(k[0] == z for k in keys)
            print(f"zoom {z}: {n} blocks, {n * META * META} tiles")
        print(f"{2 * len(keys)} requests or more, {sum(any(not p.exists() for p in raw_paths(*k)) for k in keys)} blocks missing")
    elif args.command == "download":
        download(area, args.workers or 8)
    elif args.command == "land":
        land(area)
    elif args.command == "describe":
        describe(area)
    else:
        build(area, args.workers or max(1, (os.cpu_count() or 4) - 2))


if __name__ == "__main__":
    main()
