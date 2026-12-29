#!/usr/bin/env python3
"""Make a folder that runs on a computer without Godot, Rust or Python.

    package.py windows          dist/picsim-windows, with the terrain
    package.py linux            the same for Linux
    package.py windows --zip    also in one file, easier to copy than its 58,000 files
    package.py terrain          the terrain alone, in files small enough to be published
    package.py test-windows     run the tests of the simulation as Windows programs

Needs `godot` 4.8 with its export templates. On Linux, building for Windows also needs podman or docker; the first
time, that takes several minutes and 7 GB of disk. On Fedora, the packages listed in tools/windows/Containerfile do
instead. On Windows, it needs Rust and only makes the Windows package.
"""
import json, math, os, shutil, struct, subprocess, sys, zipfile
from pathlib import Path

import version

ROOT = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-gnu"
CACHE = ROOT / "target/container"
# Compiling everything together takes three times as long, but the air is simulated 15% faster.
BUILD = ["cargo", "build", "--release", "--config", 'profile.release.lto="thin"', "--config", "profile.release.codegen-units=1"]
START = """PicSim

Start {program}. Everything it needs is in this folder; keep them together.
Settings and prepared air go to {settings}.
{more}Real stick, pedals and levers: menu, Controls.
With a television in front of a real cockpit: menu, Settings, View and headset.

Free software under the GNU General Public License, version 3 or later: see LICENSE.
Sources of the terrain and of other data: menu, Credits.
"""


def run(*command, **more):
    print("$", *[str(c) for c in command[:6]], "..." if len(command) > 6 else "", flush=True)
    subprocess.run([str(c) for c in command], check=True, cwd=ROOT, **more)


def in_container(*command):
    """Runs a command with Rust for Windows and Wine, on this project."""
    engine = shutil.which("podman") or shutil.which("docker") or sys.exit("This needs podman or docker.")
    image = "picsim-windows"
    run(engine, "build", "-q", "-t", image, ROOT / "tools/windows")
    for folder in ["cargo", "home"]:
        (CACHE / folder).mkdir(parents=True, exist_ok=True)
    user = ["--userns=keep-id"] if "podman" in engine else ["--user", f"{os.getuid()}:{os.getgid()}"]
    run(engine, "run", "--rm", "--init", *user, "--security-opt", "label=disable", "-v", f"{ROOT}:{ROOT}", "-w", ROOT,
        "-e", f"CARGO_HOME={CACHE}/cargo", "-e", f"HOME={CACHE}/home", "-e", "WINEDEBUG=-all", image, *command)


def builds_for_windows():
    """Whether this computer already has what the container brings. Only that of Fedora counts: with the MinGW of Ubuntu
    22.04 or 24.04, Windows programs refuse to load the library, "no access to memory location"."""
    fedora = Path("/etc/fedora-release").exists() and shutil.which("x86_64-w64-mingw32-gcc")
    return bool(fedora) and any(Path("/usr/lib/rustlib", TARGET, "lib").glob("libstd-*"))


def build(system):
    if system == "linux" or os.name == "nt":
        run(*BUILD)
    else:
        command = [*BUILD, "--target", TARGET]
        run(*command) if builds_for_windows() else in_container(*command)
        # Where soaring.gdextension looks for it.
        shutil.copy2(ROOT / f"target/{TARGET}/release/soaring_godot.dll", ROOT / "target/release/soaring_godot.dll")


def test_windows():
    # One part after the other: each already uses every core. Wine's own services would never end by themselves.
    in_container("sh", "-c", f"cargo test --release --target {TARGET} -p soaring-core --config "
                 f"'target.{TARGET}.runner=\"wine\"'; result=$?; wineserver -k; exit $result")


def package(system, zipped):
    build(system)
    folder = ROOT / f"dist/picsim-{system}"
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    program = "picsim.exe" if system == "windows" else "picsim"
    run("godot", "--headless", "--path", "game", "--export-release", system.capitalize(), folder / program)
    if not (folder / program).exists():
        sys.exit("Godot made nothing: are its export templates installed?")
    settings = r"%APPDATA%\Godot\app_userdata" if system == "windows" else "~/.local/share/godot/app_userdata"
    # Notepad has long known this end of line only.
    more = "" if system == "windows" else "To find it among your applications: menu, Settings, General.\n"
    text = START.format(program=program, settings=settings, more=more)
    (folder / "READ ME.txt").write_text(text, newline="\r\n" if system == "windows" else "\n")
    shutil.copy2(ROOT / "LICENSE", folder / "LICENSE.txt")
    # Those of the letters and icons must come with every copy.
    for text in [*ROOT.glob("game/fonts/LICENSE-*.txt"), *ROOT.glob("game/icons/LICENSE-*.txt")]:
        shutil.copy2(text, folder / text.name)
    computer = ROOT / "data/xcsoar" / system
    if computer.exists():
        shutil.copytree(computer, folder / "xcsoar", copy_function=link)
    else:
        print("No flight computer: tools/xcsoar/build.py makes it. The game works without.")
    terrain = ROOT / "data/terrain/lfnl"
    if terrain.exists():
        # The same files under a second name take no room.
        shutil.copytree(terrain, folder / "data/terrain/lfnl", copy_function=link)
    else:
        print("No terrain in", terrain)
    print(folder)
    if zipped:
        pack(folder)


# The terrain published with the game: up to this level everywhere, with pixels 1.7 m wide, and finer ones only so far
# from the start, in kilometres. Trees and buildings stand on level 16, so they come with it. Together with the game,
# it must stay under the 2 GiB that GitHub takes for one file.
LIGHT = 15
FINER = {16: 15.0, 17: 5.0, 18: 2.5}
LARGEST = 1.9 * 2**30


def is_light(start, z, x, y):
    if z <= LIGHT:
        return True
    # The same answer for the four tiles that replace a coarser one: it takes all of them.
    n = 2 ** (z - 1)
    longitude = (x // 2 + 0.5) / n * 360 - 180
    latitude = math.degrees(math.atan(math.sinh(math.pi * (1 - 2 * (y // 2 + 0.5) / n))))
    east = math.radians(longitude - start["lon"]) * math.cos(math.radians(start["lat"]))
    return 6371 * math.hypot(east, math.radians(latitude - start["lat"])) <= FINER.get(z, 0)


def terrain():
    """One file with what the game needs, and others with the rest. Each opens in the folder of the game."""
    folder = ROOT / "data/terrain/lfnl"
    out = ROOT / "dist/terrain"
    out.mkdir(parents=True, exist_ok=True)
    about = json.loads((folder / "tileset.json").read_text(encoding="utf-8"))
    index = (folder / "index.bin").read_bytes()
    tiles = [index[at : at + 20] for at in range(8, len(index), 20)]
    light = [t for t in tiles if is_light(about["start"], *struct.unpack_from("<III", t))]
    sources = "\n".join(text for key, text in about.items() if key.endswith("credits")) + "\n"
    rest, parts, size = [], [[]], 0
    for file in sorted(f for f in folder.rglob("*") if f.is_file() and f.name != "index.bin"):
        place = file.relative_to(folder).with_suffix("").parts[-3:]
        if all(p.isdigit() for p in place) and len(place) == 3 and not is_light(about["start"], *map(int, place)):
            size += file.stat().st_size + 200
            if size > LARGEST:
                parts.append([])
                size = file.stat().st_size
            parts[-1].append(file)
        else:
            rest.append(file)
    lists = {"light": (rest, b"SSI1" + struct.pack("<I", len(light)) + b"".join(light))}
    lists |= {f"fine-{i + 1}": (part, index) for i, part in enumerate(parts)}
    for name, (some, list_of_tiles) in lists.items():
        path = out / f"lfnl-{name}.zip"
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=1) as z:
            z.writestr("data/terrain/lfnl/index.bin", list_of_tiles)
            z.writestr("data/terrain/lfnl/SOURCES.txt", sources)
            for file in some:
                z.write(file, file.relative_to(ROOT))
        print(path, f"{path.stat().st_size / 2**30:.2f} GiB, {len(some)} files", flush=True)


def link(source, target):
    try:
        os.link(source, target)
    except OSError:
        shutil.copy2(source, target)


def pack(folder):
    """Compressed lightly: the images of the terrain are already, but its relief and the program get smaller."""
    system = folder.name.rsplit("-", 1)[1]
    path = folder.parent / f"picsim-{version.read()}-{system}.zip"
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=1) as z:
        for file in sorted(folder.rglob("*")):
            if file.is_file():
                z.write(file, file.relative_to(folder.parent))
    print(path, f"{path.stat().st_size / 1e9:.1f} GB")


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else ""
    if what == "test-windows":
        test_windows()
    elif what == "terrain":
        terrain()
    elif what in ["windows", "linux"]:
        package(what, "--zip" in sys.argv)
    else:
        sys.exit(__doc__)
