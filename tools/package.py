#!/usr/bin/env python3
"""Make a folder that runs on a computer without Godot, Rust or Python.

    package.py windows          dist/soaring-sim-windows, with the terrain
    package.py linux            the same for Linux
    package.py windows --zip    also in one file, easier to copy than its 58,000 files
    package.py test-windows     run the tests of the simulation as Windows programs

Needs `godot` 4.8 with its export templates. On Linux, building for Windows also needs podman or docker; the first
time, that takes several minutes and 7 GB of disk. On Windows, it needs Rust and only makes the Windows package.
"""
import os, shutil, subprocess, sys, zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-gnu"
CACHE = ROOT / "target/container"
START = """Soaring Sim

Start {program}. Everything it needs is in this folder; keep them together.
Settings and prepared air go to {settings}.
Real stick, pedals and levers: menu, Controls.
With a television in front of a real cockpit: menu, Settings, View from the cockpit.

Free software under the GNU General Public License, version 3 or later: see LICENSE.
Sources of the terrain and of other data: menu, Credits.
"""


def run(*command, **more):
    print("$", *[str(c) for c in command[:6]], "..." if len(command) > 6 else "", flush=True)
    subprocess.run([str(c) for c in command], check=True, cwd=ROOT, **more)


def in_container(*command):
    """Runs a command with Rust for Windows and Wine, on this project."""
    engine = shutil.which("podman") or shutil.which("docker") or sys.exit("This needs podman or docker.")
    image = "soaring-sim-windows"
    run(engine, "build", "-q", "-t", image, ROOT / "tools/windows")
    for folder in ["cargo", "home"]:
        (CACHE / folder).mkdir(parents=True, exist_ok=True)
    user = ["--userns=keep-id"] if "podman" in engine else ["--user", f"{os.getuid()}:{os.getgid()}"]
    run(engine, "run", "--rm", "--init", *user, "--security-opt", "label=disable", "-v", f"{ROOT}:{ROOT}", "-w", ROOT,
        "-e", f"CARGO_HOME={CACHE}/cargo", "-e", f"HOME={CACHE}/home", "-e", "WINEDEBUG=-all", image, *command)


def build(system):
    if system == "linux" or os.name == "nt":
        run("cargo", "build", "--release")
    else:
        in_container("cargo", "build", "--release", "--target", TARGET)
        # Where soaring.gdextension looks for it.
        shutil.copy2(ROOT / f"target/{TARGET}/release/soaring_godot.dll", ROOT / "target/release/soaring_godot.dll")


def test_windows():
    # One part after the other: each already uses every core. Wine's own services would never end by themselves.
    in_container("sh", "-c", f"cargo test --release --target {TARGET} -p soaring-core --config "
                 f"'target.{TARGET}.runner=\"wine\"'; result=$?; wineserver -k; exit $result")


def package(system, zipped):
    build(system)
    folder = ROOT / f"dist/soaring-sim-{system}"
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    program = "soaring-sim.exe" if system == "windows" else "soaring-sim"
    run("godot", "--headless", "--path", "game", "--export-release", system.capitalize(), folder / program)
    if not (folder / program).exists():
        sys.exit("Godot made nothing: are its export templates installed?")
    settings = r"%APPDATA%\Godot\app_userdata" if system == "windows" else "~/.local/share/godot/app_userdata"
    # Notepad has long known this end of line only.
    text = START.format(program=program, settings=settings)
    (folder / "READ ME.txt").write_text(text, newline="\r\n" if system == "windows" else "\n")
    shutil.copy2(ROOT / "LICENSE", folder / "LICENSE.txt")
    terrain = ROOT / "data/terrain/lfnl"
    if terrain.exists():
        # The same files under a second name take no room.
        shutil.copytree(terrain, folder / "data/terrain/lfnl", copy_function=link)
    else:
        print("No terrain in", terrain)
    print(folder)
    if zipped:
        pack(folder)


def link(source, target):
    try:
        os.link(source, target)
    except OSError:
        shutil.copy2(source, target)


def pack(folder):
    """The terrain is compressed already, so the rest is not worth the time either."""
    path = folder.with_suffix(".zip")
    with zipfile.ZipFile(path, "w", zipfile.ZIP_STORED) as z:
        for file in sorted(folder.rglob("*")):
            if file.is_file():
                z.write(file, file.relative_to(folder.parent))
    print(path, f"{path.stat().st_size / 1e9:.1f} GB")


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else ""
    if what == "test-windows":
        test_windows()
    elif what in ["windows", "linux"]:
        package(what, "--zip" in sys.argv)
    else:
        sys.exit(__doc__)
