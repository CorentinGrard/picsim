# Contributing

Thank you for looking. Everyone is welcome, and you don't need to program to help.

## Glider pilots

Say what doesn't feel like a glider. Open an [issue](https://github.com/CorentinGrard/picsim/issues/new/choose) with the glider, the weather, what you did, what the simulator did, and what a real glider would do. A flight recording or a page of a flight manual is worth a lot.

## Translators

```
python3 tools/words.py new de
```

makes `game/languages/de.po`, to fill in with any text editor or with Poedit. Then `python3 tools/words.py` says what is missing.

## Programmers

The [README](README.md) explains how to build it. Before a large change, open an issue, so that nobody works for nothing. The [open questions](docs/open-questions.md) say what was decided and why.

A few rules keep the simulator honest:

- **Behaviour comes from physics**, never from a special case. Lift and clouds are never placed by hand.
- **Numbers have a source**, or the word "estimated". That goes for gliders, instruments and air.
- **The simulation doesn't know the display.** `crates/soaring-core` must not depend on Godot.
- **No single area.** Positions are earth-centred and in double precision.
- **Only what may be shared under the GPL**, version 3 or later: code, models, data and drawings. Name where they come from. OpenStreetMap data stays in its own file.

Before a pull request:

```
cargo fmt
cargo clippy --release --all-targets
cargo test --release -p soaring-core
python3 tools/words.py
python3 tools/shaders.py
godot --headless --path game -s tests/controls.gd
godot --headless --path game -s tests/pages.gd
godot --headless --path game -s tests/real_days.gd
godot --headless --path game -s tests/damaged.gd
godot --headless --path game -s tests/launcher.gd
godot --headless --path game -s tests/cockpits.gd
godot --headless --path game -s tests/computer.gd
godot --headless --path game -s tests/downloads.gd
godot --headless --path game -s tests/finer.gd
```

The same checks run by themselves on each pull request, on Linux and Windows, so run here only those that your change concerns.

`cargo test` leaves out the slow tests, most of which simulate air. GitHub runs them. After changing the physics of the air, run here those that concern it, and always the following, because two of them need the real terrain, which GitHub doesn't have:

```
cargo test --release -p soaring-core --test real_day -- --ignored
```

After changing how a flight begins, goes on or ends, also let the game play itself. In some ten minutes, it flies in several kinds of weather and from each kind of start, watches a flight again, begins every lesson, and reports errors in scripts. Without the terrain, or with `-- --made-up` at the end, it does so over terrain that it makes up, as the checks of pull requests do:

```
godot --headless --path game -s tests/flying.gd
```

It takes less than half as long in three parts at the same time: `-- --part=1/3`, `-- --part=2/3` and `-- --part=3/3`. One part alone is often enough. Its limits are in real time, so run nothing else heavy beside it.

If there are packed squares of several places in `data/terrain`, `tests/lands.gd` goes from one to the other in the same game, in about a minute.

By contributing, you agree that your work is published under the licence of the project.

VR can be tried without a headset, with [Monado](https://monado.freedesktop.org) and its simulated one: start `monado-service` with `SIMULATED_ENABLE=1 XRT_COMPOSITOR_NULL=1`, then the game with `XR_RUNTIME_JSON` set to Monado's `openxr_monado.json`.

The flight computer is the real XCSoar, which is built apart from the game: see [tools/xcsoar](tools/xcsoar/README.md). Without it, the game works and its screen stays dark.

## Making a version

`python3 tools/package.py windows --zip` makes `dist/picsim-windows`, a folder that runs without installing anything, and the same in one file. `linux` instead of `windows` makes the Linux version. Both take the squares around LFNL and the catalogue of `data/terrain`, or else its loose tiles. `test-windows` runs the tests as Windows programs. The first lines of `tools/package.py` say what it needs.

For everybody, GitHub makes them when a version tag arrives:

```
python3 tools/version.py 0.2.0        # changes it everywhere
                                      # then describe and date it in CHANGELOG.md, and commit
git tag v0.2.0
git push origin main v0.2.0
```

It runs every check, packs both systems with the published terrain, starts each package, the Windows one on a real Windows, and only then publishes. It stops if the tag, the files and the changelog don't agree. A tag such as `v0.2.0-beta.1` is published as a trial version.

The terrain is too large to be made there, and rarely changes. It has a release of its own, whose name is in `.github/workflows/release.yml`. After changing the terrain, `python3 tools/package.py terrain` makes `dist/terrain/lfnl-squares.zip`. Publish it under a new name, such as `terrain-lfnl-4`, and change both names in that file: it still unpacks `lfnl-light.zip`, with the loose tiles of version 0.3.0.
