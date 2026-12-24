# Soaring Sim (working name)

An open-source soaring simulator: fly gliders over real terrain, in air that behaves like the real thing.

> **Status, 2026-12-24:** prototype. You can fly a Grob Twin III in still air over the real relief around LFNL (Saint-Martin-de-Londres). There is no lift, wind or landing yet. The prototype also decides whether Godot is kept.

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

- A large fleet of gliders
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

You need [Godot 4.8](https://godotengine.org/download), Rust 1.94 or later, and Python 3 with NumPy and Pillow. It has only been run on Linux so far.

Prepare the terrain once. This downloads several GB from IGN:

```
python3 tools/terrain/terrain.py download tools/terrain/areas/lfnl.json
python3 tools/terrain/terrain.py build tools/terrain/areas/lfnl.json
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

You start in a steady glide, 900 m above the airfield, facing Pic Saint-Loup.

| Control | Mouse and keyboard |
| --- | --- |
| Stick | Click, then move the mouse; or arrow keys |
| Pedals | A and D (Q and D on a French keyboard) |
| Airbrakes | S opens, W closes (S and Z) |
| Trim for the current speed | T |
| Look around | Hold the right mouse button |
| Outside view, free camera | C, F |
| Pause, restart, release the mouse | Space, Enter, Escape |

A joystick takes over as soon as it moves. Its third axis works the pedals.

To measure performance, run `godot --path game -- --benchmark`. The options are listed in `game/benchmark.gd`.

## Code

| Folder | Content |
| --- | --- |
| `crates/soaring-core` | Flight, world and terrain logic, without any display. Test it with `cargo test --release -p soaring-core`. |
| `crates/soaring-godot` | Connects it to Godot |
| `game` | Godot project |
| `tools/terrain` | [Terrain preparation](tools/terrain/README.md) |

## Documents

- [Requirements](docs/requirements.md): what the simulator must do
- [Open questions](docs/open-questions.md): what is still to be decided

This project is not affiliated with Condor.
