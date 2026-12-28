#!/usr/bin/env python3
"""Measures how much of the rain falls steadily from the thick clouds of fronts, and how uneven it is.

    python3 tools/rain.py fetch <folder>
    python3 tools/rain.py kinds <folder>
    python3 tools/rain.py uneven <folder>

`fetch` takes 1.3 MB from Open-Meteo (https://open-meteo.com, CC BY 4.0), slowly, because it is free and refuses to be
asked for much at once. What the folder already has is not asked for again.

`kinds` uses two places near LFNL, from June to October 2024 and from March to October 2025. It tells how much of the rain
by day comes with clouds of middle height and little energy for storms, and what `_steady_rain` in game/real_weather.gd
makes of it.

`uneven` uses 121 places 10 km apart around LFNL, on five days with rain. They are from AROME, a model of Météo-France
with cells of 1.5 km. It tells how much of the land stays dry, how much the rain varies from place to place, and how much
it is alike some way apart, for the test in crates/soaring-core/src/atmosphere/fronts.rs.
"""

import json
import math
import pathlib
import sys
import time
import urllib.parse
import urllib.request

SITE = "https://historical-forecast-api.open-meteo.com/v1/forecast?"
PLACES = [(43.8, 3.78), (44.7, 5.0)]
SEASONS = [
    ("2024-06-01", "2024-08-31"),
    ("2024-09-01", "2024-10-31"),
    ("2025-03-01", "2025-05-31"),
    ("2025-06-01", "2025-08-31"),
    ("2025-09-01", "2025-10-31"),
]
DAYS = ["2025-03-09", "2025-03-22", "2025-04-13", "2025-04-16", "2025-10-22"]
# Places of the grid along each side, and how far apart they are, km.
SIDE, APART = 11, 10.0
# Less than this in an hour is dry, mm.
DRY = 0.1
# Hours of the day that count, UTC.
BY_DAY = range(8, 18)
# As in game/real_weather.gd: part of the sky that clouds of middle height cover, and energy for storms, J/kg.
COVERED, CALM = (0.5, 0.8), (200, 600)


def ask(file, places, first, last, what, **more):
    if file.exists():
        return
    asked = {
        "latitude": ",".join(f"{p[0]:.3f}" for p in places),
        "longitude": ",".join(f"{p[1]:.3f}" for p in places),
        "start_date": first,
        "end_date": last,
        "hourly": ",".join(what),
        "timezone": "GMT",
    }
    address = SITE + urllib.parse.urlencode(asked | more, safe=",")
    request = urllib.request.Request(address, headers={"User-Agent": "python"})
    text = urllib.request.urlopen(request, timeout=120).read()
    json.loads(text)
    file.write_bytes(text)
    print(file.name, flush=True)
    time.sleep(20)


def fetch(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for first, last in SEASONS:
        what = ["precipitation", "showers", "cloud_cover_mid", "cape"]
        ask(folder / f"season-{first}.json", PLACES, first, last, what)
    north, east = PLACES[0]
    steps = [(i - SIDE // 2) * APART / 111.2 for i in range(SIDE)]
    grid = [(north + j, east + i / math.cos(math.radians(north))) for j in steps for i in steps]
    for day in DAYS:
        what = ["precipitation", "cape", "cloud_cover_mid"]
        ask(folder / f"grid-{day}.json", grid, day, day, what, models="meteofrance_arome_france_hd")


def between(value, low, high):
    """How far a value is from one number to another, from 0 to 1."""
    return min(max((value - low) / (high - low), 0.0), 1.0)


def kinds(folder):
    hours = []
    for file in sorted(folder.glob("season-*.json")):
        for place in json.loads(file.read_text()):
            told = place["hourly"]
            for i, at in enumerate(told["time"]):
                hours.append((at, *(told[k][i] or 0.0 for k in ("precipitation", "showers", "cloud_cover_mid", "cape"))))
    steady = []
    for at, rain, showers, middle, energy in hours:
        part = between(middle / 100, *COVERED) * (1.0 - between(energy, *CALM))
        steady.append((at, max(rain - showers, 0.0) * part))
    day = [i for i, hour in enumerate(hours) if int(hour[0][11:13]) in BY_DAY]
    wet = [i for i in day if hours[i][1] >= DRY]
    quiet = [i for i in wet if hours[i][3] >= 80 and hours[i][4] < 200]
    water = lambda those: sum(hours[i][1] for i in those)
    print(f"{len(hours)} hours, {len(wet) / len(day):.1%} of those by day are wet")
    print(f"middle clouds over 80% and less than 200 J/kg: {len(quiet) / len(wet):.0%} of the wet hours, {water(quiet) / water(wet):.0%} of their water")
    amounts = sorted(hours[i][1] for i in quiet)
    print(f"half of them have more than {amounts[len(amounts) // 2]:.1f} mm/h, a tenth more than {amounts[int(0.9 * len(amounts))]:.1f}")
    found = [steady[i][1] for i in day]
    print(f"the game takes {sum(found) / water(day):.0%} of the water by day, in {sum(r >= DRY for r in found) / len(day):.1%} of the hours")
    days = {}
    for at, rain in steady:
        days[at[:10]] = max(days.get(at[:10], 0.0), rain)
    print(f"{sum(r >= DRY for r in days.values()) / len(days):.0%} of the days have some")


def uneven(folder):
    many = SIDE * SIDE
    steady = []
    for file in sorted(folder.glob("grid-*.json")):
        places = [place["hourly"] for place in json.loads(file.read_text())]
        for hour in range(24):
            rain, energy, middle = ([p[k][hour] for p in places] for k in ("precipitation", "cape", "cloud_cover_mid"))
            if None in rain:
                continue
            mean = lambda values: sum(v or 0.0 for v in values) / many
            if mean(rain) >= DRY and mean(middle) >= 70 and mean(energy) < 300:
                steady.append((mean(rain), rain))
    print(f"{len(steady)} hours of steady rain")
    spread = lambda mean, rain: math.sqrt(sum((r - mean) ** 2 for r in rain) / many)
    for low, high in ((0.1, 0.3), (0.3, 1.0), (1.0, 3.0), (3.0, 30.0)):
        some = [hour for hour in steady if low <= hour[0] < high]
        if some:
            dry = sum(sum(r < DRY for r in rain) for _, rain in some) / many / len(some)
            varies = sum(spread(mean, rain) / mean for mean, rain in some) / len(some)
            print(f"{low} to {high} mm/h on average: {len(some)} hours, {dry:.0%} is dry, spread {varies:.2f} of the mean")
    for apart in range(1, 5):
        pairs = [(j * SIDE + i, j * SIDE + i + apart) for j in range(SIDE) for i in range(SIDE - apart)]
        pairs += [(i * SIDE + j, (i + apart) * SIDE + j) for j in range(SIDE) for i in range(SIDE - apart)]
        alike = [sum((rain[a] - mean) * (rain[b] - mean) for a, b in pairs) / len(pairs) / spread(mean, rain) ** 2 for mean, rain in steady]
        print(f"alike {apart * APART:.0f} km apart: {sum(alike) / len(alike):.2f}")


if __name__ == "__main__":
    commands = {"fetch": fetch, "kinds": kinds, "uneven": uneven}
    if len(sys.argv) != 3 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    commands[sys.argv[1]](pathlib.Path(sys.argv[2]))
