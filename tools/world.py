#!/usr/bin/env python3
"""Make the map of the world behind the squares that players choose from: land, lakes, coasts and borders.

    world.py            write game/world/world.bin

From Natural Earth at 1:50 million (https://www.naturalearthdata.com), in the public domain, less than 1 MB. Needs GDAL for
Python. The file is packed with gzip. It starts with SSW1, and then has six lists, each after its length: points of the land,
the triangles between them, the same for lakes, then lines along coasts and along borders, two points for each. Points are on
Mercator's square map of the whole earth, from 0 to 1 eastwards and southwards.
"""
import array, gzip, math, struct, urllib.request
from pathlib import Path

from osgeo import ogr

ROOT = Path(__file__).resolve().parent.parent
RAW = ROOT / "data/raw/world"
OUT = ROOT / "game/world/world.bin"
SOURCE = "https://naciscdn.org/naturalearth/50m/"
FILES = {"land": "physical/ne_50m_land.zip", "lakes": "physical/ne_50m_lakes.zip", "borders": "cultural/ne_50m_admin_0_boundary_lines_land.zip"}
HIGHEST = 85.0      # degrees: the map ends there
MOST = 120          # points of a polygon before it is cut into quarters. The work grows with their square and more
SMALLEST = 1.5e-5   # parts of the whole map: islands and lakes narrower than this, 0.6 km, are left out

ogr.UseExceptions()


def shapes(name):
    """The polygons or lines of a file, on the square map."""
    path = RAW / Path(FILES[name]).name
    if not path.exists():
        RAW.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(SOURCE + FILES[name], timeout=300) as answer:
            path.write_bytes(answer.read())
    data = ogr.Open(f"/vsizip/{path}")
    out = []

    def add(shape):
        if shape.GetGeometryName() == "LINESTRING":
            out.append([flat(*point[:2]) for point in shape.GetPoints()])
        elif shape.GetGeometryName() == "POLYGON":
            out.append([[flat(*point[:2]) for point in shape.GetGeometryRef(i).GetPoints()] for i in range(shape.GetGeometryCount())])
        else:
            for i in range(shape.GetGeometryCount()):
                add(shape.GetGeometryRef(i))
    for feature in data.GetLayer(0):
        add(feature.GetGeometryRef())
    return out


def flat(longitude, latitude):
    latitude = max(-HIGHEST, min(HIGHEST, latitude))
    return (longitude + 180) / 360, 0.5 - math.asinh(math.tan(math.radians(latitude))) / (2 * math.pi)


def polygon(ring):
    line = ogr.Geometry(ogr.wkbLinearRing)
    for x, y in ring:
        line.AddPoint_2D(x, y)
    line.CloseRings()
    made = ogr.Geometry(ogr.wkbPolygon)
    made.AddGeometry(line)
    return made if made.IsValid() else made.MakeValid()


def pieces(shape):
    """A shape cut into pieces of few points. Holes are left to lie under what is drawn over them."""
    if shape.GetGeometryName() != "POLYGON":
        for i in range(shape.GetGeometryCount()):
            if shape.GetGeometryRef(i).GetDimension() == 2:
                yield from pieces(shape.GetGeometryRef(i))
        return
    ring = shape.GetGeometryRef(0)
    if ring is None or ring.GetPointCount() < 4:
        return
    if ring.GetPointCount() <= MOST:
        yield [point[:2] for point in ring.GetPoints()[:-1]]
        return
    west, east, north, south = shape.GetEnvelope()
    middle = (west + east) / 2, (north + south) / 2
    for x0, x1 in ((west, middle[0]), (middle[0], east)):
        for y0, y1 in ((north, middle[1]), (middle[1], south)):
            yield from pieces(shape.Intersection(polygon([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])))


def triangles(ring):
    """Cuts one corner after the other off a polygon without holes."""
    turn = lambda a, b, c: (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    left = list(range(len(ring)))
    if sum(ring[i][0] * ring[i - len(ring) + 1][1] - ring[i - len(ring) + 1][0] * ring[i][1] for i in left) < 0:
        left.reverse()
    out = []
    while len(left) > 3:
        for k in range(len(left)):
            i, j, l = left[k - 1], left[k], left[(k + 1) % len(left)]
            a, b, c = ring[i], ring[j], ring[l]
            if turn(a, b, c) <= 0:
                continue
            within = lambda p: p not in (a, b, c) and turn(a, b, p) >= 0 and turn(b, c, p) >= 0 and turn(c, a, p) >= 0
            if not any(within(ring[m]) for m in left if m not in (i, j, l)):
                out += [i, j, l]
                del left[k]
                break
        else:
            # Only corners without a width are left.
            return out
    return out + left


def filled(polygons):
    points, corners, area = [], [], 0.0
    for shape in polygons:
        for ring in pieces(shape):
            first = len(points)
            made = triangles(ring)
            corners += [first + i for i in made]
            points += ring
            for i in range(0, len(made), 3):
                a, b, c = (ring[m] for m in made[i:i + 3])
                area += abs((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2
    wanted = sum(shape.GetArea() for shape in polygons)
    print(f"{len(points)} points, {len(corners) // 3} triangles, {area / wanted:.5f} of the area")
    assert abs(area / wanted - 1) < 0.002
    return points, corners


def lines(rings):
    """Pairs of points, without what only runs along the edge of the map."""
    top = flat(0, HIGHEST)[1]
    edge = lambda p, q: p[0] == q[0] and p[0] in (0, 1) or p[1] == q[1] and p[1] in (top, 1 - top)
    return [point for ring in rings for p, q in zip(ring, ring[1:]) if not edge(p, q) for point in (p, q)]


def main():
    wide = lambda ring: max(max(p[a] for p in ring) - min(p[a] for p in ring) for a in (0, 1)) > SMALLEST
    land = [[ring for ring in shape if wide(ring)] for shape in shapes("land") if wide(shape[0])]
    lakes = [shape[0] for shape in shapes("lakes") if wide(shape[0])] + [ring for shape in land for ring in shape[1:]]
    ground = filled([polygon(shape[0]) for shape in land])
    water = filled([polygon(ring) for ring in lakes])
    coasts = lines([ring for shape in land for ring in shape] + lakes)
    borders = lines(shapes("borders"))
    out = b"SSW1"
    for points, corners in (ground, water):
        out += struct.pack("<I", len(points)) + array.array("f", [v for point in points for v in point]).tobytes()
        out += struct.pack("<I", len(corners)) + array.array("i", corners).tobytes()
    for points in (coasts, borders):
        out += struct.pack("<I", len(points)) + array.array("f", [v for point in points for v in point]).tobytes()
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(gzip.compress(out, 9, mtime=0))
    print(OUT, f"{OUT.stat().st_size / 1e3:.0f} kB, {len(coasts) // 2} pieces of coast, {len(borders) // 2} of borders")


if __name__ == "__main__":
    main()
