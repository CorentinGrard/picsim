"""Switzerland for terrain.py and scenery.py, from the open data of swisstopo, with the relief and the images of the world
around it. It writes the same files into data/raw that these two fetch from IGN, so that they can build the rest.

swisstopo offers squares of 1 km as files that also hold coarser versions of themselves. Only the version that is needed
is fetched. Its terms ask to take files for use without the internet, rather than its map service:
https://www.geo.admin.ch/en/general-terms-of-use-fsdi
"""
import gzip, io, json, math, re, shutil, time, urllib.request, zipfile
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor

import numpy as np
from PIL import Image, ImageDraw
from osgeo import gdal, osr

import terrain as t
import world

CATALOGUE = "https://data.geo.admin.ch/api/stac/v1/collections/{}/items?bbox={}&limit=100"
CREDITS = "Relief and images of Switzerland: © swisstopo, swissALTI3D and SWISSIMAGE."
AROUND = world.CREDITS      # beyond the border
CHART_CREDITS = "Relief: © swisstopo and Copernicus. Airfields: © OpenStreetMap contributors"
COMPUTER_SOURCES = "Roads and towns of Switzerland: © swisstopo, swissTLM3D."
# What to fetch: collection, which file of it, and how many pixels along 1 km.
IMAGES = ("ch.swisstopo.swissimage-dop10", "_0.1_2056.tif", 1250)
RELIEF = ("ch.swisstopo.swissalti3d", "_2_2056_5728.tif", 500)
# The same around airfields.
FINE_IMAGES = (*IMAGES[:2], 5000)
FINE_RELIEF = ("ch.swisstopo.swissalti3d", "_0.5_2056_5728.tif", 2000)
# Beyond the border, the relief of the world is moved to meet that of Switzerland, less and less over so many metres.
MEETS_WITHIN = 3000.0
MARGIN = 8                  # tiles of zoom 14 around the squares where that is worked out


def folder():
    return t.raw() / "files"


def ask(address):
    for attempt in range(6):
        try:
            with urllib.request.urlopen(urllib.request.Request(address, headers={"User-Agent": "terrain-tool"}), timeout=60) as r:
                return json.load(r)
        except OSError as e:
            error = e
            time.sleep(2 ** attempt)
    raise RuntimeError(f"{address}: {error!r}")


def degrees(box):
    """A box of Web Mercator in degrees: west, south, east, north."""
    lat = lambda y: math.degrees(math.atan(math.sinh(y / t.HALF * math.pi)))
    return box[0] / t.HALF * 180, lat(box[1]), box[2] / t.HALF * 180, lat(box[3])


def newest(what, box):
    """The newest file of each square of 1 km in a box of Web Mercator, by the name of the square."""
    collection, ending, _ = what
    address, found = CATALOGUE.format(collection, ",".join(f"{v:.5f}" for v in degrees(box))), {}
    while address:
        page = ask(address)
        for item in page["features"]:
            _, year, square = item["id"].rsplit("_", 2)
            for file in item["assets"].values():
                if file["href"].endswith(ending) and year >= found.get(square, ("",))[0]:
                    found[square] = year, file["href"]
        address = next((link["href"] for link in page["links"] if link["rel"] == "next"), None)
    return {square: address for square, (_, address) in found.items()}


def fetch(address, path, pixels):
    """The version of a file that has so many pixels along each side."""
    photo = ["COMPRESS=JPEG", "JPEG_QUALITY=95", "PHOTOMETRIC=YCBCR"]
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_suffix(".part")
    for attempt in range(6):
        try:
            whole = gdal.Open("/vsicurl/" + address)
            options = photo if whole.RasterCount == 3 else ["COMPRESS=DEFLATE", "PREDICTOR=3"]
            gdal.Translate(str(part), whole, format="GTiff", width=pixels, height=pixels, creationOptions=["TILED=YES", *options])
            part.replace(path)
            return
        except RuntimeError as e:
            error = e
            time.sleep(2 ** attempt)
    raise RuntimeError(f"{address}: {error}")


def fetch_all(what, box, name, workers, wanted=lambda square: True):
    """Fetches what is missing in a box, and returns a file that stands for all of it."""
    place, start = folder() / name, time.time()
    files = {square: address for square, address in newest(what, box).items() if wanted(square)}
    missing = [(address, place / f"{square}.tif", what[2]) for square, address in files.items()
               if not (place / f"{square}.tif").exists()]
    with ThreadPoolExecutor(workers) as pool:
        for i, _ in enumerate(pool.map(lambda job: fetch(*job), missing), 1):
            if i % 250 == 0 or i == len(missing):
                print(f"{name}: {i}/{len(missing)} files after {time.time() - start:.0f} s", flush=True)
    whole = folder() / f"{name}.vrt"
    gdal.BuildVRT(str(whole), [str(place / f"{square}.tif") for square in sorted(files)], addAlpha=what[0] == IMAGES[0],
                  VRTNodata=None if what[0] == IMAGES[0] else -9999).FlushCache()
    return whole


# --- Beyond the border -------------------------------------------------------

def spread(values, known):
    """Fills what is not known with what is around it, smoothly: from smaller and smaller pictures of it."""
    if known.all() or min(known.shape) < 2:
        return np.where(known, values, values[known].mean() if known.any() else 0).astype("f4")
    rows, cols = (n + n % 2 for n in known.shape)
    weight = np.zeros((rows, cols), "f4")
    weight[:known.shape[0], :known.shape[1]] = known
    sums = np.zeros_like(weight)
    sums[:known.shape[0], :known.shape[1]] = np.where(known, values, 0)
    half = lambda a: a.reshape(rows // 2, 2, cols // 2, 2).sum((1, 3))
    sums, weight = half(sums), half(weight)
    smaller = spread(sums / np.maximum(weight, 1), weight > 0)
    larger = np.asarray(Image.fromarray(smaller).resize((cols, rows), Image.Resampling.BILINEAR))
    return np.where(known, values, larger[:known.shape[0], :known.shape[1]]).astype("f4")


def meet(swiss, around, metre):
    """What to add to the relief around Switzerland for both to meet. `metre` is the size of a pixel."""
    known = np.isfinite(swiss)
    if known.all():
        return np.zeros_like(around)
    mask = gdal.GetDriverByName("MEM").Create("", known.shape[1], known.shape[0], 1, gdal.GDT_Byte)
    mask.GetRasterBand(1).WriteArray(known.astype("u1"))
    away = gdal.GetDriverByName("MEM").Create("", known.shape[1], known.shape[0], 1, gdal.GDT_Float32)
    gdal.ComputeProximity(mask.GetRasterBand(1), away.GetRasterBand(1), ["VALUES=1"])
    part = np.clip(1 - away.ReadAsArray() * metre / MEETS_WITHIN, 0, 1)
    return spread(np.where(known, swiss - around, 0), known) * part * part * (3 - 2 * part)


def measure(args):
    """A block of what the satellite measured."""
    zoom, x, y, pixels, path, days = args
    size, side = 2 * t.HALF / 2 ** zoom, t.META * pixels
    box = (-t.HALF + x * size, t.HALF - (y + t.META) * size, -t.HALF + (x + t.META) * size, t.HALF - y * size)
    part = path.with_suffix(".part")
    world.write_file(part, world.images(box, side, side, days).round().astype("u1"), box)
    part.replace(path)


def paint(args):
    """The same as a picture."""
    path, look, out = args
    file = gdal.Open(str(path))
    west, wide, _, north, _, high = file.GetGeoTransform()
    world.write_file(out, world.photograph(file.ReadAsArray().astype("f4"), look),
                     (west, north + high * file.RasterYSize, west + wide * file.RasterXSize, north))


def around(area, images, relief, workers):
    """Files with the relief and the images of the world, made to look like those of Switzerland, coarse and fine."""
    made = {name: folder() / f"{name}.{ending}" for name, ending in (
        ("far_relief", "tif"), ("near_relief", "tif"), ("far_images", "vrt"), ("near_images", "vrt"))}
    regions = {region["zoom"]: t.region_tiles(area, region) for region in area["regions"]}
    near = [v // 4 + more for v, more in zip(regions[16], (-MARGIN, -MARGIN, MARGIN, MARGIN))]
    if not (folder() / "days.json").exists():
        size, (x0, y0, x1, y1) = 2 * t.HALF / 2 ** 12, regions[12]
        days = world.clearest((-t.HALF + x0 * size, t.HALF - y1 * size, -t.HALF + x1 * size, t.HALF - y0 * size))
        t.write_atomic(folder() / "days.json", json.dumps(days).encode())
    days = json.loads((folder() / "days.json").read_text())
    print("satellite images of", ", ".join(day["day"] for day in days), flush=True)
    for name, zoom, (x0, y0, x1, y1) in (("near", 14, near), ("far", 12, regions[12])):
        size, n = 2 * t.HALF / 2 ** zoom, t.GRID - 1
        box = (-t.HALF + x0 * size, t.HALF - y1 * size, -t.HALF + x1 * size, t.HALF - y0 * size)
        # Heights are at the corners of these pixels, like those of tiles.
        half, wide, high = size / n / 2, (x1 - x0) * n + 1, (y1 - y0) * n + 1
        edges = (box[0] - half, box[1] - half, box[2] + half, box[3] + half)
        if not made[f"{name}_relief"].exists():
            lowest = world.relief(edges, wide, high)
            if name == "near":
                metre = size / n * math.cos(math.radians(area["start"]["lat"]))
                more = meet(world.cut([relief], edges, wide, high, 1, "average", True)[0], lowest, metre)
                world.write_file(folder() / "meeting.tif", more[None], edges)
            else:
                more = np.nan_to_num(world.cut([folder() / "meeting.tif"], edges, wide, high, 1, "bilinear")[0])
            world.write_file(made[f"{name}_relief"], (lowest + more)[None], edges)
            print(f"{name}: relief of the world", flush=True)
        # As fine as the satellite sees, or as the tiles show.
        blocks = [(zoom, x, y, 160 if name == "near" else t.PIXELS, folder() / f"{name}_measured" / f"{x}_{y}.tif", days)
                  for y in range(y0, y1, t.META) for x in range(x0, x1, t.META)]
        with ProcessPoolExecutor(workers) as pool:
            for _ in pool.map(measure, [block for block in blocks if not block[4].exists()]):
                pass
            # Pixels of 40 m are enough to compare the colours.
            if name == "near" and not (folder() / "look.json").exists():
                wide, high = (x1 - x0) * 40, (y1 - y0) * 40
                photo = folder() / "photo.tif"
                if not photo.exists():
                    world.write_file(photo, world.cut([images], box, wide, high, 3, "average", True), box)
                photo = gdal.Open(str(photo)).ReadAsArray()
                look = world.alike(world.images(box, wide, high, days), np.where(photo == -9999, np.nan, photo))
                t.write_atomic(folder() / "look.json", json.dumps(look).encode())
            look = json.loads((folder() / "look.json").read_text())
            pictures = [folder() / f"{name}_images" / block[4].name for block in blocks]
            for _ in pool.map(paint, [(block[4], look, picture) for block, picture in zip(blocks, pictures)]):
                pass
        gdal.BuildVRT(str(made[f"{name}_images"]), [str(picture) for picture in pictures], addAlpha=True).FlushCache()
        print(f"{name}: images of the world", flush=True)
    return made


def download(area, workers):
    regions = {region["zoom"]: t.region_tiles(area, region) for region in area["regions"]}

    def box(zoom):
        size, (x0, y0, x1, y1) = 2 * t.HALF / 2 ** zoom, regions[zoom]
        # A little more, so that nothing ends at the edge.
        more = 200.0
        return (-t.HALF + x0 * size - more, t.HALF - y1 * size - more, -t.HALF + x1 * size + more, t.HALF - y0 * size + more)

    images = fetch_all(IMAGES, box(16), "images", 2 * workers)
    relief = fetch_all(RELIEF, box(16), "relief", 2 * workers)
    made = around(area, images, relief, workers)
    images, relief = [made["far_images"], made["near_images"], images], [made["far_relief"], made["near_relief"], relief]
    if 18 in regions:
        images.append(fetch_all(FINE_IMAGES, box(18), "fine_images", workers))
        relief.append(fetch_all(FINE_RELIEF, box(18), "fine_relief", workers))
    world.write_blocks(area, images, relief, workers)


# --- What stands on the ground, for scenery.py --------------------------------

SCENERY_CREDITS = "Trees, buildings and cables of Switzerland: © swisstopo, swissSURFACE3D and swissTLM3D."
WOODS_CREDITS = "Kinds of trees in Switzerland: © BAFU and WSL, Waldmischungsgrad LFI."
WAYS_CREDITS = "Roads, water and vineyards of Switzerland: © swisstopo, swissTLM3D."
# The height of everything, as fine as roofs need.
SURFACE = ("ch.swisstopo.swisssurface3d-raster", "_0.5_2056_5728.tif", 1000)
MAP = "ch.swisstopo.swisstlm3d"
LEAFY_SHARE = ("https://data.geo.admin.ch/ch.bafu.landesforstinventar-waldmischungsgrad/landesforstinventar-waldmischungsgrad/"
               "landesforstinventar-waldmischungsgrad_2056.tif")

# Numbers of the map for each kind of thing, and what scenery.py and ways.py call them, which are the words of IGN.
BUILDINGS = {13: "Eglise", 12: "Eglise", 11: "Chapelle", 19: "Château", 4: "Tour, donjon", 9: "Serre", 5: "Silo", 6: "Silo"}
OPEN_BUILDINGS = (8, 15)            # roofs on posts
NOT_BUILDINGS = (3, 7, 16, 17, 18, 22, 24)      # chimneys, shafts, what is below ground, walls, bridges, covered roads
ROADS = {2: 11.0, 21: 9.0, 8: 11.0, 20: 9.0, 9: 7.0, 10: 5.0, 11: 3.5, 15: 2.3, 0: 5.0, 1: 5.0, 4: 5.0, 5: 5.0, 6: 4.0}  # width, metres
MOTORWAYS = (2, 21)
NATURAL = 200                       # surface of a road that is not paved
HIDDEN_ROADS = (700, 1000, 1100, 1200, 1400)    # galleries, tunnels, subways, inside a building
# Layer and number of each kind of cable, where its cables hang beside its middle, and the radius of their curve, metres: see
# SAG in scenery.py. Those of cable cars, gondolas and chair lifts are drawn much tighter than power lines. Estimated.
CABLES = [("TLM_LEITUNG", 0, (-1, 0, 1), 1500.0), ("TLM_UEBRIGE_BAHN", 0, (-1, 1), 4000.0),
          ("TLM_UEBRIGE_BAHN", 1, (-1, 1), 4000.0), ("TLM_UEBRIGE_BAHN", 2, (-1, 1), 4000.0), ("TLM_UEBRIGE_BAHN", 3, (0,), 3000.0)]
# Metres between two supports. Closer points of the map are the wheels of a station.
SUPPORTS_APART = 25.0
PAVED_RUNWAY = 3
ROCK = (1, 3, 7)                    # cliffs, boulders and scree without much on them
RIVER, LAKE, GLACIER, OLD_SNOW, WOOD, OPEN_WOOD, BUSHES, GROUP_OF_TREES = 5, 10, 9, 15, 12, 13, 6, 14
# A town among the names of the map, and how many people live in one of each size at least.
TOWN, PEOPLE = 0, {100: 100_000, 200: 50_000, 300: 10_000, 400: 2_000, 500: 1_000, 600: 100}
# How much greener than grey a leaf is on the images, as a part of all light, and the lowest thing that is no grass.
LEAF_GREEN, LOWEST_TREE = 0.02, 1.5
# Metres above which a wood that nobody looked into is of conifers.
CONIFERS_FROM = 1000.0
# The heights of trees compare two surveys of different years. Where ice melted in between, they show the lost ice: so many
# metres around a glacier, and above this height, only what the map knows too is a tree.
MELTS_WITHIN, TREES_UP_TO = 200.0, 2500.0


def swiss_box(area):
    """The finest squares of an area in the Swiss grid: west, south, east, north in metres."""
    region = next(r for r in area["regions"] if r["zoom"] == 16)
    size, (x0, y0, x1, y1) = 2 * t.HALF / 2 ** 16, t.region_tiles(area, region)
    return swiss((-t.HALF + x0 * size, t.HALF - y1 * size, -t.HALF + x1 * size, t.HALF - y0 * size))


def reference(code):
    out = osr.SpatialReference()
    out.ImportFromEPSG(code)
    out.SetAxisMappingStrategy(osr.OAMS_TRADITIONAL_GIS_ORDER)
    return out


def swiss(box):
    return osr.CoordinateTransformation(reference(3857), reference(2056)).TransformBounds(*box, 21)


def fetch_map():
    """The map of all of Switzerland, 2.7 GB, unpacked. The names in it are written for Windows."""
    out = folder() / "map.gdb"
    if out.exists():
        return
    page = ask(f"https://data.geo.admin.ch/api/stac/v1/collections/{MAP}/items?limit=100")
    newest_one = max(page["features"], key=lambda item: item["id"])
    address = next(file["href"] for file in newest_one["assets"].values() if file["href"].endswith(".gdb.zip"))
    packed, part = folder() / "map.zip", folder() / "map.part"
    print("fetching", address, flush=True)
    with urllib.request.urlopen(urllib.request.Request(address, headers={"User-Agent": "terrain-tool"}), timeout=60) as r, open(packed, "wb") as f:
        shutil.copyfileobj(r, f, 1 << 22)
    shutil.rmtree(part, ignore_errors=True)
    part.mkdir()
    with zipfile.ZipFile(packed) as z:
        for entry in z.infolist():
            name = entry.filename.replace("\\", "/").rsplit("/", 1)[-1]
            if re.fullmatch(r"\w[\w.]*", name):
                with z.open(entry) as a, open(part / name, "wb") as b:
                    shutil.copyfileobj(a, b, 1 << 22)
    part.rename(out)
    packed.unlink()


def features(layer, box, where=None):
    """Things of a layer of the map in a box of the Swiss grid: their number, facts and shape in degrees."""
    file = gdal.OpenEx(str(folder() / "map.gdb"), gdal.OF_VECTOR)
    found = file.GetLayerByName(layer)
    found.SetSpatialFilterRect(*box)
    found.SetAttributeFilter(where)
    turn = osr.CoordinateTransformation(reference(2056), reference(4326))
    for thing in found:
        shape = thing.GetGeometryRef()
        if shape:
            shape.Transform(turn)
            yield thing.GetField("UUID"), thing, json.loads(shape.ExportToJson())["coordinates"]


def write_topo(args):
    """What is on one tile, in the form in which scenery.py gets it from IGN."""
    x, y, kinds = args
    import scenery
    size = 2 * t.HALF / 2 ** scenery.TOPO_ZOOM
    box = swiss((-t.HALF + x * size, t.HALF - (y + 1) * size, -t.HALF + (x + 1) * size, t.HALF - y * size))
    out = {kind: [] for kind in kinds}

    def add(kind, number, shape, **facts):
        out[kind].append({"id": number, "properties": facts, "geometry": {"coordinates": shape}})

    if "bati" in out:
        for number, thing, shape in features("TLM_GEBAEUDE_FOOTPRINT", box):
            kind = thing.GetField("OBJEKTART")
            if kind not in NOT_BUILDINGS:
                add("bati", number, shape, nature=BUILDINGS.get(kind, "Indifférenciée"), construction_legere=kind in OPEN_BUILDINGS)
    if "route" in out:
        for number, thing, lines in features("TLM_STRASSE", box):
            kind, height = thing.GetField("OBJEKTART"), thing.GetField("STUFE")
            if kind not in ROADS or thing.GetField("KUNSTBAUTE") in HIDDEN_ROADS or height < 0:
                continue
            width = ROADS[kind]
            name = "Type autoroutier" if kind in MOTORWAYS else "Route à 1 chaussée"
            if thing.GetField("BELAGSART") == NATURAL:
                name = "Route empierrée" if width >= 3 else "Chemin"
            for i, line in enumerate(lines):
                add("route", f"{number}-{i}", line, nature=name, largeur_de_chaussee=width, nombre_de_voies=2 if width >= 7 else 1,
                    position_par_rapport_au_sol="0", etat_de_l_objet="En service")
    if "eau" in out:
        for number, _, shape in features("TLM_BODENBEDECKUNG", box, f"OBJEKTART IN ({RIVER}, {LAKE})"):
            add("eau", number, shape, persistance="Permanent", position_par_rapport_au_sol="0")
    if "champ" in out:
        for number, _, shape in features("TLM_NUTZUNGSAREAL", box, f"OBJEKTART = {vineyard()}"):
            add("champ", number, shape, code_cultu="VRC")
    if "ligne_electrique" in out:
        for layer, kind, sides, sag in CABLES:
            for number, _, lines in features(layer, box, f"OBJEKTART = {kind}"):
                for i, line in enumerate(lines):
                    add("ligne_electrique", f"{number}-{i}", supports(line), sides=sides, sag=sag)
    for kind, things in out.items():
        t.write_atomic(scenery.topo_path(kind, x, y), gzip.compress(json.dumps(things).encode()))


def is_paved(lat, lon):
    """Whether the map has a hard runway at a place."""
    east, north, _ = osr.CoordinateTransformation(reference(4326), reference(2056)).TransformPoint(lon, lat)
    return any(True for _ in features("TLM_VERKEHRSBAUTE_PLY", (east - 5, north - 5, east + 5, north + 5), f"OBJEKTART = {PAVED_RUNWAY}"))


def supports(line):
    """The points of a cable that hold it up: both ends, and what is far enough from the others."""
    def apart(a, b):
        return math.hypot((a[0] - b[0]) * math.cos(math.radians(a[1])), a[1] - b[1]) * 111_195 > SUPPORTS_APART
    out = [line[0]]
    for point in line[1:-1]:
        if apart(point, out[-1]) and apart(point, line[-1]):
            out.append(point)
    return [*out, line[-1]]


def vineyard():
    """The number of vineyards among the areas of the map: its own list says so."""
    file = gdal.OpenEx(str(folder() / "map.gdb"), gdal.OF_VECTOR)
    text = file.ExecuteSQL("GetLayerDefinition TLM_NUTZUNGSAREAL").GetNextFeature().GetField(0)
    return next(int(code) for name, code in re.findall(r"<SubtypeName>(.*?)</SubtypeName>\s*<SubtypeCode>(\d+)<", text) if name == "Reben")


def squares_with(box):
    """The squares of 1 km where something may stand that has a height."""
    file, out = gdal.OpenEx(str(folder() / "map.gdb"), gdal.OF_VECTOR), set()
    for layer, where in (("TLM_BODENBEDECKUNG", f"OBJEKTART IN ({WOOD}, {OPEN_WOOD}, {BUSHES}, {GROUP_OF_TREES})"),
                         ("TLM_GEBAEUDE_FOOTPRINT", None), ("TLM_EINZELBAUM", None)):
        found = file.GetLayerByName(layer)
        found.SetSpatialFilterRect(*box)
        found.SetAttributeFilter(where)
        for thing in found:
            west, east, south, north = (int(v // 1000) for v in thing.GetGeometryRef().GetEnvelope())
            out |= {f"{e}-{n}" for e in range(west, east + 1) for n in range(south, north + 1)}
    return out


def ground_file(area):
    """What covers the ground, and single trees, turned to Web Mercator so that they can be painted into blocks."""
    out = folder() / "ground.gpkg"
    if not out.exists():
        part = out.with_suffix(".part.gpkg")
        part.unlink(missing_ok=True)
        gdal.VectorTranslate(str(part), str(folder() / "map.gdb"), format="GPKG", layers=["TLM_BODENBEDECKUNG", "TLM_EINZELBAUM"],
                             selectFields=["OBJEKTART"], spatFilter=swiss_box(area), dstSRS="EPSG:3857", dim="XY")
        part.rename(out)
    return out


def painted(layer, box, side, where=None, value=None):
    """A picture of the kinds of things of `ground_file` in a box, or of where they are."""
    picture = gdal.GetDriverByName("MEM").Create("", side, side, 1, gdal.GDT_Byte)
    picture.SetProjection("EPSG:3857")
    picture.SetGeoTransform((box[0], (box[2] - box[0]) / side, 0, box[3], 0, (box[1] - box[3]) / side))
    gdal.Rasterize(picture, str(folder() / "ground.gpkg"), layers=[layer], where=where,
                   **({"attribute": "OBJEKTART"} if value is None else {"burnValues": [value]}))
    return picture.ReadAsArray()


def around_ice(box, side):
    """Where a glacier or old snow is less than `MELTS_WITHIN` away, in a box as `painted` takes it."""
    coarse, metre = side // 8, math.cos(2 * math.atan(math.exp(box[1] / t.HALF * math.pi)) - math.pi / 2)
    cell = (box[2] - box[0]) / coarse
    far = math.ceil(MELTS_WITHIN / metre / cell)
    wide = (box[0] - far * cell, box[1] - far * cell, box[2] + far * cell, box[3] + far * cell)
    ice = np.isin(painted("TLM_BODENBEDECKUNG", wide, coarse + 2 * far), (GLACIER, OLD_SNOW))
    # How many cells of ice are in the square around each one.
    count = np.pad(ice.cumsum(0).cumsum(1), ((1, 0), (1, 0)))
    whole = 2 * far + 1
    near = count[whole:, whole:] - count[:-whole, whole:] - count[whole:, :-whole] + count[:-whole, :-whole] > 0
    return near.repeat(8, 0).repeat(8, 1)


def write_survey(args):
    """Heights above the ground and what covers it, for a block of scenery.py."""
    import scenery
    samples, x, y, surface, relief = args
    side, n = scenery.BLOCK, scenery.BLOCK // samples
    size = 2 * t.HALF / 2 ** scenery.ZOOM
    box = (-t.HALF + x * size, t.HALF - (y + n) * size, -t.HALF + (x + n) * size, t.HALF - y * size)
    top, bottom = (world.cut([file], box, side, side, 1, "bilinear")[0] for file in (surface, relief))
    metres = np.nan_to_num(top - bottom).clip(0, 63.75)
    packed = io.BytesIO()
    np.savez_compressed(packed, quarters=np.round(metres * 4).astype("u1"))
    t.write_atomic(scenery.heights_path(samples, x, y), packed.getvalue())

    # The images say what is green.
    block = [v // t.META * t.META for v in (x, y)]
    image = Image.open(t.raw_paths(scenery.ZOOM, *block)[0])
    corner = [(v - b) * t.PIXELS for v, b in zip((x, y), block)]
    image = image.crop((*corner, *(c + n * t.PIXELS for c in corner))).resize((side, side), Image.Resampling.BOX)
    red, green, blue = np.moveaxis(np.asarray(image).astype("f4"), 2, 0)
    leaf = (2 * green - red - blue) / (red + green + blue + 1) > LEAF_GREEN
    # Trees that the map knows need not be green on them: they may stand in the shade.
    ground = painted("TLM_BODENBEDECKUNG", box, side)
    single = np.pad(painted("TLM_EINZELBAUM", box, side, value=1) > 0, 2)
    single = np.any([single[2 + j:side + 2 + j, 2 + i:side + 2 + i] for j in range(-2, 3) for i in range(-2, 3)], 0)
    known = np.isin(ground, (WOOD, OPEN_WOOD, BUSHES, GROUP_OF_TREES)) | single
    leaf |= known
    tall = metres >= LOWEST_TREE
    tree = leaf & tall & (known | ~around_ice(box, side) & (np.nan_to_num(bottom) < TREES_UP_TO))
    share = world.cut([folder() / "leafy.tif"], box, side, side, 1, "bilinear")[0]
    leafy = np.where(np.isfinite(share), share >= 50, np.nan_to_num(bottom) < CONIFERS_FROM)

    number = scenery.CLASS
    classes = np.full((side, side), number["bare"], "u1")
    classes[leaf & ~np.isin(ground, ROCK)] = number["grass"]
    classes[tree] = np.where(leafy, number["leafy"], number["conifer"])[tree]
    classes[tree & (ground == BUSHES)] = number["shrub"]
    classes[np.isin(ground, (GLACIER, OLD_SNOW))] = number["snow"]
    # Trees hang over a river. A lake is as high as on the day of each survey.
    classes[(ground == RIVER) & ~tall | (ground == LAKE)] = number["water"]
    drawn = Image.new("L", (side, side))
    draw = ImageDraw.Draw(drawn)
    metre = samples / (size * math.cos(math.radians(scenery.corner(x, y + n / 2, scenery.ZOOM)[0])))
    for thing in scenery.load_topo("champ", x, y, n):
        for polygon in thing["geometry"]["coordinates"]:
            draw.polygon(scenery.shape_in_pixels(polygon[0], x, y, samples), fill=number["vine"])
    for thing in scenery.load_topo("route", x, y, n):
        if thing["properties"]["nature"] in ("Type autoroutier", "Route à 1 chaussée"):
            line = [((a - x) * samples, (b - y) * samples) for a, b in (t.tile_at(q[1], q[0], scenery.ZOOM) for q in thing["geometry"]["coordinates"])]
            draw.line(line, fill=number["sealed"], width=max(1, round(thing["properties"]["largeur_de_chaussee"] * metre)))
    drawn = np.asarray(drawn)
    classes = np.where((drawn > 0) & ~tall, drawn, classes)
    houses = Image.new("1", (side, side))
    draw = ImageDraw.Draw(houses)
    for thing in scenery.load_topo("bati", x, y, n):
        for polygon in thing["geometry"]["coordinates"]:
            draw.polygon(scenery.shape_in_pixels(polygon[0], x, y, samples), fill=1)
    classes[np.asarray(houses)] = number["building"]
    # Beyond the border nobody looked. Within it, heights are missing where nothing stands.
    classes[~np.isfinite(bottom)] = 0
    packed = io.BytesIO()
    np.savez_compressed(packed, classes=classes)
    t.write_atomic(scenery.cover_path(samples, x, y), packed.getvalue())


def write_roofs(args):
    """The finer heights of a block that has buildings."""
    import scenery
    x, y, surface, relief = args
    side, size = scenery.BLOCK, 2 * t.HALF / 2 ** scenery.ZOOM
    n = side // scenery.FINE
    box = (-t.HALF + x * size, t.HALF - (y + n) * size, -t.HALF + (x + n) * size, t.HALF - y * size)
    top, bottom = (world.cut([file], box, side, side, 1, "bilinear")[0] for file in (surface, relief))
    packed = io.BytesIO()
    np.savez_compressed(packed, quarters=np.round(np.nan_to_num(top - bottom).clip(0, 63.75) * 4).astype("u1"),
                        known=np.ones((n * scenery.SQUARES,) * 2, bool))
    t.write_atomic(scenery.roofs_path(x, y), packed.getvalue())


def write_woods(args):
    """What woods are made of, as scenery.py has it from the forest inventory of IGN."""
    import scenery
    x, y = args
    side, size = scenery.WOOD_PIXELS, 2 * t.HALF / 2 ** scenery.TOPO_ZOOM
    box = (-t.HALF + x * size, t.HALF - (y + 1) * size, -t.HALF + (x + 1) * size, t.HALF - y * size)
    share = world.cut([folder() / "leafy.tif"], box, side, side, 1, "average")[0]
    there = np.isin(painted("TLM_BODENBEDECKUNG", box, side), (WOOD, OPEN_WOOD, GROUP_OF_TREES))
    # Spruces and larches are by far the most common conifers of the Alps.
    kinds = np.select([share >= 75, share >= 50, share >= 25], [scenery.BROADLEAVED, scenery.MIXED_BROADLEAVED, scenery.MIXED_CONIFERS], scenery.FIRS)
    out = io.BytesIO()
    np.save(out, np.where(there, kinds, 0).astype("u1"))
    t.write_atomic(scenery.woods_path(x, y), out.getvalue())


def computer(area, kind):
    """Main roads and towns for computer_map.py, in the form in which it gets them from IGN."""
    import computer_map
    west, south, east, north = computer_map.extent(area)[1]
    box = osr.CoordinateTransformation(reference(4326), reference(2056)).TransformBounds(west, south, east, north, 21)
    if kind == "roads":
        return [{"id": number, "properties": {"importance": str(thing.GetField("VERKEHRSBEDEUTUNG") // 100)},
                 "geometry": {"type": "MultiLineString", "coordinates": lines}}
                for number, thing, lines in features("TLM_STRASSE", box, "VERKEHRSBEDEUTUNG IN (100, 200, 300)")]
    found = []
    for number, thing, place in features("TLM_SIEDLUNGSNAME_ZENTRUM", box, f"OBJEKTART = {TOWN} AND EINWOHNERKATEGORIE <= {max(PEOPLE)}"):
        facts = {"nom_officiel": thing.GetField("NAME"), "code_insee_de_la_commune": number, "code_insee": number,
                 "population": PEOPLE[thing.GetField("EINWOHNERKATEGORIE")]}
        found.append({"id": number, "properties": facts, "geometry": {"coordinates": place}})
    return found


def download_scenery(area, workers):
    import scenery
    box, start = swiss_box(area), time.time()
    fetch_map()
    ground_file(area)
    if not (folder() / "leafy.tif").exists():
        gdal.Warp(str(folder() / "leafy.tif"), "/vsicurl/" + LEAFY_SHARE, outputBounds=box, outputType=gdal.GDT_Float32,
                  dstNodata=-9999, creationOptions=["COMPRESS=DEFLATE", "TILED=YES"])
    print(f"map after {time.time() - start:.0f} s", flush=True)
    region = next(r for r in area["regions"] if r["zoom"] == 16)
    size, (x0, y0, x1, y1) = 2 * t.HALF / 2 ** 16, t.region_tiles(area, region)
    there = squares_with(box)
    surface = fetch_all(SURFACE, (-t.HALF + x0 * size, t.HALF - y1 * size, -t.HALF + x1 * size, t.HALF - y0 * size), "surface",
                        2 * workers, lambda square: square in there)
    relief = folder() / "relief.vrt"
    near = scenery.topo_tiles(area)

    def make(pool, what, work, jobs):
        for _ in pool.map(work, jobs):
            pass
        print(f"{len(jobs)} {what} after {time.time() - start:.0f} s", flush=True)

    with ProcessPoolExecutor(workers) as pool:
        kinds = [kind for kind in ("bati", "route", "champ", "ligne_electrique") if not all(scenery.topo_path(kind, *at).exists() for at in near)]
        make(pool, "tiles of things", write_topo, [(*at, kinds) for at in near] if kinds else [])
        make(pool, "tiles of water", write_topo, [(*at, ["eau"]) for at in scenery.wide_tiles(area) if not scenery.topo_path("eau", *at).exists()])
        make(pool, "tiles of woods", write_woods, [at for at in near if not scenery.woods_path(*at).exists()])
        make(pool, "blocks of heights", write_survey, [(*b, surface, relief) for b in scenery.blocks(area) if not scenery.cover_path(*b).exists()])
        make(pool, "blocks of roofs", write_roofs, [(*b, surface, relief) for b in sorted(scenery.roof_squares(area)) if not scenery.roofs_path(*b).exists()])
