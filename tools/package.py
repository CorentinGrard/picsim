#!/usr/bin/env python3
"""Make a folder that runs on a computer without Godot, Rust or Python.

    package.py windows          dist/picsim-windows, with the terrain
    package.py linux            the same for Linux
    package.py windows --zip    also in one file
    package.py terrain          the terrain alone, in one file to be published
    package.py test-windows     run the tests of the simulation as Windows programs

Needs `godot` 4.8 with its export templates. On Linux, building for Windows also needs podman or docker; the first
time, that takes several minutes and 7 GB of disk. On Fedora, the packages listed in tools/windows/Containerfile do
instead. On Windows, it needs Rust and only makes the Windows package.
"""
import json, os, shutil, subprocess, sys, zipfile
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
    for land in lands():
        # The same files under a second name take no room.
        shutil.copytree(land, folder / land.relative_to(ROOT), copy_function=link)
    print(folder)
    if zipped:
        pack(folder)


def lands():
    """The folders of the terrain that comes with the game: its squares and the list of those to download, or else the
    loose tiles that were published before there were squares."""
    squares, loose = ROOT / "data/terrain/lfnl-squares", ROOT / "data/terrain/lfnl"
    if squares.exists():
        return [folder for folder in [squares, ROOT / "data/terrain/catalogue"] if folder.exists()]
    if loose.exists():
        return [loose]
    print("No terrain in", squares)
    return []


# GitHub takes no larger file, and the game must fit beside the terrain.
LARGEST = 1.9 * 2**30


def terrain():
    """One file that opens in the folder of the project. Its content is compressed already."""
    path = ROOT / "dist/terrain/lfnl-squares.zip"
    path.parent.mkdir(parents=True, exist_ok=True)
    found = lands()
    if not found or found[0].name != "lfnl-squares":
        sys.exit("First pack the squares: tools/terrain/pack.py")
    credits = {}
    for about in sorted(found[0].glob("*.about.json")):
        said = json.loads(about.read_text(encoding="utf-8"))
        credits |= dict.fromkeys([*said["credits"], said["chart"]])
    with zipfile.ZipFile(path, "w", zipfile.ZIP_STORED) as z:
        z.writestr("data/terrain/lfnl-squares/SOURCES.txt", "\n".join(credits) + "\n")
        for folder in found:
            for file in sorted(folder.iterdir()):
                z.write(file, file.relative_to(ROOT))
    size = path.stat().st_size
    print(path, f"{size / 2**30:.2f} GiB")
    if size > LARGEST:
        sys.exit("That is too large for GitHub.")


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
