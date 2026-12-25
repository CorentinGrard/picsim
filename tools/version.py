"""The version of the game, written in several files that must agree.

    version.py                print it
    version.py 0.2.0          change it everywhere
    version.py --check v0.2.0    stop with an error unless this is it, and CHANGELOG.md describes and dates it
    version.py --notes        print what CHANGELOG.md says about it

Versions follow https://semver.org. Until 1.0.0, a new middle number means that something may no longer work as
before, such as saved settings, and a new last number that nothing like that has changed.
"""
import re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# From the text of https://semver.org.
SEMVER = r"(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*)?"
PLACES = {
    "Cargo.toml": re.compile(rf'(?m)^(version = ")({SEMVER})(")'),
    "game/project.godot": re.compile(rf'(?m)^(config/version=")({SEMVER})(")'),
}


def read():
    found = {}
    for path, pattern in PLACES.items():
        match = pattern.search((ROOT / path).read_text(encoding="utf-8")) or sys.exit(f"No version in {path}")
        found[path] = match[2]
    if len(set(found.values())) > 1:
        sys.exit(f"The versions differ: {found}. Run version.py with the right one.")
    return next(iter(found.values()))


def write(version):
    if not re.fullmatch(SEMVER, version):
        sys.exit(f"{version} is not a version such as 0.2.0 or 0.2.0-beta.1: see https://semver.org")
    for path, pattern in PLACES.items():
        text = (ROOT / path).read_text(encoding="utf-8")
        with open(ROOT / path, "w", encoding="utf-8", newline="\n") as file:
            file.write(pattern.sub(rf"\g<1>{version}\g<3>", text, count=1))
    # Cargo.lock repeats it.
    subprocess.run(["cargo", "metadata", "--offline", "--format-version=1"], cwd=ROOT, check=True, stdout=subprocess.DEVNULL)


def notes(version):
    text = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    match = re.search(rf"(?ms)^## {re.escape(version)}\b[^\n]*\n(.*?)(?=^## |\Z)", text)
    return match[1].strip() if match else sys.exit(f"CHANGELOG.md says nothing about {version}")


if __name__ == "__main__":
    what = sys.argv[1:]
    if not what:
        print(read())
    elif what[0] == "--check" and len(what) == 2:
        if what[1] != f"v{read()}":
            sys.exit(f"The tag is {what[1]}, but the files say {read()}. Run version.py before making the tag.")
        notes(read())
        if not re.search(rf"(?m)^## {re.escape(read())} - \d{{4}}-\d\d-\d\d$", (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")):
            sys.exit(f"CHANGELOG.md doesn't say on which day {read()} is published: ## {read()} - year-month-day")
    elif what == ["--notes"]:
        print(notes(read()))
    elif len(what) == 1 and not what[0].startswith("-"):
        write(what[0])
    else:
        sys.exit(__doc__)
