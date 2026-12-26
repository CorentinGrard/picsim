# Terrain tool

Turns IGN open data into the tiles that the simulator displays. It covers metropolitan France; other countries need other sources.

It needs Python 3, NumPy and Pillow.

```
python3 tools/terrain/terrain.py plan     tools/terrain/areas/lfnl.json
python3 tools/terrain/terrain.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/terrain.py build    tools/terrain/areas/lfnl.json
python3 tools/terrain/terrain.py land     tools/terrain/areas/lfnl.json
python3 tools/terrain/terrain.py describe tools/terrain/areas/lfnl.json
```

- `plan` shows how much would be downloaded.
- `download` skips what is already there, so it can be stopped and run again.
- `build` writes the tiles to `data/terrain/<name>`.
- `land` adds the land cover (woods, garrigue, crops, water, and so on), which decides how much the ground heats the air and what a glider lands on. It also needs GDAL with its Python module, and covers the whole world. Without it, everything counts as grass.
- `describe` only copies the name, the start position and the runways, after changing them. `build` and `land` do it too.

Then what stands on the ground, with `scenery.py`:

```
python3 tools/terrain/scenery.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/scenery.py build    tools/terrain/areas/lfnl.json
```

- `download` fetches the height of everything above the ground, what covers it, the outlines of buildings, and power lines, for the regions of zoom 16 and above. It can be stopped and run again. Around LFNL it receives about 5 GB and keeps 760 MB. What covers the ground comes slowly: about half an hour.
- `build` finds each tree, shapes the roofs and writes one file per tile of zoom 16. A tree must be green on the map of land cover, and buildings that are missing from BD TOPO are added from it. It takes colours from the images, so run `terrain.py build` first. It also maps which woods are pines, firs or leafy trees.
- `woods` only makes that map, for terrain that has none yet. Run `download` first: it only fetches what is missing, about 55 MB around LFNL.

Last, what IGN does not have, with `landmarks.py`:

```
python3 tools/terrain/landmarks.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/landmarks.py build    tools/terrain/areas/lfnl.json
```

It makes one request to OpenStreetMap's Overpass service, for windsocks, runways, masts, water towers, chimneys, windmills, wind turbines and small power lines. Run `terrain.py build` and `scenery.py download` first.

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

`runways` is optional. Without it, flights can only start high above the start position. Each runway has:

| Field | Meaning |
| --- | --- |
| `ends` | Latitude and longitude of the middle of each end. Flights start on the approach that faces the wind. |
| `width` | In metres |
| `surface` | `grass` or `asphalt` |

The [OurAirports](https://ourairports.com/data/) list (public domain) helps to find runways. Measure the ends on the images, so that they match the ground, and say so in `note`.

## Sources

| Data | Source | Licence |
| --- | --- | --- |
| Relief | IGN LiDAR HD terrain model; IGN RGE ALTI where it has gaps | Etalab 2.0 |
| Images | IGN BD ORTHO, 20 cm | Etalab 2.0 |
| Trees | IGN LiDAR HD, height model (MNH) | Etalab 2.0 |
| Leaves or needles, what is no tree, buildings missing from BD TOPO | IGN CoSIA, land cover in cells of 20 cm | Etalab 2.0 |
| Buildings, power lines | IGN BD TOPO; roof heights from LiDAR HD | Etalab 2.0 |
| Kinds of woods | IGN BD Forêt | Etalab 2.0 |
| Windsocks, other runways, masts and towers, small power lines | [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors | ODbL 1.0 |
| Land cover | [ESA WorldCover 2021](https://doi.org/10.5281/zenodo.7254221), 10 m | CC BY 4.0 |

Where neither source has relief, the height is set to 0 (sea).

The OpenStreetMap licence asks that data derived from it stay under the same licence. So `landmarks.csv` is kept apart from the other files, and says so on its first lines.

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

`land/12/<x>/<y>.land`: 256 rows of 256 bytes from the north-west corner, each a WorldCover class (10 trees, 20 shrubs, 30 grass, 40 crops, 50 buildings, 60 bare ground, 80 water, and so on).

`woods/12/<x>/<y>.woods`: 512 rows of 512 bytes from the north-west corner. 1 broadleaved, 2 mixed with more broadleaved trees, 3 mixed with more conifers, 4 pines, 5 firs, spruces and larches, 0 for anything else.

`scenery/16/<x>/<y>.scenery`: `SSO2`, then the number of trees, buildings, pieces of cable and pylons (u32 each), then all of them in that order. Heights are in metres above the ground at that place. Colours have 5 bits of red, 6 of green and 5 of blue. Places are pairs of i16, east then south from the north-west corner, in 1/8192 of the tile; they may lie outside it.

| Thing | Content |
| --- | --- |
| Tree, 9 bytes | place (u16 each, in 1/65536 of the tile), height (u8, 1/4 m), crown radius (u8, 1/10 m), colour (u16), kind (u8: 1 leaves, 2 needles, 3 shrub, 0 not known). Files that start with `SSO1` are older and lack the kind |
| Building | number of corners (u8), kind (u8: 0 house, 1 hall, 2 greenhouse), height of the edge of the roof and of its ridge (u16 each, 1/10 m), colour of the roof (u16), corners (places). With four corners and a higher ridge, the ridge runs along the first side. |
| Cable, 12 bytes | both ends (places), their heights (u16 each, 1/10 m). A long span is made of several pieces. |
| Pylon, 8 bytes | place, height (u16, 1/10 m), direction of the line (u16, in 1/65536 of a turn clockwise from north) |

`landmarks.csv`: text, one thing per line, latitudes and longitudes in degrees. Lines that start with `#` are comments.

| Line | Content |
| --- | --- |
| `water_tower`, `mast`, `turbine`, `windmill`, `chimney` | height in metres, latitude, longitude. Heights are often missing from OpenStreetMap and then estimated by kind. |
| `windsock` | latitude, longitude |
| `runway` | name, `grass` or `asphalt`, width in metres, latitude and longitude of both ends |
| `line` | latitude and longitude of each point of a small power line. Poles are added where the points are far apart. |
