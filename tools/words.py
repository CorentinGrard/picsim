#!/usr/bin/env python3
"""List the words of the game that a translation still lacks.

    words.py            check every file in game/languages; fails when something is missing or left over
    words.py new de     start game/languages/de.po, with every word still to translate

After adding a file, name it in game/words.gd (LANGUAGES) and in game/project.godot (locale/translations).
"""
import ast, json, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LANGUAGES = ROOT / "game/languages"
STRING = r'"((?:[^"\\]|\\.)*)"'
# Strings in the scripts that nobody reads: names of nodes, classes, keys of dictionaries and so on.
NOT_WORDS = re.compile(r"^(?:[a-z0-9_:/.\-]*|res://.*|user://.*|--.*|\W*|(?:\.\./)?[A-Z][A-Za-z]*(?:3D|2D|Button|Container|Slider|Edit|List|Environment|Label|Choice|Languages)|Button|Label|Control|Choice|Languages|\^.*\$|(?:[A-Z0-9][A-Za-z0-9-]* )+| UTC|(?:\d|%[ds]) km|%d fps|T|X|V|OpenXR|Windows|Linux|Wayland|km/h|m/s|UTC|UTC %02d:%02d|VARIO *|2 MIN TURN|VOL|g|0\.45 l|20 s|× 100 m?|[a-z_]+@kt|%d min|weak link|\*\.igc.*|[A-Za-z_-]+=.*|SSW\d|Range: .*|\[Desktop Entry\]|GenericName|Comment|Keywords|applications/.*| --path |env |(?:%[.0-9]*[sfd][ .-]*(?:UTC|json)?\s*)+)$")
SILENT = ["benchmark.gd", "flight_benchmark.gd", "flight_computer.gd", "look.gd", "photos.gd", "places.gd", "words.gd", "marks.gd"]
# Keys by the name that is printed on them, and other words that stand alone in lower case.
KEYS = ["Enter", "Esc", "Space", "Arrows", "Home", "Page up, down", "Mouse wheel", "Left button", "Right button", "Escape", "Left, right", "Up, down"]
ALONE = ["speed", "climb", "height", "wind", "highest", "flown", "bank", "nose", "pedals", "airbrakes", "trim", "wheel", "pause", "menu", "metal", "launch, let go", "outside, free view", "wider, narrower view", "“%s”", "%s: %s"]
# Words of the simulation, by context: parts that break, and what stands or lies in the way.
PARTS = ["gear.rs", "glider.rs", "gliders.rs"]
THINGS = ["ground.rs", "scenery.rs"]


def unescape(text):
    return text.replace("\\n", "\n").replace('\\"', '"').replace("\\\\", "\\")


def wanted():
    """Every word as (context, text), in the order of the code."""
    found = {}
    for path in sorted((ROOT / "game").glob("*.gd")):
        if path.name in SILENT:
            continue
        code = path.read_text()
        # Nobody reads comments, nor the log.
        code = re.sub(r"(?m)^\s*(?:#|print\().*$", "", code)
        for context in re.finditer(r'const COMPASS := \[(.*?)\]', code):
            for text in re.findall(STRING, context[1]):
                found["compass", text] = path.name
        code = re.sub(r"const COMPASS := .*", "", code)
        for text, context in re.findall(r'say\("([a-z]+)", \[\], "([a-z ]+)"\)', code):
            found[context, text] = path.name
        code = re.sub(r'"[a-z]+", \[\], "[a-z ]+"', "", code).replace('"against"', "")
        for text in re.findall(STRING, code):
            plain = unescape(text)
            letters = re.sub(r"%[+0-9.]*[a-z%]|\{\w\}|\[/?color.*?\]|km/h|m/s|hPa|°C|kg|\bm\b", "", plain)
            if NOT_WORDS.match(plain) or not re.search(r"[A-Za-z]{2}", letters):
                continue
            if plain.startswith(("Panel", "Node", "Vertex")) or re.match(r"^[a-z_]+(,[a-z_ ]+)*$", plain):
                continue
            found["key" if plain in KEYS else "", plain] = path.name
    for text in ["one seat", "two seats", "wheel folds away", "fixed wheel", "grass", "asphalt"]:
        found["", text] = "glider_page.gd, start_page.gd"
    for text in ALONE:
        found["", text] = "messages.gd, keyboard_view.gd, story_bar.gd"
    found["", "over %s"] = "places.gd"
    core = ROOT / "crates/soaring-core/src"
    for name in PARTS:
        for text in re.findall(r'name: "([a-z ]+)"', (core / name).read_text()):
            found["", text] = name
    # What the instructor says. Tests lie elsewhere, and other strings are names of things for the program.
    code = re.sub(r"(?m)^\s*//.*$", "", (core / "lessons.rs").read_text())
    for text in re.findall(STRING, re.sub(r"\\\n\s*", "", code)):
        letters = re.sub(r"%[+0-9.]*[a-z%]|km/h|m/s|min\b", "", text)
        if re.search(r"[A-Za-z]{2}", letters) and not re.match(r"^[a-z]+$", text):
            found["", text] = "lessons.rs"
    for name in THINGS:
        code = (core / name).read_text().split("#[cfg(test)]")[0]
        for text in re.findall(r'"((?:a|an|the) [a-z ]+|asphalt|grass|bare ground|scrub)"', code):
            found["against", text] = name
    for land in json.loads((ROOT / "tools/terrain/lands.json").read_text(encoding="utf-8"))["countries"]:
        found["", land["name"]] = "lands.json"
    for path in sorted((ROOT / "tools/terrain").glob("*.py")):
        for line in ast.parse(path.read_text()).body:
            if isinstance(line, ast.Assign) and ast.unparse(line.targets[0]).endswith("CREDITS"):
                found["", ast.literal_eval(line.value)] = path.name
    return found


def read(path):
    """Words of a .po file: {(context, text): translation}."""
    words, entry, field = {}, {}, None
    for line in path.read_text().splitlines() + [""]:
        line = line.strip()
        start = re.match(r'(msgctxt|msgid|msgstr) (".*")$', line)
        if start:
            field = start[1]
            entry[field] = json.loads(start[2])
        elif line.startswith('"') and field:
            entry[field] += json.loads(line)
        elif not line and "msgid" in entry:
            words[entry.get("msgctxt", ""), entry["msgid"]] = entry.get("msgstr", "")
            entry, field = {}, None
    words.pop(("", ""), None)
    return words


def entry(context, text, translation, origin):
    quote = lambda s: json.dumps(s, ensure_ascii=False)
    lines = [f"#: {origin}"] + ([f"msgctxt {quote(context)}"] if context else [])
    for name, value in [("msgid", text), ("msgstr", translation)]:
        parts = value.split("\n")
        if len(parts) == 1:
            lines.append(f"{name} {quote(value)}")
        else:
            lines += [f'{name} ""'] + [quote(p + "\n") for p in parts[:-1]] + [quote(parts[-1])]
    return "\n".join(lines) + "\n"


def write(code, words, found):
    head = f'msgid ""\nmsgstr ""\n"Language: {code}\\n"\n"Content-Type: text/plain; charset=UTF-8\\n"\n'
    body = [entry(c, t, words.get((c, t), ""), origin) for (c, t), origin in found.items()]
    (LANGUAGES / f"{code}.po").write_text("\n".join([head] + body))


def placeholders(text):
    return re.findall(r"%[+0-9.]*[a-z%]|\{\w\}", text)


def main():
    found = wanted()
    if sys.argv[1:2] == ["new"]:
        path = LANGUAGES / f"{sys.argv[2]}.po"
        if path.exists():
            sys.exit(f"{path} exists already")
        write(sys.argv[2], {}, found)
        return
    wrong = 0
    for path in sorted(LANGUAGES.glob("*.po")):
        words = read(path)
        notes = [f"missing: {t!r}" for t in found if not words.get(t)]
        notes += [f"no longer used: {t!r}" for t in words if t not in found]
        notes += [f"numbers differ: {t!r}" for t, w in words.items() if w and sorted(placeholders(t[1])) != sorted(placeholders(w))]
        print(f"{path.name}: {len(words)} words, {len(notes)} to look at")
        print("\n".join("  " + n for n in notes))
        wrong += len(notes)
    sys.exit(wrong > 0)


if __name__ == "__main__":
    main()
