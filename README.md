# Soaring Sim (working name)

An open-source soaring simulator: fly gliders over real terrain, in air that behaves like the real thing.

> **Status, 2026-12-24:** requirements only. There is no code, and no technology has been chosen.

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

## Documents

- [Requirements](docs/requirements.md): what the simulator must do
- [Open questions](docs/open-questions.md): what is still to be decided, including the technology

This project is not affiliated with Condor.
