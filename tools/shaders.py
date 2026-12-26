#!/usr/bin/env python3
"""Looks for shaders where a variable has the name of a uniform. It must find nothing.

Godot 4.8 then reads the uniform instead of the variable, even when they are in different files, and says nothing.
"""

import re
import sys
from pathlib import Path

GAME = Path(__file__).resolve().parent.parent / "game"
UNIFORM = re.compile(r"^\s*(?:(?:global|instance)\s+)?uniform\s+(?:(?:lowp|mediump|highp)\s+)?\w+\s+(\w+)", re.M)
INCLUDE = re.compile(r'\s*#include\s+"res://(.*)"')
VARIABLE = re.compile(r"\b(?!return\b|group_uniforms\b)[A-Za-z]\w*\s+(\w+)\s*(?:\[[^]]*\]\s*)?(?=[=;,)])")


def whole(path: Path, seen: set[Path]) -> str:
    """A shader with all that it includes, without comments."""
    seen.add(path)
    lines = []
    for line in path.read_text(encoding="utf-8").splitlines():
        found = INCLUDE.match(line)
        if not found:
            lines.append(line.split("//")[0])
        elif GAME / found[1] not in seen:
            lines.append(whole(GAME / found[1], seen))
    return "\n".join(lines)


def main() -> int:
    shaders = sorted(GAME.rglob("*.gdshader"))
    wrong = 0
    for path in shaders:
        text = whole(path, set())
        uniforms = set(UNIFORM.findall(text))
        rest = "\n".join(line for line in text.splitlines() if not UNIFORM.match(line))
        for name in sorted(uniforms & set(VARIABLE.findall(rest))):
            print(f"  {path.name}: a variable has the name of the uniform {name}")
            wrong += 1
    print(f"{len(shaders)} shaders, {wrong} to look at")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
