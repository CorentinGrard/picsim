#!/usr/bin/env python3
"""Measures the clouds of real skies, and those of the simulated air in the same way, to compare them.

    python3 tools/skies.py fetch <folder> [first day] [last day]
    python3 tools/skies.py real <folder>
    python3 tools/skies.py ours <file> ...

`fetch` takes the summer of 2025 unless it is told other days, like 2025-05-01: about 250 MB. The files of `ours` come
from the `bases` example of soaring-core. It needs numpy and h5py.

The real skies are from Cloudnet (https://cloudnet.fmi.fi), part of the European research infrastructure ACTRIS, under
the CC BY 4.0 licence. Its stations look straight up with a radar and a lidar, and say every 30 s at which heights there
are droplets or ice, in steps of 20 to 40 m. Very thin cirrus escapes them.

So both skies are seen from a fixed point below, for an hour, while the wind carries the clouds over it. The base of a
cloud is where a quarter of its profiles begin lower, and its top where a tenth of them end higher. The spread is the
height between the lowest and the highest quarter of the bases of that hour.
"""

import json
import math
import multiprocessing
import pathlib
import re
import sys
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor

import numpy as np

SITE = "https://cloudnet.fmi.fi/"
# Those that also measure the temperature and the moisture near the ground.
STATIONS = ["granada", "juelich", "laquila", "lindenberg", "munich", "palaiseau"]
PRODUCTS = {"classification": "clouds", "weather-station": "ground"}
# Kinds of target: https://docs.cloudnet.fmi.fi. Droplets, and droplets or ice.
DROPLETS = (1, 3, 5, 7)
CLOUD = (1, 3, 4, 5, 6, 7)
# A cloud takes so long to pass, seconds. Longer ones are layers.
PASSES = (90, 900)
# Cumulus are looked for below this height above the ground, and other clouds above the next one, metres.
LOW, ABOVE = 4000.0, 3500.0
# Clear air that parts two layers, metres.
APART = 500.0


def runs(on):
    """Where it is true without a pause: first and last + 1."""
    edges = np.flatnonzero(np.diff(np.r_[0, on.astype(int), 0]))
    return list(zip(edges[::2], edges[1::2]))


def single_clouds(bases, tops, step):
    """Base and depth of each cloud that passes, and how many were too long to be single."""
    on = np.isfinite(bases)
    # One missing profile doesn't split a cloud.
    for a, b in runs(~on):
        if b - a == 1 and 0 < a and b < len(on):
            on[a] = True
    found, long = [], 0
    for a, b in runs(on):
        lasts = (b - a) * step
        if PASSES[0] <= lasts <= PASSES[1]:
            seen = np.isfinite(bases[a:b])
            base = np.percentile(bases[a:b][seen], 25, method="nearest")
            found.append((base, np.percentile(tops[a:b][seen], 90, method="nearest") - base))
        long += lasts > PASSES[1]
    return found, long


def spread(values):
    return np.percentile(values, 75) - np.percentile(values, 25)


def told(values, parts=(10, 25, 50, 75, 90)):
    return " / ".join(f"{np.percentile(values, p):.0f}" for p in parts) if len(values) > 7 else f"only {len(values)}"


# Real skies

def ask(address):
    request = urllib.request.Request(address, headers={"User-Agent": "PicSim tools/skies.py"})
    for wait in (0, 2, 6):
        time.sleep(wait)
        try:
            return urllib.request.urlopen(request, timeout=60).read()
        except OSError as problem:
            last = problem
    raise last


def fetch(folder, first="2025-05-01", last="2025-08-31"):
    folder.mkdir(parents=True, exist_ok=True)
    wanted = []
    for station in STATIONS:
        for product, name in PRODUCTS.items():
            files = json.loads(ask(f"{SITE}api/files?site={station}&dateFrom={first}&dateTo={last}&product={product}"))
            for file in files:
                address, day = file["downloadUrl"], file["measurementDate"]
                if address.startswith(SITE) and re.fullmatch(r"\d{4}-\d\d-\d\d", day):
                    wanted.append((address, folder / f"{station}_{day}_{name}.nc", int(file["size"])))

    def one(address, path, size):
        if path.exists() and path.stat().st_size == size:
            return
        data = ask(address)
        if len(data) != size:
            raise OSError(f"{path.name} did not arrive whole: start again")
        path.write_bytes(data)

    with ThreadPoolExecutor(4) as pool:
        list(pool.map(lambda file: one(*file), wanted))
    print(f"{len(wanted)} files in {folder}")


def column(file, name):
    values = np.array(file[name][()], float)
    empty = file[name].attrs.get("_FillValue")
    return values if empty is None else np.where(np.isclose(values, float(np.ravel(empty)[0])), np.nan, values)


def hours_of(path):
    """What is seen in each hour of a day, from 9 to 17 h UTC, and what lies above from 9 to 18 h."""
    import h5py
    station, day, _ = path.stem.split("_")
    try:
        with h5py.File(path) as file, h5py.File(path.with_name(f"{station}_{day}_ground.nc")) as ground:
            when, height = column(file, "time"), column(file, "height") - np.nanmean(column(file, "altitude"))
            kinds, rain = file["target_classification"][()], column(file, "rain_detected") > 0
            air = [column(ground, name) for name in ("time", "air_temperature", "relative_humidity")]
    except (OSError, KeyError):
        return None
    if len(when) < 100:
        return None
    step = np.median(np.diff(when)) * 3600
    drops, cloud = np.isin(kinds, DROPLETS), np.isin(kinds, CLOUD)
    first = drops.argmax(1)
    lowest = np.where(drops.any(1), height[first], np.nan)
    lowest[lowest >= LOW] = np.nan
    # Where the droplets above that end.
    ends = ~drops & (np.arange(len(height)) > first[:, None])
    top = np.where(ends.any(1), height[ends.argmax(1)], height[-1])
    hours = []
    for hour in range(9, 17):
        now, near = (when >= hour) & (when < hour + 1), (air[0] >= hour) & (air[0] < hour + 1)
        # Some radars look elsewhere for a few minutes of each hour.
        if now.sum() * step < 2900 or not (np.isfinite(air[1][near]).any() and np.isfinite(air[2][near]).any()):
            continue
        celsius, humidity = np.nanmean(air[1][near]) - 273.15, np.nanmean(air[2][near])
        part = math.log(min(max(humidity, 0.02), 1.0)) + 17.27 * celsius / (celsius + 237.3)
        # 125 m for each degree between the temperature and the dew point, as pilots learn.
        condensation = 125.0 * (celsius - 237.3 * part / (17.27 - part))
        # At their true times, so that a pause doesn't join two clouds.
        slots = round(3600 / step)
        profiles = np.full((2, slots), np.nan)
        profiles[:, np.clip((when[now] - hour) * slots, 0, slots - 1).astype(int)] = lowest[now], top[now]
        found, long = single_clouds(*profiles, step)
        cover = np.isfinite(lowest[now]).mean()
        base, depth = np.median(found, 0) if found else (np.nan, np.nan)
        cumulus = (hour >= 10 and not rain[now].any() and len(found) >= 4 and long == 0 and 0.05 <= cover <= 0.6
                   and -300 <= base - condensation <= 500)
        differ = spread([b for b, _ in found]) if found else np.nan
        hours.append((hour, cumulus, base, base - condensation, differ, depth))

    layers, heights = [], []
    deep = np.median(np.diff(height))
    during = (when >= 9) & (when < 18) & ~rain
    for profile in cloud[during]:
        joined = []
        for a, b in runs(profile):
            if joined and (a - joined[-1][1]) * deep < APART:
                joined[-1][1] = b
            else:
                joined.append([a, b])
        higher = [height[a] for a, _ in joined if height[a] >= ABOVE]
        layers.append(len(higher))
        heights += higher
    there = np.array(layers) > 0
    for a, b in runs(~there):
        # Five minutes without it don't end a patch.
        if (b - a) * step < 300 and 0 < a and b < len(there):
            there[a:b] = True
    patches = [(b - a) * step / 60 for a, b in runs(there) if (b - a) * step >= 120]
    return hours, layers, heights, patches


def real(folder):
    paths = sorted(folder.glob("*_clouds.nc"))
    with multiprocessing.Pool() as pool:
        days = [day for day in pool.map(hours_of, paths) if day]
    chosen = [day for day in days if any(cumulus for _, cumulus, *_ in day[0])]
    hours = [hour for day in chosen for hour in day[0] if hour[1]]
    rises = []
    for day in chosen:
        bases = [(hour, base) for hour, cumulus, base, *_ in day[0] if cumulus]
        rises += [(b[1] - a[1]) / (b[0] - a[0]) for a, b in zip(bases, bases[1:]) if b[0] - a[0] <= 2]
    print(f"{len(paths)} days, {len(hours)} hours with cumulus on {len(chosen)} of them. For 10 / 25 / 50 / 75 / 90 % of them:")
    print("spread of the bases, m:             ", told([hour[4] for hour in hours]))
    depths = np.array([hour[5] for hour in hours])
    for low, high in ((0, 250), (250, 500), (500, 9999)):
        some = [hour[4] for hour in hours if low <= hour[5] < high]
        print(f"  with clouds {low} to {high} m deep:".ljust(36), told(some), f"({len(some)} hours)")
    print("depth of the clouds, m:             ", told(depths))
    print("bases above condensation, m:        ", told([hour[3] for hour in hours]))
    print("rise of the bases, m each hour:     ", told(rises))
    covers = np.array([np.mean(np.array(day[1]) > 0) for day in chosen if day[1]])
    print(f"Clouds that begin more than {ABOVE:.0f} m above the ground, on these days from 9 to 18 h UTC:")
    print("part of the time, %:                ", told(100 * covers))
    shares = [np.mean((covers >= a) & (covers < b)) for a, b in ((0, 0.05), (0.05, 0.3), (0.3, 0.7), (0.7, 1.1))]
    print("days with less than 5 %, 30 %, 70 %, and more:", " / ".join(f"{100 * s:.0f} %" for s in shares))
    layers = np.array([n for day in chosen for n in day[1] if n])
    print(f"two layers or more, when there are any: {100 * np.mean(layers > 1):.0f} %")
    print("height of their bases, m:           ", told([h for day in chosen for h in day[2]]))
    print("time that a patch takes, minutes:   ", told([p for day in chosen for p in day[3]]))


# The simulated air

def ours(path):
    head, data = path.read_bytes().split(b"\n", 1)
    about = json.loads(head)
    n, step = about["cells"], 30
    bases, tops = np.frombuffer(data, "<f4").reshape(2, n, n).astype(float)
    upwind = np.array([math.cos(math.radians(about["from"])), math.sin(math.radians(about["from"]))])
    chance = np.random.default_rng(1)
    spreads, higher, depths = [], [], []
    # 400 places from which to look up for an hour. The square goes round, and its clouds don't change meanwhile.
    for _ in range(400):
        away = np.arange(3600 // step) * step * about["wind"] / about["width"]
        rows, columns = (np.floor(chance.uniform(0, n) + away * upwind[i]).astype(int) % n for i in (0, 1))
        # In steps of 25 m, like the instruments.
        shift = chance.uniform(0, 25)
        seen, ends = (np.floor((side[rows, columns] + shift) / 25) * 25 + 12.5 - shift for side in (bases, tops))
        found, long = single_clouds(seen, ends, step)
        if len(found) >= 4 and long == 0 and 0.05 <= np.isfinite(seen).mean() <= 0.6:
            spreads.append(spread([b for b, _ in found]))
            base, depth = np.median(found, 0)
            higher.append(base - about["condensation"])
            depths.append(depth)
    print(f"{path.name}: spread of the bases, m: {told(spreads)}; depth of the clouds, m: {told(depths)}; "
          f"above condensation, m: {told(higher)}; {len(spreads)} hours")


def main():
    what, *rest = sys.argv[1:] or [""]
    if what == "fetch" and rest:
        fetch(pathlib.Path(rest[0]), *rest[1:3])
    elif what == "real" and rest:
        real(pathlib.Path(rest[0]))
    elif what == "ours" and rest:
        for path in rest:
            ours(pathlib.Path(path))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
