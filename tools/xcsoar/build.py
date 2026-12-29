#!/usr/bin/env python3
"""Builds the flight computer, XCSoar, to run inside the game.

    build.py linux      data/xcsoar/linux
    build.py windows    data/xcsoar/windows
    build.py source     dist/xcsoar-<version>-source.tar.xz, which must be published beside every copy of the programs

It takes one fixed version, applies `embedded.patch`, and compiles in a container, so it needs podman or docker. The first
time takes about an hour and 15 GB of disk; `package.py` then copies the result into the package.
"""
import hashlib, os, shutil, subprocess, sys, tarfile, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
VERSION = "7.47.1"
COMMIT = "518d4118a97d1ad880ba36a01be0cc4bce7e3a06"
REPOSITORY = "https://github.com/XCSoar/XCSoar.git"
WORK = ROOT / "target/xcsoar"
PATCH = HERE / "embedded.patch"
FONTS = "https://github.com/dejavu-fonts/dejavu-fonts/releases/download/version_2_37/dejavu-fonts-ttf-2.37.tar.bz2"
FONTS_SUM = "fa9ca4d13871dd122f61258a80d01751d603b4d3ee14095d65453b4e846e17d7"
# Those that XCSoar looks for first.
WANTED_FONTS = ["DejaVuSansCondensed.ttf", "DejaVuSansCondensed-Bold.ttf", "DejaVuSansCondensed-Oblique.ttf",
                "DejaVuSansCondensed-BoldOblique.ttf", "DejaVuSansMono.ttf"]
# How it is built for each system: options, and the program that comes out.
SYSTEMS = {
    # Everything goes into the program, so it runs on any Linux.
    "linux": (["TARGET=UNIX", "USE_THIRDPARTY_LIBS=y", "HOST_TRIPLET=x86_64-linux-musl", "ZXING=n", "ENABLE_ALSA=n", "GEOTIFF=n",
               "LDFLAGS=-static"], "output/UNIX/bin/xcsoar", "xcsoar"),
    "windows": (["TARGET=PC", "X64=y"], "output/PC/bin/XCSoar.exe", "xcsoar.exe")}


def run(*command, **more):
    print("$", *[str(c) for c in command[:8]], "..." if len(command) > 8 else "", flush=True)
    subprocess.run([str(c) for c in command], check=True, **more)


def source(system):
    """The source with our changes, one folder per system: both may be built at the same time."""
    folder = WORK / system
    stamp = folder / ".picsim-patched"
    wanted = COMMIT + hashlib.sha256(PATCH.read_bytes()).hexdigest()
    if stamp.exists() and stamp.read_text() == wanted:
        return folder
    if not (folder / ".git").exists():
        folder.mkdir(parents=True, exist_ok=True)
        run("git", "init", "-q", cwd=folder)
    run("git", "fetch", "-q", "--depth=1", REPOSITORY, COMMIT, cwd=folder)
    run("git", "checkout", "-q", "--force", COMMIT, cwd=folder)
    # New files of an older patch. What was compiled stays.
    run("git", "clean", "-q", "-fd", "-e", "output", cwd=folder)
    run("git", "submodule", "update", "-q", "--init", "--depth=1", "lib/glm", cwd=folder)
    run("git", "apply", PATCH, cwd=folder)
    stamp.write_text(wanted)
    return folder


def compile_for(system):
    options, made, program = SYSTEMS[system]
    folder = source(system)
    engine = shutil.which("podman") or shutil.which("docker") or sys.exit("This needs podman or docker.")
    image = f"picsim-xcsoar-{system}"
    run(engine, "build", "-q", "-t", image, HERE / system)
    home = WORK / f"home-{system}"
    home.mkdir(parents=True, exist_ok=True)
    user = ["--userns=keep-id"] if "podman" in engine else ["--user", f"{os.getuid()}:{os.getgid()}"]
    make = [engine, "run", "--rm", "--init", *user, "--security-opt", "label=disable", "-v", f"{folder}:/src", "-v", f"{home}:/home/build",
            "-e", "HOME=/home/build", "-w", "/src", image, "make", f"-j{max(1, os.cpu_count() - 2)}", *options, "VFB=y", "DEBUG=n", "USE_CCACHE=y"]
    # What it is made of has to be there before anything can look for it.
    run(*make, "libs")
    run(*make, made)
    if system == "linux":
        # It is eight times larger with what helps to find errors. For Windows, that is already gone.
        run(*make[:make.index("make")], "strip", made)
    out = ROOT / "data/xcsoar" / system
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    shutil.copy2(folder / made, out / program)
    shutil.copy2(folder / "COPYING", out / "LICENSE.txt")
    shutil.copy2(folder / "AUTHORS", out / "AUTHORS.txt")
    add_fonts(out / "fonts")
    (out / "READ ME.txt").write_text(
        f"XCSoar {VERSION}, https://xcsoar.org, with the changes in tools/xcsoar/embedded.patch of PicSim, which let it run inside the\n"
        "game. It is not an official version: please report problems with it to PicSim, not to the XCSoar project.\n"
        "It is free software under the GNU General Public License, version 2 or later: see LICENSE.txt. Its source with these\n"
        f"changes, and that of what it contains, is xcsoar-{VERSION}-source.tar.xz, beside the game where you found it.\n", encoding="utf-8")
    print(out)


def add_fonts(folder):
    archive = WORK / "fonts.tar.bz2"
    if not archive.exists() or hashlib.sha256(archive.read_bytes()).hexdigest() != FONTS_SUM:
        with urllib.request.urlopen(FONTS, timeout=60) as r:
            archive.write_bytes(r.read())
    if hashlib.sha256(archive.read_bytes()).hexdigest() != FONTS_SUM:
        sys.exit("The fonts are not the expected ones.")
    folder.mkdir()
    with tarfile.open(archive) as t:
        for file in t.getmembers():
            name = file.name.rsplit("/", 1)[-1]
            if name in WANTED_FONTS or name == "LICENSE":
                (folder / (name if name != "LICENSE" else "LICENSE.txt")).write_bytes(t.extractfile(file).read())


def pack_source():
    """Our source of XCSoar, and the archives of everything that is compiled into the two programs."""
    made = ROOT / f"dist/xcsoar-{VERSION}-source.tar.xz"
    made.parent.mkdir(exist_ok=True)
    top = f"xcsoar-{VERSION}-source"
    leave = lambda entry: None if Path(entry.name).name in (".git", "output", ".picsim-patched") else entry
    with tarfile.open(made, "w:xz") as t:
        t.add(source("linux"), f"{top}/xcsoar", filter=leave)
        t.add(HERE, f"{top}/tools", filter=lambda e: None if "__pycache__" in e.name else e)
        seen = set()
        for system in SYSTEMS:
            for file in sorted((WORK / system / "output/download").glob("*.*")):
                if file.is_file() and not file.name.startswith(("lock.", "tmp")) and file.name not in seen:
                    seen.add(file.name)
                    t.add(file, f"{top}/libraries/{file.name}")
    if not seen:
        sys.exit("Build the programs first: that fetches the libraries.")
    print(made, f"{made.stat().st_size / 1e6:.0f} MB")


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) == 2 else ""
    if what in SYSTEMS:
        compile_for(what)
    elif what == "source":
        pack_source()
    else:
        sys.exit(__doc__)
