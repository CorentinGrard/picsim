"""Finds the shape of roofs from the heights of the survey.

A roof is the lowest of a few planes: one for a flat or leaning roof, two for a gable, three or four when it also
slopes at its ends. A building that no such roof explains is cut into parts, each with its own. Lengths are in metres.
"""
import math

import numpy as np

STEEPEST = 1.7              # metres up per metre: 60 degrees, as on old roofs of slate
STEEPEST_TILES = 0.8        # tiles would slide down; in the register around LFNL, 95% are below 0.73
STEEPEST_LEANING = 0.7      # a roof with one slope is never that steep: it is a step, or a tree
FLATTEST = 0.05             # less is as good as flat
# Square metres times square metres: how much better a shape must explain the heights than a flat one, and how much
# better two parts must do than one. The survey is not exact, and blurs.
LEANING, GABLE, SHIFTED, HIP, HALF_HIP, PART = 2.5, 1.5, 2.5, 2.0, 2.5, 5.0
MOST_PARTS = 12
NARROWEST, SMALLEST = 2.2, 7.0      # metres and square metres of a part
LOWEST = 1.5                # what is lower above the ground is beside the building
MOST_SAMPLES = 600          # are enough for any roof


def templates():
    """Every shape tried, for a slope of 1: its planes as slopes along both axes of the building, and what to multiply
    half its length and half its width with for their heights."""
    out = [("leaning", LEANING, [(1, 0, 0, 0)]), ("leaning", LEANING, [(0, 1, 0, 0)])]
    for turned in (False, True):        # the ridge runs along the first axis, or the second
        def plane(along, across, length, width):
            return (across, along, width, length) if turned else (along, across, length, width)
        for o in (0.0, -0.15, 0.15, -0.3, 0.3):
            out.append(("gable", SHIFTED if o else GABLE, [plane(0, 1, 0, -o), plane(0, -1, 0, o)]))
        sides, ends = [plane(0, 1, 0, 0), plane(0, -1, 0, 0)], [plane(1, 0, 1, -1), plane(-1, 0, 1, -1)]
        out += [("hip", HIP, sides + ends), ("hip", HALF_HIP, sides + ends[:1]), ("hip", HALF_HIP, sides + ends[1:])]
    return out


SHAPES = templates()
PLANES = np.array([(p * 4)[:4] for _, _, p in SHAPES], float).reshape(-1, 4)
PRICES = np.array([p for _, p, _ in SHAPES])
LONG, WIDE = (np.array([n == "hip" and i // 8 == k for i, (n, _, _) in enumerate(SHAPES, -2)]) for k in (0, 1))
MOST = np.array([STEEPEST_LEANING if n == "leaning" else STEEPEST for n, _, _ in SHAPES])
LEAST = np.where([n == "leaning" for n, _, _ in SHAPES], -MOST, 0)


def after(points):
    return np.concatenate([points[1:], points[:1]])


def area(p):
    x, y = p[:, 0], p[:, 1]
    q = after(p)
    return float(x @ q[:, 1] - y @ q[:, 0]) / 2


def main_axis(points):
    """The direction most walls follow, or are square to, as a unit vector."""
    side = after(points) - points
    length = np.hypot(side[:, 0], side[:, 1])
    turn = 4 * np.arctan2(side[:, 1], side[:, 0])
    angle = math.atan2(length @ np.sin(turn), length @ np.cos(turn)) / 4
    return math.cos(angle), math.sin(angle)


def within(points, x, y):
    """Which places are inside a shape, and how far each is from its edge."""
    a, d = points, after(points) - points
    ax, ay, dx, dy = a[:, :1], a[:, 1:], d[:, :1], d[:, 1:]
    px, py = x - ax, y - ay
    crosses = ((py < 0) != (py < dy)) & (px < dx * py / np.where(dy == 0, 1, dy))
    t = np.minimum(np.maximum((px * dx + py * dy) / np.maximum(dx * dx + dy * dy, 1e-9), 0), 1)
    px, py = px - t * dx, py - t * dy
    return np.bitwise_xor.reduce(crosses, 0), np.sqrt((px * px + py * py).min(0))


class Part:
    """A piece of a building: its outline, which of its sides are only cuts, and the survey over it."""

    def __init__(self, points, cut, survey, cell, steepest=STEEPEST):
        self.points, self.cut, self.cell, self.steepest = points, cut, cell, steepest
        self.area = abs(area(points))
        x, y, h = survey
        inside, away = within(points, x, y)
        self.survey = x[inside], y[inside], h[inside]
        # The survey blurs the edge of a roof.
        use = inside & (away > 0.6 * math.sqrt(cell))
        if use.sum() < 6:
            use = inside
        self.kind, self.planes, self.cost, self.error = "unknown", None, 0.0, 0.0
        x, y, h = x[use], y[use], h[use]
        if len(h) < 4:
            return
        self.solve(x, y, h)
        off = np.abs(h - self.height(x, y))
        near = off <= max(0.8, 3.7 * float(np.median(off)))
        # Boughs and chimneys above, holes below.
        missed = len(h) - int(near.sum())
        if 0 < missed < 0.25 * len(h):
            cost, error = self.cost, self.error
            self.solve(x[near], y[near], h[near])
            self.cost, self.error = min(cost, self.cost + 0.5 * missed * cell), error

    def solve(self, x, y, h):
        """Tries every shape along the two directions of the walls, and keeps the one that explains the heights best."""
        ax, ay = self.axis = main_axis(self.points)
        u, v = self.points @ (ax, ay), self.points @ (-ay, ax)
        low, high = (u.min(), v.min()), (u.max(), v.max())
        middle = (low[0] + high[0]) / 2, (low[1] + high[1]) / 2
        long, wide = max(high[0] - low[0], 0.1) / 2, max(high[1] - low[1], 0.1) / 2
        c = PLANES[:, 2] * long + PLANES[:, 3] * wide
        f = PLANES[:, :2] @ np.stack([x * ax + y * ay - middle[0], y * ax - x * ay - middle[1]]) + c[:, None]
        f = f.reshape(len(SHAPES), 4, -1).min(1)
        n = len(h)
        mean, means = h.sum() / n, f.sum(1) / n
        h, f = h - mean, f - means[:, None]
        spread, both, total = np.maximum((f * f).sum(1), 1e-9), f @ h, float(h @ h)
        slope = np.minimum(np.maximum(both / spread, LEAST), np.minimum(MOST, self.steepest))
        left = total + slope * (slope * spread - 2 * both)
        price = left * self.cell + PRICES
        # The ridge of a hip runs along its longer side.
        price[LONG if long < 0.95 * wide else WIDE if wide < 0.95 * long else slice(0, 0)] = np.inf
        best = int(price.argmin())
        if price[best] < total * self.cell and abs(slope[best]) > FLATTEST:
            self.kind = SHAPES[best][0]
            k, base, left = float(slope[best]), float(mean - slope[best] * means[best]), float(left[best])
            chosen = range(best * 4, best * 4 + len(SHAPES[best][2]))
            planes = [(PLANES[i, 0], PLANES[i, 1], c[i]) for i in chosen]
            self.cost = float(price[best])
        else:
            self.kind, k, base, left, planes = "flat", 0.0, float(mean + np.median(h)), total, [(0.0, 0.0, 0.0)]
            self.cost = total * self.cell
        self.error = math.sqrt(max(left, 0) / n)
        self.ridge = (ax, ay) if len(planes) > 1 and planes[0][0] == 0 else (-ay, ax)
        # As height = c + east * x + south * y.
        self.planes = np.array([(base + k * (c - s * middle[0] - e * middle[1]),
                                 k * (s * ax - e * ay), k * (s * ay + e * ax)) for s, e, c in planes])

    def height(self, x, y):
        c, east, south = self.planes.T
        return (c[:, None] + east[:, None] * x + south[:, None] * y).min(0)

    def cuts(self):
        """Straight lines through the inside, from side to side, as (side, part of it, other side, part of it)."""
        p, n = self.points, len(self.points)
        turn = 1 if area(p) > 0 else -1
        side = after(p) - p
        found = []
        for i in range(n):
            before, ahead = side[i - 1], side[i]
            bend = (before[0] * ahead[1] - before[1] * ahead[0]) * turn
            sizes = math.hypot(*before), math.hypot(*ahead)
            if bend > -0.3 * sizes[0] * sizes[1]:
                continue
            for wx, wy in (before / sizes[0], -ahead / sizes[1]):
                # Where a line from this corner first meets a side.
                across = wx * side[:, 1] - wy * side[:, 0]
                across[np.abs(across) < 1e-9] = 1e-9
                dx, dy = p[:, 0] - p[i, 0], p[:, 1] - p[i, 1]
                far, t = (dx * side[:, 1] - dy * side[:, 0]) / across, (dx * wy - dy * wx) / across
                ok = (far > 0.05) & (t >= 0) & (t <= 1)
                ok[[i - 1, i]] = False
                if ok.any():
                    k = int(np.where(ok, far, np.inf).argmin())
                    found.append((i, 0.0, k, float(t[k])))
        # Towers and wings of a plain shape show only in their heights.
        if self.error > 0.6 and self.area > 40:
            ax, ay = self.axis
            for square in ((ax, ay), (-ay, ax)):
                q = p @ square
                r = after(q) - q
                r[np.abs(r) < 1e-9] = 1e-9
                low, high = float(q.min()), float(q.max())
                count = min(max(int((high - low) / 2), 2), 12)
                for c in np.linspace(low, high, count + 1)[1:-1]:
                    t = (c - q) / r
                    met = np.flatnonzero((t > 0) & (t < 1))
                    if len(met) == 2:
                        i, j = met.tolist()
                        found.append((i, float(t[i]), j, float(t[j])))
        return found

    def split(self, i, t, j, s, gain):
        """The two parts on both sides of a cut, if they do so much better."""
        p, n = self.points, len(self.points)
        a, b = p[i] + (p[(i + 1) % n] - p[i]) * t, p[j] + (p[(j + 1) % n] - p[j]) * s
        shapes = []
        for start, first, end, last in ((i, a, j, b), (j, b, i, a)):
            between = [k % n for k in range(start + 1, (end if end > start else end + n) + 1)]
            points, cut = tidy(np.array([first, *p[between], last]), [self.cut[k] for k in [start, *between]] + [True])
            if len(points) < 3 or abs(area(points)) < SMALLEST:
                return None
            ax, ay = main_axis(points)
            u, v = points @ (ax, ay), points @ (-ay, ax)
            if min(u.max() - u.min(), v.max() - v.min()) < NARROWEST:
                return None
            shapes.append((points, cut))
        left, out = self.cost - gain, []
        for points, cut in shapes:
            out.append(Part(points, cut, self.survey, self.cell, self.steepest))
            left -= out[-1].cost
            if out[-1].planes is None or left <= 0:
                return None
        return out


def tidy(points, cut):
    """Without corners that are the same as the next one."""
    apart = np.abs(after(points) - points).max(1) > 0.05
    return points[apart], [c for c, a in zip(cut, apart) if a]


def join(part, others, outline):
    """Lets the ridge of a wing run on until it meets the roof beside it."""
    if part.kind not in ("gable", "hip"):
        return
    p, n = part.points, len(part.points)
    turn = 1 if area(p) > 0 else -1
    for i in range(n):
        a, b = p[i], p[(i + 1) % n]
        side = b - a
        length = math.hypot(*side)
        out = np.array([side[1], -side[0]]) / length * turn
        if not part.cut[i] or abs(out @ part.ridge) < 0.9:
            continue
        along = a + side * np.linspace(0, 1, 9)[:, None]
        z = part.height(*along.T)
        top = along[z.argmax()]
        step = np.arange(0.5, 12, 0.5)
        x, y = top[0] + out[0] * step, top[1] + out[1] * step
        met = np.zeros(len(step), bool)
        for o in others:
            if o is not part and o.planes is not None:
                met |= within(o.points, x, y)[0] & (o.height(x, y) >= z.max() - 0.05)
        if not met.any():
            continue
        far = out * step[met.argmax()]
        ends = np.array([a + far, b + far])
        if within(outline, *ends.T)[0].all():
            part.points = np.concatenate([p[:i + 1], ends, p[i + 1:]])
            part.cut = part.cut[:i] + [True] * 3 + part.cut[i + 1:]
        return


def shape(points, cut, x, y, h, step, steepest=STEEPEST):
    """The parts of a building with their roofs. `cut` says which sides are no walls. `x`, `y` and `h` are the survey
    around it, a sample every `step`, without what is not above the ground."""
    points, cut = tidy(points, cut)
    if len(points) < 3:
        return []
    skip = max(1, math.isqrt(len(h) // MOST_SAMPLES))
    parts, done = [Part(points, cut, (x[::skip], y[::skip], h[::skip]), step * step * skip, steepest)], []
    while parts:
        part = parts.pop()
        best = None
        if part.planes is not None and part.error > 0.12 and len(parts) + len(done) + 2 <= MOST_PARTS:
            gain = PART
            for cut in part.cuts():
                two = part.split(*cut, gain)
                if two:
                    gain, best = part.cost - two[0].cost - two[1].cost, two
        if best:
            parts += best
        else:
            done.append(part)
    if len(done) > 1:
        for part in done:
            join(part, done, points)
    return done
