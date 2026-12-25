#!/usr/bin/env python3
"""Makes crates/soaring-core/data/climate.bin: the usual temperature of the sea and moisture of the soil, everywhere, for each month.

    python3 tools/climate.py <folder with both files>

It is only needed to make the table again. The files come from the NOAA Physical Sciences Laboratory, whose data are in
the public domain (means of 1991 to 2020):

- sst.oisst.mon.ltm.1991-2020.nc, https://downloads.psl.noaa.gov/Datasets/noaa.oisst.v2/new/
- soilw.mon.ltm.v2.nc, https://downloads.psl.noaa.gov/Datasets/cpcsoil/

It needs numpy, and ncdump from the netCDF tools. The table holds one byte for each month, each degree of latitude from
the north and each degree of longitude from Greenwich eastwards: first (temperature in °C + 5) × 6, then the moisture as
a part of the 760 mm that the soil of that model can hold, × 255.
"""

import pathlib
import subprocess
import sys

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parent.parent
HOLDS = 760.0


def read(path, name):
    text = subprocess.run(["ncdump", "-v", name, "-p", "6", str(path)], capture_output=True, text=True, check=True).stdout
    text = text[text.index("data:"):]
    text = text[text.index("=", text.index(name + " =")) + 1:text.rindex(";")]
    values = np.array([np.nan if v.strip() in ("_", "NaN", "NaNf") else float(v) for v in text.split(",")])
    return np.where(values < -100.0, np.nan, values)


def spread(field):
    """Gives places without a value that of their neighbours, step by step, so that coasts have both."""
    field = field.copy()
    while np.isnan(field).any():
        padded = np.pad(np.pad(field, ((0, 0), (1, 1)), mode="wrap"), ((1, 1), (0, 0)), mode="edge")
        around = np.stack([padded[1 + a:181 + a, 1 + b:361 + b] for a in (-1, 0, 1) for b in (-1, 0, 1)])
        known = ~np.isnan(around)
        mean = np.where(known, around, 0.0).sum(0) / np.maximum(known.sum(0), 1)
        field = np.where(np.isnan(field) & known.any(0), mean, field)
    return field


def northward(field, latitudes):
    return field if latitudes[0] > latitudes[-1] else field[:, ::-1]


def main():
    folder = pathlib.Path(sys.argv[1])
    sea_file, soil_file = folder / "sst.oisst.mon.ltm.1991-2020.nc", folder / "soilw.mon.ltm.v2.nc"
    sea = northward(read(sea_file, "sst").reshape(12, 180, 360), read(sea_file, "lat"))
    soil = northward(read(soil_file, "soilw").reshape(12, 360, 720), read(soil_file, "lat"))
    # Four squares of half a degree make one.
    four = np.stack([soil[:, a::2, b::2] for a in (0, 1) for b in (0, 1)])
    known = ~np.isnan(four)
    soil = np.where(known.any(0), np.where(known, four, 0.0).sum(0) / np.maximum(known.sum(0), 1), np.nan)
    sea = np.stack([spread(month) for month in sea])
    soil = np.stack([spread(month) for month in soil])
    table = np.concatenate([(sea + 5.0) * 6.0, soil / HOLDS * 255.0])
    out = ROOT / "crates/soaring-core/data/climate.bin"
    out.write_bytes(np.clip(np.rint(table), 0, 255).astype(np.uint8).tobytes())
    print(out, out.stat().st_size, "bytes")


main()
