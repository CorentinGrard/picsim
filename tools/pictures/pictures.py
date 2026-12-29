#!/usr/bin/env python3
"""Draw the icon of the game and the picture it shows while it starts: game/icon.png and game/start.png.

    pictures.py             draw both again
    pictures.py skyline     work out the skyline again from the terrain first, skyline.json

The mountains are the real ones: Pic Saint-Loup and the cliff of Hortus from the east, from the relief of the game (IGN).
They are drawn steeper than they are. The glider is the Twin III of the game. This needs `godot`, a screen, NumPy and
Pillow.
"""
import json, subprocess, sys, tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
GAME = HERE.parent.parent / "game"
# Pictures are drawn so many times larger, then made smaller, so that edges are smooth.
OVER = 2
# Colours from the top, 0, to the horizon, 1. Those of each line of hills, the nearest first: at its crest, and so many
# pixels below, where the mist lies.
SKY = [(0, "174a75"), (0.30, "2f78ab"), (0.62, "7db4d6"), (0.86, "cfe3e6"), (1, "f7e7c6")]
HILLS = [("1c4450", "2a5c68", 260), ("255a6c", "86b1bd", 430), ("6494a8", "b3ccd2", 110), ("8fb4c6", "c9d8d9", 70), ("b9cfd6", "e3e4da", 40)]
# Stronger ones, to be seen at 16 pixels.
ICON_SKY = [(0, "14538c"), (0.45, "2f86c0"), (0.82, "9acce4"), (1, "fbe9c0")]
ICON_HILLS = [("123542", "0e2730", 200), ("174352", "1f5768", 420), ("5c93ab", "a9cbd3", 160), ("8db7ca", "cfdedd", 90), ("b9d2da", "e9e6d6", 50)]


def godot(script, *options):
    subprocess.run(["godot", "--path", GAME, *(["--headless"] if script == "skyline.gd" else []), "-s", HERE / script, "--", *options], check=True)


def colour(text):
    return np.array([int(text[i : i + 2], 16) for i in (0, 2, 4)], float)


def landscape(size, horizon, scale, steeper, middle, sky, hills):
    """The skyline with the sky above. `scale`: pixels for each degree. `middle`: which degree is in the middle, 0 for that
    of the skyline."""
    known = json.loads((HERE / "skyline.json").read_text())
    width, height = (n * OVER for n in size)
    down = (np.arange(height) + 0.5) / OVER
    stops = [s[0] for s in sky]
    rows = np.stack([np.interp(down / horizon, stops, [colour(s[1])[c] for s in sky]) for c in range(3)], -1)
    picture = np.repeat(rows[:, None, :], width, 1)
    across = ((np.arange(width) + 0.5) / OVER - size[0] / 2) / scale + middle + known["wide"] / 2
    for line, (crest, mist, depth) in reversed(list(zip(known["lines"], hills))):
        edge = horizon - np.interp(across, np.linspace(0, known["wide"], len(line)), line) * scale * steeper
        # Mist lies in the valleys: colours depend on the height, not on how far below the crest.
        part = np.clip((down - edge.min()) / depth, 0, 1)[:, None]
        part = part * part * (3 - 2 * part)
        ground = colour(crest) * (1 - part) + colour(mist) * part
        picture = np.where((down[:, None] >= edge[None, :])[..., None], ground[:, None, :], picture)
    return Image.fromarray(picture.astype("uint8")).resize(size, Image.LANCZOS)


def cut(path, longest):
    glider = Image.open(path)
    glider = glider.crop(glider.getbbox())
    part = longest / max(glider.size)
    return glider.resize((round(glider.width * part), round(glider.height * part)), Image.LANCZOS)


def start(folder):
    """The game fills the window with it, whatever its shape: what matters stays within the middle, 1920 × 720 pixels.
    game/start_screen.gd knows where the name stands."""
    picture = landscape((2560, 1440), 950, 72, 1.65, 1.2, SKY, HILLS)
    glider = cut(folder / "start.png", 860)
    picture.paste(glider, (1350, 372), glider)
    letters = ImageFont.truetype(GAME / "fonts/BarlowSemiCondensed-SemiBold.ttf", 250)
    ImageDraw.Draw(picture).text((400, 356), "PicSim", font=letters, fill="white")
    picture.save(GAME / "start.png", optimize=True)


def icon(folder):
    side = 1024
    picture = landscape((side, side), 880, 74, 2.0, -5.6, ICON_SKY, ICON_HILLS)
    glider = cut(folder / "icon.png", 900)
    picture.paste(glider, ((side - glider.width) // 2, 40), glider)
    corners = Image.new("L", (side * OVER, side * OVER), 0)
    ImageDraw.Draw(corners).rounded_rectangle((0, 0, side * OVER - 1, side * OVER - 1), radius=220 * OVER, fill=255)
    picture.putalpha(corners.resize((side, side), Image.LANCZOS))
    picture.resize((512, 512), Image.LANCZOS).save(GAME / "icon.png", optimize=True)


if __name__ == "__main__":
    if "skyline" in sys.argv[1:]:
        godot("skyline.gd", HERE / "skyline.json")
    with tempfile.TemporaryDirectory() as folder:
        godot("glider.gd", folder)
        start(Path(folder))
        icon(Path(folder))
    for name in ["icon.png", "start.png"]:
        print(GAME / name, f"{(GAME / name).stat().st_size // 1024} KiB")
