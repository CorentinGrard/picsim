# Terrain tool

Turns open data into the tiles that the simulator displays. Each country has its own sources, and `source` in the file of an area says which to use:

| `source` | Covers | Written in |
| --- | --- | --- |
| none | Metropolitan France, from IGN | `terrain.py`, `scenery.py`, `ways.py` |
| `swisstopo` | Switzerland, from swisstopo; what lies beyond its border from the data of the whole world | `swisstopo.py`, `world.py` |
| `everywhere` | Any place on earth, much coarser: images of 10 m, relief of 30 m, trees and houses | `everywhere.py`, `world.py` |

A country with finer data needs a file like `swisstopo.py`. It only fetches things and writes them to `data/raw/<source>` in the form that IGN's have there; all that follows is the same everywhere.

It needs Python 3, NumPy and Pillow, and GDAL with its Python module for the land cover and for anything but France.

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
- `land` adds the land cover (woods, garrigue, crops, water, and so on), which decides how much the ground heats the air and what a glider lands on. It needs GDAL, and covers the whole world. Without it, everything counts as grass.
- `describe` only copies the name, the start position and the runways, after changing them. `build` and `land` do it too.

Then what stands on the ground, with `scenery.py`:

```
python3 tools/terrain/scenery.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/scenery.py build    tools/terrain/areas/lfnl.json
```

- `download` fetches the height of everything above the ground, what covers it, the outlines of buildings, and power lines, for the regions of zoom 16 and above. It can be stopped and run again. Around LFNL it receives about 9 GB and keeps 1 GB. Finer heights for roofs, 3.6 GB of these, are only fetched where the map has buildings. What covers the ground comes slowly: about half an hour.
- `build` finds each tree, shapes the roofs and writes one file per tile of zoom 16. A tree must be green on the map of land cover, and buildings that are missing from BD TOPO are added from it. It takes colours from the images, so run `terrain.py build` first. It also maps which woods are pines, firs or leafy trees. Around LFNL it took 40 minutes with eight processes, beside other work, mostly in the towns and on the rows of vines.
- `woods` only makes that map, for terrain that has none yet. Run `download` first: it only fetches what is missing, about 55 MB around LFNL.
- `ways` only makes the files of roads, water and vineyards, described below. For terrain that has none yet, run `download` first here too: about 135 MB around LFNL. Terrain without them still works: roads and water are then as on the images, and vineyards are flat.

Hedges come from BD TOPO as lines, and are filled with bushes as high as the survey says. Where it shows nothing, but the images show leaves, bushes get a usual height of 2 m.

Buildings take three steps, each in a file of its own:

1. `roofs.py` finds the shape of each roof in the survey, and cuts buildings with several roofs into parts.
2. `photos.py` finds how far each roof is on the image from its outline on the map, as they are up to some 2 m apart, and where the sun was when the image was taken.
3. `buildings.py` finds which walls touch other buildings, and chooses kinds and materials from the register in BD TOPO, or from the colour of the roof where it says nothing.

The images of the roofs are not copied: the game cuts them out of the tiles of `terrain.py`.

`ways.py` draws roads, water and vineyards as lines, so that the game can show sharp edges from any distance:

1. **Roads** come from BD TOPO. They are moved sideways onto the asphalt of the land cover map, some 0.7 m on average.
2. **Water** comes from BD TOPO too, but is only kept where the land cover map has some, or where trees hide it: many rivers of the south are dry beds of stones for most of the year.
3. **Vineyards** are where farmers declared them, or where the land cover map has vines. Which way their rows go, how far apart they are and where each stands is measured on the images. A field whose rows don't show clearly gets none, such as one of young plants.

Last, what IGN does not have, with `landmarks.py`:

```
python3 tools/terrain/landmarks.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/landmarks.py build    tools/terrain/areas/lfnl.json
```

It makes one request to OpenStreetMap's Overpass service, for windsocks, runways, masts, water towers, chimneys, windmills, wind turbines and small power lines. Run `terrain.py build` and `scenery.py download` first.

The flight computer has a map of its own, made with `computer_map.py`:

```
python3 tools/terrain/computer_map.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/computer_map.py build    tools/terrain/areas/lfnl.json
```

- `download` fetches the main roads from BD TOPO and the towns from ADMIN EXPRESS, about 21 MB around LFNL.
- `build` writes `map.xcm` beside the tiles, about 5 MB: the relief of the same tiles, every 6 seconds of an angle or some 180 m, their lakes and rivers, and these roads and towns. XCSoar reads it like any map of its own.

The airfields are not in it, because they come from OpenStreetMap: the game writes them into a file apart.

Nothing in `data/` is committed.

## Packing squares

Loose tiles take too much room for a whole country, so `pack.py` packs them into squares about 55 km wide:

```
python3 tools/terrain/pack.py build tools/terrain/areas/lfnl.json
python3 tools/terrain/pack.py check tools/terrain/areas/lfnl.json
```

- `build` writes them to `data/terrain/<name>-squares`, in some four minutes around LFNL. `--only 9-261-186` builds a single one again.
- `check` compares them with the loose tiles, and says how far heights are off.

Images are made again from what IGN sent, so that nothing is packed twice. The game reads both forms. The published terrain still has loose tiles. Without options, the game takes all squares of `data/terrain`, and chooses those around the airfield of the flight. To have only some:

```
godot --path game -- --terrain="$PWD/data/terrain/lfnl-squares"
```

Squares have less detail away from airfields: relief every 7 m and images of 1.7 m, instead of 3.4 m and 0.9 m. `around_airfields` in the area file says where they have more, in the same way as `regions`.

| | Loose tiles | Squares |
| --- | --- | --- |
| Terrain around LFNL | 4.6 GB | 0.7 GB |
| Terrain around Münster in the Swiss Alps, one square | 2.7 GB | 0.5 GB |

## Offering land for download

`lands.json` lists the countries, the folders with their squares, and the address that they can be downloaded from. From it, `catalogue.py` makes the list that the game shows:

```
python3 tools/terrain/catalogue.py build
python3 tools/terrain/catalogue.py serve
```

- `build` writes `data/terrain/catalogue`: `catalogue.json` with the size and the SHA-256 of each file, and `airfields.csv` apart from it, as it comes from OpenStreetMap. Do it again after packing squares.
- `serve` offers all squares to games on this computer only, and says how to start one without land. `--slow 2` sends 2 MB each second, to see a download on its way.

`finer` in `lands.json` names the service that a country has for finer images during a flight: `by` whom it is, the `address` of an image of 256 pixels with `{z}`, `{x}` and `{y}` of the grid that online maps use, the finest zoom that it goes `to`, and the `credit` that it asks for. Read its terms first: the service must allow it without a key, and the licence must allow any use.

To publish land, all files of its squares go into one folder of a server with https, and its address into `from`. `newer` is the address of the catalogue itself, where games look for a newer one. A file never changes once it is published: a new form of a square needs another address, or games would refuse it until they have the new catalogue.

## Adding an area

Copy `areas/lfnl.json`, then change the name, the start position and the regions. Each region is a square around the start position:

| Field | Meaning |
| --- | --- |
| `zoom` | Finest detail in the region. Each step up halves the size of a tile. |
| `align` | The region is widened to whole tiles of this zoom. Use the `zoom` of the next coarser region, or one of the zooms below it that exists there, and stay at least 3 below `zoom`. |
| `half_width_km` | Distance from the start position to the edge of the square, at least. |
| `square` | Instead of `half_width_km`: the region is this tile, such as `9-267-181`, and needs no `align`. |
| `scenery` | `true` gives trees and buildings to a region of zoom 14. Finer ones always have them. |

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
| Hedges, roads, water | IGN BD TOPO, corrected with CoSIA | Etalab 2.0 |
| Vineyards | [Register of fields](https://www.data.gouv.fr/datasets/rpg-2022-registre-parcellaire-graphique) (RPG) of ASP and IGN, CoSIA; their rows from BD ORTHO | Etalab 2.0 |
| Windsocks, other runways, masts and towers, small power lines | [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors | ODbL 1.0 |
| Land cover | [ESA WorldCover 2021](https://doi.org/10.5281/zenodo.7254221), 10 m | CC BY 4.0 |

Where neither source has relief, the height is set to 0 (sea).

For Switzerland, instead of those of IGN:

| Data | Source | Licence |
| --- | --- | --- |
| Relief | [swissALTI3D](https://www.swisstopo.admin.ch/en/height-model-swissalti3d), 2 m, and 0.5 m around airfields | [Free use](https://www.swisstopo.admin.ch/en/conditions-geodata), if the source is named |
| Images | [SWISSIMAGE](https://www.swisstopo.admin.ch/en/orthoimage-swissimage-10) | The same |
| Heights of trees and roofs | [swissSURFACE3D raster](https://www.swisstopo.admin.ch/en/height-model-swisssurface3d-raster), minus the relief | The same |
| Buildings, roads, water, glaciers, vineyards, power lines, cable cars, towns | [swissTLM3D](https://www.swisstopo.admin.ch/en/landscape-model-swisstlm3d) | The same |
| Leaves or needles | [Waldmischungsgrad LFI](https://opendata.swiss/en/dataset/waldmischungsgrad-lfi) of BAFU and WSL, 10 m | Free use, if the source is named |
| Relief beyond the border | [Copernicus GLO-30](https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM), 30 m | [Free use](https://docs.sentinel-hub.com/api/latest/static/files/data/dem/resources/license/License-COPDEM-30.pdf), if the source is named |
| Images beyond the border | [Sentinel-2](https://registry.opendata.aws/sentinel-2-l2a-cogs/), 10 m, from the clearest summer days | [Free use](https://sentinels.copernicus.eu/documents/247904/690755/Sentinel_Data_Legal_Notice), if the source is named |

- swisstopo offers squares of 1 km as files that also hold coarser versions of themselves. Only the version that is needed is fetched, as its [terms](https://www.geo.admin.ch/en/general-terms-of-use-fsdi) ask to take files rather than its map service for use without the internet.
- The relief of the world is moved to meet the Swiss one, less and less over 3 km, so that there is no step at the border. The satellite images get the brightness and the tint of the Swiss ones. They come from single days, not from a mosaic such as ESA WorldCover's: that takes glaciers for clouds and leaves them out.
- The height of a tree compares two surveys of different years. Around glaciers and above 2,500 m that shows lost ice, so only trees that the map knows too stand there.
- Runways are measured on the images: the outlines of the map are up to 5 m off.
- No trees and buildings stand beyond the border yet.
- All that is fetched for one square and what is seen from it takes 17 GB of disk in `data/raw/swisstopo`. Building it from that takes about ten minutes.

For `everywhere`:

| Data | Source | Licence |
| --- | --- | --- |
| Relief | Copernicus GLO-30, 30 m | As above |
| Images | Sentinel-2, 10 m, from the clearest days of the `season` | As above |
| Heights of trees | [Meta and World Resources Institute](https://registry.opendata.aws/dataforgood-fb-forests/), 1 m, worked out from satellite images | CC BY 4.0 |
| Outlines of buildings | [Google Open Buildings](https://sites.research.google/gr/open-buildings/), worked out from satellite images: Africa, Latin America, South and South-East Asia. Elsewhere there are none yet | CC BY 4.0 |
| Water, kinds of land | ESA WorldCover 2021, 10 m | CC BY 4.0 |
| Main roads on the map of the flight computer | [Natural Earth](https://www.naturalearthdata.com) | Public domain |
| Towns on that map | [GeoNames](https://www.geonames.org) | CC BY 4.0 |

- `"season"` in the area file says between which days of the year images are taken, such as `["10-01", "12-15"]`. Without it, they are from the summer of the north.
- A region of zoom 14 that says `"scenery": true` gets trees and buildings too. These are otherwise only for zoom 16 and above.
- The images are turned from measured light into the colours of a photograph by the same rule for all of the earth, so that squares match.
- Relief measured from space is some 20 cm off from one point to the next. So the ground of the runways in the area file is made smooth along a curve. Other airstrips stay as rough as the data.
- Buildings are drawn as high as is usual for their size, with flat roofs: nobody measured them.
- One square and what is seen from it is a download of a few GB, of which 0.5 GB stays in `data/raw/everywhere`.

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

Relief samples lie on the tile edges, so neighbouring tiles share theirs. [Squares](#squares) keep the same things in another form.

`land/12/<x>/<y>.land`: 256 rows of 256 bytes from the north-west corner, each a WorldCover class (10 trees, 20 shrubs, 30 grass, 40 crops, 50 buildings, 60 bare ground, 80 water, and so on).

`woods/12/<x>/<y>.woods`: 512 rows of 512 bytes from the north-west corner. 1 broadleaved, 2 mixed with more broadleaved trees, 3 mixed with more conifers, 4 pines, 5 firs, spruces and larches, 0 for anything else.

`ways/12/<x>/<y>.ways`: `SSW1`, then the number of outlines of water, of roads and of blocks of vines (u32 each), then all of them in that order. A tile without any has no file. Each file also knows what lies up to 1/16 of a tile beyond its own. Places are pairs of u16, east then south, from 0 at 1/16 of a tile before the north-west corner to 65535 at 1/16 after the south-east one.

| Thing | Content |
| --- | --- |
| Outline | number of corners (u16), corners (places). The line is closed. What an odd number of outlines surrounds is inside, so an island is an outline within another |
| Road | kind (u8: 0 paved, 1 gravel, 2 track), lanes (u8, 0 not known), width (u8, 1/10 m), number of points (u16), points of its middle (places) |
| Block of vines whose rows go one way | rows in a tile eastwards, then southwards, and the part of a row at its north-west corner (f32 each): rows stand where `u × east + v × south + part` is a whole number, `u` and `v` being parts of the tile. Then the number of outlines (u8), and the outlines |

`scenery/16/<x>/<y>.scenery`: `SSO3`, then the number of trees, buildings, pieces of cable and pylons (u32 each), then all of them in that order. Heights are in metres above the ground at that place. Colours have 5 bits of red, 6 of green and 5 of blue. Places are pairs of i16, east then south from the north-west corner, in 1/8192 of the tile; they may lie outside it.

| Thing | Content |
| --- | --- |
| Tree, 9 bytes | place (u16 each, in 1/65536 of the tile), height (u8, 1/4 m), crown radius (u8, 1/10 m), colour (u16), kind (u8: 1 leaves, 2 needles, 3 shrub, 0 not known). Files that start with `SSO1` are older and lack the kind |
| Building, or a part of one with a simple roof | number of corners and of planes (u8 each), kind (u8: 0 house, 1 hall, 2 greenhouse, 3 church, 4 castle, 5 shed), walls (u8: 1 or 2 stone, 3 concrete, 4 brick, 6 wood, others rendered), roof (u8: 1 tiles, 2 slate, 3 sheet metal, 4 gravel), storeys (u8, 0 not known), look (u8: any number, the same for all parts), colour of the roof (u16), how far the roof is on the image from its corners, east then south (i8 each, 1/10 m), planes, sides, corners (places) |
| Plane of a roof, 7 bytes | height at the mean of the corners, above the ground there (i16, 1/100 m), what it gains across the tile eastwards and southwards (i16 each, 1/16 m), what to multiply the light of the image with (u8, 1/64). The roof is the lowest of its planes |
| Sides | 2 bits each, from the lowest of each byte, for the side after each corner: 0 a wall, 1 another part or building stands there and is lower, 2 it is as high or higher |

| Cable, 12 bytes | both ends (places), their heights (u16 each, 1/10 m). A long span is made of several pieces. |
| Pylon, 8 bytes | place, height (u16, 1/10 m), direction of the line (u16, in 1/65536 of a turn clockwise from north) |

Files that start with `SSO1` are older. Their buildings have a number of corners (u8), a kind (u8), the height of the edge of the roof and of its ridge (u16 each, 1/10 m), the colour of the roof (u16) and corners (places). With four corners and a higher ridge, the ridge runs along the first side.

`landmarks.csv`: text, one thing per line, latitudes and longitudes in degrees. Lines that start with `#` are comments.

| Line | Content |
| --- | --- |
| `water_tower`, `mast`, `turbine`, `windmill`, `chimney` | height in metres, latitude, longitude. Heights are often missing from OpenStreetMap and then estimated by kind. |
| `windsock` | latitude, longitude |
| `runway` | name, `grass` or `asphalt`, width in metres, latitude and longitude of both ends |
| `line` | latitude and longitude of each point of a small power line. Poles are added where the points are far apart. |

### Squares

A square is a tile of zoom 9 with all that lies in it. Each of its files is a [PMTiles 3](https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md) archive, which any tool for that form can open, and says itself where its data comes from. A square without trees has no file for them.

| File | Zooms | One tile |
| --- | --- | --- |
| `9-<x>-<y>.images.pmtiles` | 9 to 15, around airfields to 18 | 512 × 512 WebP image. Its colours are sharpened first, because WebP blurs them |
| `9-<x>-<y>.relief.pmtiles` | 9 to 15, around airfields to 18 | Relief, below |
| `9-<x>-<y>.cover.pmtiles` | 12 | What `land`, `woods` and `ways` above have, one after the other, each after its length in bytes (u32). The length is 0 for what is missing |
| `9-<x>-<y>.scenery.pmtiles` | 16 | The same as a `scenery` file above |
| `9-<x>-<y>.landmarks.csv` | | The lines of `landmarks.csv` above whose first place is in the square |

All but the images are packed with gzip. A tile that is missing is cut out of the next coarser one.

Relief has 129 × 129 heights, as above:

| Bytes | Content |
| --- | --- |
| 4 | `SSR1` |
| 1 | `shift`: heights are whole steps of 2^-shift metres: 12 cm to zoom 14, 6 cm to zoom 16, then 3 cm |
| 1 | 0 |
| 2 | samples per side, 129 |
| 4 | height of the north-west corner in steps, signed |
| 129 × 129 | low bytes of all numbers, rows from north to south |
| 129 × 129 | their high bytes |

Each number is what a height differs from what its neighbours suggest: the western plus the northern minus the north-western one, or the only one of these at the northern and western edge. Differences are folded to be positive: 0, -1, 1, -2, 2 become 0, 1, 2, 3, 4.

The text of a relief file also has `heights`: the lowest and the highest point of each tile in whole metres, in the order of the file. The game chooses tiles by them without reading any relief.
