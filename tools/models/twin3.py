"""The Grob G 103 C Twin III, from outside: hull, frames, canopies, fairings and its name. See build.py. Its cockpit is made by the game,
like that of any other glider: see game/interior.gd and game/boards.json.

Sources. Hull: the data that the simulation flies, measured on the drawing in the test report of R. H. Johnson. Canopies and colours:
photographs of Twin IIIs on Wikimedia Commons (see README.md here).
"""
import math
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).parent))
sys.dont_write_bytecode = True
import bpy  # noqa: E402

from forms import Hull, body, colours, cut, join, letters, prism, save, sheet, step  # noqa: E402

said = sys.argv[sys.argv.index("--") + 1:]
hull = Hull(said[0])
bpy.ops.wm.read_factory_settings(use_empty=True)

colours.update(paint=(0.80, 0.80, 0.79), rubber=(0.015, 0.015, 0.016), glass=(0.8, 0.8, 0.8), trim=(0.6, 0.05, 0.04))


# --- Edge of the canopies ----------------------------------------------------------------------------------------

# The same curve as GliderModel.sill_at.
EDGE = np.array(hull.data["glass"])
_z = np.arange(-2.4, 0.9, 0.002)
_first = EDGE[0, 1] + (EDGE[1, 1] - EDGE[0, 1]) / (EDGE[1, 0] - EDGE[0, 0]) * (_z - EDGE[0, 0])
_last = EDGE[-1, 1] + (EDGE[-1, 1] - EDGE[-2, 1]) / (EDGE[-1, 0] - EDGE[-2, 0]) * (_z - EDGE[-1, 0])
_y = np.where(_z < EDGE[0, 0], _first, np.where(_z > EDGE[-1, 0], _last, np.interp(_z, EDGE[:, 0], EDGE[:, 1])))
_w = 1 + np.cos(np.linspace(-math.pi, math.pi, 111))
_y = np.convolve(np.pad(_y, 55, mode="edge"), _w / _w.sum(), "valid")
NOSE, REAR = EDGE[0, 0], EDGE[-1, 0]
#: Between the two panes of glass, where their frames meet: "arches" in game/boards.json covers it from inside.
ARCH = (-0.86, -0.67)


def sill(aft):
    return float(np.interp(aft, _z, _y))


def pane_edge(aft, wide=0.045):
    """Lower edge of the glass, above the frame."""
    slope = (sill(aft + 0.01) - sill(aft - 0.01)) / 0.02
    return sill(aft) + wide * math.hypot(1, slope)


def corner(aft, end, size):
    """How much a round corner lifts the edge of the glass near its end."""
    near = max(size - abs(aft - end), 0.0)
    return size - math.sqrt(max(size * size - near * near, 0.0))


# --- Hull --------------------------------------------------------------------------------------------------------------

def outside():
    aft = np.concatenate([hull.first + 0.10 * np.linspace(0, 1, 14) ** 2, np.arange(hull.first + 0.115, hull.data["stern"], 0.032), [hull.data["stern"]]])
    # Curves instead of the straight pieces between the rings of the simulation.
    rings = hull._rings
    slopes = np.gradient(rings[:, 1:], rings[:, 0], axis=0)

    def fine(z):
        i = int(np.clip(np.searchsorted(rings[:, 0], z) - 1, 0, len(rings) - 2))
        a, b = rings[i], rings[i + 1]
        h = b[0] - a[0]
        t = np.clip((z - a[0]) / h, 0, 1)
        if i < 2:
            return a[1:] + (b[1:] - a[1:]) * t
        return ((1 + 2 * t) * (1 - t) ** 2 * a[1:] + t * (1 - t) ** 2 * h * slopes[i] + t * t * (3 - 2 * t) * b[1:] + t * t * (t - 1) * h * slopes[i + 1])

    rows = []
    for z in aft:
        top, bottom, wide = fine(z)
        q = 2 / hull.power(z)
        rows.append([(math.copysign(abs(math.cos(a)) ** q, math.cos(a)) * max(wide, 0.0008),
                      (top + bottom) / 2 + math.copysign(abs(math.sin(a)) ** q, math.sin(a)) * max((top - bottom) / 2, 0.0008), z)
                     for a in np.linspace(0, math.tau, 88, endpoint=False)])
    whole = body(rows)
    global WHOLE
    WHOLE = whole
    zs = np.arange(NOSE - 0.12, REAR + 0.1, 0.014)

    def opening(gap):
        return [(z, sill(z) + gap) for z in zs] + [(zs[-1], 1.0), (zs[0], 1.0)]

    def glass(a, b, round_a, round_b):
        inner = [z for z in zs if a < z < b]
        edge = [(z, pane_edge(z) + corner(z, a, round_a) + corner(z, b, round_b)) for z in [a, *inner, b]]
        return edge + [(b, 1.0), (a, 1.0)]

    def skin(p):
        return abs(hull.off(p)) < 0.0035

    front = prism(glass(NOSE - 0.1, ARCH[0], 0.0, 0.07))
    rear = prism(glass(ARCH[1], REAR + 0.08, 0.07, 0.0))
    cut(whole, [("DIFFERENCE", prism(opening(-0.0012)))], "hull", "paint", skin, node="hull", sharp=60)
    wide = prism(opening(0.0012))
    split = prism([(-0.7655, -1), (-0.7655, 1), (-0.7635, 1), (-0.7635, -1)])
    cut(whole, [("INTERSECT", wide), ("DIFFERENCE", front), ("DIFFERENCE", rear), ("DIFFERENCE", split)], "frame", "paint", skin, node="frame", sharp=60, thick=0.004, side=-1)
    for pane, name in [(front, "front"), (rear, "rear")]:
        cut(whole, [("INTERSECT", wide), ("INTERSECT", pane)], name, "glass", skin, node="glass", sharp=60)


def fairing(wheel, ahead, behind, half, deep, fullest=0.42):
    """A streamlined cover, open below, for a wheel that sticks out of the belly half way."""
    x, y, z = wheel["middle"]
    r = wheel["radius"]
    rows = []
    for t in np.concatenate([[0.004], np.linspace(0, 1, 34)[1:-1], [0.996]]):
        aft = z - ahead + (ahead + behind) * t
        size = math.sqrt(math.sin(math.pi / 2 * t / fullest)) if t < fullest else math.cos(math.pi / 2 * (t - fullest) / (1 - fullest)) ** 0.9
        size = max(size, 0.02)
        belly = hull.ring(min(aft, hull.last))[1]
        wide, low = half * size ** 0.8, belly - deep * size
        high = belly + 0.05
        ring = [(wide * math.copysign(abs(math.cos(a)) ** 0.75, math.cos(a)), high + (low - high) * math.sin(a) ** 0.75, aft) for a in np.linspace(0, math.pi, 25)]
        rows.append(ring)
    whole = body(rows)
    gap = 0.25 * r + 0.012
    slot = prism([(z - r - 0.014, -2.0), (z + r + 0.014, -2.0), (z + r + 0.014, y + r), (z - r - 0.014, y + r)], half=gap)
    # Only what is outside the hull, without the face where they touch.
    cut(whole, [("DIFFERENCE", slot), ("DIFFERENCE", WHOLE)], "fairing", "paint", lambda p: p[2] > hull.last - 0.02 or hull.off(p) < -0.0015, node="hull", sharp=50)
    # Dark where the wheel goes in.
    rows = [[(s * gap, hull.point(min(aft, hull.last - 0.01), hull.angle(min(aft, hull.last - 0.01), -9.0) - 1e-3)[1] - 0.004, aft) for s in (-1, 0, 1)] for aft in np.linspace(z - r - 0.014, z + r + 0.014, 10)]
    sheet("well", rows, "rubber", node="hull", thick=0.002, side=0)


def outside_details():
    main, *others = hull.data["wheels"]
    fairing(main, 0.62, 0.74, 0.155, 0.095)
    for wheel in others:
        r = wheel["radius"]
        if wheel["middle"][2] < 0:
            fairing(wheel, 1.9 * r, 2.3 * r, 0.055 + 0.25 * r, 0.34 * r)
        else:
            fairing(wheel, 2.4 * r, 1.3 * r, 0.022 + 0.25 * r, 0.55 * r, fullest=0.55)

    # Behind the wing, its corner with the hull runs out in a spike.
    _, chord, lead, pitch = hull.data["wing"][0]
    high, slope = hull.data["rises"][0][1], math.tan(math.radians(pitch))
    out_at = [r for r in hull.data["rises"]]
    dihedral = (out_at[1][1] - out_at[0][1]) / (out_at[1][0] - out_at[0][0])
    start, end = lead + 0.50 * chord, lead + chord + 0.40
    for hand in (-1, 1):
        rows = []
        for aft in np.linspace(start, end, 34):
            s = (aft - lead) / chord
            q = min(s, 1.0)
            thick = 0.5 * 0.165 * chord * 5 * 2 * 0.5 * (0.2969 * math.sqrt(q) - 0.126 * q - 0.3516 * q * q + 0.2843 * q ** 3 - 0.1015 * q ** 4) * 1.24
            left = 1 - float(step(1.0, (end - lead) / chord, s))
            tall = max(thick, 0.0) + 0.016 * float(step(0.62, 1.0, s)) * left + 0.0008
            wide = (0.010 + 0.115 * float(step(0.50, 0.98, s))) * left ** 0.9 + 0.0008
            half = hull.half(aft, high)
            y = high + dihedral * half - slope * (min(s, 1.0 + 0.4 * (s - 1)) * chord) + 4 * 0.03 * q * (1 - q) * chord
            ring = []
            for a in np.linspace(-math.pi / 2, math.pi / 2, 15):
                up = tall * math.sin(a)
                ring.append((hand * (hull.half(aft, y + up) - 0.004 + wide * max(math.cos(a), 0) ** 1.6), y + up, aft))
            ring += [(hand * (half - 0.05), y + tall * u, aft) for u in (0.8, 0.0, -0.8)]
            rows.append(ring)
        sheet("spike", rows, "paint", node="hull", around=True, ends=True, sharp=70)

    # The name of the type, on both sides of the nose.
    font = str(pathlib.Path(__file__).resolve().parents[2] / "game/fonts/Barlow-SemiBold.ttf")
    for hand in (-1, 1):
        def place(along, up):
            aft = -2.235 + along if hand < 0 else -1.85 - along
            y = -0.128 + 0.035 * (aft + 2.235) + up
            a = hull.angle(aft, y)
            return hull.point(aft, a, -0.0012) * [hand, 1, 1]
        letters("TWIN III", font, 0.052, place, "trim", node="hull", lean=0.28, spaced=1.12)


outside()
outside_details()
things = join()
if set(things) != {"hull", "frame", "glass"}:
    sys.exit(f"wrong parts: {sorted(things)}")
for part, thing in things.items():
    print("outside", part, len(thing.data.polygons))
save(said[1])
