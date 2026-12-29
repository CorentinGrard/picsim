"""The Grob G 103 C Twin III: hull, canopies and both cockpits. See build.py.

Sources. Hull: the data that the simulation flies, measured on the drawing in the test report of R. H. Johnson. Panels, holes and
places of the controls: the drawings to scale and the pictures in the flight manual of the Twin II, pages 17 to 20, whose cockpit
is closely related. Canopies, colours, cowl and compass: photographs of Twin IIIs on Wikimedia Commons (see README.md here).
Depths, seats and everything behind the panel are estimated.
"""
import math
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).parent))
sys.dont_write_bytecode = True
import bpy  # noqa: E402

from forms import (STILL, Hull, board, body, box, colours, cut, even, grown, join, letters, light, mark, pivots, prism, rounded, save, sheet, smooth,  # noqa: E402
                   solid, step, tube, turned, turning)

said = sys.argv[sys.argv.index("--") + 1:]
hull = Hull(said[0])
DRAFT = "--draft" in said
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.context.scene.world = bpy.data.worlds.new("sky")

colours.update(
    paint=(0.80, 0.80, 0.79), lining=(0.075, 0.077, 0.08), gelcoat=(0.55, 0.55, 0.53), cowl=(0.022, 0.022, 0.024), panel=(0.10, 0.104, 0.11),
    fabric=(0.42, 0.055, 0.025), leather=(0.03, 0.028, 0.027), rubber=(0.015, 0.015, 0.016), metal=(0.55, 0.56, 0.57), white=(0.75, 0.75, 0.73),
    black=(0.018, 0.018, 0.02), blue=(0.02, 0.12, 0.50), green=(0.03, 0.38, 0.12), yellow=(0.85, 0.60, 0.02), red=(0.60, 0.03, 0.02),
    webbing=(0.05, 0.075, 0.15), skin=(0.35, 0.17, 0.10), hat=(0.6, 0.6, 0.55), jeans=(0.045, 0.07, 0.14), shirt=(0.30, 0.34, 0.38), shoe=(0.07, 0.05, 0.04), glass=(0.8, 0.8, 0.8), trim=(0.6, 0.05, 0.04))


# --- Edge of the canopies ----------------------------------------------------------------------------------------

EDGE = np.array(hull.data["glass"])
_z = np.arange(-2.4, 0.9, 0.002)
_first = EDGE[0, 1] + (EDGE[1, 1] - EDGE[0, 1]) / (EDGE[1, 0] - EDGE[0, 0]) * (_z - EDGE[0, 0])
_last = EDGE[-1, 1] + (EDGE[-1, 1] - EDGE[-2, 1]) / (EDGE[-1, 0] - EDGE[-2, 0]) * (_z - EDGE[-1, 0])
_y = np.where(_z < EDGE[0, 0], _first, np.where(_z > EDGE[-1, 0], _last, np.interp(_z, EDGE[:, 0], EDGE[:, 1])))
_w = 1 + np.cos(np.linspace(-math.pi, math.pi, 111))
_y = np.convolve(np.pad(_y, 55, mode="edge"), _w / _w.sum(), "valid")
NOSE, REAR = EDGE[0, 0], EDGE[-1, 0]
#: Between the two panes of glass, where their frames meet.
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


def rim():
    """Along the edge of the opening, from the right rear over the nose to the left rear: points, outwards, and up along the skin."""
    side = []
    for aft in np.concatenate([np.arange(0.27, NOSE + 0.12, -0.012), NOSE + 0.12 * np.linspace(1, 0, 26) ** 2]):
        top = hull.ring(aft)[0]
        angle = hull.angle(aft, min(sill(aft), top))
        side.append(hull.point(aft, angle))
    side = np.array(side)
    side[-1, 0] = 0.0
    path = even(np.vstack([side, side[-2::-1] * [-1, 1, 1]]), 280)
    out, along = [], np.gradient(path, axis=0)
    for p, t in zip(path, along):
        n = hull.outwards(p[2], hull.angle(p[2], p[1])) * [1 if p[0] >= 0 else -1, 1, 1]
        t = t / np.linalg.norm(t)
        up = np.cross(n, t)
        up /= np.linalg.norm(up)
        out.append((p, n, up if up[1] > 0 or p[2] < NOSE + 0.05 and up[2] > 0 else -up))
    return out


RIM = rim()


def along_rim(name, profile, look, part=slice(None), **more):
    """`profile`: how far into the cockpit, and up along the skin."""
    sheet(name, [[p - n * a + up * b for a, b in profile] for p, n, up in RIM[part]], look, around=True, ends=True, **more)


# --- Outside ---------------------------------------------------------------------------------------------------------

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
    sheet("well", rows, "rubber", thick=0.002, side=0)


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


# --- Inside of the hull ------------------------------------------------------------------------------------------------

def lining():
    rows = []
    for aft in np.concatenate([np.linspace(-2.33, NOSE, 10), np.linspace(NOSE + 0.01, 0.27, 64)]):
        edge = hull.angle(aft, sill(aft)) if aft > NOSE else math.pi / 2
        rows.append([hull.point(aft, a, 0.014) for a in np.linspace(math.pi - edge, math.tau + edge, 44)])
    sheet("lining", rows, "lining", thick=0.003, side=0)
    for aft in (-2.32, 0.262):
        ring = [hull.point(aft, a, 0.016) for a in np.linspace(0, math.tau, 48, endpoint=False)]
        if aft > 0:
            ring = [p for p in ring if p[1] < 0.42]
        solid("wall", [*ring, *[p + np.array([0, 0, 0.004]) for p in ring]],
              [tuple(range(len(ring))), tuple(range(len(ring), 2 * len(ring))), *[(k, (k + 1) % len(ring), (k + 1) % len(ring) + len(ring), k + len(ring)) for k in range(len(ring))]], "lining")
    # What the canopies close on, its seal, and their own frame.
    along_rim("ledge", [(0.003, 0.001), (0.003, -0.030), (0.010, -0.034), (0.034, -0.034), (0.041, -0.028), (0.043, -0.018), (0.040, -0.004), (0.033, 0.001)], "black")
    along_rim("seal", [(0.013 + 0.0045 * math.cos(a), 0.003 + 0.0045 * math.sin(a)) for a in np.linspace(0, math.tau, 8, endpoint=False)], "rubber")
    along_rim("frame inside", [(0.004, 0.008), (0.004, 0.053), (0.008, 0.055), (0.013, 0.052), (0.024, 0.024), (0.026, 0.014), (0.022, 0.008)], "black", part=slice(4, -4))
    for a, b in [(ARCH[0] - 0.008, -0.767), (-0.762, ARCH[1] + 0.008)]:
        rows = []
        for aft, deep in [(a, 0.004), (a, 0.010), (a + 0.010, 0.022), (b - 0.010, 0.022), (b, 0.010), (b, 0.004)]:
            edge = hull.angle(aft, sill(aft) + 0.01)
            rows.append([hull.point(aft, t, deep) for t in np.linspace(edge, math.pi - edge, 64)])
        sheet("arch", rows, "black", sharp=30, thick=0.002, side=0)


# --- Seats ---------------------------------------------------------------------------------------------------------------

SEAT = [(-1.500, -0.350), (-1.532, -0.305), (-1.528, -0.262), (-1.490, -0.243), (-1.400, -0.262), (-1.290, -0.322), (-1.190, -0.372), (-1.100, -0.378),
        (-1.020, -0.336), (-0.965, -0.240), (-0.930, -0.120), (-0.900, 0.000), (-0.873, 0.120), (-0.852, 0.225)]
SLOT = 0.056
#: How far a pedal moves each way: PEDALS in model_cockpit.gd.
TRAVEL = 0.040


def seat(back, up, name, top=0.225):
    """The shell, with raised sides and a slot for the stick, and its cushions."""
    line = np.array([p for p in SEAT if p[1] <= top]) + [back, up]
    spine = smooth(line, 60)
    along = np.gradient(spine, axis=0)
    along /= np.linalg.norm(along, axis=1)[:, None]
    normal = np.stack([along[:, 1], -along[:, 0]], axis=1)
    normal *= np.sign(normal[:, 1] + 1e-3 - 2 * (along[:, 1] > 0.9) * normal[:, 0])[:, None]
    for i in range(len(normal)):
        if normal[i].dot([-0.5, 0.86]) < 0:
            normal[i] *= -1

    def point(i, t, lift=0.0):
        """`t`: from the middle, 0, to the wall, 1."""
        z, y = spine[i]
        rise = 0.105 * step(0.58, 1.0, abs(t)) ** 1.4 * step(0, 10, i)
        at = np.array([z, y]) + normal[i] * (rise + lift)
        room = hull.half(at[0], at[1], 0.022)
        # Shoulders of the back: rounded, lower at the sides.
        falls = 0.085 * step(0.50, 1.0, abs(t)) * step(len(spine) - 17, len(spine) - 1, i)
        at = at - along[i] * falls
        return np.array([t * room * (1 - 0.6 * falls), at[1], at[0]])

    def column(i, x):
        return point(i, x / max(hull.half(spine[i][0], spine[i][1], 0.022), 0.05))

    last = int(np.argmin(np.abs(spine[:, 0] - (-1.300 + back)) + (spine[:, 1] > -0.2 + up) * 9))
    for hand in (-1, 1):
        rows = []
        for i in range(len(spine)):
            near = abs(column(i, SLOT)[0]) / max(hull.half(*spine[i], 0.022), 0.05)
            rows.append([point(i, hand * t) for t in np.linspace(near, 1, 15)])
        sheet(name + " side", rows, "gelcoat", thick=0.005, side=0, sharp=50)
    sheet(name + " middle", [[column(i, x) for x in np.linspace(-SLOT, SLOT, 7)] for i in range(last, len(spine))], "gelcoat", thick=0.005, side=0, sharp=50)
    # Walls of the slot, down to the floor, and a soft edge around it.
    for hand in (-1, 1):
        tube(name + " slot edge", [column(i, SLOT) * [hand, 1, 1] + [0, 0.002, 0] for i in range(0, last + 1)], 0.0052, "rubber", sides=8)
        sheet(name + " slot", [[(hand * SLOT, column(i, SLOT)[1], spine[i][0]), (hand * SLOT, -0.425 + up, spine[i][0])] for i in range(2, last + 1)], "leather", thick=0.004, side=0)
    sheet(name + " slot end", [[(x, y, spine[last][0]) for x in (-SLOT, SLOT)] for y in (column(last, SLOT)[1], -0.425 + up)], "leather", thick=0.004, side=0)

    def cushion(label, z0, z1, half, deep, seams, part):
        chosen = [i for i in range(len(spine)) if part(spine[i]) and i >= last]
        n = len(chosen)
        above, below = [], []
        for j, i in enumerate(chosen):
            s = j / (n - 1)
            end = min(1.0, 4 * (1 - (1 - min(s, 1 - s) * 9) ** 2) ** 0.5 / 4) if min(s, 1 - s) < 1 / 9 else 1.0
            quilt = 0.72 + 0.28 * abs(math.sin(math.pi * s * seams)) ** 0.35
            ring, low = [], []
            for x in np.linspace(-1, 1, 25):
                side = math.sqrt(max(1 - abs(x) ** 7, 0.0))
                fold = 1 - 0.20 * math.exp(-((abs(x) - 0.60) / 0.035) ** 2)
                room = max(hull.half(*spine[i], 0.022), 0.05)
                ring.append(point(i, x * half / room, 0.006 + deep * end * side * quilt * fold))
                low.append(point(i, x * half / room, 0.004))
            above.append(ring)
            below.append(low)
        rows = [np.vstack([a, b[::-1]]) for a, b in zip(above, below)]
        sheet(label, rows, "fabric", around=True, ends=True, sharp=70)

    cushion(name + " cushion", 0, 0, 0.185, 0.042, 3, lambda p: p[1] < -0.285 + up)
    cushion(name + " back", 0, 0, 0.190, 0.052, 5, lambda p: -0.26 + up < p[1] < min(top, 0.205) + up - 0.015)


def head_rest(back, up):
    at = np.array([0.0, 0.330 + up, -0.835 + back])
    lean = turning((-14, 0, 0))
    rows = []
    for t in np.linspace(-1, 1, 21):
        fat = (1 - abs(t) ** 4) ** 0.35 if abs(t) < 1 else 0.02
        ring = []
        for a in np.linspace(0, math.tau, 28, endpoint=False):
            c, s = math.cos(a), math.sin(a)
            ring.append(at + lean @ np.array([t * 0.105, 0.062 * fat * math.copysign(abs(s) ** 0.6, s), 0.028 * fat * math.copysign(abs(c) ** 0.6, c)]))
        rows.append(ring)
    sheet("head rest", rows, "fabric", around=True, ends=True, sharp=80)
    for x in (-0.05, 0.05):
        tube("head rest post", [at + [x, -0.03, 0.01], at + [x, -0.12, 0.012]], 0.006, "metal", sides=10)


# --- Panels ---------------------------------------------------------------------------------------------------------------

#: Half the outline of each board, and its holes, millimetres from the middle and down from the top, as drawn in the manual.
#: Holes: name, then x, y and diameter, or x, y, width and height.
FRONT = {
    "outline": [(0, 0), (45, 0), (78, 1), (103, 7), (122, 19), (135, 37), (142, 62), (142.5, 92), (139, 124), (131, 158), (117, 190), (97, 215), (76, 230), (62, 239)],
    "neck": 59.5, "foot": 383, "top": (0.150, -1.680), "lean": 12.0,
    "holes": [("2", 0, 58, 80), ("3", -86, 75, 80), ("4", 87, 75, 80), ("5", -74, 167, 80), ("6", 75, 167, 80), ("8", 0, 135, 57), ("9", 0, 203, 52),
              ("7", 0, 344, 57), ("10", 0, 276, 80, 59)],
    # The same board, cut for a flight computer with an upright screen of 5 inches. Estimated: the upper dials move up and
    # the lower ones outwards, as far as the rings of smaller instruments allow, which reach 6 mm over the holes. The slip ball goes below, and places
    # 2 and 9 make room.
    "beside": [("3", -86, 70, 80), ("4", 86, 70, 80), ("5", -78, 162, 80), ("6", 78, 162, 80), ("8", 0, 203, 57),
               ("7", 0, 344, 57), ("10", 0, 276, 80, 59), ("arm", 0, 78, 70, 115)]}
BACK = {
    "outline": [(0, 0), (40, 1.5), (75, 7), (105, 17), (126, 32), (136, 52), (137.5, 74), (133, 98), (120, 122), (99, 143), (76, 157), (62, 164)],
    "neck": 60, "foot": 368, "top": (0.215, -0.585), "lean": 12.0,
    "holes": [("1", 0, 49, 80), ("2", -86, 69, 80), ("3", 86, 69, 80), ("5", 0, 126, 57), ("4", 0, 226, 80), ("6", 0, 316, 57)]}


def panel(kind, plan):
    lean = math.radians(plan["lean"])
    top = np.array([0, *plan["top"]])
    right, up, out = np.array([1.0, 0, 0]), np.array([0, math.cos(lean), -math.sin(lean)]), np.array([0, math.sin(lean), math.cos(lean)])

    def place(x, y, z=0.0):
        return top + right * x + up * y + out * z

    half = smooth(np.array(plan["outline"]) * [1, 1], 40)
    half = np.vstack([half, [plan["neck"], half[-1][1] + 6], [plan["neck"], plan["foot"] - 8], [plan["neck"] - 2.5, plan["foot"] - 2], [plan["neck"] - 8, plan["foot"]]]) / 1000
    ring = [(x, -y) for x, y in half] + [(-x, -y) for x, y in half[:0:-1]]
    # A board that can be changed for another is a part of its own, and so are its holes.
    for cut_for, node in [("holes", "front_board" if "beside" in plan else STILL), ("beside", "front_board_beside")]:
        holes = []
        for name, x, y, *size in plan.get(cut_for, []):
            x, y = x / 1000, -y / 1000
            spot = np.eye(4)
            spot[:3, 0], spot[:3, 1], spot[:3, 2], spot[:3, 3] = right, up, out, place(x, y, 0.0015)
            if len(size) == 1:
                holes.append((x, y, size[0] / 2000 + 0.0006))
            else:
                holes.append((x, y, size[0] / 1000, size[1] / 1000, 0.003))
            mark(f"{cut_for.removesuffix('s')}_{kind.lower()}_{name}_{'x'.join(str(s) for s in size)}", spot)
        if holes:
            board(f"{kind} board", ring, holes, 0.003, place, "panel", node=node)
    # A cowl over the dials, with a rounded lip, that runs forward and gets smaller.
    upper = np.array([p for p in half if p[1] < (0.128 if kind == "Front" else 0.090)])
    arc = even(np.vstack([upper[::-1] * [-1, -1], upper[1:] * [1, -1]]), 61)
    along = np.gradient(arc, axis=0)
    away = np.stack([-along[:, 1], along[:, 0]], axis=1)
    away /= np.linalg.norm(away, axis=1)[:, None]
    rows = []
    for grow, z in [(0.004, -0.004), (0.004, 0.030), (0.006, 0.036), (0.010, 0.038), (0.0135, 0.035), (0.015, 0.028), (0.015, 0.0)]:
        rows.append([place(*(p + a * grow), z) for p, a in zip(arc, away)])
    start = np.array([place(*(p + a * 0.015)) for p, a in zip(arc, away)])
    if kind == "Front":
        far = np.array([[0.118 * math.sin(a) * (1 + 0.12 * abs(math.sin(a))), 0.082 + 0.082 * math.cos(a), -1.925] for a in np.linspace(-1.75, 1.75, 61)])
    else:
        far = np.array([[0.135 * math.sin(a) * (1 + 0.15 * abs(math.sin(a))), 0.10 + 0.135 * math.cos(a), -0.835] for a in np.linspace(-1.75, 1.75, 61)])
    for t in np.linspace(0, 1, 16)[1:]:
        s = float(t * t * (1.4 - 0.4 * t))
        row = start * (1 - s) + far * s
        row[:, 2] = start[:, 2] * (1 - t) + far[:, 2] * t
        rows.append(row)
    sheet(f"{kind} cowl", rows, "cowl", sharp=60)
    # Dark behind the dials, and the foot down to the floor.
    foot = plan["foot"] / 1000
    for x in (-1, 1):
        sheet(f"{kind} foot", [[place(x * (plan["neck"] / 1000 - 0.002), -y, z) for y in np.linspace(0.225 if kind == "Front" else 0.150, foot, 6)] for z in (-0.001, -0.085)], "panel", thick=0.002, side=0)
    middle = (half[:, 1].max()) / 2
    box(f"{kind} back", (0.250, 0.190, 0.004), place(0, -0.110, -0.070), "black", turned=(-plan["lean"], 0, 0))
    box(f"{kind} foot back", (0.116, foot - 0.2, 0.004), place(0, -(foot + 0.2) / 2, -0.070), "black", turned=(-plan["lean"], 0, 0))
    # Screws of the board.
    upper, lower = ((0.118, 0.030), (0.088, 0.215)) if kind == "Front" else ((0.112, 0.026), (0.099, 0.128))
    for x, y in [(side * x, y) for x, y in (upper, lower, (0.052, foot - 0.012)) for side in (-1, 1)]:
        turned(f"{kind} screw", [(0.0, -0.001), (0.0042, -0.001), (0.0042, 0.0012), (0.0034, 0.0022), (0.0, 0.0026)], place(x, -y, 0.0015), out, "metal", sides=14)
    return place, out


def front_extras(place, out):
    # Ventilation at the top left, distance of the pedals at the top right: knobs on the board.
    for x, look in [(-0.1265, "black"), (0.1265, "black")]:
        turned("knob", [(0.004, 0), (0.004, 0.006), (0.0085, 0.007), (0.0095, 0.010), (0.0095, 0.016), (0.0080, 0.0185), (0.0, 0.019)], place(x, -0.1215, 0.0015), out, look, sides=24)
    # Release of the cable: yellow, at the foot of the board.
    at = place(-0.082, -0.318, 0.004)
    pivots["release"] = at
    box("release plate", (0.046, 0.052, 0.003), place(-0.080, -0.318, 0.0), "panel", turned=(-12, 0, 0), bevel=0.001)
    turned("release ring", [(0.0185, 0.0), (0.0185, 0.0012), (0.0105, 0.0012), (0.0105, 0.0)], place(-0.082, -0.318, 0.0015), out, "white", sides=36)
    turned("release rod", [(0.0032, -0.10), (0.0032, 0.022)], at, out, "metal", node="release", sides=12)
    turned("release knob", [(0.006, 0.016), (0.0135, 0.022), (0.0170, 0.030), (0.0165, 0.039), (0.0110, 0.046), (0.0, 0.048)], at, out, "yellow", node="release", sides=28)
    # Ball compass on its foot.
    foot = np.array([0, 0.166, -1.765])
    turned("compass foot", [(0.026, -0.006), (0.024, 0.002), (0.011, 0.006), (0.009, 0.020)], foot, (0, 1, 0), "black", sides=28)
    middle = foot + [0, 0.047, 0]
    ball, ring = 0.036, []
    for a in np.linspace(0.62, math.pi, 22):
        ring.append((ball * math.sin(a), -ball * math.cos(a)))
    look = np.array([0, 0.18, 1.0]) / math.hypot(0.18, 1)
    outer = [(r, -h) for r, h in ring]
    turned("compass cup", [(0.0, -0.0335), *[(r * 0.93, h * 0.93) for r, h in outer[-2:0:-1]], (0.0205, 0.0265), (0.0200, 0.0285), (0.0212, 0.0302), *outer], middle, look, "black", sides=40, ends=False)
    box("compass mark", (0.0011, 0.030, 0.0008), middle + look * 0.0292, "red", turned=(-math.degrees(math.atan(0.18)), 0, 0), bevel=0)
    spot = np.eye(4)
    spot[:3, 3] = middle
    mark("compass", spot)


# --- Controls -------------------------------------------------------------------------------------------------------------

def stick(back, up, node):
    pivot = np.array([0, -0.395 + up, -1.395 + back])
    pivots[node] = pivot
    tube("stick", [pivot, pivot + [0, 0.10, 0.004], pivot + [0, 0.19, 0.012], pivot + [0, 0.270, 0.034]], 0.0105, "metal", node=node, count=20)
    path = smooth([pivot + [0, 0.225, 0.020], pivot + [0, 0.275, 0.036], pivot + [0, 0.318, 0.046], pivot + [0, 0.352, 0.048]], 40)
    # A grip with room for four fingers.
    swell = [0.0165 + 0.0022 * math.sin(t * 8 * math.pi) * (0.12 < t < 0.88) + 0.004 * float(step(0.86, 1.0, t)) - 0.004 * float(step(0.06, 0.0, t)) for t in np.linspace(0, 1, 40)]
    tube("grip", path, swell, "rubber", node=node, sides=24, bevel=0.003)
    turned("talk button", [(0.0085, -0.002), (0.0085, 0.002), (0.0065, 0.0045), (0.0, 0.005)], path[-1] + [0, 0.001, -0.002], (0, 1, -0.05), "red", node=node, sides=20)
    # A leather boot around its foot, that leans with it. It starts lower than one sees, so that no gap opens.
    rows = [[(0.052 * math.cos(a), -0.385 + up, -1.392 + back + 0.085 * math.sin(a)) for a in np.linspace(0, math.tau, 40, endpoint=False)]]
    for i in range(29):
        t = i / 28
        fold = 0.0045 * math.sin(t * 8 * math.pi)
        wide, long = 0.052 * (1 - t) + 0.015 * t + fold, 0.085 * (1 - t) + 0.015 * t + fold
        rows.append([(wide * math.cos(a), -0.352 + up + 0.090 * t, -1.392 + back + 0.006 * t + long * math.sin(a)) for a in np.linspace(0, math.tau, 40, endpoint=False)])
    sheet("boot", rows, "leather", node=node, around=True, ends=True, sharp=80)


def pedals(back, up, node, reach):
    for hand, side in [(-1, "left"), (1, "right")]:
        name = f"{node}_{side}"
        foot = np.array([hand * 0.058, -0.330 + up, reach + back])
        pivots[name] = foot
        path = [foot, foot + [0, 0.10, 0.004], foot + [0, 0.196, 0.010], foot + [hand * 0.018, 0.214, 0.011], foot + [hand * 0.100, 0.214, 0.011]]
        tube("pedal", path, 0.0105, "white", node=name, count=44)
        tube("heel loop", [foot + [hand * 0.085, 0.205, 0.012], foot + [hand * 0.088, 0.10, -0.012], foot + [hand * 0.040, 0.030, -0.018], foot], 0.004, "black", node=name, count=24, sides=8)


def side_controls(back, up, prefix):
    """Airbrakes and trim on the left, emergency release of the canopy on both sides."""
    def wall(aft, high, inside):
        return hull.half(aft, high, 0.016) - inside

    # Airbrakes: a blue grip that hangs from a rod under the edge. It is pulled back to open them.
    aft, high = -1.555 + back, sill(-1.50 + back) - 0.070
    x = -wall(aft + 0.1, high, 0.040)
    pivots[prefix + "brake"] = np.array([x, high, aft])
    tube("brake rod", [(x - 0.004, high, aft - 0.16), (x, high, aft + 0.012)], 0.0065, "metal", node=prefix + "brake", sides=14)
    tube("brake arm", [(x, high, aft), (x + 0.010, high - 0.012, aft + 0.004)], 0.008, "blue", node=prefix + "brake", sides=14)
    tube("brake grip", [(x + 0.010, high + 0.012, aft - 0.008), (x + 0.013, high - 0.020, aft + 0.006), (x + 0.014, high - 0.060, aft + 0.022), (x + 0.014, high - 0.096, aft + 0.036)],
         [0.0120, 0.0148, 0.0140, 0.0160], "blue", node=prefix + "brake", count=26, sides=20, bevel=0.003)
    box("brake guide", (0.026, 0.030, 0.045), (x - 0.010, high, aft - 0.030), "black", bevel=0.004)
    box("brake guide", (0.022, 0.026, 0.035), (x - 0.008, high, aft - 0.115), "black", bevel=0.004)

    # Trim: a small green grip in a slot.
    aft, high = -1.330 + back, -0.115 + up
    x = -wall(aft, high, 0.012)
    plate = [(aft - 0.075, high), (aft + 0.075, high)]
    for a in (-0.070, 0.070):
        pass
    rail = [np.array([-wall(z, high + d, 0.004), high + d, z]) for d in (-0.017, 0.017) for z in np.linspace(plate[0][0], plate[1][0], 8)]
    sheet("trim plate", [rail[:8], rail[8:]], "panel", thick=0.004, side=0, bevel=0.001)
    slot = [np.array([-wall(z, high + d, 0.0075), high + d, z]) for d in (-0.0035, 0.0035) for z in np.linspace(aft - 0.058, aft + 0.058, 8)]
    sheet("trim slot", [slot[:8], slot[8:]], "rubber", thick=0.002, side=0)
    pivots[prefix + "trim"] = np.array([x, high, aft])
    tube("trim arm", [(x - 0.004, high, aft), (x + 0.024, high + 0.004, aft)], 0.0040, "metal", node=prefix + "trim", sides=12)
    turned("trim knob", [(0.0060, 0.0), (0.0105, 0.004), (0.0125, 0.012), (0.0115, 0.021), (0.0060, 0.026), (0.0, 0.027)], (x + 0.018, high + 0.003, aft), (1, 0.14, 0), "green", node=prefix + "trim", sides=24)

    # Canopy, in an emergency: red, on both sides.
    for hand in (-1, 1):
        aft = (-1.225 if hand < 0 else -1.42) + back
        high = sill(aft) - 0.062
        x = hand * wall(aft, high, 0.014)
        box("jettison base", (0.012, 0.030, 0.050), (x, high, aft), "black", bevel=0.003)
        tube("jettison grip", [(x - hand * 0.004, high, aft - 0.012), (x - hand * 0.022, high, aft - 0.012), (x - hand * 0.028, high, aft - 0.004), (x - hand * 0.028, high, aft + 0.066)],
             [0.005, 0.006, 0.0075, 0.0085], "red", count=26, sides=16)


def plate():
    """Speeds and weights, on the right wall."""
    aft, high = -1.30, -0.125
    at = hull.point(aft, hull.angle(aft, high), 0.020)
    n = -hull.outwards(aft, hull.angle(aft, high))
    x = np.array([0, 0, 1.0])
    x -= n * x.dot(n)
    x /= np.linalg.norm(x)
    spot = np.eye(4)
    spot[:3, 0], spot[:3, 1], spot[:3, 2], spot[:3, 3] = x, np.cross(n, x), n, at
    mark("plate", spot)


def pockets(back, up):
    for hand in (-1, 1):
        rows = []
        for t in np.linspace(0, 1, 26):
            aft = -1.19 + 0.21 * t + back
            row = []
            for s in np.linspace(0, 1, 18):
                high = -0.235 + 0.165 * s + up + 0.008 * math.sin(math.pi * t)
                bulge = 0.026 * math.sin(math.pi * t) ** 0.6 * math.sin(math.pi * min(s * 0.62 + 0.05, 1)) ** 0.8
                row.append((hand * (hull.half(aft, high, 0.018) - bulge), high, aft))
            rows.append(row)
        sheet("pocket", rows, "leather", thick=0.003, side=0, sharp=70)
        tube("pocket edge", [np.array(r[-1]) + [-hand * 0.001, 0.001, 0] for r in rows], 0.0042, "webbing", sides=10)


# --- The pilot whose eyes are used ---------------------------------------------------------------------------------------------

def pilot():
    node = "body"

    def cloth(amount, seed):
        rng = np.random.default_rng(seed)
        waves = [(rng.uniform(6, 26), rng.integers(1, 5), rng.uniform(0, 6), rng.uniform(0.3, 1)) for _ in range(9)]
        return lambda s, a: amount * sum(w * math.sin(f * s * 2 + k * a + p) for f, k, p, w in waves) / 4

    for hand, side in [(-1, "left"), (1, "right")]:
        hip, knee, ankle = (np.array([hand * x, y, z]) for x, y, z in [(0.088, -0.262, -1.110), (0.150, -0.112, -1.535), (0.104, -0.242, -1.845)])
        pivots["thigh_" + side], pivots["shin_" + side], pivots["shoe_" + side] = hip, knee, ankle
        folds, more = cloth(0.0040, 3 + hand), cloth(0.0040, 9 + hand)
        tube("thigh", [hip, (hand * 0.114, -0.203, -1.270), (hand * 0.138, -0.142, -1.420), knee], [0.088, 0.083, 0.071, 0.0615], "jeans", node="thigh_" + side, count=60, sides=36,
             dents=lambda s, a: folds(s, a) * (1 + 1.5 * float(step(0.72, 1.0, s))) * (1 - float(step(0.93, 1.0, s))), domes=True, sharp=80)
        tube("shin", [knee, (hand * 0.146, -0.140, -1.640), (hand * 0.126, -0.194, -1.750), ankle], [0.0610, 0.0565, 0.0505, 0.0480], "jeans", node="shin_" + side, count=50, sides=36,
             dents=lambda s, a: more(s, a) * (1 + 1.4 * float(step(0.75, 1.0, s))) * float(step(0.0, 0.10, s)), domes=True, sharp=80)
        rows = []
        # A shoe: heel, instep, toes.
        heel = np.array([hand * 0.102, -0.304, -1.855])
        lean = turning((46, hand * 3, 0))
        for t in np.linspace(0, 1, 26):
            wide = 0.030 + 0.016 * math.sin(math.pi * min(t * 0.95 + 0.05, 1)) + 0.008 * float(step(0.5, 0.8, t))
            wide *= math.sqrt(max(1 - max((t - 0.86) / 0.14, 0) ** 2, 0.02)) * math.sqrt(max(1 - max((0.08 - t) / 0.08, 0) ** 2, 0.05))
            tall = 0.092 * (1 - t) ** 0.8 + 0.045 * t ** 0.5 * (1 - 0.35 * t)
            ring = []
            for a in np.linspace(0, math.tau, 24, endpoint=False):
                c, s = math.cos(a), math.sin(a)
                ring.append(heel + lean @ np.array([wide * math.copysign(abs(c) ** 0.8, c), tall * (0.5 + 0.5 * math.copysign(abs(s) ** 0.7, s)), 0.045 - 0.262 * t]))
            rows.append(ring)
        sheet("shoe", rows, "shoe", node="shoe_" + side, around=True, ends=True, sharp=70)
    # Chest and belly.
    folds = cloth(0.004, 11)
    rows = []
    spine = smooth([(0, -0.275, -1.120), (0, -0.215, -1.085), (0, -0.120, -1.045), (0, -0.010, -1.010), (0, 0.080, -0.985), (0, 0.150, -0.965)], 40)
    for i, p in enumerate(spine):
        s = i / 39
        wide = np.interp(s, [0, 0.2, 0.55, 0.8, 1], [0.165, 0.160, 0.170, 0.185, 0.150])
        deep = np.interp(s, [0, 0.2, 0.55, 0.8, 1], [0.098, 0.106, 0.108, 0.100, 0.075])
        rows.append([p + np.array([math.cos(a) * wide, 0.28 * math.sin(a) * deep, -0.96 * math.sin(a) * deep]) * (1 + folds(s, a) / 0.09) for a in np.linspace(0, math.tau, 44, endpoint=False)])
    sheet("shirt", rows, "shirt", node=node, around=True, ends=True, sharp=80)
    # Straps that meet at a round buckle.
    buckle = np.array([0, -0.150, -1.181])

    def strap(points):
        path = smooth(points, 40)
        along = np.gradient(path, axis=0)
        along /= np.linalg.norm(along, axis=1)[:, None]
        rows = []
        for p, t in zip(path, along):
            out = p - np.array([p[0] * 0.2, p[1] - 0.06, -0.99])
            out -= t * out.dot(t)
            out /= np.linalg.norm(out)
            across = np.cross(t, out)
            p = p + out * 0.004
            rows.append([p + across * x + out * h for x, h in [(-0.022, 0), (-0.0215, 0.0016), (0.0215, 0.0016), (0.022, 0), (0.0215, -0.0016), (-0.0215, -0.0016)]])
        sheet("strap", rows, "webbing", node=node, around=True, ends=True, sharp=50)

    for hand in (-1, 1):
        strap([(hand * 0.088, 0.170, -0.985), (hand * 0.084, 0.115, -1.062), (hand * 0.066, 0.020, -1.112), (hand * 0.036, -0.080, -1.148), buckle + [hand * 0.014, 0.020, 0.004]])
        strap([(hand * 0.200, -0.300, -1.080), (hand * 0.176, -0.222, -1.120), (hand * 0.112, -0.176, -1.172), buckle + [hand * 0.024, -0.002, 0.002]])
    face = np.array([0, 0.42, -0.90])
    turned("buckle", [(0.030, -0.006), (0.033, 0.0), (0.032, 0.007), (0.027, 0.010), (0.018, 0.0105), (0.017, 0.013), (0.0, 0.014)], buckle, face, "metal", node=node, sides=36)


def fist(grip, turn, mirror, node):
    """A right hand around something upright whose middle is at `grip`. `turn`: 3 × 3; `mirror`: -1 makes it a left one."""
    def rel(*points):
        return [grip + turn @ (np.array(p) * [mirror, 1, 1]) for p in points]

    parts = [(rel((0.036, 0.024, 0.030), (0.036, 0.000, 0.028), (0.034, -0.026, 0.030)), [0.020, 0.023, 0.019], 1.25),
             (rel((0.042, 0.010, 0.002), (0.042, -0.012, 0.004)), [0.017, 0.016], 1.2),
             (rel((0.036, 0.000, 0.022), (0.044, -0.012, 0.062), (0.052, -0.020, 0.108)), [0.027, 0.0250, 0.0260], 0.88)]
    for up, size, reach in [(0.031, 0.0095, 0.0), (0.0105, 0.0100, 0.0015), (-0.0095, 0.0096, 0.0), (-0.0280, 0.0084, -0.003)]:
        r = 0.0285 + reach
        parts.append((rel((0.047, up + 0.002, 0.004), (0.042, up + 0.001, -0.020), (0.020, up, -r - 0.004), (-0.006, up - 0.001, -r - 0.003), (-0.025, up - 0.002, -0.016), (-0.026, up - 0.002, 0.004)),
                      [size * 1.12, size * 1.14, size * 1.06, size, size * 0.98, size * 0.82], 1.0))
    parts.append((rel((0.030, 0.022, 0.040), (0.012, 0.043, 0.036), (-0.010, 0.050, 0.022), (-0.022, 0.049, 0.002)), [0.015, 0.0135, 0.0112, 0.0092], 1.0))
    grown("hand", parts, "skin", node=node)
    pivots[node] = rel((0.050, -0.018, 0.092))[0]
    return pivots[node]


def arms():
    """Both arms bend at the elbow. The right hand holds the stick; the left one rests on the thigh, or holds the airbrakes."""
    def sleeve(name, path, radius, node, seed, cuff):
        rng = np.random.default_rng(seed)
        waves = [(rng.uniform(8, 24), rng.integers(1, 4), rng.uniform(0, 6)) for _ in range(6)]

        def folds(s, a):
            return 0.0010 * sum(math.sin(f * s * 2 + k * a + p) for f, k, p in waves) * (1.0 - 0.75 * float(step(0.75, 1.0, s))) * float(step(0.0, 0.12, s))
        path = smooth(path, 60)
        tube(name, path, np.interp(np.linspace(0, 1, 60), np.linspace(0, 1, len(radius)), radius), "shirt", node=node, sides=30, dents=folds, domes=not cuff, sharp=80)
        if cuff:
            # Over the end of the sleeve everywhere, even where that is wider.
            ends = np.interp(np.linspace(0, 1, 60), np.linspace(0, 1, len(radius)), radius)[-6:]
            tube("cuff", path[-6:] + (path[-1] - path[-6]) * 0.06, ends + 0.0030, "shirt", node=node, sides=30, bevel=0.0012)
            tube("elbow", [path[0], path[1]], radius[0], "shirt", node=node, sides=30, domes=True, sharp=80)

    wrist = fist(pivots["stick"] + np.array([0, 0.300, 0.043]), np.eye(3), 1, "hand")
    for hand, prefix, elbow, end, seed in [(1, "", np.array([0.232, -0.135, -1.035]), wrist, 5), (-1, "left_", np.array([-0.228, -0.130, -1.080]), None, 7)]:
        if end is None:
            palm = np.array([-0.146, -0.070, -1.420])
            end = palm + [-0.009, 0.002, 0.088]
        shoulder = np.array([hand * 0.178, 0.112, -0.958])
        pivots[prefix + "upper_arm"], pivots[prefix + "forearm"] = shoulder, elbow
        sleeve("forearm", [elbow, elbow * 0.58 + end * 0.42 + [hand * 0.006, 0.004, 0], end], [0.049, 0.045, 0.0345], prefix + "forearm", seed, True)
        sleeve("upper arm", [shoulder, shoulder * 0.55 + elbow * 0.45 + [hand * 0.010, 0, -0.004], elbow], [0.062, 0.057, 0.0495], prefix + "upper_arm", seed + 1, False)

    def lay(*points):
        return [palm + np.array(p) for p in points]

    parts = [(lay((0.006, 0.002, 0.034), (0.002, 0.005, 0.004), (0.000, 0.004, -0.024)), [0.026, 0.034, 0.036], 0.42),
             (lay((0.004, 0.004, 0.018), (-0.004, 0.004, 0.060), (-0.010, 0.002, 0.104)), [0.028, 0.0255, 0.0262], 0.80)]
    for x, size, long, bend in [(0.027, 0.0088, 0.062, 0.010), (0.009, 0.0094, 0.070, 0.002), (-0.009, 0.0090, 0.065, -0.004), (-0.026, 0.0078, 0.050, -0.010)]:
        y = -0.42 * (x / 0.071) ** 2 * 0.071
        parts.append((lay((x * 0.9, 0.006 + y * 0.6, -0.022), (x * 1.05 + bend * 0.3, 0.013 + y, -0.022 - long * 0.42), (x * 1.12 + bend * 0.6, 0.008 + y * 1.2, -0.022 - long * 0.78), (x * 1.15 + bend, 0.001 + y * 1.3, -0.022 - long * 1.05)),
                      [size * 1.15, size * 1.08, size, size * 0.82], 1.0))
    parts.append((lay((0.018, -0.002, 0.030), (0.038, -0.006, 0.012), (0.049, -0.013, -0.010), (0.052, -0.020, -0.028)), [0.015, 0.0125, 0.0108, 0.0085], 1.0))
    grown("left hand", parts, "skin", node="left_hand")
    pivots["left_hand"] = palm + np.array([-0.009, 0.002, 0.088])
    # Around the grip of the airbrakes, from behind.
    grip = pivots["brake"] + np.array([0.0135, -0.048, 0.018])
    fist(grip, turning((-14, 0, 0)) @ turning((0, 66, 0)), -1, "left_fist")


def head():
    """Seen from outside only."""
    node, at = "head", np.array([0, 0.338, -1.040])
    pivots[node] = at

    def rel(*points):
        return [at + np.array(p) for p in points]

    grown("head", [(rel((0, 0.026, 0.012), (0, 0.018, -0.004)), [0.078, 0.078], 1.10), (rel((0, 0.000, -0.018), (0, -0.040, -0.034)), [0.070, 0.054], 0.95),
                   (rel((0, -0.066, -0.052), (0, -0.074, -0.056)), [0.032, 0.030], 0.8), (rel((0, 0.012, -0.090), (0, -0.018, -0.104)), [0.009, 0.0125], 1.0),
                   (rel((0, -0.050, 0.020), (0, -0.170, 0.050)), [0.052, 0.058], 1.0),
                   *[(rel((x * 0.078, 0.016, 0.004), (x * 0.081, -0.018, 0.000)), [0.013, 0.010], 1.4) for x in (-1, 1)]], "skin", node=node, fine=0.0045, faces=2500)
    # A hat against the sun, and dark glasses.
    turned("hat", [(0.140, 0.034), (0.142, 0.037), (0.092, 0.052), (0.089, 0.060), (0.088, 0.092), (0.079, 0.114), (0.052, 0.124), (0.0, 0.126)], at + [0, 0, 0.004], (0, 1, -0.10), "hat", node=node, sides=48, sharp=60)
    turned("brim", [(0.140, 0.034), (0.090, 0.046), (0.0, 0.050)], at + [0, 0, 0.004], (0, 1, -0.10), "hat", node=node, sides=48, sharp=60)
    rows = [[at + [0.074 * math.sin(a), up, 0.012 - 0.098 * math.cos(a) - 0.004 * math.cos(2 * a)] for a in np.linspace(-1.25, 1.25, 30)] for up in (0.024, 0.010, -0.010)]
    sheet("glasses", rows, "black", node=node, thick=0.003, side=0)


# --- All of it --------------------------------------------------------------------------------------------------------------------

outside()
outside_details()
lining()
REACH = 1.075
PEDALS = -1.965
seat(0.0, 0.0, "front seat")
head_rest(0.0, 0.0)
seat(REACH, 0.030, "rear seat")
head_rest(REACH, 0.020)
front_extras(*panel("Front", FRONT))
panel("Back", BACK)
stick(0.0, 0.0, "stick")
stick(REACH - 0.02, 0.030, "rear_stick")
pedals(0.0, 0.0, "pedal", PEDALS)
pedals(REACH, 0.030, "rear_pedal", PEDALS)
side_controls(0.0, 0.0, "")
side_controls(REACH, 0.030, "rear_")
pockets(0.0, 0.0)
plate()
pilot()
arms()
head()

things = join()

# Nothing from inside may show outside, not even with the pedals or the airbrakes at the end of their way.
outside_ok = True
for name, thing in things.items():
    if name in ("hull", "frame", "glass", "head", STILL):
        continue
    points = np.empty(len(thing.data.vertices) * 3)
    thing.data.vertices.foreach_get("co", points)
    points = points.reshape(-1, 3) + np.array(thing.location)
    points = np.stack([points[:, 0], points[:, 2], -points[:, 1]], axis=1)
    moves = [(0, 0, 0)]
    if "pedal" in name or "shoe" in name:
        moves = [(0, 0, -TRAVEL), (0, 0, TRAVEL)]
    if name.endswith("brake"):
        moves += [(0.028, -0.012, 0.20)]
    for move in moves:
        for p in points[:: max(len(points) // 900, 1)] + np.array(move):
            if p[1] < sill(p[2]) and hull.off(p) < 0.004:
                print(f"STICKS OUT: {name} at {np.round(p, 3)}, {hull.off(p) * 1000:.0f} mm")
                outside_ok = False
                break
if not outside_ok:
    sys.exit(1)
inside = [thing for name, thing in things.items() if name not in ("hull", "frame", "glass")]
for part in ("hull", "frame", "glass"):
    print("outside", part, len(things[part].data.polygons))
things["glass"].hide_render = True
target = pathlib.Path(said[1])
light(inside, 1024 if DRAFT else 2048, 24 if DRAFT else 48, str(target.with_name(target.stem + "_light.png")),
      fleeting=[things[name] for name in ("left_hand", "left_fist", "left_forearm", "left_upper_arm")],
      instead={things["front_board_beside"]: things["front_board"]})
save(str(target))
