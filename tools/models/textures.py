#!/usr/bin/env python3
"""Draws the tiny bumps of leather and cloth in `game/models`, as directions that surfaces face. They repeat without a seam."""
import pathlib

import numpy as np
from PIL import Image

SIZE = 256
OUT = pathlib.Path(__file__).resolve().parents[2] / "game/models"


def leather(rng):
    """Cells around random points, with rounded tops."""
    points = rng.random((420, 2))
    y, x = np.mgrid[0:SIZE, 0:SIZE] / SIZE
    first = np.full((SIZE, SIZE), 9.0)
    second = first.copy()
    for py, px in points:
        dy, dx = np.abs(y - py), np.abs(x - px)
        far = np.hypot(np.minimum(dy, 1 - dy), np.minimum(dx, 1 - dx))
        second = np.where(far < first, first, np.minimum(second, far))
        first = np.minimum(first, far)
    return np.clip((second - first) * 34, 0, 1) ** 0.6


def cloth(rng):
    """Threads that go over and under each other."""
    threads = 32
    y, x = np.mgrid[0:SIZE, 0:SIZE] / SIZE * threads
    over = (np.floor(x) + np.floor(y)) % 2
    across, along = np.abs(np.sin(np.pi * y)), np.abs(np.sin(np.pi * x))
    uneven = np.kron(rng.random((threads, threads)), np.ones((SIZE // threads, SIZE // threads)))
    return np.where(over > 0, across * (0.6 + 0.4 * along), along * (0.6 + 0.4 * across)) * (0.8 + 0.2 * uneven)


for name, draw, deep in [("leather", leather, 3.0), ("cloth", cloth, 2.0)]:
    high = draw(np.random.default_rng(4))
    dx = (np.roll(high, -1, 1) - np.roll(high, 1, 1)) * deep
    dy = (np.roll(high, -1, 0) - np.roll(high, 1, 0)) * deep
    n = np.dstack([-dx, dy, np.ones_like(high)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    Image.fromarray(np.uint8(np.round((n * 0.5 + 0.5) * 255))).save(OUT / f"{name}.png", optimize=True)
