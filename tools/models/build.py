#!/usr/bin/env python3
"""Builds the detailed models in `game/models`: tools/models/build.py twin3

A glider takes its hull from the data that the simulation flies, so both stay the same. The people in them need clothes and
skins of MakeHuman, unpacked into one folder, see the README: tools/models/build.py --assets=<folder> luc anne karim

This needs `godot` and Blender 5, which nobody needs to play or to build the game.
"""
import concurrent.futures
import pathlib
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
MODELS = ROOT / "game/models"
PEOPLE = ("luc", "anne", "karim")


def blender(script, *given, **more):
    subprocess.run(["blender", "--background", "--factory-startup", "--python-exit-code", "1", "--python", ROOT / "tools/models" / script, "--", *given],
                   check=True, **more)


def glider(name):
    with tempfile.TemporaryDirectory() as folder:
        hull = pathlib.Path(folder) / "hull.json"
        # It ends by itself even when a script of the game has a fault, which would otherwise keep it open for ever.
        subprocess.run(["godot", "--headless", "--path", ROOT / "game", "--quit-after", "20", "-s", ROOT / "tools/models/hull.gd", "--", name, hull],
                       check=True, stdout=subprocess.DEVNULL, timeout=60)
        if not hull.exists():
            sys.exit("The game could not tell the hull: see above. After adding a class, open the game once in the editor, or run it with --import.")
        blender(f"{name}.py", hull, MODELS / f"{name}.glb")


def person(name, assets):
    (MODELS / "people").mkdir(exist_ok=True)
    blender("people.py", name, assets, MODELS / f"people/{name}.glb")


if __name__ == "__main__":
    names = [a for a in sys.argv[1:] if not a.startswith("--")]
    assets = [pathlib.Path(a.partition("=")[2]).resolve() for a in sys.argv[1:] if a.startswith("--assets=")]
    people = [n for n in names if n in PEOPLE]
    if not names or people and not assets:
        sys.exit(__doc__)
    for name in names:
        if name not in people:
            glider(name)
    with concurrent.futures.ThreadPoolExecutor() as pool:
        list(pool.map(lambda name: person(name, assets[0]), people))
