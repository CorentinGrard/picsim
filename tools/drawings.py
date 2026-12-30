#!/usr/bin/env python3
"""Fetches the drawings and photographs that the check sheets of the gliders are laid over.

They come from `crates/soaring-core/data/drawings.csv` and go to `data/drawings`, which git leaves out: most of them may
be looked at, but not passed on. Then run `cargo run --release -p soaring-core --example sheets`.

Pages of papers need `pdftoppm`, from Poppler."""

import csv
import shutil
import subprocess
import sys
import time
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIST = ROOT / "crates/soaring-core/data/drawings.csv"
HERE = ROOT / "data/drawings"


def fetch(link, file):
    """Some sites refuse whoever asks too quickly: wait, then ask again."""
    ask = urllib.request.Request(link, headers={"User-Agent": "glider-drawings/1.0"})
    for wait in (5, 20, 0):
        try:
            with urllib.request.urlopen(ask, timeout=60) as answer:
                file.write_bytes(answer.read())
            print(file.name)
            time.sleep(1)
            return
        except OSError as problem:
            print(f"{file.name}: {problem}", file=sys.stderr)
            time.sleep(wait)


def draw(paper, page, width, file):
    size = ["-scale-to-x", width, "-scale-to-y", "-1"]
    part = ["-f", page, "-l", page, "-singlefile", "-gray", "-png"]
    subprocess.run(["pdftoppm", *part, *size, paper, file.with_suffix("")], check=True)


def main():
    HERE.mkdir(parents=True, exist_ok=True)
    with LIST.open(encoding="utf-8", newline="") as text:
        pictures = [row for row in csv.reader(text) if row and row[0] == "picture"]
    wanted, pages = {}, []
    for _, name, link, page, width, *_ in pictures:
        paper = page != "0"
        file = HERE / (name + (".png" if paper else Path(link).suffix))
        if file.exists():
            continue
        source = HERE / f"{name.split('-')[0]}.pdf" if paper else file
        if paper:
            pages.append((source, page, width, file))
        if not source.exists():
            wanted[link] = source
    if pages and not shutil.which("pdftoppm"):
        sys.exit("Pages of papers need pdftoppm, from Poppler (package poppler-utils).")
    # Several sites at once, but one thing at a time from each.
    sites = {}
    for link, file in wanted.items():
        sites.setdefault(urllib.parse.urlsplit(link).netloc, []).append((link, file))
    with ThreadPoolExecutor(4) as workers:
        list(workers.map(lambda site: [fetch(*one) for one in site], sites.values()))
        list(workers.map(lambda one: one[0].exists() and draw(*one), pages))
    there = sum(any(HERE.glob(f"{row[1]}.[pj][pn]g")) for row in pictures)
    print(f"{there} of {len(pictures)} pictures are in {HERE}")
    return there < len(pictures)


if __name__ == "__main__":
    sys.exit(main())
