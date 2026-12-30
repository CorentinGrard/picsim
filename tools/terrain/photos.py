"""Lines roofs up with the aerial images, and evens out the sunshine of the day when they were taken.

The outlines of the map and the images don't agree: they are up to some 2 m apart, by groups of houses. Without
correcting that, a strip of the street would show on roofs.
"""
import math

import numpy as np
from PIL import Image, ImageDraw

from terrain import PIXELS, piece, read_tile, tile_path

FURTHEST = 3.6              # metres between a roof on the map and on the image, at most
USUAL = 1.5                 # metres: most are nearer than this
TOGETHER = 18.0             # metres: houses that close are shifted by nearly the same
STRONGEST = 12              # an edge can't count more than this many levels of grey per pixel
# Metres up per metre: flatter roofs say little about where the sun was.
SLOPING = 0.15
GREEN = 0.05                # how much greener than red and blue a leaf is, as a part of all light


def linear(c):
    c = np.asarray(c, "f4") / 255
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def encoded(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-9) ** (1 / 2.4) - 0.055) * 255


def soften(a):
    """Over three rows and three columns."""
    p = np.pad(a, ((0, 0),) * (a.ndim - 2) + ((1, 1), (1, 1)), mode="edge")
    a = (p[..., :-2, :] + 2 * p[..., 1:-1, :] + p[..., 2:, :]) / 4
    return (a[..., :-2] + 2 * a[..., 1:-1] + a[..., 2:]) / 4


class Photo:
    """The finest images over `n` tiles of zoom `zoom` each way. Places are parts of a tile from the first corner."""

    def __init__(self, out, zoom, x, y, n, finest, metres):
        f = 2 ** (finest - zoom)
        image = Image.new("RGB", (n * f * PIXELS,) * 2)
        # On coarser images, no wall can be told from the street.
        self.sharp = tile_path(out, zoom, x, y).exists()
        for j in range(n * f):
            for i in range(n * f):
                if tile_path(out, finest, x * f + i, y * f + j).exists():
                    image.paste(read_tile(out, finest, x * f + i, y * f + j)[1].convert("RGB"), (i * PIXELS, j * PIXELS))
                elif not self.sharp and (found := piece(out, finest, x * f + i, y * f + j)):
                    image.paste(found[1], (i * PIXELS, j * PIXELS))
        self.pixels = np.asarray(image)
        self.scale = f * PIXELS             # pixels per tile
        self.metre = self.scale / metres    # pixels per metre

    def offsets(self, outlines):
        """How far each roof is from its outline, in parts of a tile, eastwards and southwards."""
        if not outlines or not self.sharp:
            return np.zeros((len(outlines), 2))
        # Coarse images are read between their pixels.
        finer = 1 if self.metre > 3 else 2
        metre, scale = self.metre * finer, self.scale * finer
        grey = Image.fromarray(self.pixels).convert("L")
        if finer > 1:
            grey = grey.resize((grey.width * finer,) * 2, Image.Resampling.BICUBIC)
        grey = np.asarray(grey, "f4")
        grey = soften(soften(grey))
        side = len(grey)
        steps = [np.clip(np.gradient(grey, axis=a) * 8, -127, 127).astype("i1") for a in (1, 0)]
        del grey
        reach = round(FURTHEST * metre)
        shifts = np.arange(-reach, reach + 1)
        fits, lengths = [], []
        for points in outlines:
            p = np.asarray(points) * scale
            along = np.roll(p, -1, 0) - p
            length = np.hypot(*along.T)
            lengths.append(length.sum() / metre)
            places, across = [], []
            for a, d, l in zip(p, along, length):
                count = int(l / 3)
                if count > 1:
                    places.append(a + d * ((np.arange(count) + 0.5) / count)[:, None])
                    across.append(np.tile([d[1] / l, -d[0] / l], (count, 1)))
            if not places:
                fits.append(np.zeros((len(shifts),) * 2, "f4"))
                continue
            places, across = np.concatenate(places), np.concatenate(across).astype("f4")
            cols, rows = ((places[:, i, None] + shifts).astype(int).clip(0, side - 1) for i in (0, 1))
            edge = sum(s[rows[:, :, None], cols[:, None, :]] * across[:, i, None, None] for i, s in enumerate(steps))
            fit = np.minimum(np.abs(edge) / 8, STRONGEST).mean(0)
            fits.append((fit - fit.mean()) / (fit.std() + 1e-3))
        fits = soften(np.array(fits))
        far = shifts / metre
        likely = -(far[:, None] ** 2 + far ** 2) / (2 * USUAL ** 2)
        middles = np.array([np.mean(p, 0) for p in outlines]) * scale / metre
        weights = np.sqrt(np.array(lengths))
        found = []
        for middle in middles:
            away = np.hypot(*(middles - middle).T)
            near = np.flatnonzero(away < 3.3 * TOGETHER)
            w = np.exp(-(away[near] / TOGETHER) ** 2 / 2) * weights[near]
            row, col = np.unravel_index((np.tensordot(w, fits[near], 1) / w.max() + likely).argmax(), likely.shape)
            found.append((shifts[col] / scale, shifts[row] / scale))
        return np.array(found)

    def under(self, points):
        """The light of each pixel within a shape, and where they are: rows of (red, green, blue), then x and y."""
        p = np.asarray(points) * self.scale
        left, top = np.maximum(np.floor(p.min(0)).astype(int), 0)
        right, bottom = np.minimum(np.ceil(p.max(0)).astype(int) + 1, len(self.pixels))
        if right - left < 1 or bottom - top < 1:
            return np.zeros((0, 3), "f4"), np.zeros(0), np.zeros(0)
        mask = Image.new("1", (int(right - left), int(bottom - top)))
        ImageDraw.Draw(mask).polygon([(a - left, b - top) for a, b in p.tolist()], fill=1)
        rows, cols = np.nonzero(np.asarray(mask))
        light = linear(self.pixels[top:bottom, left:right][rows, cols])
        return light, (cols + left + 0.5) / self.scale, (rows + top + 0.5) / self.scale


def bare(light):
    """Which pixels are not leaves above the roof."""
    return 2 * light[:, 1] - light[:, 0] - light[:, 2] < GREEN * light.sum(1)


def sunshine(pairs):
    """Where light came from: how much brighter than its shade a surface is, for each part of its normal (east, up,
    south). `pairs` are two slopes of the same roof, each its normal and its brightness."""
    if len(pairs) < 12:
        return np.zeros(3)
    n1, l1, n2, l2 = (np.array(v, "f8") for v in zip(*pairs))
    # Both are equally bright once their light is taken away: l1 / (1 + sun . n1) = l2 / (1 + sun . n2).
    a, b = l2[:, None] * n1 - l1[:, None] * n2, l1 - l2
    size = l1 + l2
    a, b = a / size[:, None], b / size
    weight = np.ones(len(b))
    for _ in range(12):
        # Slopes that lie the other way round say nothing about how high the sun was: 1 is likely.
        m = a * weight[:, None]
        sun = np.linalg.solve(m.T @ a + np.diag([1e-3, 0.05, 1e-3]) * len(b), m.T @ b + np.array([0, 0.05, 0]) * len(b))
        weight = 1 / (1 + ((a @ sun - b) / 0.06) ** 2)
    return sun


def evened(sun, normal):
    """What to multiply the light of a surface with, so that it is as bright as if it were level."""
    bright = 1 + float(np.dot(sun, normal))
    return min(max((1 + sun[1]) / max(bright, 0.2), 0.6), 2.5)


def normal_of(plane):
    n = np.array([-plane[1], 1.0, -plane[2]])
    return n / math.sqrt(n @ n)
