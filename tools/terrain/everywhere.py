"""Any place on earth for terrain.py and scenery.py, with nothing but free data of the whole world: relief every 30 m and
images of 10 m, see world.py, trees and houses that others found on finer satellite images, land cover, main roads and
towns. It writes the same files into data/raw that these two fetch from IGN, so that they can build the rest.
"""
import csv, gzip, io, json, math, shutil, time, urllib.request, zipfile
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor

import numpy as np
from PIL import Image, ImageDraw
from osgeo import gdal, ogr

import photos
import terrain as t
import world
from world import CREDITS

CHART_CREDITS = "Relief: © Copernicus. Airfields: © OpenStreetMap contributors"
COMPUTER_SOURCES = "Roads: Natural Earth. Towns: © GeoNames, CC BY 4.0."
SCENERY_CREDITS = ("Heights of trees: © Meta and World Resources Institute, CC BY 4.0. "
                   "Outlines of buildings: © Google, Open Buildings, CC BY 4.0.")
# The ground of a runway is made smooth so many metres beyond its sides and its ends, then less and less over so many more.
# Relief measured from space is some 20 cm off from one point to the next, which would shake a glider that rolls.
BESIDE_RUNWAY, BEYOND_RUNWAY, SMOOTH_WITHIN = 15.0, 60.0, 100.0
# One file covers a tile of this zoom, in pixels of about 1 m, or a cell of this level on Google's globe.
CANOPY = "https://dataforgood-fb-data.s3.amazonaws.com/forests/v2/global/dinov3_global_chm_v2_ml3/chm/{}.tif"
CANOPY_ZOOM = 10
BUILDINGS = "https://storage.googleapis.com/open-buildings-data/v3/polygons_s2_level_4_gzip/{}_buildings.csv.gz"
BUILDINGS_LEVEL = 4
SURE = 0.7                  # how sure Google must be that something is a building, from 0.65 to 1
# From so many square metres on, a building is a hall. How high they are, metres: nobody measured that. Estimated.
HALL, LOW, HIGH = 150.0, 3.0, 4.5
LOWEST_TREE, LOWEST_CROWN = 2.0, 3.0    # metres: lower ones are bushes
LAND_WATER, LAND_TREES = 80, 10         # classes of WorldCover
TOWNS = "https://download.geonames.org/export/dump/cities500.zip"
ROADS = "https://naciscdn.org/naturalearth/10m/cultural/ne_10m_roads.zip"
IMPORTANT = {"Major Highway": "1", "Beltway": "1", "Bypass": "1", "Secondary Highway": "2", "Road": "3"}


def folder():
    return t.raw() / "files"


def box_of(area, zoom, scenery=False):
    """The regions of an area at some zoom, or those with trees and houses, as one box of Web Mercator."""
    found = [(t.region_tiles(area, r), 2 * t.HALF / 2 ** r["zoom"]) for r in area["regions"] if (r.get("scenery") if scenery else r["zoom"] == zoom)]
    return (min(x[0] * size for x, size in found) - t.HALF, t.HALF - max(x[3] * size for x, size in found),
            max(x[2] * size for x, size in found) - t.HALF, t.HALF - min(x[1] * size for x, size in found))


def strip(runway):
    """The smooth line that the ground of a runway follows: its middle, direction, half its length and width, and a curve."""
    (south, west), (north, east) = runway["ends"]
    lat, lon = (south + north) / 2, (west + east) / 2
    metres = lambda a, o: ((o - lon) * 111_320 * math.cos(math.radians(lat)), (a - lat) * 110_800)
    end = metres(north, east)
    half = math.hypot(*end)
    out = {"lat": lat, "lon": lon, "way": [end[0] / half, end[1] / half], "half": half, "wide": runway["width"] / 2}
    size = (half + 100) / math.cos(math.radians(lat))
    x, y = lon / 180 * t.HALF, math.asinh(math.tan(math.radians(lat))) / math.pi * t.HALF
    box, n = (x - size, y - size, x + size, y + size), math.ceil(half / 10)
    along, across = beside(out, box, n)
    use = (np.abs(along) < half + BEYOND_RUNWAY) & (np.abs(across) < out["wide"] + BESIDE_RUNWAY)
    out["curve"] = np.polyfit(along[use] / half, world.relief(box, n, n)[use], 3).tolist()
    return out


def beside(strip, box, n):
    """For each pixel of a square picture: metres along a runway from its middle, and across."""
    at = (np.arange(n) + 0.5) / n
    lon, y = (box[0] + at * (box[2] - box[0])) / t.HALF * 180, box[3] - at * (box[3] - box[1])
    lat = np.degrees(np.arctan(np.sinh(y / t.HALF * math.pi)))[:, None]
    east = (lon - strip["lon"]) * 111_320 * math.cos(math.radians(strip["lat"]))
    north, (u, v) = (lat - strip["lat"]) * 110_800, strip["way"]
    return east * u + north * v, north * u - east * v


def smooth_runways(heights, box, strips):
    for one in strips:
        along, across = beside(one, box, len(heights))
        past = np.hypot(np.maximum(np.abs(along) - one["half"] - BEYOND_RUNWAY, 0),
                        np.maximum(np.abs(across) - one["wide"] - BESIDE_RUNWAY, 0))
        part = np.clip(1 - past / SMOOTH_WITHIN, 0, 1)
        part = part * part * (3 - 2 * part)
        ends = 1 + (BEYOND_RUNWAY + SMOOTH_WITHIN) / one["half"]
        heights = heights + (np.polyval(one["curve"], np.clip(along / one["half"], -ends, ends)) - heights) * part
    return heights


def make_block(args):
    """Image and relief of a block, see `raw_paths` in terrain.py."""
    (z, x, y), days, strips = args
    size, side = 2 * t.HALF / 2 ** z, t.META * t.PIXELS
    box = (-t.HALF + x * size, t.HALF - (y + t.META) * size, -t.HALF + (x + t.META) * size, t.HALF - y * size)
    image_path, relief_path = t.raw_paths(z, x, y)
    if not image_path.exists():
        # Not much finer than the satellite sees, with some pixels more for what lies beside the block.
        finer = 2 if z > 12 else 1
        n, more = side // finer, 16
        edge = more * t.META * size / n
        wide = (box[0] - edge, box[1] - edge, box[2] + edge, box[3] + edge)
        light = photos.encoded(world.images(wide, n + 2 * more, n + 2 * more, days, True) / 1e4).astype("f4")
        whole = [Image.fromarray(band).resize((side, side), Image.Resampling.BICUBIC, (more, more, n + more, n + more)) for band in light]
        out = io.BytesIO()
        Image.fromarray(np.stack([np.asarray(band) for band in whole], 2).round().clip(0, 255).astype("u1")).save(out, "JPEG", quality=95, subsampling="4:4:4")
        t.write_atomic(image_path, out.getvalue())
    if not relief_path.exists():
        n, half = t.META * (t.GRID - 1) + 1, size / (t.GRID - 1) / 2
        wide = (box[0] - half, box[1] - half, box[2] + half, box[3] + half)
        out = io.BytesIO()
        # Rounder than what was measured, whose corners would show.
        np.save(out, smooth_runways(world.relief(wide, n, n, "cubicspline"), wide, strips).astype("<f4"))
        t.write_atomic(relief_path, out.getvalue())


def download(area, workers):
    own = folder() / area["name"]
    if not (own / "days.json").exists():
        seasons = (area["season"],) * 2 if "season" in area else world.SUMMER
        t.write_atomic(own / "days.json", json.dumps(world.clearest(box_of(area, 12), seasons)).encode())
    days = json.loads((own / "days.json").read_text())
    print("satellite images of", ", ".join(day["day"] for day in days), flush=True)
    strips, start = [strip(runway) for runway in area.get("runways", [])], time.time()
    jobs = [(key, days, strips) for key in t.metatiles(area) if not all(path.exists() for path in t.raw_paths(*key))]
    with ProcessPoolExecutor(min(workers, 6)) as pool:
        for i, _ in enumerate(pool.map(make_block, jobs), 1):
            if i % 10 == 0 or i == len(jobs):
                print(f"{i}/{len(jobs)} blocks after {time.time() - start:.0f} s", flush=True)


def fetch(address, path):
    """A whole file. Returns nothing if there is none, as over the sea."""
    if path.exists():
        return path
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_name(path.name + ".part")
    for attempt in range(6):
        try:
            with urllib.request.urlopen(urllib.request.Request(address, headers={"User-Agent": "terrain-tool"}), timeout=60) as r, open(part, "wb") as f:
                shutil.copyfileobj(r, f, 1 << 20)
            part.replace(path)
            return path
        except OSError as e:
            if getattr(e, "code", 0) in (403, 404):
                return None
            error = e
            time.sleep(2 ** attempt)
    raise RuntimeError(f"{address}: {error!r}")


def canopy_files(area):
    """Names of the files with the heights of trees: each digit says in which quarter of the last square it lies."""
    size, (west, south, east, north) = 2 * t.HALF / 2 ** CANOPY_ZOOM, box_of(area, 0, True)
    columns = range(math.floor((west + t.HALF) / size + 1e-6), math.ceil((east + t.HALF) / size - 1e-6))
    rows = range(math.floor((t.HALF - north) / size + 1e-6), math.ceil((t.HALF - south) / size - 1e-6))
    return ["".join(str((x >> i & 1) + 2 * (y >> i & 1)) for i in reversed(range(CANOPY_ZOOM))) for y in rows for x in columns]


def cell(lat, lon, level=BUILDINGS_LEVEL):
    """Name of the cell of Google's globe (S2) that a place is in: a side of a cube, then a quarter of it again and again."""
    a, o = math.radians(lat), math.radians(lon)
    p = math.cos(a) * math.cos(o), math.cos(a) * math.sin(o), math.sin(a)
    axis = max(range(3), key=lambda i: abs(p[i]))
    face, (x, y, z) = axis + (3 if p[axis] < 0 else 0), p
    u, v = ((y, z, x), (-x, z, y), (-x, -y, z), (z, y, x), (z, -x, y), (-y, -x, z))[face][:2]
    u, v = (w / p[axis] for w in (u, v))
    along = lambda w: 0.5 * math.sqrt(1 + 3 * w) if w >= 0 else 1 - 0.5 * math.sqrt(1 - 3 * w)
    i, j = (min(int(along(w) * 2 ** level), 2 ** level - 1) for w in (u, v))
    turn, number = face & 1, face
    for bit in reversed(range(level)):
        quarter = ((0, 1, 3, 2), (0, 3, 1, 2), (2, 3, 1, 0), (2, 1, 3, 0))[turn][(i >> bit & 1) * 2 + (j >> bit & 1)]
        number, turn = number * 4 + quarter, turn ^ (1, 0, 0, 3)[quarter]
    return f"{(number * 2 + 1) << 60 - 2 * level:016x}".rstrip("0")


def write_houses(area, tiles):
    """All buildings of an area, in the form in which scenery.py gets them from IGN."""
    import scenery
    west, south, east, north = box_of(area, 0, True)
    lon = lambda x: x / t.HALF * 180
    lat = lambda y: math.degrees(math.atan(math.sinh(y / t.HALF * math.pi)))
    # Cells are far larger than the steps between these places.
    names = {cell(lat(south + (north - south) * i / 8), lon(west + (east - west) * j / 8)) for i in range(9) for j in range(9)}
    found, count = {tile: [] for tile in tiles}, 0
    for name in sorted(names):
        path = fetch(BUILDINGS.format(name), folder() / "buildings" / f"{name}.csv.gz")
        if not path:
            continue
        with gzip.open(path, "rt", encoding="utf-8", newline="") as lines:
            for row in csv.DictReader(lines):
                x, y = t.tile_at(float(row["latitude"]), float(row["longitude"]), scenery.TOPO_ZOOM)
                here = found.get((int(x), int(y)))
                if here is None or float(row["confidence"]) < SURE:
                    continue
                shape = json.loads(ogr.CreateGeometryFromWkt(row["geometry"]).ExportToJson())
                hall = float(row["area_in_meters"]) > HALL
                here.append({"id": row["full_plus_code"] + row["area_in_meters"],
                             "properties": {"nature": "Indifférenciée", "usage_1": "Agricole" if hall else "", "hauteur": HIGH if hall else LOW},
                             "geometry": {"coordinates": [shape["coordinates"]] if shape["type"] == "Polygon" else shape["coordinates"]}})
                count += 1
    for (x, y), things in found.items():
        t.write_atomic(scenery.topo_path("bati", x, y), gzip.compress(json.dumps(things).encode()))
    print(f"{count} buildings", flush=True)


def land_cover(box, side):
    """The classes of WorldCover, 10 m."""
    corners = {(a // 3 * 3, o // 3 * 3) for a, o in world.degrees_around(box)}
    names = [f"{'NS'[a < 0]}{abs(a):02d}{'EW'[o < 0]}{abs(o):03d}" for a, o in sorted(corners)]
    return world.read([t.LAND.format(name) for name in names], box, side, side, [1], "near")[0]


def write_survey(args):
    """Heights above the ground and what covers it, for a block of scenery.py, and what its woods are made of."""
    import scenery
    samples, x, y = args
    side, n = scenery.BLOCK, scenery.BLOCK // samples
    size = 2 * t.HALF / 2 ** scenery.ZOOM
    box = (-t.HALF + x * size, t.HALF - (y + n) * size, -t.HALF + (x + n) * size, t.HALF - y * size)
    # Most of the pixels below one of these count, or thin crowns would be lost in the mean.
    metres = np.nan_to_num(world.cut([folder() / "canopy.vrt"], box, side, side, 1, "q3")[0]).clip(0, 63)
    houses = Image.new("1", (side, side))
    draw = ImageDraw.Draw(houses)
    for thing in scenery.load_topo("bati", x, y, n):
        for polygon in thing["geometry"]["coordinates"]:
            draw.polygon(scenery.shape_in_pixels(polygon[0], x, y, samples), fill=1)
    houses = np.asarray(houses)
    metres[houses] = 0
    number = scenery.CLASS
    classes = np.full((side, side), number["bare"], "u1")
    classes[metres >= LOWEST_TREE] = number["shrub"]
    classes[metres >= LOWEST_CROWN] = number["leafy"]
    classes[land_cover(box, side) == LAND_WATER] = number["water"]
    classes[houses] = number["building"]
    for path, values in ((scenery.heights_path(samples, x, y), {"quarters": np.round(metres * 4).astype("u1")}),
                         (scenery.cover_path(samples, x, y), {"classes": classes})):
        packed = io.BytesIO()
        np.savez_compressed(packed, **values)
        t.write_atomic(path, packed.getvalue())


def write_woods(args):
    import scenery
    x, y = args
    size = 2 * t.HALF / 2 ** scenery.TOPO_ZOOM
    box = (-t.HALF + x * size, t.HALF - (y + 1) * size, -t.HALF + (x + 1) * size, t.HALF - y * size)
    out = io.BytesIO()
    np.save(out, np.where(land_cover(box, scenery.WOOD_PIXELS) == LAND_TREES, scenery.BROADLEAVED, 0).astype("u1"))
    t.write_atomic(scenery.woods_path(x, y), out.getvalue())


def download_scenery(area, workers):
    """Trees from the heights that Meta found on finer satellite images, buildings from those that Google found, water from the
    land cover. Cables, roads and hedges are not known."""
    import scenery
    start, tiles = time.time(), scenery.topo_tiles(area)
    with ThreadPoolExecutor(workers) as pool:
        files = [str(f) for f in pool.map(lambda name: fetch(CANOPY.format(name), folder() / "canopy" / f"{name}.tif"), canopy_files(area)) if f]
        list(pool.map(lambda a: fetch(a, folder() / a.rsplit("/", 1)[1]), (TOWNS, ROADS)))
    gdal.BuildVRT(str(folder() / "canopy.vrt"), files).FlushCache()
    if not all(scenery.topo_path("bati", *tile).exists() for tile in tiles):
        write_houses(area, tiles)
    with ProcessPoolExecutor(workers) as pool:
        for what, work, jobs in (("tiles of woods", write_woods, [at for at in tiles if not scenery.woods_path(*at).exists()]),
                                 ("blocks of trees", write_survey, [b for b in scenery.blocks(area) if not scenery.cover_path(*b).exists()])):
            for _ in pool.map(work, jobs):
                pass
            print(f"{len(jobs)} {what} after {time.time() - start:.0f} s", flush=True)


def is_paved(lat, lon):
    """Nobody knows."""
    return False


def computer(area, kind):
    """Main roads and towns for computer_map.py, in the form in which it gets them from IGN."""
    import computer_map
    west, south, east, north = computer_map.extent(area)[1]
    if kind == "roads":
        layer = gdal.OpenEx(f"/vsizip/{folder() / ROADS.rsplit('/', 1)[1]}", gdal.OF_VECTOR)
        roads = layer.GetLayer(0)
        roads.SetSpatialFilterRect(west, south, east, north)
        return [{"id": road.GetFID(), "properties": {"importance": IMPORTANT[road.GetField("type")]},
                 "geometry": json.loads(road.GetGeometryRef().ExportToJson())} for road in roads if road.GetField("type") in IMPORTANT]
    found = []
    with zipfile.ZipFile(folder() / TOWNS.rsplit("/", 1)[1]) as z, z.open("cities500.txt") as lines:
        for line in io.TextIOWrapper(lines, "utf-8"):
            words = line.split("\t")
            lat, lon = float(words[4]), float(words[5])
            if south < lat < north and west < lon < east:
                facts = {"nom_officiel": words[1], "code_insee_de_la_commune": words[0], "code_insee": words[0], "population": int(words[14])}
                found.append({"id": words[0], "properties": facts, "geometry": {"coordinates": [lon, lat]}})
    return found
