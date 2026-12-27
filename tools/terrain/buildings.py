"""Puts together what is known of buildings: their outline and materials from the map, their roof from the survey, and
its colours from the images. Lengths are in metres from the corner of a block, eastwards and southwards."""
import math
import struct
import zlib

import numpy as np

import photos
import roofs

# As `Kind`, `Cover` and `Side` in scenery.rs read them. Walls have the numbers of the register, see `register`.
HOUSE, HALL, GREENHOUSE, CHURCH, CASTLE, SHED = range(6)
TILES, SLATE, SHEET, GRAVEL = 1, 2, 3, 4
WALL, CUT, HIDDEN = 0, 1, 2

KINDS = {"Serre": GREENHOUSE, "Eglise": CHURCH, "Chapelle": CHURCH, "Château": CASTLE, "Tour, donjon": CASTLE,
         "Fort, blockhaus, casemate": CASTLE, "Arène ou théâtre antique": CASTLE, "Monument": CASTLE,
         "Arc de triomphe": CASTLE, "Industriel, agricole ou commercial": HALL, "Silo": HALL}
LARGE, SMALL = 400.0, 40.0          # square metres: a hall, and a hut
HIGHEST_HUT, USUAL_HUT = 5.5, 2.6   # metres
HIGHEST_SHED = 4.2
BESIDE = 0.25                       # metres: what is that close to a wall touches it
SHORTEST = 0.8                      # metres of a wall that touches another roof, or doesn't
MOST_CORNERS, MOST_PLANES = 255, 4


def with_yards(outline, yards):
    """One outline for a building with yards: a seam leads to each of them, and back. Also which sides are seams."""
    points, seams = np.asarray(outline, float), [False] * len(outline)
    left = [np.asarray(y, float) for y in yards]
    while left:
        sides = np.concatenate([np.stack([p, roofs.after(p)], 1) for p in (points, *left)])
        ways = [(math.dist(p, q), i, k, j) for i, p in enumerate(points) for k, yard in enumerate(left) for j, q in enumerate(yard)]
        # The shortest that crosses no wall.
        way = next(((i, k, j) for _, i, k, j in sorted(ways)[:200] if not crosses(points[i], left[k][j], sides)), None)
        if not way:
            break
        i, k, j = way
        yard = left.pop(k)
        if roofs.area(yard) * roofs.area(points) > 0:
            yard, j = yard[::-1], len(yard) - 1 - j
        points = np.concatenate([points[:i + 1], yard[j:], yard[:j + 1], points[i:]])
        seams = seams[:i] + [True] + [False] * len(yard) + [True] + seams[i:]
    return points, seams


def crosses(a, b, sides):
    """Whether a straight line passes through one of some others. Touching them is not enough."""
    turn = lambda p, q, r: (q[..., 0] - p[..., 0]) * (r[..., 1] - p[..., 1]) - (q[..., 1] - p[..., 1]) * (r[..., 0] - p[..., 0])
    c, d = sides[:, 0], sides[:, 1]
    return bool(((turn(a, b, c) * turn(a, b, d) < -1e-9) & (turn(c, d, a) * turn(c, d, b) < -1e-9)).any())


class Building:
    def __init__(self, points, info, seams=None):
        self.points, self.info = np.asarray(points, float), info
        self.seams = seams or [False] * len(points)
        self.parts = []
        self.area = abs(roofs.area(self.points))
        self.hut = False
        # Any number, always the same for the same building.
        self.look = zlib.crc32(np.round(self.points[0] * 4).astype("<i4").tobytes()) & 255


def register(code):
    """The first material of two that the land register names, 0 if none."""
    return int(code[0]) if code and code[0].isdigit() else 0


def slate_is_used(buildings):
    """Whether the register names slate for more than a few roofs of a region. Unknown when it names nothing."""
    covers = [register(b.info.get("materiaux_de_la_toiture")) for b in buildings]
    slates = covers.count(SLATE)
    return (slates + 0.5) / (slates + covers.count(TILES) + 1) > 0.03


def shape(building, x, y, above, sea, step, slate):
    """Finds its roof. `above` is the survey above the ground, `sea` above the sea, for each `x` and `y`. Where slate is
    not used, no roof is steep."""
    tiled = not slate or register(building.info.get("materiaux_de_la_toiture")) == TILES
    building.slate = slate
    built = above > roofs.LOWEST
    if building.hut and built.any() and np.median(above[built]) > HIGHEST_HUT:
        built[:] = False
    steepest = roofs.STEEPEST_TILES if tiled else roofs.STEEPEST
    survey = x[built], y[built], sea[built]
    parts = roofs.shape(building.points, building.seams, *survey, step, steepest) if built.any() else []
    building.parts = [p for p in parts if len(p.points) >= 3]
    building.known = any(p.planes is not None for p in building.parts)
    if not building.parts:
        points, cut = roofs.tidy(building.points, building.seams)
        if len(points) >= 3:
            building.parts = [roofs.Part(points, cut, (np.zeros(0),) * 3, 1.0)]


def find_huts(buildings):
    """Small buildings that touch no other. When one seems high, that is a tree above it that the map of leaves misses,
    and the height on the map is wrong for the same reason. Narrow houses of a village do touch others."""
    low = np.array([b.points.min(0) for b in buildings]) - 2 * BESIDE
    high = np.array([b.points.max(0) for b in buildings]) + 2 * BESIDE
    for k, b in enumerate(buildings):
        b.hut = b.area < SMALL and KINDS.get(b.info.get("nature")) not in (CHURCH, CASTLE)
        near = np.flatnonzero(((low < high[k]) & (high > low[k])).all(1)) if b.hut else []
        for other in (buildings[j] for j in near if j != k):
            for one, two in ((b, other), (other, b)):
                places = np.concatenate([one.points + (roofs.after(one.points) - one.points) * t for t in (0, 0.25, 0.5, 0.75)])
                inside, away = roofs.within(two.points, *places.T)
                if (inside | (away < BESIDE)).any():
                    b.hut = False


def flat_roofs(building, ground):
    """For parts that the survey misses: as high as the other ones, or as the map says."""
    for part in building.parts:
        if part.planes is None:
            others = [p for p in building.parts if p.planes is not None]
            if others:
                height = float(np.mean([o.height(*o.points.T).mean() for o in others]))
            else:
                known = building.info.get("hauteur") or 4.0
                if building.hut and known > HIGHEST_HUT:
                    known = USUAL_HUT
                height = ground(*part.points.mean(0)) + max(known, 2.0)
            part.planes = np.array([[height, 0.0, 0.0]])
    middles = [p.points.mean(0) for p in building.parts]
    building.height = max(float(p.height(*m[:, None])[0] - ground(*m)) for p, m in zip(building.parts, middles))


def meet(parts):
    """Finds which walls touch another roof, and cuts them where that changes."""
    low = np.array([p.points.min(0) for p in parts]) - 1
    high = np.array([p.points.max(0) for p in parts]) + 1
    found = []
    for k, part in enumerate(parts):
        p, n = part.points, len(part.points)
        turn = 1 if roofs.area(p) > 0 else -1
        side = roofs.after(p) - p
        length = np.hypot(*side.T)
        counts = np.maximum((length / 0.4).astype(int), 3)
        at = [(np.arange(c) + 0.5) / c for c in counts]
        owner = np.repeat(np.arange(n), counts)
        places = p[owner] + side[owner] * np.concatenate(at)[:, None]
        out = np.stack([side[:, 1], -side[:, 0]], 1) / length[:, None] * turn
        beyond = places + out[owner] * BESIDE
        highest = np.full(len(owner), -np.inf)
        for j in np.flatnonzero(((low < high[k]) & (high > low[k])).all(1)):
            if j != k:
                there, _ = roofs.within(parts[j].points, *beyond.T)
                highest[there] = np.maximum(highest[there], parts[j].height(*beyond[there].T))
        own = part.height(*places.T)
        state = np.where(highest == -np.inf, WALL, np.where(highest > own - 0.1, HIDDEN, CUT))
        # Seams to a yard have the same roof on both sides.
        state[roofs.within(p, *beyond.T)[0]] = HIDDEN
        points, sides = [], []
        for i in range(n):
            s = state[owner == i]
            if part.cut[i]:
                s = np.maximum(s, CUT)
            for start, end, what in runs(s, length[i]):
                points.append(p[i] + side[i] * start)
                sides.append(what)
        if len(points) > MOST_CORNERS:
            points, sides = list(p), [int(np.bincount(state[owner == i]).argmax()) for i in range(n)]
        found.append((np.array(points), sides))
    # Only now, as the others are compared with what they were.
    for part, (points, sides) in zip(parts, found):
        part.points, part.sides = points, sides


def runs(state, length):
    """Pieces of a wall with the same state, as parts of its length."""
    ends = [0, *(np.flatnonzero(np.diff(state)) + 1).tolist(), len(state)]
    out = [[a, b, int(state[a])] for a, b in zip(ends, ends[1:])]
    while len(out) > 1:
        i = min(range(len(out)), key=lambda i: out[i][1] - out[i][0])
        if (out[i][1] - out[i][0]) / len(state) * length >= SHORTEST:
            break
        # The longer neighbour takes it over.
        j = max((j for j in (i - 1, i + 1) if 0 <= j < len(out)), key=lambda j: out[j][1] - out[j][0])
        out[j] = [min(out[i][0], out[j][0]), max(out[i][1], out[j][1]), out[j][2]]
        del out[i]
        joined = out[:1]
        for r in out[1:]:
            if r[2] == joined[-1][2]:
                joined[-1][1] = r[1]
            else:
                joined.append(r)
        out = joined
    return [(a / len(state), b / len(state), what) for a, b, what in out]


def light_of(building, photo, tile):
    """The middle light of each slope of its roof on the images."""
    for part in building.parts:
        light, x, y = photo.under(part.points / tile + building.offset)
        x, y = x * tile - building.offset[0] * tile, y * tile - building.offset[1] * tile
        bare = photos.bare(light)
        planes = part.planes
        which = (planes[:, :1] + planes[:, 1:2] * x + planes[:, 2:] * y).argmin(0)
        part.light = []
        for i in range(len(planes)):
            use = bare & (which == i)
            part.light.append((int(use.sum()), np.median(light[use], 0) if use.any() else np.zeros(3)))


def pairs(buildings):
    """Two slopes of one roof that differ in their light only, for `photos.sunshine`."""
    for b in buildings:
        for part in b.parts:
            if part.kind == "gable" and min(part.light[0][0], part.light[1][0]) >= 12:
                (_, one), (_, two) = part.light[:2]
                if math.hypot(*part.planes[0][1:]) > photos.SLOPING:
                    yield photos.normal_of(part.planes[0]), one.sum(), photos.normal_of(part.planes[1]), two.sum()


def finish(building, sun):
    """Decides what it is and what it is made of."""
    info = building.info
    level = all(math.hypot(*p[1:]) < 0.05 for part in building.parts for p in part.planes)
    steep = max(math.hypot(*p[1:]) for part in building.parts for p in part.planes)
    total, colour = 0, np.zeros(3)
    for part in building.parts:
        part.gains = [photos.evened(sun, photos.normal_of(p)) for p in part.planes]
        seen = sum(n for n, _ in part.light)
        part.colour = sum(n * g * c for (n, c), g in zip(part.light, part.gains)) / seen if seen else None
        if seen:
            total, colour = total + seen, colour + part.colour * seen
    colour = colour / total if total else np.array([0.30, 0.22, 0.17])
    for part in building.parts:
        part.colour = colour if part.colour is None else part.colour
    red = float((colour[0] - colour[2]) / max(colour.sum(), 1e-3))

    kind = KINDS.get(info.get("nature"), HOUSE)
    if kind == HOUSE and info.get("usage_1") in ("Agricole", "Industriel"):
        kind = HALL
    light = info.get("construction_legere") or info.get("usage_1") == "Annexe"
    if kind == HOUSE and building.area < (2 * SMALL if light else SMALL) and building.height < HIGHEST_SHED:
        kind = SHED
    walls, cover = register(info.get("materiaux_des_murs")), register(info.get("materiaux_de_la_toiture"))
    if cover not in (TILES, SLATE, SHEET) or level:
        if level:
            cover = SHEET if kind in (HALL, SHED) and cover != GRAVEL else GRAVEL
        elif kind in (HALL, SHED):
            cover = TILES if red > REDDISH else SHEET
        else:
            cover = SLATE if building.slate and red < GREYISH and steep > 0.6 else TILES
    if kind == HOUSE and building.area > LARGE and cover == SHEET and info.get("usage_1") != "Résidentiel":
        kind = HALL
    building.kind, building.walls, building.cover, building.red = kind, walls, cover, red


# How much redder than blue the light of a roof is, as a part of all of it. Of the roofs of tiles in the register around
# LFNL, half are above 0.087 and 95% above 0.047.
REDDISH, GREYISH = 0.075, 0.04


def pack(building, part, ground, tile, corner, colour):
    """The record that scenery.rs reads. `corner` is that of its tile, `ground` the height of the ground."""
    middle = part.points.mean(0)
    planes, gains = part.planes[:MOST_PLANES], part.gains[:MOST_PLANES]
    level = ground(*middle)
    whole = lambda v, most: int(min(max(round(v), -most - 1), most))
    record = struct.pack("<7B", len(part.points), len(planes), building.kind, building.walls, building.cover,
                         min(building.info.get("nombre_d_etages") or 0, 255), building.look)
    record += colour + struct.pack("<2b", *(whole(v * tile * 10, 127) for v in building.offset))
    for (height, east, south), gain in zip(planes, gains):
        at = height + east * middle[0] + south * middle[1] - level
        record += struct.pack("<3hB", whole(at * 100, 32767), whole(east * tile * 16, 32767),
                              whole(south * tile * 16, 32767), whole(gain * 64, 255))
    sides = bytearray((len(part.points) + 3) // 4)
    for i, side in enumerate(part.sides):
        sides[i // 4] |= side << i % 4 * 2
    places = (part.points - corner) / tile * 8192
    return record + bytes(sides) + np.round(places).clip(-32768, 32767).astype("<i2").tobytes()
