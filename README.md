<img src="game/icon.png" alt="" width="96">

# PicSim

An open-source soaring simulator: fly gliders over real terrain, in air that behaves like the real thing.

[![Check](https://github.com/CorentinGrard/picsim/actions/workflows/check.yml/badge.svg)](https://github.com/CorentinGrard/picsim/actions/workflows/check.yml)
[![Licence: GPL 3 or later](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)

[![A glider along the cliff of Pic Saint-Loup, the wind made visible, an aerotow and a landing](docs/media/flight.webp)](docs/media/flight.mp4)

[The whole film](docs/media/flight.mp4), 40 seconds in full HD. Everything in it is the game itself.

> **Status:** prototype. You can take off, soar, land and take lessons, but in only one area: 25 km around LFNL (Saint-Martin-de-Londres, in the south of France), with the landscape visible for 100 km.

- **Air that is simulated, not placed by hand.** The wind meets the real relief and the sun heats the real ground. Ridge lift, thermals, cumulus, mountain waves and rotors come out of that.
- **The wind made visible.** Press V: threads flow with it, red where it rises and blue where it sinks.
- **Weather that differs from place to place:** cool sea air behind the front of the sea breeze, high thermals over the plateaus inland.
- **Showers and storms** that grow by themselves, with rain, hail, lightning, and gusts that run ahead of them.
- **Fog and low cloud** in the valleys on damp mornings, with the hills above it, until the sun thins it.
- **The weather of a real day,** past or forecast, hour by hour, if you want it.
- **Winch launch and aerotow.**
- **Nine lessons with a debrief,** from the first turn to a broken cable and a landing in a field.
- **Watch your flights again,** or real ones from their IGC file, in the air of that day.
- **108 gliders**, from the Grunau Baby to the eta, each flying by the polar that was measured in flight, or else by the figures of its maker.
- **Real instruments**, with the delays and errors of real ones.
- **Real terrain** from French open data, with each tree, building and power line where it stands.
- **At home or in a real cockpit:** keyboard and mouse, sticks, pedals and levers, a television in front of a cockpit, or a VR headset (new, not yet tried on a real one).
- **Linux and Windows**, in English and French. No account, no tracking. It only asks the internet for something when you want it. For the weather of a real day, [Open-Meteo.com](https://open-meteo.com) learns a place, to the nearest kilometre, points around it to know the weather there and to find the sea, and a date. If you turn on sharper ground during the flight, the map service of the country ([IGN](https://geoservices.ign.fr) or [swisstopo](https://www.swisstopo.admin.ch)) learns roughly where you fly close to the ground.

| | |
| --- | --- |
| ![The cockpit in a turn, with its instruments and its yaw string](docs/media/cockpit.jpg) | ![The wind over Pic Saint-Loup, red where it rises and blue where it sinks](docs/media/wind.jpg) |
| ![An aerotow on a calm evening](docs/media/tow.jpg) | ![In a mountain wave, with lens-shaped clouds](docs/media/wave.jpg) |
| ![Watching a flight again, with its path through the air](docs/media/replay.jpg) | ![Choosing a glider](docs/media/menu.jpg) |

## Play

1. Download the file for your system from the [latest version](https://github.com/CorentinGrard/picsim/releases/latest), about 1.8 GB with its terrain.
2. Unpack it. Nothing needs installing.
3. Start `picsim.exe` on Windows, or `picsim` on Linux. There, the settings can put it among your applications: "General".

Windows may warn that it doesn't know the program: choose "More info", then "Run anyway". On Linux, it needs a system from 2022 or later. The graphics card must support Vulkan. The first time, preparing the air takes one to four minutes, the longest in a strong wind; the same weather then starts in a few seconds.

[**How to fly**](docs/flying.md) explains the controls, the instruments, the weather, VR and real cockpits. In short: "Fly again" or a lesson on the first page, arrow keys to steer, S and W for the airbrakes, H to see all keys.

The terrain is most detailed near the airfield, and has trees and buildings for 15 km around it. For the same everywhere, unpack all the `lfnl-fine` files of the [terrain](https://github.com/CorentinGrard/picsim/releases/tag/terrain-lfnl-3) over the folder of the game, 2.3 GB more.

## Goal

Build an open-source glider simulator in the spirit of [Condor](https://www.condorsoaring.com), and do better than it where we can: the air, the weather of real days, the terrain, access on several systems, and club training. It starts by being very good at a few things in one area, then grows.

It doesn't replace an instructor, and doesn't count as official training.

What it must do is in the [requirements](docs/requirements.md). What is decided and why, and what is still open, is in the [open questions](docs/open-questions.md). What comes next is in the [roadmap](docs/roadmap.md).

## Build it yourself

You need [Godot 4.8](https://godotengine.org/download) and Rust 1.94 or later.

First, the terrain. The quickest is to unpack `lfnl-light.zip` from the [terrain files](https://github.com/CorentinGrard/picsim/releases/tag/terrain-lfnl-3) in the folder of the project. To make it from the sources, or for another area in France, see the [terrain tools](tools/terrain/README.md).

Then build the code and import the project:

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

`-- --fly` skips the menu, and `-- --still` flies in still air. With either, `--glider=ls8`, `--day="Mountain wave"` and `--start=winch` choose the glider, the weather and the start, and `--lesson=circuit` a lesson. All options are listed in `game/main.gd`. `-- --benchmark` measures performance, with its options in `game/benchmark.gd`, and `-- --photos=<folder>` takes pictures of the sky, with its options in `game/photos.gd`.

| Folder | Content |
| --- | --- |
| `crates/soaring-core` | Flight, landing, obstacles, air, clouds and terrain logic, without any display. Test it with `cargo test --release -p soaring-core`, and with `-- --include-ignored` after it for the slow tests too. Its `examples` compare the glider with its polar, thermals with measurements and cumulus with other models, draw mountain waves, launch from each runway, and let automatic pilots soar. Gliders are in `data/gliders.csv` and their shapes in `data/shapes.csv`; after changing one, run the `fit` example. The `sheets` example writes a page for each glider that compares it with the real one |
| `crates/soaring-godot` | Connects it to Godot |
| `game` | Godot project |
| `game/tests` | Tests the controls with a simulated cockpit, opens every page of the menu, and reads real days: `godot --headless --path game -s tests/controls.gd`, then `tests/pages.gd`, `tests/real_days.gd`, `tests/damaged.gd`, which reads damaged files, and `tests/launcher.gd`, which puts the game among the applications of a Linux desktop. `tests/cockpits.gd` compares the detailed models with what the simulation flies, `tests/panels.gd` swaps instruments, and `tests/computer.gd` starts the flight computer. `tests/flying.gd` plays the game: weather, starts, replay and lessons. It needs no terrain |
| `tools/terrain` | [Terrain preparation](tools/terrain/README.md), and what stands on it |
| `tools/drawings.py` | Fetches the drawings and photographs that those pages lay the gliders over |
| `tools/words.py` | Checks the translations in `game/languages`, and starts new ones: `python3 tools/words.py new de` |
| `tools/package.py` | Makes the versions for Windows and Linux |
| `tools/version.py` | Changes and checks the version |
| `tools/pictures` | Draws the icon and the start picture, from the relief and the Twin III of the game |
| `tools/xcsoar` | [Builds the flight computer](tools/xcsoar/README.md), the real XCSoar with small changes |
| `tools/models` | [Builds the detailed models](tools/models/README.md) of gliders and their cockpits with Blender |

## Taking part

Pilots, translators and programmers are welcome: see [Contributing](CONTRIBUTING.md). The most useful thing a glider pilot can do is to say what doesn't feel like a glider.

What changed in each version is in the [changelog](CHANGELOG.md).

## Licence

Copyright 2026, the authors of PicSim.

PicSim is free software: you can redistribute it and modify it under the terms of the [GNU General Public License](LICENSE) as published by the Free Software Foundation, version 3 or, at your option, any later version. It comes without any warranty.

The terrain is not covered by it and keeps its own licences:

- Relief, images, trees, kinds of woods, land cover, buildings and power lines: IGN, [Etalab 2.0 open licence](https://www.etalab.gouv.fr/wp-content/uploads/2018/11/open-licence.pdf).
- Land cover: © ESA WorldCover project 2021, contains modified Copernicus Sentinel data (2021) processed by the ESA WorldCover consortium, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- Windsocks, runways, masts and small power lines: © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), Open Database Licence 1.0. They are in a file of their own, `landmarks.csv`.

The photographs of grass, soil and asphalt in `game/ground` are from [ambientCG](https://ambientcg.com), in the public domain ([CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)). `tools/ground.py` prepares them, and makes `structure.jpg` itself, from chance. The trees in `game/trees` are pictures of scanned trees from [Poly Haven](https://polyhaven.com), by Rob Tuytel, Rico Cilliers, James Ray Cock and Jenelle van Heerden, in the public domain too. `tools/trees/trees.py` takes them.

The people in the gliders come from [MakeHuman](http://www.makehumancommunity.org) and are in the public domain (CC0): their shape, skin, eyes, hair and shoes by the MakeHuman team, shirts and one pair of trousers by MargaretToigo, the other trousers by Cortu, glasses by spamrakuen. `tools/models/people.py` dresses and seats them.

The letters of the menu are [Barlow](https://github.com/jpt/barlow), under the [SIL Open Font License 1.1](game/fonts/LICENSE-Barlow.txt), and its icons are from [Lucide](https://lucide.dev), under the [ISC licence](game/icons/LICENSE-Lucide.txt).

The flight computer is [XCSoar](https://xcsoar.org), by the XCSoar project, under the GNU General Public License, version 2 or later. It is a program of its own, with small changes that are in [tools/xcsoar](tools/xcsoar/README.md). Its map is made from the same open data of IGN as the landscape.

The pictures and the film on this page show that terrain. Drawings used to measure gliders are credited in `crates/soaring-core/data/shapes.csv`, and those used to measure their tails and to check them in `drawings.csv` beside it, and the people who measured polars in `polars.csv`.

The weather of real days comes from [Open-Meteo.com](https://open-meteo.com), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), free for uses that earn nothing. Three days of it are in `crates/soaring-core/tests/data`.

How warm the sea and how moist the soil usually are in each month comes from the [NOAA Physical Sciences Laboratory](https://psl.noaa.gov) in Boulder, Colorado, in the public domain: OISST version 2 for the sea, and the soil moisture of the Climate Prediction Center. `tools/climate.py` prepares `crates/soaring-core/data/climate.bin`.

The simulated clouds are compared with real ones seen by the stations of [Cloudnet](https://cloudnet.fmi.fi), part of ACTRIS, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). `tools/skies.py` fetches their data, which are not part of the game.

This project is not affiliated with Condor.
