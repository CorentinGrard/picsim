#!/usr/bin/env python3
"""List the squares that players can download, for the map in the game where they choose them.

    catalogue.py build            write data/terrain/catalogue, from the squares of all countries in lands.json
    catalogue.py serve            the same, and serve the squares on this computer only, to try downloads
    catalogue.py serve --slow 5   at so many megabytes each second

Pack the squares with `pack.py` first. The catalogue says where each square is, so that its host can change without a new
version of the game. What comes from OpenStreetMap is in a file of its own, `airfields.csv`, because of its licence.
"""
import argparse, base64, functools, http.server, json, math, re, sys, time, zlib
from pathlib import Path

import numpy as np

import pack
import terrain as t

LANDS = Path(__file__).with_name("lands.json")
OUT = t.ROOT / "data" / "terrain" / "catalogue"
POINTS = 64         # heights along each side of a square, as in game/catalogue.gd
LARGEST = 2 ** 31   # bytes that GitHub takes for one file
SAME = 5000         # metres: runways of the same name that are closer than this belong to one airfield
NOTE = "# Airfields: \u00a9 OpenStreetMap contributors, Open Database Licence 1.0, https://www.openstreetmap.org/copyright"
NAME = re.compile(r"^(?:([A-Z]{4}) )?(.*?)\s*(\d\d[A-Z]?/\d\d[A-Z]?|\d\d[LRC])?$")    # as in game/plan.gd


def forms(folder):
    """What `about.json` says of each form of each square in a folder: {name: {"whole" or "far": what it says}}."""
    found = {}
    for file in sorted(folder.glob("*.about.json")):
        name = file.name.removesuffix(".about.json")
        form = "far" if name.endswith(".far") else "whole"
        found.setdefault(name.removesuffix(".far"), {})[form] = json.loads(file.read_text(encoding="utf-8"))
    return found


def files(folder, name, form, about):
    """The files of one form of a square, each with its length and its SHA-256, `about.json` among them."""
    stem = folder / (name + (".far" if form == "far" else ""))
    for end, (size, _) in about["files"].items():
        path = Path(f"{stem}.{end}")
        assert path.stat().st_size == size, f"{path} is not what its square was made with"
        assert size < LARGEST, f"{path} is too large"
    text = Path(f"{stem}.about.json").read_bytes()
    return {"about.json": [len(text), pack.hashlib.sha256(text).hexdigest()], **about["files"]}


def heights(folder, name):
    """A coarse relief of a square: whole metres, rows from the north-west, two bytes each, and packed."""
    path = folder / f"{name}.far.relief.pmtiles"
    tiles, _ = pack.read_pack(path if path.exists() else folder / f"{name}.relief.pmtiles")
    fine = pack.unpack_relief(tiles[pack.number(*map(int, name.split("-")))])
    each = (len(fine) - 1) // POINTS
    blocks = fine[:-1, :-1].reshape(POINTS, each, POINTS, each).mean((1, 3))
    # Steps of 5 m look the same and take half the room. Land never becomes sea.
    steps = np.where(blocks < 0.6, 0, np.maximum(np.round(blocks / 5) * 5, 5))
    return base64.b64encode(zlib.compress(steps.astype("<i2").tobytes(), 9)).decode()


def apart(a, b):
    """Metres between two places."""
    east = math.radians(b[1] - a[1]) * math.cos(math.radians(a[0]))
    return 6371e3 * math.hypot(east, math.radians(b[0] - a[0]))


def runways_of(folder, name, about):
    """The runways of a square, those that somebody measured apart from those in OpenStreetMap: [name, one end, the other]."""
    measured = [(f"{field['title']} {r['name']}", *r["ends"]) for field in about.get("airfields", []) for r in field["runways"]]
    marks, others = folder / f"{name}.landmarks.csv", []
    for line in marks.read_text(encoding="utf-8").splitlines() if marks.exists() else []:
        words = line.split(",")
        if words[0] == "runway":
            ends = [float(w) for w in words[4:8]]
            others.append((words[1], ends[:2], ends[2:]))
    return measured, others


def airfields(measured, others):
    """The airfields of these runways: [title, where flights start or else the longest runway, the length of that]."""
    found, runways, measured = [], measured + others, len(measured)
    for i, (title, a, b) in enumerate(runways):
        code, called, _ = NAME.match(title).groups()
        called = called or title
        middle, length = [(a[i] + b[i]) / 2 for i in (0, 1)], apart(a, b)
        same = next((f for f in found if f["called"] == called and apart(f["at"], middle) < SAME), None)
        if same is None:
            found.append({"called": called, "title": f"{code} {called}" if code else called, "at": middle, "length": length, "stays": i < measured})
        elif length > same["length"]:
            same.update(at=same["at"] if same["stays"] else middle, length=length)
    return [(f["title"], f["at"], f["length"]) for f in found]


def make(address=None):
    """The catalogue, and the lines about airfields. With an `address`, all squares are there."""
    lands = json.loads(LANDS.read_text(encoding="utf-8"))
    out = {"form": 1, "made": time.strftime("%Y-%m-%d"), "newer": lands["newer"] if address is None else address + "catalogue.json", "countries": []}
    lines = [NOTE, "# name, latitude, longitude, length of the longest runway in metres"]
    for land in lands["countries"]:
        squares, measured, others, chart = {}, [], [], []
        for folder in (t.ROOT / "data" / "terrain" / name for name in land["folders"]):
            for name, known in forms(folder).items():
                square = squares.setdefault(name, {})
                for form, about in known.items():
                    square[form] = files(folder, name, form, about)
                square["heights"] = heights(folder, name)
                for about in known.values():
                    chart += [about["chart"]] if about.get("chart") and about["chart"] not in chart else []
                if "whole" in known:
                    there = runways_of(folder, name, known["whole"])
                    measured += there[0]
                    others += there[1]
        lines += [f"{title.replace(',', ' ')},{at[0]:.6f},{at[1]:.6f},{length:.0f}" for title, at, length in airfields(measured, others)]
        country = {"name": land["name"], "from": land.get("from", "") if address is None else address, "chart": " ".join(chart), "squares": squares}
        for more in ("parts", "finer"):
            if more in land:
                country[more] = land[more]
        out["countries"].append(country)
        whole = [square["whole"] for square in squares.values() if "whole" in square]
        print(f"{land['name']}: {len(whole)} squares, {sum(size for one in whole for size, _ in one.values()) / 1e6:.0f} MB, "
              f"and {sum('far' in square for square in squares.values())} seen from afar")
    return json.dumps(out, ensure_ascii=False, separators=(",", ":")), "\n".join(lines) + "\n"


def write(texts, out):
    out.mkdir(parents=True, exist_ok=True)
    for name, text in zip(("catalogue.json", "airfields.csv"), texts):
        t.write_atomic(out / name, text.encode())
        print(out / name, f"{len(text.encode()) / 1e3:.0f} kB")


class Handler(http.server.BaseHTTPRequestHandler):
    """Serves the files of some folders by their names, also from a byte on, as GitHub does."""
    protocol_version = "HTTP/1.1"

    def __init__(self, *args, folders, slow, **more):
        self.folders, self.slow = folders, slow
        super().__init__(*args, **more)

    def do_GET(self):
        name = self.path.rsplit("/", 1)[-1]
        path = next((folder / name for folder in self.folders if re.fullmatch(r"[\w.-]+", name) and (folder / name).is_file()), None)
        if path is None:
            self.send_error(404)
            return
        size = path.stat().st_size
        wanted = re.fullmatch(r"bytes=(\d+)-", self.headers.get("Range", ""))
        first = int(wanted[1]) if wanted else 0
        if first >= size and wanted:
            self.send_error(416)
            return
        self.send_response(206 if wanted else 200)
        self.send_header("Content-Length", str(size - first))
        if wanted:
            self.send_header("Content-Range", f"bytes {first}-{size - 1}/{size}")
        self.end_headers()
        with open(path, "rb") as file:
            file.seek(first)
            began, sent = time.monotonic(), 0
            while data := file.read(1 << 16):
                try:
                    self.wfile.write(data)
                except (BrokenPipeError, ConnectionResetError):
                    self.close_connection = True
                    return
                sent += len(data)
                if self.slow:
                    time.sleep(max(sent / self.slow / 1e6 - (time.monotonic() - began), 0))

    def log_message(self, form, *args):
        print(self.path, *args[1:2], flush=True)


def serve(port, slow):
    address = f"http://127.0.0.1:{port}/"
    # Not among the land of the game, which would take it for the newest catalogue.
    out = t.ROOT / "data" / "catalogue-here"
    write(make(address), out)
    lands = json.loads(LANDS.read_text(encoding="utf-8"))
    folders = [out] + [OUT.with_name(name) for land in lands["countries"] for name in land["folders"]]
    server = http.server.ThreadingHTTPServer(("127.0.0.1", port), functools.partial(Handler, folders=folders, slow=slow))
    empty = t.ROOT / "data" / "land-to-try"
    print(f"\nServing the squares at {address}. To start the game without any land, and to download some of it:\n"
          f"  godot --path game -- --terrain=\"{out}\" --land=\"{empty}\"\nCtrl+C ends it.", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["build", "serve"])
    parser.add_argument("--out", type=Path, default=OUT, help="folder for the two files")
    parser.add_argument("--port", type=int, default=8600)
    parser.add_argument("--slow", type=float, default=0.0, metavar="MB/S", help="send no faster than this")
    args = parser.parse_args()
    if args.command == "build":
        write(make(), args.out)
    else:
        serve(args.port, args.slow)


if __name__ == "__main__":
    sys.exit(main())
