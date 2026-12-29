# The flight computer

The computer on the panel is the real [XCSoar](https://xcsoar.org), which runs as a program of its own beside the game. It gets
what the instruments measure, as it would from a real logger and vario, and the game shows its picture and passes on fingers.

```
python3 tools/xcsoar/build.py linux
python3 tools/xcsoar/build.py windows
python3 tools/terrain/computer_map.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/computer_map.py build    tools/terrain/areas/lfnl.json
```

The first two put it into `data/xcsoar/`, where the game finds it, and `tools/package.py` copies it into the package. They need
podman or docker, and each takes about half an hour the first time. The others make its map from the terrain. Without any of this, the
game still works: the screen of the computer stays dark.

## What it is built from

- One fixed version of XCSoar, named in `build.py`. To take a newer one, change `VERSION` and `COMMIT`, make the patch fit again, change
  the version in `ALWAYS` of `game/flight_computer.gd`, and run `tests/computer.gd` and a flight.
- `embedded.patch`, our changes. Most of them let XCSoar run without a window:
  - `src/ui/event/Embedded.*`: it writes each picture into a file that the game reads from memory, and listens to its standard input.
  - Small repairs, so that its version without a window builds for Windows, and for Linux as a single file.
- The fonts DejaVu, because Windows and small Linux systems lack what XCSoar looks for.

The program for Linux holds all of its libraries, so it runs on any distribution.

## Between the game and XCSoar

- **Pictures.** The variable `XCSOAR_EMBEDDED` names a file. It starts with `XCSPIC1` and a zero, then the width, height, bytes per
  row and a number that is odd while a picture is written and grows with each. The pixels follow at byte 64: blue, green, red, unused.
- **Fingers and keys.** One line each on the standard input: `d 120 80`, `m 121 82` and `u 121 82` for a finger that touches, moves and
  leaves, in pixels, and `e Zoom in` for one of XCSoar's own input events. XCSoar ends when this input ends, so it never outlives
  the game.
- **What the glider measures.** XCSoar connects to the game on this computer only, and reads the sentences that `computer.rs` in
  `crates/soaring-core` writes: place and height once a second, with the errors of a real receiver, speed through the air, height by
  pressure and vario five times a second.
- **Settings.** The game writes `picsim.prf` in `user://xcsoar` before each start. Some settings always come from the game, others only
  until the player changes them in XCSoar (`ALWAYS` and `WISHED` in `game/flight_computer.gd`).

## Publishing

XCSoar is under the GNU General Public License, version 2 or later. Whoever gets the programs must get their source too:
`build.py source` makes one file of it, with our changes and the libraries. Publish it in the same place.
