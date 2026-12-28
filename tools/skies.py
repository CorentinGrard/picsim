#!/usr/bin/env python3
"""Measures the clouds of real skies, and those of the simulated air in the same way, to compare them.

    python3 tools/skies.py fetch <folder> [first day] [last day]
    python3 tools/skies.py real <folder>
    python3 tools/skies.py layers <folder>
    python3 tools/skies.py ours <file> ...
    python3 tools/skies.py around <day> <file>
    python3 tools/skies.py apart <folder>

`fetch` takes the summer of 2025 unless it is told other days, like 2025-05-01: about 250 MB. The files of `ours` come
from the `bases` example of soaring-core. It needs numpy and h5py.

The real skies are from Cloudnet (https://cloudnet.fmi.fi), part of the European research infrastructure ACTRIS, under
the CC BY 4.0 licence. Its stations look straight up with a radar and a lidar, and say every 30 s at which heights there
are droplets or ice, in steps of 20 to 40 m. Very thin cirrus escapes them.

So both skies are seen from a fixed point below, for an hour, while the wind carries the clouds over it. The base of a
cloud is where a quarter of its profiles begin lower, and its top where a tenth of them end higher. The spread is the
height between the lowest and the highest quarter of the bases of that hour.

`layers` compares the clouds above the same stations with the moisture of the air that Open-Meteo gives there, to know how
much cloud there is in air of a certain moisture. Its data is under the CC BY 4.0 licence (https://open-meteo.com).

`around` writes what Open-Meteo says of the air on a day like 2025-05-27 at 25 places around LFNL, 50 km apart, for the
`elsewhere` example of soaring-core.

`apart` compares the layers of cloud above LFNL with those 100 km away, in four months of 2025 as Open-Meteo knows them:
3 MB. The game takes the heights of the layers from the middle, and how much cloud there is from the air of each place.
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
    request = urllib.request.Request(address, headers={"User-Agent": "python"})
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


# Clouds and the moisture of the air

# Its model gives moisture over ice when it is cold, the others over water.
OVER_ICE = ["juelich"]
SERVICE = "https://historical-forecast-api.open-meteo.com/v1/forecast"
PRESSURES = [1000, 975, 950, 925, 900, 850, 800, 700, 600, 500, 400, 300, 250, 200, 150]
FIRST, LAST = "2025-05-01", "2025-08-31"
# All that `around` asks for.
EVERY_PRESSURE = [1000, 975, 950, 925, 900, 850, 800, 700, 600, 500, 400, 300, 250, 200, 150]
# Heights above the sea at which both are compared, metres.
STEP = 250.0
LEVELS = np.arange(3625.0, 12000.0, STEP)
# Between which heights above the ground clouds are added up, and where all those of a slice are independent, metres.
MIDDLE, HIGH, INDEPENDENT = (3000.0, 8000.0), (8000.0, 13000.0), 1000.0


def air_above(station, folder):
    """Height of a station, and what the weather service said of the air above it: each hour, by pressure."""
    path = folder / f"{station}_air.json"
    if not path.exists():
        site = next(s for s in json.loads(ask(SITE + "api/sites")) if s["id"] == station)
        kinds = [f"{kind}_{p}hPa" for kind in ("geopotential_height", "temperature", "relative_humidity") for p in PRESSURES]
        said = json.loads(ask(f"{SERVICE}?latitude={site['latitude']}&longitude={site['longitude']}&timezone=GMT"
                              f"&start_date={FIRST}&end_date={LAST}&hourly={','.join(kinds + ['cloud_cover_mid', 'cloud_cover_high'])}"))
        path.write_text(json.dumps(said | {"altitude": site["altitude"]}))
    said = json.loads(path.read_text())
    numbers = {name: np.array(values, float) for name, values in said["hourly"].items() if name != "time"}
    of = lambda kind: np.array([numbers[f"{kind}_{p}hPa"] for p in PRESSURES]).T
    told_of = np.array([numbers["cloud_cover_mid"], numbers["cloud_cover_high"]]).T / 100
    return float(said["altitude"]), of("geopotential_height"), of("temperature"), of("relative_humidity") / 100, told_of


def clouds_of(path):
    """For each hour without rain of a day: the hour, the part of it with cloud at each of `LEVELS`, and between the heights
    of `MIDDLE` and of `HIGH`."""
    import h5py
    try:
        with h5py.File(path) as file:
            when, height, kinds, rain = (file[name][()] for name in ("time", "height", "target_classification", "rain_detected"))
            ground = float(np.mean(file["altitude"][()]))
    except (OSError, KeyError):
        return []
    cloud = np.isin(kinds, CLOUD)
    if height.max() < LEVELS[-1]:
        return []
    seen = []
    for hour in range(24):
        now = (when >= hour) & (when < hour + 1)
        if now.sum() < 80 or np.mean(np.array(rain[now], float) > 0) >= 0.02:
            continue
        part = lambda low, high: cloud[now][:, (height >= low) & (height < high)].any(1).mean()
        seen.append([hour, *(part(z - STEP / 2, z + STEP / 2) for z in LEVELS), *(part(ground + a, ground + b) for a, b in (MIDDLE, HIGH))])
    return seen


def over_ice(humidity, celsius):
    """Humidity compared with what air holds beside ice, from that beside water, by the formulas of layers of cold air in
    vapour.rs (Bolton 1980, Buck 1981)."""
    water = np.exp(17.67 * celsius / (celsius + 243.5))
    ice = np.exp(22.46 * celsius / (celsius + 272.62))
    return np.where(celsius < 0, humidity * water / ice, humidity)


def layers(folder):
    full, cover, bands, service = [], [], [], []
    for station in STATIONS:
        if station in OVER_ICE:
            continue
        ground, height, celsius, humidity, says = air_above(station, folder)
        paths = [p for p in sorted(folder.glob(f"{station}_*_clouds.nc")) if FIRST <= p.name.split("_")[1] <= LAST]
        with multiprocessing.Pool() as pool:
            days = pool.map(clouds_of, paths, 8)
        for path, day in zip(paths, days):
            first = (np.datetime64(path.name.split("_")[1]) - np.datetime64(FIRST)).astype(int) * 24
            for hour, *seen in day:
                at = first + hour
                if np.isnan(height[at]).any() or np.isnan(humidity[at]).any():
                    continue
                here = [np.interp(LEVELS, height[at], values[at]) for values in (humidity, celsius)]
                full.append(np.minimum(over_ice(*here), 1))
                cover.append(seen[:-2])
                bands.append((seen[-2:], [(LEVELS >= ground + a) & (LEVELS < ground + b) for a, b in (MIDDLE, HIGH)]))
                service.append(says[at])
    full, cover, service = np.array(full), np.array(cover), np.array(service)
    print(f"{len(full)} hours without rain above {len(STATIONS) - len(OVER_ICE)} stations, from {LEVELS[0]:.0f} to {LEVELS[-1]:.0f} m")
    print("moisture, % of what air holds beside ice, and part of the time with cloud at such a height, %:")
    for low in (0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95):
        some = (full >= low) & (full < low + (0.05 if low >= 0.9 else 0.1))
        print(f"  from {100 * low:.0f}: {100 * cover[some].mean():.0f}")
    print(f"  full: {100 * cover[full >= 1].mean():.0f}")
    best = None
    for power in (3, 4, 5, 6, 7):
        rule = full**power
        most = (rule * cover).sum() / (rule * rule).sum()
        error = np.sqrt(np.mean((most * rule - cover) ** 2))
        print(f"  {most:.2f} × moisture^{power}: error {error:.3f}, correlation {np.corrcoef(rule.ravel(), cover.ravel())[0, 1]:.3f}")
        best = min(best or (9,), (error, most, power))
    _, most, power = best
    each = most * full**power
    for name, band in (("middle height", 0), ("great height", 1)):
        seen = np.array([b[0][band] for b in bands])
        adds = np.array([np.log(1 - e[b[1][band]]).sum() for e, b in zip(each, bands)]) * STEP / INDEPENDENT
        top = np.array([e[b[1][band]].max() for e, b in zip(each, bands)])
        for who, says in (("this rule", np.maximum(1 - np.exp(adds), top)), ("the service itself", service[:, band])):
            print(f"cover by clouds of {name}, by {who}: error {np.sqrt(np.mean((says - seen) ** 2)):.2f}, "
                  f"correlation {np.corrcoef(says, seen)[0, 1]:.2f}, seen when it says over 80 %: {100 * seen[says > 0.8].mean():.0f} %")


# The weather around a place

def around(day, path, lat=43.80, lon=3.78):
    """First the place, `# latitude longitude elevation`, then a line for each hour: the hour, what is said of the ground
    and of clouds, and five numbers for each pressure."""
    single = ["temperature_2m", "dew_point_2m", "pressure_msl", "cloud_cover_mid", "cloud_cover_high",
              "boundary_layer_height", "cloud_cover_low", "precipitation"]
    each = ["geopotential_height", "temperature", "relative_humidity", "wind_speed", "wind_direction"]
    kinds = single + [f"{kind}_{p}hPa" for p in EVERY_PRESSURE for kind in each]
    step = 50 / 111.2
    places = [(lat + j * step, lon + i * step / math.cos(math.radians(lat))) for j in range(-2, 3) for i in range(-2, 3)]
    lats, lons = (",".join(f"{place[axis]:.3f}" for place in places) for axis in (0, 1))
    said = json.loads(ask(f"{SERVICE}?latitude={lats}&longitude={lons}&start_date={day}&end_date={day}&timezone=GMT"
                          f"&wind_speed_unit=ms&hourly={','.join(kinds)}"))
    lines, missing = [], 0
    for (north, east), there in zip(places, said):
        lines.append(f"# {north:.3f} {east:.3f} {there['elevation']:.0f}")
        for hour in range(24):
            numbers = [there["hourly"][kind][hour] for kind in kinds]
            missing += numbers.count(None)
            lines.append(" ".join([str(hour)] + [f"{number or 0:g}" for number in numbers]))
    path.write_text("\n".join(lines) + "\n")
    print(f"{path}: {len(places)} places, {missing} numbers missing")


# The same layers at other places. They are cut out as in crates/soaring-core/src/atmosphere/layers.rs.

MONTHS = [("2025-01-01", "2025-01-31"), ("2025-04-01", "2025-04-30"), ("2025-07-01", "2025-07-31"), ("2025-10-01", "2025-10-31")]
ABOVE = [p for p in PRESSURES if p <= 900]
THIN, LEAST = 100.0, 0.03
HEIGHTS = np.arange(2500.0, 12500.0, THIN)
SLOTS = [(2500, 4500), (4500, 6500), (6500, 9000), (9000, 12500)]


def covers(there, hour):
    """Part of the sky with cloud at each of `HEIGHTS`."""
    height, celsius, humidity = (np.array([there["hourly"][f"{kind}_{p}hPa"][hour] for p in ABOVE], float)
                                 for kind in ("geopotential_height", "temperature", "relative_humidity"))
    here = [np.interp(HEIGHTS, height, values) for values in (humidity / 100, celsius)]
    return 0.62 * np.clip(over_ice(*here), 0, 1)**5


def cut(covers):
    """Lower side, top and cover of the layer in each of `SLOTS`, or None."""
    left, found = covers.copy(), [None] * len(SLOTS)
    for _ in range(2 * len(SLOTS)):
        low = high = int(left.argmax())
        most = left[low]
        if most < LEAST / 2:
            break
        while low > 0 and left[low - 1] >= most / 2:
            low -= 1
        while high + 1 < len(left) and left[high + 1] >= most / 2:
            high += 1
        cover = max(most, 1 - math.exp(np.log(1 - left[low:high + 1]).sum() * THIN / INDEPENDENT))
        base, top = HEIGHTS[low] - THIN / 2, HEIGHTS[high] + THIN / 2
        slot = next((i for i, s in enumerate(SLOTS) if (base + top) / 2 < s[1]), len(SLOTS) - 1)
        if cover > max(found[slot][2] if found[slot] else 0, LEAST):
            found[slot] = (base, top, cover)
        while low > 0 and left[low - 1] <= left[low]:
            low -= 1
        while high + 1 < len(left) and left[high + 1] <= left[high]:
            high += 1
        left[low:high + 1] = 0
    return found


def at_heights_of(layers, covers):
    """Part of the sky with cloud where the air is that of `covers`, but the layers are as high as these."""
    clear = 1.0
    for layer, (low, high) in zip(layers, SLOTS):
        base, top = layer[:2] if layer else ((low + high) / 2 - 250, (low + high) / 2 + 250)
        some = covers[(HEIGHTS >= base) & (HEIGHTS < top)]
        each = np.mean(some**0.2)**5
        clear *= 1 - max(each, 1 - (1 - each)**((top - base) / INDEPENDENT))
    return 1 - clear


def apart(folder, lat=43.80, lon=3.78):
    folder.mkdir(parents=True, exist_ok=True)
    step = 100 / 111.2
    places = [(lat + j * step, lon + i * step / math.cos(math.radians(lat))) for i, j in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1))]
    lats, lons = (",".join(f"{place[axis]:.3f}" for place in places) for axis in (0, 1))
    kinds = [f"{kind}_{p}hPa" for kind in ("geopotential_height", "temperature", "relative_humidity") for p in ABOVE]
    differ, later, skies = [], [], []
    whole = lambda layers: 1 - math.prod(1 - layer[2] for layer in layers if layer)
    for first, last in MONTHS:
        path = folder / f"apart_{first}.json"
        if not path.exists():
            path.write_bytes(ask(f"{SERVICE}?latitude={lats}&longitude={lons}&start_date={first}&end_date={last}&timezone=GMT"
                                 f"&hourly={','.join(kinds)}"))
        said = json.loads(path.read_text())
        for hour in range(6, len(said[0]["hourly"]["time"]) - 3, 3):
            airs = [covers(there, hour) for there in said] + [covers(said[0], hour + 3)]
            if hour % 24 > 18 or np.isnan(airs).any():
                continue
            here, *others, then = [cut(air) for air in airs]
            for layer in (l for l in here if l and l[2] >= 0.15):
                for others_of, other in [(differ, o) for o in others] + [(later, then)]:
                    same = [l[0] - layer[0] for l in other if l and l[2] >= 0.15 and abs(l[0] + l[1] - layer[0] - layer[1]) < 4000]
                    others_of.append(abs(min(same, key=abs)) if same else np.nan)
            skies += [(whole(other), at_heights_of(here, air), whole(here)) for other, air in zip(others, airs[1:])]
    for name, values in (("100 km away", differ), ("3 hours later", later)):
        there = np.array(values)[np.isfinite(values)]
        print(f"{name}: the layer is there {100 * len(there) / len(values):.0f} % of the time, its lower side higher or lower by, m: {told(there)}")
    real, game, same = np.array(skies).T
    for name, says in (("heights from the middle, amounts from each place", game), ("the same sky everywhere", same)):
        print(f"cover 100 km away, {name}: {says.mean():.2f} instead of {real.mean():.2f}, error {np.sqrt(np.mean((says - real)**2)):.2f}, "
              f"correlation {np.corrcoef(says, real)[0, 1]:.2f}")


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
    elif what == "layers" and rest:
        layers(pathlib.Path(rest[0]))
    elif what == "ours" and rest:
        for path in rest:
            ours(pathlib.Path(path))
    elif what == "around" and len(rest) == 2:
        around(rest[0], pathlib.Path(rest[1]))
    elif what == "apart" and rest:
        apart(pathlib.Path(rest[0]))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
