# Soaring Sim (working name)

An open-source soaring simulator: fly gliders over real terrain, in air that behaves like the real thing.

> **Status, 2026-12-24:** prototype. You can soar in 108 gliders over the real relief around LFNL (Saint-Martin-de-Londres), on ridges, in thermals under cumulus and in mountain waves, and land. Trees, buildings, power lines and windsocks stand where they really are. The air and the clouds are simulated, not placed by hand. The cockpit instruments have the delays and errors of real ones. It speaks French and English. There is no take-off yet. The prototype also decides whether Godot is kept.

## Goal

Build an open-source glider simulator in the spirit of [Condor](https://www.condorsoaring.com), and do better than it where we can.

Matching everything Condor does is not the starting point. The plan is to be very good at a few things, in one area, then grow.

### Where it could be better (proposed)

1. **The air.** Lift that comes from the relief, the wind, the sun and the ground, instead of being placed by hand.
2. **Real days.** Load the weather of a given day and fly it.
3. **Terrain.** Detailed relief from open data.
4. **Access.** Easy to start, on more than one operating system.
5. **Club training.** Circuits, launch failures and outlandings at the club's own airfield.

### Not in the first version (proposed)

- Worldwide scenery
- Online competitions
- Powered aircraft
- Any claim to replace an instructor or count as official training

## First milestone (proposed)

One glider, one area, wind on a ridge, a few thermals and a vario you can hear.

It is a success if:

- the glider's sink rate matches its published polar;
- you can stay up on the ridge when the wind is right, and not when it isn't;
- you can find, centre and climb in a thermal by feel and sound;
- glider pilots who try it say that it feels like a glider.

If the last point fails and tuning doesn't fix it, stop and rethink before adding anything.

## Running the prototype

You need [Godot 4.8](https://godotengine.org/download), Rust 1.94 or later, and Python 3 with NumPy and Pillow. This way of running it is for Linux; for Windows, see below.

Prepare the terrain once. This downloads several GB from IGN. The third line adds the land cover, and also needs GDAL with its Python module. The next two add trees, buildings and power lines, and the last two add windsocks, other runways, masts and small power lines from OpenStreetMap. Without these four the ground is flat but everything else works:

```
python3 tools/terrain/terrain.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/terrain.py build tools/terrain/areas/lfnl.json
python3 tools/terrain/terrain.py land tools/terrain/areas/lfnl.json
python3 tools/terrain/scenery.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/scenery.py build tools/terrain/areas/lfnl.json
python3 tools/terrain/landmarks.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/landmarks.py build tools/terrain/areas/lfnl.json
```

Build the code and import the project:

```
cargo build --release
mkdir -p game/.godot && echo "res://soaring.gdextension" > game/.godot/extension_list.cfg
godot --headless --path game --import
```

The middle line avoids a crash in Godot 4.8, which otherwise happens when it closes after first importing a project with a Rust extension.

Then start it:

```
godot --path game
```

Press Fly, then choose a glider, the weather and where to start: high above an airfield, in the circuit, or on the final approach facing the wind. The menu remembers your last choice. The first time, preparing the air takes a minute or two; the same weather then starts in a few seconds.

**Gliders.** From the Grunau Baby to the eta, each with its polar as the simulator flies it. Load water in those that carry some. Flaps follow the speed by themselves until you move them. Each has its own shape and colours. The page says whether the shape was measured on a drawing or estimated from photographs. Press C to look at it from outside.

**Language.** The simulator starts in the language of your computer if it knows it, else in English. You can change it in the settings.

With the usual weather, the wind blows on the north face of Pic Saint-Loup. The best lift is about 150 m in front of the crest. Press V to see the air: red arrows rise, blue ones sink. Cumulus form when the thermals reach the height where the air's moisture condenses, which depends on the temperature and the dew point. The weather page shows it.

**Mountain wave.** Choose the day of that name and start 2,500 m above the airfield. Fly north-west until the variometer rises, then turn into the wind and tack across it, like a boat, to stay in the same place over the ground. Smooth lens-shaped clouds mark the crests, higher than the cumulus.

**Rotor.** On the "Wave and rotor" day, the wind under the crests turns back near the ground and the air is rough up to about 1,000 m. Look for torn clouds below the smooth ones. Fly through it with speed in hand, and expect sudden sink. Real rotors can be much more violent.

**Instruments.** Airspeed, vane variometer, altimeter, electronic variometer with sound and its mean over 20 s, load factor, clock, slip ball, compass, outside temperature. As in a real glider, the vane variometer is about 3 seconds late, the altimeter shows the height above sea level only if you set today's pressure, and the compass is wrong in turns. Hold X to lean towards the panel. The figures in the corner are exact; turn them off in the settings to fly by the instruments.

To land, fly the final approach at about 95 km/h with the airbrakes half open, round out a few metres above the ground, and hold the glider off until it settles. Then keep it straight with the pedals. Opening the airbrakes fully also pulls the wheel brake. You can land anywhere, but scrub, water or a hard touch will break the glider, and so will any tree, building or cable that it touches on the way.

| Control | Mouse and keyboard |
| --- | --- |
| Stick, with the mouse | Click, then move the mouse |
| Wings and nose, with the keyboard | Arrow keys: left and right bank, down raises the nose, up lowers it |
| Pedals | A and D (Q and D on a French keyboard) |
| Automatic pedals on or off | P |
| Airbrakes, and wheel brake when fully open | S opens, W closes (S and Z) |
| Flaps up, flaps down | Q and E (A and E) |
| Flaps by themselves again | R |
| Wheel up or down | G |
| Trim for the current speed, with the mouse or a joystick | T |
| Pressure set on the altimeter | Page up, page down |
| Look around | Hold the right mouse button |
| Wider or narrower view, closer to the instruments | Mouse wheel, hold X |
| Outside view, free camera | C, F |
| Show the air | V |
| Variometer sound on or off | M |
| Same flight again, in the same air | Enter |
| Show or hide the keys | H |
| Pause | Space |
| Menu | Escape |

**Stick, pedals and levers.** Plug them in, open Controls in the menu and choose "Set up stick, pedals and airbrakes". The screen asks for one movement after another, and goes on by itself once you hold each still, so you can stay in the cockpit. They may be on several devices and wired either way round. A trim lever, a flap lever and buttons can be added one by one. The same page shows what each control does now, and can reverse it. The setup is kept for next time.

- With real pedals, turns are no longer coordinated for you.
- An airbrake lever counts as closed until it first moves, because it says nothing before.
- If a control is unplugged in flight, the keyboard replaces it and a message says so.
- Two boards of the same model can only be told apart when both are plugged in, by their order. If they ever swap, set them up again.

Until you set anything up, a single joystick takes over as soon as it moves, and its third axis works the pedals.

**Arrow keys** say where the wings and the nose should go, not where the stick should be. Hold one and the glider keeps banking or pitching; let go and it stays there. It also holds its attitude from the start, before you touch anything. A second of the right arrow gives about 22 degrees of bank, a tap a few. Below 2 degrees the wings level themselves. Simulated hands move the stick, with the same controls as anybody. They lower the nose as a turn gets steeper and stay clear of the stall, but holding the down arrow still stalls it. Close to the stall they also bank more slowly: gain speed first to turn steeply. The mouse and the joystick move the stick itself, without any help.

**In front of a real cockpit.** In the settings, under "View from the cockpit", choose large instruments at the bottom or the top of the picture: the drawn cockpit disappears. Give the size of the screen and its distance, and the page says how much smaller than life things look. Turn the mouse wheel in flight to change the height of the view. Around 45 degrees is a good start on a television.

**Pedals.** A turn made with the ailerons alone slips a lot, as in a real glider. So the pedals follow the yaw string by themselves while you fly, and keep the glider straight on the ground. Their mark is then green. A and D take over while you hold them, a joystick's pedals take over for good, and P turns the help on or off.

To measure performance, run `godot --path game -- --benchmark`. The options are listed in `game/benchmark.gd`. `-- --fly` skips the menu, and `-- --still` flies in still air. With either, `--glider=ls8`, `--day="Mountain wave"` and `--start=final` choose the glider, the weather and the start. All options are listed in `game/main.gd`. `-- --photos=<folder>` takes pictures of the sky; its options are in `game/photos.gd`.

## Making a version for other computers

```
python3 tools/package.py windows --zip
```

This makes `dist/soaring-sim-windows`, a folder that runs without installing anything, and the same in one file. It takes about 5 GB, nearly all of it terrain. On the other computer, unpack it and start `soaring-sim.exe`. Windows may warn that it doesn't know the program: choose "More info", then "Run anyway". The file is larger than 4 GB, so a USB stick must be in exFAT or NTFS.

It needs Godot's export templates and, on Linux, podman or docker. `linux` instead of `windows` makes the Linux version, and `test-windows` runs the tests as Windows programs. The Windows version has been tested under Wine, but not on a real Windows computer yet.

## Code

| Folder | Content |
| --- | --- |
| `crates/soaring-core` | Flight, landing, obstacles, air, clouds and terrain logic, without any display. Test it with `cargo test --release -p soaring-core`. Its `examples` compare the glider with its polar, thermals with measurements and cumulus with other models, draw mountain waves, and let automatic pilots soar. Gliders are in `data/gliders.csv` and their shapes in `data/shapes.csv`; after changing one, run the `fit` example. |
| `crates/soaring-godot` | Connects it to Godot |
| `game` | Godot project |
| `tools/words.py` | Checks the translations in `game/languages`, and starts new ones: `python3 tools/words.py new de` |
| `tools/package.py` | Makes the versions for Windows and Linux |
| `game/tests` | Tests the controls with a simulated cockpit: `godot --headless --path game -s tests/controls.gd` |
| `tools/terrain` | [Terrain preparation](tools/terrain/README.md), and what stands on it |

## Documents

- [Requirements](docs/requirements.md): what the simulator must do
- [Open questions](docs/open-questions.md): what is still to be decided

## Licence

Copyright 2026, the authors of Soaring Sim.

Soaring Sim is free software: you can redistribute it and modify it under the terms of the [GNU General Public License](LICENSE) as published by the Free Software Foundation, version 3 or, at your option, any later version. It comes without any warranty.

The data that the terrain tools download is not covered by it and keeps its own licences, [listed here](tools/terrain/README.md). Drawings used to measure gliders are credited in `crates/soaring-core/data/shapes.csv`.

This project is not affiliated with Condor.
