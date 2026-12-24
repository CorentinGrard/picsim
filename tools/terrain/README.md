# Terrain tool

Turns IGN open data into the tiles that the simulator displays. It covers metropolitan France; other countries need other sources.

It needs Python 3, NumPy and Pillow.

```
python3 tools/terrain/terrain.py plan     tools/terrain/areas/lfnl.json
python3 tools/terrain/terrain.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/terrain.py build    tools/terrain/areas/lfnl.json
```

- `plan` shows how much would be downloaded.
- `download` skips what is already there, so it can be stopped and run again.
- `build` writes the tiles to `data/terrain/<name>`.

Nothing in `data/` is committed.

## Adding an area

Copy `areas/lfnl.json`, then change the name, the start position and the regions. Each region is a square around the start position:

| Field | Meaning |
| --- | --- |
| `zoom` | Finest detail in the region. Each step up halves the size of a tile. |
| `align` | The region is widened to whole tiles of this zoom. Use the `zoom` of the next coarser region, or one of the zooms below it that exists there, and stay at least 3 below `zoom`. |
| `half_width_km` | Distance from the start position to the edge of the square, at least. |

At the latitude of LFNL:

| Zoom | Tile width | Relief every | Image pixel |
| --- | --- | --- | --- |
| 12 | 7 km | 55 m | 14 m |
| 14 | 1.8 km | 14 m | 3.4 m |
| 16 | 440 m | 3.4 m | 0.9 m |
| 18 | 110 m | 0.9 m | 0.2 m |

## Sources

| Data | Source | Licence |
| --- | --- | --- |
| Relief | IGN LiDAR HD terrain model; IGN RGE ALTI where it has gaps | Etalab 2.0 |
| Images | IGN BD ORTHO, 20 cm | Etalab 2.0 |

Where neither source has relief, the height is set to 0 (sea).

## File format

Tiles use the world-wide Web Mercator grid of online maps, so all areas share one numbering. Numbers are little-endian.

`index.bin`: `SSI1`, tile count (u32), then for each tile: zoom, x, y (u32 each), lowest and highest point in metres (f32 each).

`<zoom>/<x>/<y>.tile`:

| Bytes | Content |
| --- | --- |
| 4 | `SST1` |
| 1 | zoom |
| 1 | `shift`: heights are stored in steps of 2^-shift metres |
| 2 | samples per side, 129 |
| 4 | base height, signed, in 1/32 m |
| 4 + 4 | x, y |
| 4 | image size in bytes |
| 129 × 129 × 2 | heights above the base, unsigned, rows from north to south |
| rest | 512 × 512 JPEG image |

Relief samples lie on the tile edges, so neighbouring tiles share theirs.
