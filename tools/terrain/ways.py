"""Roads, water and vineyards as lines, so that the game can draw them sharply from any distance. Part of scenery.py.

The map (BD TOPO) says where they are. The land cover that IGN finds on its images (CoSIA) then corrects it: roads move
onto their asphalt, some 0.7 m away, and water is only kept where there is some, as many rivers of the south are dry beds
of white stones for most of the year.

Farmers declare where vineyards are (RPG). Which way their rows go, how far apart and where each one stands is measured on
the aerial images. The file format is described in README.md.
"""
import math, struct

import numpy as np
from PIL import Image, ImageDraw

import scenery
from terrain import HALF, LAND_PIXELS, PIXELS, read_tile, tile_at, tile_path, write_atomic

CREDITS = "Roads, water and vineyards: IGN BD TOPO, CoSIA and BD ORTHO, ASP and IGN RPG. Etalab 2.0 open licence."
ZOOM = scenery.TOPO_ZOOM    # one file covers one tile of this zoom
MARGIN = 1 / 16             # of a tile, that each file knows beyond its own
FULL = 65535                # what the far end of the margin is written as
SEA = (0, 80)               # classes of WorldCover: not known, which is open sea, and water

# Pixels per tile side of the pictures that water is found on: 1.7 m each in France, or 7 m far from the airfield.
NEAR, FAR = scenery.COARSE << scenery.ZOOM - ZOOM, 1024
# Metres around a place under trees that decide whether there is water below them.
LOOK_AROUND = 25.0
SMALLEST_WATER, SMALLEST_ISLAND = 150.0, 60.0   # square metres
STRAIGHT = 0.35             # pixels that a corner may be off when a line is made simpler

PAVED, GRAVEL, TRACK = range(3)
KINDS = {"Type autoroutier": PAVED, "Route à 2 chaussées": PAVED, "Route à 1 chaussée": PAVED, "Rond-point": PAVED,
         "Bretelle": PAVED, "Route empierrée": GRAVEL, "Chemin": TRACK}
# Metres, where the map doesn't say. Estimated.
USUAL_WIDTH = {PAVED: 4.0, GRAVEL: 3.0, TRACK: 2.5}
# Metres between two looks at a road, how far beside the map its middle may be, and looks that are compared on each side.
LOOK, BESIDE, SIDE_LOOKS = 6.0, 3.5, 5

# What RPG calls vineyards: for wine, those not yet in production, and for the table.
VINEYARDS = ("VRC", "VRN", "VRT")
SMALLEST_VINEYARD = 400.0   # square metres
# Zoom of the images on which rows are found, and how far apart they may be, metres. Finer images give the same. Then how
# many of their pixels there are for one of `NEAR`.
ROWS_ZOOM, ROWS = 16, (1.4, 3.6)
FINER = (PIXELS << ROWS_ZOOM - ZOOM) // NEAR
# One vineyard has at most so many blocks whose rows go different ways. Metres around a place that decide which it is in,
# and how strong its rows must be there. Half of what is seen is usual.
MOST_BLOCKS, BLOCK_SEEN, SEEN_ROWS = 4, 8.0, 0.15
# How much of what the images show in a block its rows must explain, from 0 to 1, and how much darker than the ground they
# must be: young plants hardly show, and do not stand up yet.
CLEAR_ROWS, PLAIN_ROWS = 0.3, 0.06


def tile_width(y):
    """Of a tile in this row, metres."""
    return 2 * HALF / 2 ** ZOOM * math.cos(math.radians(scenery.corner(0, y + 0.5, ZOOM)[0]))


def boxes(values, reach):
    """The mean of a picture over squares that reach so many pixels to each side."""
    for axis in (0, 1):
        sums = np.cumsum(np.pad(values.astype("f4"), [(reach + 1, reach) if a == axis else (0, 0) for a in (0, 1)],
                                mode="edge"), axis, dtype="f8")
        n = values.shape[axis]
        first, last = (np.take(sums, np.arange(n) + k, axis) for k in (0, 2 * reach + 1))
        values = (last - first) / (2 * reach + 1)
    return values


def outlines(there):
    """The closed lines around what is there on a picture, in pixels from its corner, water on the same side of each."""
    p = np.pad(there, 1).astype("i1")
    after = {}
    r, c = np.nonzero(p[1:, :] != p[:-1, :])        # between a pixel and the one below it
    down = p[r, c] > 0
    for a, b, d in zip(r.tolist(), c.tolist(), down.tolist()):
        start, end = ((a, b), (a, b - 1)) if d else ((a, b - 1), (a, b))
        after.setdefault(start, []).append(end)
    r, c = np.nonzero(p[:, 1:] != p[:, :-1])        # between a pixel and the one to its right
    right = p[r, c] > 0
    for a, b, d in zip(r.tolist(), c.tolist(), right.tolist()):
        start, end = ((a - 1, b), (a, b)) if d else ((a, b), (a - 1, b))
        after.setdefault(start, []).append(end)
    while after:
        first = at = next(iter(after))
        ring = []
        while True:
            ring.append(at)
            ways = after[at]
            # Where two pixels only touch at a corner, any way out closes a line.
            following = ways.pop()
            if not ways:
                del after[at]
            at = following
            if at == first:
                break
        yield np.array(ring, "f8")[:, ::-1]


def smooth(ring, size):
    """The same line without the steps of the pixels. What lies on the border of the picture stays there."""
    n = len(ring)
    if n < 12:
        return ring
    border = (ring == 0) | (ring == size)
    reach = 3
    turned = np.concatenate([ring[-reach:], ring, ring[:reach]])
    sums = np.cumsum(np.concatenate([np.zeros((1, 2)), turned]), 0)
    return np.where(border, ring, (sums[2 * reach + 1:] - sums[:-2 * reach - 1]) / (2 * reach + 1))


def simpler(points, most):
    """Leaves out points of an open line that lie within `most` of what is left (Douglas and Peucker)."""
    keep = np.zeros(len(points), bool)
    keep[[0, -1]] = True
    left = [(0, len(points) - 1)]
    while left:
        a, b = left.pop()
        if b - a < 2:
            continue
        along = points[b] - points[a]
        off = points[a + 1:b] - points[a]
        length = np.hypot(*along)
        far = np.abs(off[:, 0] * along[1] - off[:, 1] * along[0]) / length if length > 1e-9 else np.hypot(*off.T)
        i = int(far.argmax())
        if far[i] > most:
            keep[a + 1 + i] = True
            left += [(a, a + 1 + i), (a + 1 + i, b)]
    return points[keep]


def simpler_ring(ring, most):
    """The same for a closed line, as two open halves: it has no ends to start from."""
    far = int(np.hypot(*(ring - ring[0]).T).argmax())
    halves = simpler(ring[:far + 1], most), simpler(np.concatenate([ring[far:], ring[:1]]), most)
    return np.concatenate([halves[0][:-1], halves[1][:-1]])


def turned(ring):
    """The surface in a closed line, negative where it is a hole: the line then runs the other way."""
    x, y = ring.T
    return np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y) / 2


def cover_around(x, y):
    """The land cover of a tile and its margin, 0 where it is not known."""
    pad = round(NEAR * MARGIN)
    size = NEAR + 2 * pad
    out = np.zeros((size, size), "u1")
    n, tiles = scenery.BLOCK // scenery.COARSE, 1 << scenery.ZOOM - ZOOM
    for by in range((y * tiles - 1) // n * n, (y + 1) * tiles + 1, n):
        for bx in range((x * tiles - 1) // n * n, (x + 1) * tiles + 1, n):
            path = scenery.cover_path(scenery.COARSE, bx, by)
            if not path.exists():
                continue
            left, top = (bx - x * tiles) * scenery.COARSE + pad, (by - y * tiles) * scenery.COARSE + pad
            x0, y0, x1, y1 = max(left, 0), max(top, 0), min(left + scenery.BLOCK, size), min(top + scenery.BLOCK, size)
            if x0 < x1 and y0 < y1:
                with np.load(path) as raw:
                    out[y0:y1, x0:x1] = raw["classes"][y0 - top:y1 - top, x0 - left:x1 - left]
    return out


def land_around(out, x, y, side):
    """Where WorldCover has water, on a tile and its margin, stretched to so many pixels a side."""
    pad = round(LAND_PIXELS * MARGIN)
    wet = np.zeros((LAND_PIXELS + 2 * pad,) * 2, bool)
    for j in (-1, 0, 1):
        for i in (-1, 0, 1):
            path = out / "land" / str(ZOOM) / str(x + i) / f"{y + j}.land"
            if path.exists():
                land = np.fromfile(path, "u1").reshape(LAND_PIXELS, LAND_PIXELS)
                rows, cols = (slice(max(k * LAND_PIXELS + pad, 0), min((k + 1) * LAND_PIXELS + pad, len(wet))) for k in (j, i))
                from_row, from_col = (max(-k * LAND_PIXELS - pad, 0) for k in (j, i))
                part = land[from_row:from_row + rows.stop - rows.start, from_col:from_col + cols.stop - cols.start]
                wet[rows, cols] = np.isin(part, SEA)
    return np.asarray(Image.fromarray(wet.astype("f4")).resize((side, side), Image.Resampling.BILINEAR)) > 0.5


def mapped(x, y, side, pad, permanent):
    """Where the map has water."""
    image = Image.new("1", (side, side))
    draw = ImageDraw.Draw(image)
    scale = side - 2 * pad
    for thing in scenery.topo_around("eau", x, y):
        p = thing["properties"]
        if p["position_par_rapport_au_sol"].startswith("-") or permanent and p["persistance"] != "Permanent":
            continue
        for polygon in thing["geometry"]["coordinates"]:
            # On a picture of its own, as its holes would else also cut what lies in them.
            rings = [[((tx - x) * scale + pad, (ty - y) * scale + pad)
                      for tx, ty in (tile_at(q[1], q[0], ZOOM) for q in ring)] for ring in polygon]
            if len(rings) == 1:
                draw.polygon(rings[0], fill=1)
                continue
            own = Image.new("1", (side, side))
            for i, ring in enumerate(rings):
                ImageDraw.Draw(own).polygon(ring, fill=0 if i else 1)
            image.paste(1, mask=own)
    return np.asarray(image)


def water(out, x, y, near):
    """The outlines of all water on a tile and its margin, in parts of the tile."""
    scale = NEAR if near else FAR
    pad = round(scale * MARGIN)
    side = scale + 2 * pad
    pixel = tile_width(y) / scale
    on_map = mapped(x, y, side, pad, not near)
    if near:
        classes = cover_around(x, y)
        # It ends at the coast.
        seen = (classes == scenery.CLASS["water"]) | (classes == 0) & land_around(out, x, y, side)
        if not seen.any():
            return []
        # Trees over the water hide it: what one sees beside them decides.
        hidden = np.isin(classes, [0] + [scenery.CLASS[name] for name in scenery.GREEN])
        reach = round(LOOK_AROUND / pixel)
        wet = boxes(on_map & seen, reach) > boxes(on_map & ~seen & ~hidden, reach)
        there = boxes(seen | (on_map & hidden & wet), 2) > 0.5
    else:
        seen = land_around(out, x, y, side)
        if not seen.any():
            return []
        # Its cells of 28 m only confirm what the map has, and are all there is of the sea.
        reach = round(40 / pixel)
        there = (on_map & (boxes(seen, reach) > 0)) | (seen & (boxes(on_map, reach) == 0))
    rings = []
    for ring in outlines(there):
        size = turned(ring) * pixel ** 2
        if size < SMALLEST_WATER and size > -SMALLEST_ISLAND:
            continue
        ring = simpler_ring(smooth(ring, side), STRAIGHT)
        if len(ring) > 2:
            rings.append((ring - pad) / scale)
    return rings


def onto_asphalt(points, width, classes, pixel, pad):
    """Moves a paved road to the middle of the asphalt around it, and says how wide that is. In pixels of `classes`."""
    steps = np.hypot(*np.diff(points, axis=0).T)
    along = np.concatenate([[0], np.cumsum(steps)])
    if along[-1] * pixel < 2:
        return points, width
    # Its own corners, and enough places in between.
    more = np.linspace(0, along[-1], max(2, math.ceil(along[-1] * pixel / LOOK) + 1))
    at = np.unique(np.concatenate([along, more]))
    at = at[np.concatenate([[True], np.diff(at) * pixel > 0.5])]
    line = np.stack([np.interp(at, along, points[:, k]) for k in (0, 1)], 1)
    ahead = np.gradient(line, axis=0)
    ahead /= np.maximum(np.hypot(*ahead.T), 1e-9)[:, None]
    side = np.stack([-ahead[:, 1], ahead[:, 0]], 1)
    offsets = np.arange(-24, 25) * 0.5
    places = (line[:, None] + side[:, None] * (offsets / pixel)[None, :, None]).astype(int)
    inside = ((places >= 0) & (places < len(classes))).all(2)
    c, r = np.moveaxis(places.clip(0, len(classes) - 1), 2, 0)
    hard = (classes[r, c] == scenery.CLASS["sealed"]) & inside
    middle = np.full(len(line), np.nan)
    wide = np.full(len(line), np.nan)
    for i, row in enumerate(hard):
        close = np.flatnonzero(row & (np.abs(offsets) <= BESIDE))
        if not len(close):
            continue
        a = b = close[np.abs(offsets[close]).argmin()]
        while a > 0 and row[a - 1]:
            a -= 1
        while b < len(row) - 1 and row[b + 1]:
            b += 1
        w, m = offsets[b] - offsets[a] + 0.5, (offsets[a] + offsets[b]) / 2
        # Wider is a yard or a junction, narrower is half hidden by trees.
        if 0.6 * width <= w <= 1.8 * width + 1.5 and abs(m) <= BESIDE:
            middle[i], wide[i] = m, w
    known = np.isfinite(middle)
    if known.sum() < 3:
        return points, width + 0.5
    # One wrong look must not bend it.
    nearby = np.array([np.median(k) if len(k := middle[max(i - SIDE_LOOKS, 0):i + SIDE_LOOKS + 1][
        known[max(i - SIDE_LOOKS, 0):i + SIDE_LOOKS + 1]]) else np.nan for i in range(len(line))])
    good = np.isfinite(nearby)
    shift = np.interp(at, at[good], nearby[good])
    shift = np.convolve(np.pad(shift, 2, mode="edge"), np.ones(5) / 5, "valid")
    return line + side * (shift / pixel)[:, None], float(np.clip(np.nanmedian(wide), 0.9 * width, width + 1.5))


def roads(x, y):
    """Kind, lanes, width and points of each road on a tile and its margin, in parts of the tile."""
    classes = cover_around(x, y)
    pad = round(NEAR * MARGIN)
    pixel = tile_width(y) / NEAR
    out = []
    for thing in scenery.topo_around("route", x, y):
        p = thing["properties"]
        kind = KINDS.get(p["nature"])
        if kind is None or p["etat_de_l_objet"] != "En service" or p["position_par_rapport_au_sol"].startswith("-"):
            continue
        points = np.array([tile_at(q[1], q[0], ZOOM) for q in thing["geometry"]["coordinates"]]) - [x, y]
        if (points.max(0) < -MARGIN).any() or (points.min(0) > 1 + MARGIN).any():
            continue
        width = float(p["largeur_de_chaussee"] or USUAL_WIDTH[kind])
        points = points * NEAR + pad
        if kind == PAVED:
            points, width = onto_asphalt(points, width, classes, pixel, pad)
        points = (simpler(points, STRAIGHT / 2) - pad) / NEAR
        for part in within(points):
            out.append((kind, int(p["nombre_de_voies"] or 0), width, part))
    return out


def within(points):
    """The parts of a line that cross the tile or its margin. They may end a little outside of it."""
    low, high = np.minimum(points[:-1], points[1:]), np.maximum(points[:-1], points[1:])
    near = ((high >= -MARGIN) & (low <= 1 + MARGIN)).all(1)
    start = None
    for i, there in enumerate([*near.tolist(), False]):
        if there and start is None:
            start = i
        elif not there and start is not None:
            part = points[start:i + 1].copy()
            # What is outside is cut at the edge, along the line.
            for end, other in ((0, 1), (-1, -2)):
                way = part[other] - part[end]
                for axis in (0, 1):
                    for edge in (-MARGIN, 1 + MARGIN):
                        if (part[end][axis] - edge) * (0.5 - edge) < 0 and way[axis]:
                            part[end] = part[end] + way * min((edge - part[end][axis]) / way[axis], 1.0)
                            way = part[other] - part[end]
            yield part
            start = None


def image_around(out, x, y):
    """How bright the ground is on a tile and its margin, 0 where there is no image, `FINER` times as fine as `NEAR`."""
    pad = round(NEAR * MARGIN) * FINER
    side = NEAR * FINER + 2 * pad
    picture = np.zeros((side, side), "u1")
    n = NEAR * FINER // PIXELS
    for j in range(y * n - 1, (y + 1) * n + 1):
        for i in range(x * n - 1, (x + 1) * n + 1):
            if tile_path(out, ROWS_ZOOM, i, j).exists():
                top, left = (j - y * n) * PIXELS + pad, (i - x * n) * PIXELS + pad
                y0, x0, y1, x1 = max(top, 0), max(left, 0), min(top + PIXELS, side), min(left + PIXELS, side)
                seen = np.asarray(read_tile(out, ROWS_ZOOM, i, j)[1].convert("L"))
                picture[y0:y1, x0:x1] = np.maximum(seen[y0 - top:y1 - top, x0 - left:x1 - left], 1)
    return picture


def strongest(plain, wave, step):
    """The wave that explains most of a picture, close to a first guess, in waves per pixel, and what it adds up to."""
    r, c = np.nonzero(plain)
    if len(r) > 20000:
        pick = np.random.default_rng(1).choice(len(r), 20000, False)
        r, c = r[pick], c[pick]
    seen, places = plain[r, c], np.stack([c, r], 1) + 0.5
    middle = places.mean(0)
    places -= middle
    for _ in range(8):
        step /= 2
        tries = [wave + step * np.array([i, j]) for i in (-1, 0, 1) for j in (-1, 0, 1)]
        sums = [seen @ np.exp(-2j * np.pi * (places @ t)) / len(seen) for t in tries]
        best = int(np.abs(sums).argmax())
        wave, found = tries[best], sums[best]
    # Rows and their shade are dark: they stand where `part` and the wave add up to a whole number.
    part = np.angle(found) / (2 * np.pi) + 0.5 - wave @ middle
    return wave, part % 1, abs(found) * math.sqrt(2) / max(math.sqrt(np.mean(seen ** 2)), 1e-6)


def rows_in(picture, there, pixel):
    """The blocks of a vineyard whose rows go one way each. `there` says where it is, on a picture `FINER` times coarser.
    Gives the same for each block, then its rows in waves per pixel of the finer picture, and the part of one at its
    corner."""
    mask = there.repeat(FINER, 0).repeat(FINER, 1)
    # Without anything wider than rows, and as strong everywhere.
    reach = max(1, round(3.0 / pixel))
    share = np.maximum(boxes(mask, reach), 1e-3)
    mean = boxes(picture * mask, reach) / share
    raw = (picture - mean) * mask
    plain = np.clip(raw / np.sqrt(np.maximum(boxes(raw ** 2, reach) / share, 4)), -3, 3)
    side = max(256, 1 << math.ceil(math.log2(max(plain.shape))))
    south, east = np.fft.fftfreq(side)[:, None], np.fft.rfftfreq(side)[None]
    often = np.hypot(east, south) / pixel
    others = (often < 1 / ROWS[1]) | (often > 1 / ROWS[0])
    around = max(1, round(BLOCK_SEEN / pixel))
    rows, cols = np.indices(plain.shape) + 0.5
    for _ in range(MOST_BLOCKS):
        if mask.sum() * pixel ** 2 < SMALLEST_VINEYARD:
            return
        waves = np.abs(np.fft.rfft2(plain * mask, (side, side)))
        waves[others] = 0
        j, i = np.unravel_index(waves.argmax(), waves.shape)
        wave, part, _ = strongest(plain * mask, np.array([east[0, i], south[j, 0]]), 1 / side)
        turn = np.exp(-2j * np.pi * (cols * wave[0] + rows * wave[1]))
        with_rows = np.hypot(boxes((plain * turn).real, around), boxes((plain * turn).imag, around))
        block = mask & (with_rows > SEEN_ROWS * np.maximum(boxes(mask, around), 0.2))
        # Whole pixels of the coarser picture, without specks.
        small = block.reshape(there.shape[0], FINER, there.shape[1], FINER).mean((1, 3))
        small = (boxes(small, 2) > 0.5) & there
        block = small.repeat(FINER, 0).repeat(FINER, 1) & mask
        if block.sum() * pixel ** 2 < SMALLEST_VINEYARD:
            return
        wave, part, clear = strongest(plain * block, wave, 1 / side)
        turn = np.exp(-2j * np.pi * (cols[block] * wave[0] + rows[block] * wave[1]))
        contrast = 2 * abs(np.mean(raw[block] * turn)) / mean[block].mean()
        if clear > CLEAR_ROWS and contrast > PLAIN_ROWS:
            yield small, wave, part
        mask &= ~block


def vineyards(out, x, y):
    """The rows and the outlines of each block of vines of a tile and its margin, in parts of the tile. The rows are how
    many there are in a tile eastwards and southwards, and the part of one at its corner: they stand where the sum is a whole
    number."""
    left = cover_around(x, y) == scenery.CLASS["vine"]
    if not left.any():
        return []
    pad = round(NEAR * MARGIN)
    pixel = tile_width(y) / NEAR
    picture = image_around(out, x, y)
    # As it is seen, but without holes for each missing plant.
    left = (boxes(left, 2) > 0.5) & (picture[::FINER, ::FINER] > 0)
    fields = []

    def add(points):
        """The vines within an outline, in pixels of the picture, which are then taken."""
        low = np.maximum(points.min(0).astype(int), 0)
        high = np.minimum(points.max(0).astype(int) + 1, len(left))
        if (low >= high).any():
            return
        own = Image.new("1", tuple(int(v) for v in high - low))
        ImageDraw.Draw(own).polygon([tuple(p) for p in points - low], fill=1)
        around = np.s_[low[1]:high[1], low[0]:high[0]]
        there = np.asarray(own) & left[around]
        if there.sum() * pixel ** 2 < SMALLEST_VINEYARD:
            return
        left[around] &= ~there
        finer = picture[tuple(slice(s.start * FINER, s.stop * FINER) for s in around)].astype("f4")
        for block, wave, part in rows_in(finer, there, pixel / FINER):
            lines = []
            for line in outlines(block):
                if turned(line) * pixel ** 2 > SMALLEST_VINEYARD or turned(line) * pixel ** 2 < -SMALLEST_ISLAND:
                    line = simpler_ring(line, 1.0)
                    if len(line) > 2:
                        lines.append((line + low - pad) / NEAR)
            if lines:
                corner = wave @ (pad - low) * FINER + part
                fields.append((np.array([*wave * NEAR * FINER, corner % 1]), lines))

    for thing in scenery.topo_around("champ", x, y):
        if thing["properties"]["code_cultu"] in VINEYARDS:
            for polygon in thing["geometry"]["coordinates"]:
                add((np.array([tile_at(q[1], q[0], ZOOM) for q in polygon[0]]) - [x, y]) * NEAR + pad)
    # Vines that nobody declared, without the edges that are left of others.
    for line in list(outlines(boxes(left, 1) > 0.99)):
        if turned(line) * pixel ** 2 > 2 * SMALLEST_VINEYARD:
            add(line)
    return fields


def packed(points):
    whole = np.round((np.asarray(points) + MARGIN) / (1 + 2 * MARGIN) * FULL).clip(0, FULL).astype("<u2")
    return struct.pack("<H", len(whole)) + whole.tobytes()


def build_tile(args):
    out, x, y, near = args
    rings = [r for r in water(out, x, y, near) if len(r) <= 65535]
    lines = [r for r in roads(x, y) if len(r[3]) <= 65535] if near else []
    fields = [f for f in vineyards(out, x, y) if len(f[1]) < 256] if near else []
    if not rings and not lines and not fields:
        return 0, 0, 0
    body = b"".join(packed(ring) for ring in rings)
    body += b"".join(struct.pack("<BBB", kind, min(lanes, 255), min(round(width * 10), 255)) + packed(points)
                     for kind, lanes, width, points in lines)
    body += b"".join(struct.pack("<3fB", *rows, len(lines_)) + b"".join(packed(line) for line in lines_)
                     for rows, lines_ in fields)
    counts = len(rings), len(lines), len(fields)
    write_atomic(out / "ways" / str(ZOOM) / str(x) / f"{y}.ways", b"SSW1" + struct.pack("<3I", *counts) + body)
    return counts
