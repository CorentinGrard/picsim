# Detailed models

Builds the hulls that are drawn by hand, and the people who sit in all gliders, in Blender, from scripts:

```sh
python3 tools/models/build.py twin3
python3 tools/models/build.py --assets=<folder> luc anne karim
godot --headless --path game --import
godot --headless --path game -s tests/cockpits.gd
```

This needs `godot` and [Blender](https://www.blender.org) 5. **Nobody needs Blender to play or to build the game:** the results are kept in `game/models`.

| File | What it does |
| --- | --- |
| `build.py` | Asks the game for the hull, then runs the right script in Blender |
| `hull.gd` | Writes the hull, the canopy, the wheels and the root of the wing that the simulation flies |
| `forms.py` | Shapes for hulls: bodies, cuts and letters |
| `twin3.py` | The hull, the frames and the canopy of the Grob G 103 C Twin III |
| `people.py` | The three people: shape, clothes, bob, belts, how they sit and how their hands close |
| `textures.py` | Tiny bumps of leather and cloth |

What is not made here:

- **Cockpits.** The game builds that of every glider from its hull (`game/interior.gd`) and from its entry in `game/boards.json`.
- **Wings and tail.** The game draws them for every glider, since they bend and turn.

## Changing or adding a board

`game/boards.json` has an entry for each id of `gliders.csv`. Lengths are millimetres, to the right of the middle and down from the upper edge of the board.

| Key | What it says |
| --- | --- |
| `like` | The entry, often a "family", that counts for all that is not said here |
| `source` | Where shape and holes come from, or "estimated". It counts for all that are `like` this entry, so give those that are not from the same source one of their own |
| `seats` | `tandem` or `beside`. Without it, there is one |
| `front`, `back` | The boards: `shape`, one of those in `game/boards.gd`, or an `outline` of its own, `wide`, `high`, `leans` in degrees, `screws` if they are not to be placed by themselves, `knob` for the yellow handle of the cable, and `holes`. If an entry gives `holes`, it gives all of them |
| `holes` | For each number: x, y, size (`57`, `80` or `80x59`), and the instrument that it is delivered with |
| `colours` | Of the cushions (`fabric`), the board and other parts |

The builder cuts the outline where hull or legs are in the way, and moves holes as little as possible until each lies on the board. Boards measured on photographs give positions to about 1 cm: say so in `source`, and never add the photograph to the repository.

Every instrument is an object of its own and fits into any hole of its size, or a larger one. Afterwards run `tests/cockpits.gd`. For one glider, add `-- --only=ls4`.

## Adding a hull

1. Write `<id>.py` beside `twin3.py`, with the id from `gliders.csv`. It must have the parts `hull`, `frame` and `glass`, because the game looks for them by name.
2. Leave out the fairings of wheels and wing roots: the game adds them to every glider (`game/fairings.gd`).
3. Add the glider to the sources below, and say what is estimated.

`tests/cockpits.gd` stops if the hull is no longer the one that the simulation flies: then build the model again.

## The people

They need the add-on [MPFB](https://extensions.blender.org/add-ons/mpfb/) 2.0.18 (GPL 3 or later) in Blender, and these packs from the [MakeHuman community](https://static.makehumancommunity.org/assets/assetpacks.html), 330 MB to download, unpacked into one folder. All that is used is in the public domain (CC0).

| Pack | What is used | By |
| --- | --- | --- |
| `makehuman_system_assets` | Skins, eyes, eyebrows, hair, shoes | MakeHuman team |
| `shirts01` | `toigo_basic_tucked_t-shirt` | MargaretToigo |
| `pants01` | `cortu_cargo_pants`, `toigo_wool_pants` | Cortu, MargaretToigo |
| `glasses01` | `spamrakuen_sagerfrogs_glasses_03` | spamrakuen |

Some files in these packs still name another licence in their first lines. None of those is used. Bob, belts and buckle are made in `people.py`.

## Sources of the Twin III

No picture or drawing from these sources is in the repository. Only sizes, places and colours were taken from them.

| What | Source |
| --- | --- |
| Hull | The data that the simulation flies, measured on the drawing in the test report of R. H. Johnson |
| Boards, size and place of their holes, places of the levers | [Flight manual of the Grob Twin II](https://utahsoaring.org/Documents/N228BG/N228BG%20USA%20Twin%20II%20Flight%20Manual.pdf), pages 17 to 20: drawings to scale and pictures. The cockpit of the Twin III is closely related |
| Canopies, colours, cowl, compass, tips of the wings | Photographs on Wikimedia Commons: "Grob G103C Glider" by Michael Pereckas (CC BY 2.0), "Grob G103C Segelfluggelaende Kammermark" by Carsten Karge (CC BY-SA 4.0), "Grob G 103 Twin III" by El Grafo (CC BY-SA 3.0) and "Twin-III-Acro D-6678 Flugzeug" (CC BY-SA 3.0 de) |
| The second board, with a flight computer in it | Estimated: the first one, with holes for a screen of 5 inches as such computers have |
| Depth of the boards | Estimated |

The letters of the nose are set in Barlow, like the pages of the game.
