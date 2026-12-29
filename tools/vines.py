#!/usr/bin/env python3
"""Paint the picture of a row of vines seen from its side, which `vines.gdshader` puts on standing sheets.

    vines.py       write game/vines/row.webp

It shows 2 m of a row, 1.75 m high, and goes on from its right edge to its left one. The aerial images give the colour,
so the picture only says how much brighter or darker each leaf is than usual, 0.5 being as usual. Nothing here comes from
a photograph: leaves, wood and light are drawn by this program.
"""
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parent.parent / "game/vines/row.webp"
WIDE, HIGH = 2.0, 1.75      # metres
SIZE = 1024, 896            # pixels
TIMES = 3                   # painted so much larger, for smooth edges
LEAVES = 900
# Outline of a leaf from its stalk: degrees from its tip, and how far the edge is. Five lobes. Estimated.
LEAF = ((0, 1.0), (14, 0.72), (24, 0.66), (48, 0.92), (66, 0.58), (80, 0.52), (108, 0.70), (135, 0.42), (165, 0.38), (180, 0.10))
WOOD = (1.15, 0.62, 1.25)   # compared with the green of leaves


def main():
    dice = np.random.default_rng(4)
    metre = SIZE[0] / WIDE * TIMES
    big = SIZE[0] * TIMES, SIZE[1] * TIMES
    colour, there = Image.new("RGB", big, (128, 128, 128)), Image.new("L", big)
    paint, cut = ImageDraw.Draw(colour), ImageDraw.Draw(there)

    def shape(points, shade):
        """What leaves the picture on one side comes back on the other."""
        for move in (-WIDE, 0, WIDE):
            p = [((x + move) * metre, (HIGH - y) * metre) for x, y in points]
            if any(0 <= x < big[0] for x, _ in p):
                paint.polygon(p, fill=tuple(int(max(0, min(255, 128 * s))) for s in shade))
                cut.polygon(p, fill=255)

    def branch(points, wide, shade):
        for (x0, y0), (x1, y1) in zip(points, points[1:]):
            length = max(math.hypot(x1 - x0, y1 - y0), 1e-6)
            sx, sy = -(y1 - y0) / length * wide / 2, (x1 - x0) / length * wide / 2
            shape([(x0 + sx, y0 + sy), (x1 + sx, y1 + sy), (x1 - sx, y1 - sy), (x0 - sx, y0 - sy)], shade)
            shape([(x1 + wide / 2 * math.cos(a), y1 + wide / 2 * math.sin(a)) for a in np.linspace(0, 2 * math.pi, 9)], shade)

    # A plant each metre, crooked as old ones are, with two arms along the wire.
    for x in (0.5, 1.5):
        points = [(x + dice.normal(0, 0.02), y) for y in np.linspace(0, 0.62, 6)]
        for k, (a, b) in enumerate(zip(points, points[1:])):
            branch([a, b], 0.065 - 0.006 * k, np.array(WOOD) * dice.uniform(0.85, 1.0))
        for way in (-1, 1):
            branch([points[-1], (x + way * 0.2, 0.68), (x + way * 0.48, 0.66)], 0.03, np.array(WOOD) * 0.8)
    # Leaves, those behind first. They get less light, as do those further down.
    for depth in np.linspace(0, 1, LEAVES):
        shoot = dice.random() < 0.10
        x = dice.uniform(0, WIDE)
        y = 1.38 + abs(dice.normal(0, 0.11)) if shoot else dice.uniform(0.58, 1.40) + dice.normal(0, 0.04)
        long = dice.uniform(0.045, 0.085) * (0.8 if shoot else 1)
        turn, flat = dice.normal(-math.pi / 2, 0.9), dice.uniform(0.55, 1.0)
        light = (0.45 + 0.75 * depth) * (0.72 + 0.32 * (y - 0.5)) * dice.uniform(0.82, 1.2)
        # Some are younger and paler.
        shade = light * np.array([1.12, 1.08, 0.9] if dice.random() < 0.25 or shoot else [0.97, 1.0, 1.0])
        outline = [(math.radians(a), r) for a, r in LEAF] + [(-math.radians(a), r) for a, r in LEAF[-2:0:-1]]
        for half in (0, 1):
            # One half faces the light a little more than the other.
            part = [p for p in outline if (p[0] >= 0) == bool(half) or p[0] in (0, math.pi)] + [(math.pi, 0.1)]
            points = []
            for a, r in part:
                u, v = r * long * math.cos(a), r * long * math.sin(a) * flat
                points.append((x + u * math.cos(turn) - v * math.sin(turn), y + u * math.sin(turn) + v * math.cos(turn)))
            if len(points) > 2:
                shape(points, shade * (1.08 if half else 0.92))
    colour, there = (np.asarray(i.resize(SIZE, Image.Resampling.BOX), "f4") for i in (colour, there))
    # Around leaves, their colour goes on, or grey would show at their edges from far away.
    near, share = colour * there[..., None], there.copy()
    for reach in (2, 4, 8, 16):
        for axis in (0, 1):
            near = sum(np.roll(near, k, axis) for k in (-reach, 0, reach))
            share = sum(np.roll(share, k, axis) for k in (-reach, 0, reach))
    around = near / np.maximum(share, 1e-3)[..., None]
    part = np.clip(there / 255, 0, 1)[..., None]
    around = np.where(share[..., None] > 1e-3, around, 128)
    pixels = np.dstack([colour * part + around * (1 - part), there]).round().clip(0, 255).astype("u1")
    OUT.parent.mkdir(exist_ok=True)
    Image.fromarray(pixels, "RGBA").save(OUT, quality=88, exact=True)
    leaves = colour[there > 200].mean(0) / 128
    print(OUT, OUT.stat().st_size // 1024, "kB, covered", (there[300:600] > 127).mean().round(2), "in the middle, brightness", leaves.round(2))


if __name__ == "__main__":
    main()
