"""Relief and images of the whole world, for places without better ones, and how to make blocks for terrain.py out of
any files that GDAL can read.

Relief is that of Copernicus, every 30 m, with trees and houses on it. Images of 10 m are those of the satellites Sentinel-2
from the clearest days, so that a whole region has the light of one day. Neither needs an account. Both are only read where
needed. `everywhere.py` makes whole areas of them.
"""
import io, json, math, time, urllib.request
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from PIL import Image
from osgeo import gdal

import terrain as t

gdal.UseExceptions()
for name, value in {"GDAL_DISABLE_READDIR_ON_OPEN": "EMPTY_DIR", "GDAL_HTTP_USERAGENT": "terrain-tool",
                    "GDAL_HTTP_MAX_RETRY": "6", "GDAL_HTTP_RETRY_DELAY": "2"}.items():
    gdal.SetConfigOption(name, value)

RELIEF = "https://copernicus-dem-30m.s3.amazonaws.com/{0}/{0}.tif"
SCENES = "https://earth-search.aws.element84.com/v1/search"
CREDITS = ("Relief: © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018, provided under COPERNICUS by the "
           "European Union and ESA; all rights reserved. Images: contains modified Copernicus Sentinel data (2021 to 2026).")
YEARS = range(2021, 2027)
# When there is least snow and the grass is green, north and south of the equator.
SUMMER = ("07-10", "09-20"), ("01-10", "03-20")
CLOUDY = 25                 # percent of a picture: those with more are left out
CLOUDS = (3, 8, 9, 10)      # classes that come with each picture: the shadow of clouds, and clouds
DAYS, ENOUGH = 4, 0.97      # days to look at, and the part of a block that must be seen before the others are left out


def degrees_around(box):
    """The south-west corners of all squares of one degree in a box of Web Mercator."""
    west, south, east, north = box
    lon = lambda x: x / t.HALF * 180
    lat = lambda y: math.degrees(math.atan(math.sinh(y / t.HALF * math.pi)))
    return [(a, o) for a in range(math.floor(lat(south)), math.ceil(lat(north)))
            for o in range(math.floor(lon(west)), math.ceil(lon(east)))]


def read(addresses, box, width, height, bands, resample="bilinear", metres=0, empty=None):
    """A part of the world as an array of bands, rows and columns. 0 where there is no file, which is the sea. `metres` is how
    wide a pixel of the files is. They also hold coarser versions, which are read where that is nearly enough. `empty` stands
    for nothing in the files."""
    wanted = (box[2] - box[0]) / width / math.cosh((box[1] + box[3]) / 2 / t.HALF * math.pi)
    coarser = math.floor(math.log2(max(1.6 * wanted / metres, 1))) if metres else 0
    options = [f"OVERVIEW_LEVEL={coarser - 1}"] if coarser else []
    sources = []
    for address in addresses:
        for attempt in range(6):
            try:
                sources.append(gdal.OpenEx("/vsicurl/" + address, open_options=options))
                break
            except RuntimeError as e:
                if "404" in str(e) or "not exist" in str(e):
                    break
                if attempt == 5:
                    raise
                time.sleep(2 ** attempt)
    if not sources:
        return np.zeros((len(bands), height, width), "f4")
    out = gdal.Warp("", sources, format="MEM", dstSRS="EPSG:3857", outputBounds=box, width=width, height=height,
                    srcBands=bands, dstBands=list(range(1, len(bands) + 1)), resampleAlg=resample, multithread=True,
                    outputType=gdal.GDT_Float32, warpMemoryLimit=512, srcNodata=empty, dstNodata=empty,
                    # A dark pixel may lack one colour, and still be there.
                    warpOptions=["UNIFIED_SRC_NODATA=YES"])
    return out.ReadAsArray().reshape(len(bands), height, width)


def relief(box, width, height, resample="bilinear"):
    name = lambda a, o: (f"Copernicus_DSM_COG_10_{'NS'[a < 0]}{abs(a):02d}_00_{'EW'[o < 0]}{abs(o):03d}_00_DEM")
    return read([RELIEF.format(name(*corner)) for corner in degrees_around(box)], box, width, height, [1], resample)[0]


def clearest(box, seasons=SUMMER):
    """The days when satellites saw most of a box, the best first: pictures, the classes of their pixels, where they are in
    degrees (west, south, east, north), and what the satellite measured in red, green and blue."""
    wide, high = (sorted({f(corner[i] + more for corner in degrees_around(box)) for f, more in ((min, 0), (max, 1))}) for i in (1, 0))
    found = []
    for year in YEARS:
        first, last = seasons[high[0] < 0]
        query = {"collections": ["sentinel-2-l2a"], "bbox": [wide[0], high[0], wide[-1], high[-1]], "limit": 250,
                 "datetime": f"{year}-{first}T00:00:00Z/{year}-{last}T00:00:00Z", "query": {"eo:cloud_cover": {"lt": CLOUDY}}}
        while query:
            request = urllib.request.Request(SCENES, json.dumps(query).encode(),
                                             {"User-Agent": "terrain-tool", "Content-Type": "application/json"})
            with urllib.request.urlopen(request, timeout=120) as r:
                page = json.load(r)
            found += page["features"]
            query = next((link["body"] for link in page["links"] if link["rel"] == "next"), None)
    days = {}
    for scene in found:
        facts = scene["properties"]
        seen = (1 - facts["eo:cloud_cover"] / 100) * (1 - facts.get("s2:nodata_pixel_percentage", 0) / 100)
        day = days.setdefault(facts["datetime"][:10], {})
        # The same picture was sometimes worked out twice. But two satellites may pass side by side on one day, and each then
        # sees a part.
        name, files = (facts["grid:code"], facts["platform"]), scene["assets"]
        if not facts.get("earthsearch:boa_offset_applied", True) and float(facts.get("s2:processing_baseline", 0)) >= 4:
            continue        # its numbers begin at 1000
        if seen > day.get(name, (0,))[0]:
            measured = [files[colour]["href"] for colour in ("red", "green", "blue")]
            day[name] = seen, files["visual"]["href"], files["scl"]["href"], scene["bbox"], measured
    best = sorted(days.items(), key=lambda day: -sum(scene[0] for scene in day[1].values()))[:DAYS]
    return [{"day": day, "scenes": [scene[1:] for scene in scenes.values()]} for day, scenes in best]


def images(box, width, height, days, measured=False):
    """Red, green and blue as the satellite saw them on the `clearest` days, from 0 to 255. Not yet like a photograph, and
    all alike where the ground sends back more than 36% of the light. Or what it `measured`: 10,000 is all of the light."""
    corners = degrees_around(box)
    west, east = min(o for _, o in corners), max(o for _, o in corners) + 1
    south, north = min(a for a, _ in corners), max(a for a, _ in corners) + 1
    out, first = np.zeros((3, height, width), "f4"), None
    for day in days:
        scenes = [s for s in day["scenes"] if s[2][0] < east and s[2][2] > west and s[2][1] < north and s[2][3] > south]
        if measured:
            seen = np.concatenate([read([s[3][i] for s in scenes], box, width, height, [1], "cubic", metres=10, empty=0) for i in range(3)])
        else:
            seen = read([s[0] for s in scenes], box, width, height, [1, 2, 3], metres=10, empty=0)
        classes = read([s[1] for s in scenes], box, width, height, [1], "near", metres=20, empty=0)[0]
        first = seen if first is None else first
        new = (out == 0).all(0) & (seen > 0).any(0) & ~np.isin(classes, CLOUDS)
        out[:, new] = seen[:, new]
        if (out > 0).any(0).mean() > ENOUGH and (first > 0).any(0).all():
            break
    # Snow in the shade is often taken for a cloud, so what is left is shown as it was on the best day.
    return np.where((out == 0).all(0), first, out)


# How much of the light of each colour an eye sees.
BRIGHT = np.array([0.30, 0.59, 0.11], "f4")[:, None, None]
# Light below which the tint is mostly that of the sky in the shade, from 0 to 255.
SHADE = 20.0


def tints(bands):
    """How bright a picture is, and how red and how blue compared with that."""
    light = (bands * BRIGHT).sum(0)
    return light, bands[0] / np.maximum(light, 1), bands[2] / np.maximum(light, 1)


def alike(satellite, photo):
    """How to give what the satellite measured the look of a photograph of the same land: which light is as rare in both, and
    how red and blue are spread."""
    there = np.isfinite(photo).all(0) & (satellite > 0).all(0)
    seen, shown = tints(satellite), tints(np.nan_to_num(photo))
    parts = np.linspace(0, 1, 65)
    look = {"seen": np.quantile(seen[0][there], parts).tolist(), "shown": np.quantile(shown[0][there], parts).tolist()}
    lit = there & (seen[0] > SHADE)
    for name, a, b in (("red", seen[1][lit], shown[1][lit]), ("blue", seen[2][lit], shown[2][lit])):
        middle, wide = zip(*((np.median(v), np.subtract(*np.percentile(v, [84, 16]))) for v in (a, b)))
        look[name] = [float(middle[0]), float(middle[1]), float(min(wide[1] / wide[0], 1.0))]
    return look


def photograph(satellite, look):
    """What the satellite measured as a picture, see `alike`."""
    light, red, blue = tints(satellite)
    bright = np.interp(light, look["seen"], look["shown"]).astype("f4")
    # In the shade there is little to tell a colour from.
    sure = light / (light + SHADE)
    red, blue = (look[name][1] + (value - look[name][0]) * look[name][2] * sure for name, value in (("red", red), ("blue", blue)))
    green = (1 - red * BRIGHT[0, 0] - blue * BRIGHT[2, 0]) / BRIGHT[1, 0]
    return (np.stack([red, green, blue]) * bright).round().clip(0, 255).astype("u1")


# --- Files on this computer --------------------------------------------------

def write_file(path, bands, box):
    """Bands, rows and columns that fill a box of Web Mercator. Without a value where they are not a number."""
    path.parent.mkdir(parents=True, exist_ok=True)
    count, height, width = bands.shape
    kind = {np.dtype("u1"): gdal.GDT_Byte, np.dtype("u2"): gdal.GDT_UInt16}.get(bands.dtype, gdal.GDT_Float32)
    file = gdal.GetDriverByName("GTiff").Create(str(path), width, height, count, kind, ["TILED=YES", "COMPRESS=DEFLATE", "BIGTIFF=IF_SAFER"])
    file.SetProjection("EPSG:3857")
    file.SetGeoTransform((box[0], (box[2] - box[0]) / width, 0, box[3], 0, (box[1] - box[3]) / height))
    for i, band in enumerate(bands, 1):
        if kind == gdal.GDT_Float32:
            file.GetRasterBand(i).SetNoDataValue(-9999)
            band = np.where(np.isfinite(band), band, -9999)
        file.GetRasterBand(i).WriteArray(band)
    file.Close()


def cut(files, box, width, height, bands, resample="cubic", alone=False):
    """A part of some files on this computer, the best ones last. Not a number where none has anything. `alone` when nothing
    else runs at the same time."""
    out = np.full((bands, height, width), np.nan, "f4")
    for file in files:
        # The last band of images says where there is one.
        shown = gdal.Warp("", str(file), format="MEM", dstSRS="EPSG:3857", outputBounds=box, width=width, height=height,
                          resampleAlg=resample, outputType=gdal.GDT_Float32, dstNodata=None if bands > 1 else -9999,
                          dstAlpha=bands > 1, warpMemoryLimit=256, multithread=alone,
                          warpOptions=["NUM_THREADS=ALL_CPUS"] if alone else None)
        found = shown.ReadAsArray().reshape(-1, height, width)
        there = found[bands] > 127 if bands > 1 else found[0] != -9999
        out[:, there] = found[:bands, there]
    return out


def write_block(args):
    """Image and relief of a block as terrain.py wants them, see `raw_paths` there."""
    (z, x, y), images, relief = args
    size = 2 * t.HALF / 2 ** z
    box = (-t.HALF + x * size, t.HALF - (y + t.META) * size, -t.HALF + (x + t.META) * size, t.HALF - y * size)
    image_path, relief_path = t.raw_paths(z, x, y)
    if not image_path.exists():
        n = t.META * t.PIXELS
        shown = np.nan_to_num(cut(images, box, n, n, 3)).round().clip(0, 255).astype("u1").transpose(1, 2, 0)
        out = io.BytesIO()
        Image.fromarray(shown).save(out, "JPEG", quality=95, subsampling="4:4:4")
        t.write_atomic(image_path, out.getvalue())
    if not relief_path.exists():
        n, half = t.META * (t.GRID - 1) + 1, size / (t.GRID - 1) / 2
        wide = (box[0] - half, box[1] - half, box[2] + half, box[3] + half)
        out = io.BytesIO()
        np.save(out, np.nan_to_num(cut(relief, wide, n, n, 1)[0]).astype("<f4"))
        t.write_atomic(relief_path, out.getvalue())


def write_blocks(area, images, relief, workers):
    """All blocks of an area that are missing, from files of images and of relief, the best ones last."""
    jobs = [(key, images, relief) for key in t.metatiles(area) if not all(path.exists() for path in t.raw_paths(*key))]
    start = time.time()
    with ProcessPoolExecutor(workers) as pool:
        for i, _ in enumerate(pool.map(write_block, jobs), 1):
            if i % 50 == 0 or i == len(jobs):
                print(f"{i}/{len(jobs)} blocks after {time.time() - start:.0f} s", flush=True)
