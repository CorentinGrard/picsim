#!/usr/bin/env python3
"""Prepare what IGN data lacks, from OpenStreetMap: windsocks, runways, masts and towers, small power lines.

    landmarks.py download areas/lfnl.json          fetch it into data/raw/osm (one request)
    landmarks.py build    areas/lfnl.json          write landmarks.csv next to the tiles of terrain.py

OpenStreetMap is under the Open Database Licence: whoever shares landmarks.csv must credit its contributors and
keep it under that licence. That is why it stays in a file of its own. The format is described in README.md.
"""
import argparse, json, math, re, sys, time, urllib.parse, urllib.request
from pathlib import Path

from scenery import TOPO_ZOOM, corner, topo_tiles
from terrain import ROOT, describe, read_area, source, write_atomic

SERVER = "https://overpass-api.de/api/interpreter"
CREDITS = "Windsocks, runways, masts and small power lines: © OpenStreetMap contributors, Open Database Licence 1.0."
WANTED = """[out:json][timeout:120][bbox:{box}];
(
  nwr[aeroway~"^(windsock|runway|airstrip|aerodrome)$"];
  nwr[man_made~"^(mast|water_tower|chimney|windmill|communications_tower)$"];
  nwr[man_made=tower]["tower:type"=communication];
  nwr[power=generator]["generator:source"=wind];
  way[power=minor_line];
);
out tags geom;"""
# Heights in metres where nobody gave one. Estimated.
USUAL = {"mast": 15, "water_tower": 25, "chimney": 30, "windmill": 9, "turbine": 90}
HARD = ("asphalt", "paved", "concrete")
# "Aérodrome de Tornac" is Tornac, "Flugplatz Raron" is Raron, and "Judea Airstrip" is Judea.
KIND_OF_FIELD = re.compile(
    r"^(Aérodrome|Aéroport|Altiport|Base ULM|Piste ULM|(Segel)?Flug(platz|hafen|feld|gelände)|Landestelle|Aviosuperficie"
    r"|Aeroporto|Aerodromo|Campo di volo) (de la |de l'|des |de |du |di |del |della )?"
    r"|(( &| Lodge| Farm| Flying| Gliding| Glider| Club)* (Air(port|field|strip)|Aerodrome|Gliderport|Landing (Site|Strip|Ground)))$", re.I)
SHORTEST_RUNWAY = 150.0     # metres; shorter ones are for models


def raw_path(area):
    return ROOT / "data" / "raw" / "osm" / f"{area['name']}.json"


def download(area):
    tiles = topo_tiles(area)
    north, west = corner(min(x for x, _ in tiles), min(y for _, y in tiles), TOPO_ZOOM)
    south, east = corner(max(x for x, _ in tiles) + 1, max(y for _, y in tiles) + 1, TOPO_ZOOM)
    query = WANTED.format(box=f"{south:.4f},{west:.4f},{north:.4f},{east:.4f}")
    # The server refuses requests that don't say what they come from.
    request = urllib.request.Request(SERVER, urllib.parse.urlencode({"data": query}).encode(),
                                     {"User-Agent": "terrain-preparation/1.0"})
    for attempt in range(5):
        try:
            with urllib.request.urlopen(request, timeout=180) as r:
                found = r.read()
            print(len(json.loads(found)["elements"]), "things found")
            break
        except (OSError, ValueError) as e:
            error = e
            time.sleep(10 * 2 ** attempt)
    else:
        sys.exit(f"OpenStreetMap did not answer: {error!r}")
    write_atomic(raw_path(area), found)


def outline(e):
    """Its points, as latitudes and longitudes."""
    if "lat" in e:
        return [(e["lat"], e["lon"])]
    if "geometry" in e:
        return [(p["lat"], p["lon"]) for p in e["geometry"] if p]
    b = e["bounds"]
    return [((b["minlat"] + b["maxlat"]) / 2, (b["minlon"] + b["maxlon"]) / 2)]


def middle(points):
    closed = points[:-1] if len(points) > 2 and points[0] == points[-1] else points
    return sum(p[0] for p in closed) / len(closed), sum(p[1] for p in closed) / len(closed)


def metres(a, b):
    """From a to b: towards the north and the east."""
    return (b[0] - a[0]) * 111_200, (b[1] - a[1]) * 111_200 * math.cos(math.radians(a[0]))


def number(text, other):
    try:
        return float(text.split()[0].replace(",", ".").rstrip("m"))
    except (AttributeError, IndexError, ValueError):
        return other


def runway_name(tags, place, fields):
    near = min(fields, key=lambda f: math.hypot(*metres(place, f[1])), default=None)
    ref = tags.get("ref", "").replace("-", "/")
    name = near[0] if near and math.hypot(*metres(place, near[1])) < 2500 else "Airstrip"
    return f"{name} {ref}".strip().replace(",", " ")


def joined(things):
    """The tags and the outline of each thing. Runways drawn in parts, with the same number and a shared end, are one."""
    out = []
    for e in things:
        tags, points = e.get("tags", {}), outline(e)
        if tags.get("aeroway") == "runway" and "ref" in tags and points[0] != points[-1]:
            for other in out:
                before = other[1]
                ends = {before[0], before[-1]}
                if other[0].get("aeroway") == "runway" and other[0].get("ref") == tags["ref"] and len(ends) == 2 and len(ends & {points[0], points[-1]}) == 1:
                    before = before if before[-1] in (points[0], points[-1]) else before[::-1]
                    other[1] = before + (points if points[0] == before[-1] else points[::-1])[1:]
                    break
            else:
                out.append([tags, points])
        else:
            out.append([tags, points])
    return out


def build(area):
    things = json.loads(raw_path(area).read_text())["elements"]
    lines, counts = [], {}

    def add(kind, *values):
        lines.append(",".join([kind, *(f"{v:.7f}".rstrip("0").rstrip(".") if isinstance(v, float) else str(v) for v in values)]))
        counts[kind] = counts.get(kind, 0) + 1

    fields = [(KIND_OF_FIELD.sub("", e["tags"].get("name", "")) or e["tags"].get("icao", ""), middle(outline(e)))
              for e in things if e.get("tags", {}).get("aeroway") in ("aerodrome", "airstrip")]
    fields = [f for f in fields if f[0]]
    # Those of the area's own description are better known: they are written first, by hand.
    known = [r["ends"] for r in area.get("runways", [])]
    for tags, points in joined(things):
        aeroway, made = tags.get("aeroway"), tags.get("man_made")
        if aeroway == "windsock":
            add("windsock", *middle(points))
        elif aeroway == "runway":
            if tags.get("area") == "yes" or tags.get("disused") == "yes" or "runway" in tags or points[0] == points[-1]:
                continue
            ends = (points[0], points[-1])
            along = metres(*ends)
            length = math.hypot(*along)
            if length < SHORTEST_RUNWAY:
                continue
            place = middle(list(ends))
            # The same strip drawn twice, or already known.
            same = False
            for other in known:
                direction = metres(*other)
                turned = abs(along[0] * direction[1] - along[1] * direction[0]) / length / math.hypot(*direction)
                same |= math.hypot(*metres(place, middle(other))) < 60 and turned < 0.1
            if same:
                continue
            known.append(ends)
            hard = tags["surface"] in HARD if "surface" in tags else bool(source()) and source().is_paved(*place)
            width = number(tags.get("width"), 12.0 if hard else 20.0)
            add("runway", runway_name(tags, place, fields), "asphalt" if hard else "grass", width, *ends[0], *ends[1])
        elif tags.get("power") == "minor_line":
            add("line", *(v for p in points for v in p))
        elif made or tags.get("power") == "generator":
            kind = {"tower": "mast", "communications_tower": "mast", None: "turbine"}.get(made, made)
            if tags.get("tower:type") == "lighting":
                continue
            add(kind, min(number(tags.get("height"), USUAL[kind]), 400.0), *middle(points))
    head = f"# {CREDITS}\n# See openstreetmap.org/copyright. This file is under the same licence.\n"
    write_atomic(ROOT / "data" / "terrain" / area["name"] / "landmarks.csv", (head + "\n".join(lines) + "\n").encode())
    describe(area, landmark_credits=CREDITS)
    print(", ".join(f"{n} {k}" for k, n in counts.items()))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["download", "build"])
    parser.add_argument("area", type=Path)
    args = parser.parse_args()
    area = read_area(args.area)
    download(area) if args.command == "download" else build(area)


if __name__ == "__main__":
    main()
