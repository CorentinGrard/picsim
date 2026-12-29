# Detailed models of gliders

Builds the hull and the cockpits of a glider in Blender, from a script, and works out the light in them:

```sh
python3 tools/models/build.py twin3            # about two minutes
python3 tools/models/build.py twin3 --draft    # half a minute, with coarser light
godot --headless --path game --import
godot --headless --path game -s tests/cockpits.gd
```

This needs `godot` and [Blender](https://www.blender.org) 5. **Nobody needs Blender to play or to build the game:** the results are kept in `game/models`.

| File | What it does |
| --- | --- |
| `build.py` | Asks the game for the hull, then runs the script of the glider in Blender |
| `hull.gd` | Writes the hull, the canopy, the wheels and the root of the wing that the simulation flies |
| `forms.py` | Shapes: sheets, tubes, plates with holes, turned parts, cuts, letters, and the light |
| `twin3.py` | The Grob G 103 C Twin III |
| `textures.py` | Tiny bumps of leather and cloth |

Wings and tail are not part of a model: the game draws them for every glider, since they bend and turn.

## Adding a glider

1. Write `<id>.py` beside `twin3.py`, with the id from `gliders.csv`. It must have the same names of parts, such as `hull`, `glass`, `stick` or `hand`, because the game moves them by name.
2. Mark each hole of the panels with `hole_front_<number>_<diameter in mm>`, or `<width>x<height>` for a square one. A second board with a flight computer in it can have its own holes, `beside_front_<number>_<size>`, and the parts `front_board` and `front_board_beside`: the game shows one of the two.
3. In `game/panels/<glider>/delivered.json`, say which instrument is in which hole. Every instrument is an object of its own and fits into any hole of its size, or a larger one.
4. Add the glider to the sources below, and say what is estimated.

The build stops if a part from inside sticks out of the hull. `tests/cockpits.gd` stops if the hull is no longer the one that the simulation flies: then build the model again.

## Sources of the Twin III

No picture or drawing from these sources is in the repository. Only sizes, places and colours were taken from them.

| What | Source |
| --- | --- |
| Hull | The data that the simulation flies, measured on the drawing in the test report of R. H. Johnson |
| Boards, size and place of their holes, places of the levers | [Flight manual of the Grob Twin II](https://utahsoaring.org/Documents/N228BG/N228BG%20USA%20Twin%20II%20Flight%20Manual.pdf), pages 17 to 20: drawings to scale and pictures. The cockpit of the Twin III is closely related |
| Canopies, colours, cowl, compass, fairings, tips of the wings | Photographs on Wikimedia Commons: "Grob G103C Glider" by Michael Pereckas (CC BY 2.0), "Grob G103C Segelfluggelaende Kammermark" by Carsten Karge (CC BY-SA 4.0), "Grob G 103 Twin III" by El Grafo (CC BY-SA 3.0) and "Twin-III-Acro D-6678 Flugzeug" (CC BY-SA 3.0 de) |
| The second board, with a flight computer in it | Estimated: the first one, with holes for a screen of 5 inches as such computers have |
| Depth of the boards, seats, side walls, pockets, foot of the stick, both pilots | Estimated |

The letters of the nose are set in Barlow, like the pages of the game.
