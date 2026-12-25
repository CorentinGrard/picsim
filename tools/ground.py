#!/usr/bin/env python3
"""Make the pictures of the ground close up, from photographs that ambientCG.com gives to the public domain (CC0 1.0).

    ground.py       fetch what is missing into data/raw/ground, and write game/ground

The aerial images say what colour the ground is, and stay in charge. These pictures only add what is too small for
them. So each is written as how much brighter or darker than usual it is, 0.5 being as usual, without the large
stains that would show how it repeats. Both files hold the kinds one below the other, in the order of `KINDS`, which
is that of `ground.gdshader`.
"""
import io, sys, urllib.request, zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
RAW = ROOT / "data/raw/ground"
OUT = ROOT / "game/ground"
KINDS = {"grass": "Grass004", "dry grass": "Ground013", "soil": "Ground103", "stones": "Ground014",
         "dead leaves": "Ground023", "asphalt": "Asphalt033"}
SIZE, SLOPES = 1024, 512    # pixels a side: colours, then slopes and heights
STAIN = 1 / 7               # of the picture: anything larger is a stain
HUE = 0.6                   # of the differences in colour, not in brightness, that is kept


def fetch(name):
    path = RAW / f"{name}.zip"
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        ask = urllib.request.Request(f"https://ambientcg.com/get?file={name}_1K-JPG.zip", headers={"User-Agent": "Mozilla/5.0"})
        with urllib.request.urlopen(ask, timeout=90) as r:
            path.write_bytes(r.read())
    return zipfile.ZipFile(path)


def picture(files, name, what, size):
    image = Image.open(io.BytesIO(files.read(f"{name}_1K-JPG_{what}.jpg")))
    # Heights have 16 bits in some.
    if image.mode.startswith("I"):
        image = Image.fromarray((np.asarray(image) / 257).astype("u1"))
    image = image.convert("L" if what == "Displacement" else "RGB").resize((size, size), Image.Resampling.LANCZOS)
    return np.asarray(image, "f8") / 255


def stains(p):
    """The picture blurred. It goes round, and so does the blur."""
    far = np.hypot(*np.meshgrid(np.fft.fftfreq(p.shape[0]), np.fft.fftfreq(p.shape[1])))
    keep = np.exp(-2 * (np.pi * far * STAIN / 2 * p.shape[0]) ** 2)[..., None]
    return np.fft.ifft2(np.fft.fft2(p, axes=(0, 1)) * keep, axes=(0, 1)).real


def make(name):
    with fetch(name) as files:
        colour = picture(files, name, "Color", SIZE)
        usual = stains(colour)
        # Compared with the brightness: compared with the little blue there is in grass, any blue would be a lot.
        colour = 1 + (colour - usual) / np.maximum(usual.mean(2, keepdims=True), 0.02)
        grey = colour.mean(2, keepdims=True)
        colour = grey + (colour - grey) * HUE
        colour /= colour.mean((0, 1))
        slopes = picture(files, name, "NormalGL", SLOPES)
        slopes[..., :2] += 0.5 - slopes[..., :2].mean((0, 1))
        height = picture(files, name, "Displacement", SLOPES)
        low, high = np.percentile(height, [1, 99])
        slopes[..., 2] = (height - low) / max(high - low, 1e-3)
    return [(np.clip(p, 0, 1) * 255).round().astype("u1") for p in (colour / 2, slopes)]


def main():
    with ThreadPoolExecutor() as pool:
        made = list(pool.map(make, KINDS.values()))
    OUT.mkdir(exist_ok=True)
    for i, (file, quality) in enumerate([("colours.jpg", 82), ("slopes.jpg", 88)]):
        Image.fromarray(np.concatenate([m[i] for m in made])).save(OUT / file, quality=quality, subsampling=0 if i else 2)
        print(OUT / file, (OUT / file).stat().st_size // 1000, "kB")


if __name__ == "__main__":
    sys.exit(main())
