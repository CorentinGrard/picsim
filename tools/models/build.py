#!/usr/bin/env python3
"""Builds the detailed models of gliders in `game/models`: tools/models/build.py twin3

A model takes its hull from the data that the simulation flies, so both stay the same. This needs `godot` and Blender 5,
which nobody needs to play or to build the game. With --draft, the light is worked out faster and less finely.
"""
import pathlib
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]


def build(name, options):
    with tempfile.TemporaryDirectory() as folder:
        hull = pathlib.Path(folder) / "hull.json"
        # It ends by itself even when a script of the game has a fault, which would otherwise keep it open for ever.
        subprocess.run(["godot", "--headless", "--path", ROOT / "game", "--quit-after", "20", "-s", ROOT / "tools/models/hull.gd", "--", name, hull],
                       check=True, stdout=subprocess.DEVNULL, timeout=60)
        if not hull.exists():
            sys.exit("The game could not tell the hull: see above. After adding a class, open the game once in the editor, or run it with --import.")
        (ROOT / "game/models").mkdir(exist_ok=True)
        subprocess.run(["blender", "--background", "--factory-startup", "--python-exit-code", "1",
                        "--python", ROOT / f"tools/models/{name}.py", "--", hull, ROOT / f"game/models/{name}.glb", *options], check=True)


if __name__ == "__main__":
    names = [word for word in sys.argv[1:] if not word.startswith("--")]
    if not names:
        sys.exit(__doc__)
    for name in names:
        build(name, [word for word in sys.argv[1:] if word.startswith("--")])
