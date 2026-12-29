# PicSim

An open-source glider simulator, comparable in purpose to Condor. Read `README.md`, `docs/requirements.md` and `docs/open-questions.md` first.

## Current state

- Prototype: 108 gliders soar in simulated air, under simulated cumulus and in mountain waves with rotors, over the terrain around LFNL, and land. Godot 4.8 for display, Rust for the simulation, Python for terrain preparation. `README.md` explains how to build and run it, `docs/flying.md` how to fly it, and `CONTRIBUTING.md` how to publish a version.
- **The stack is on trial.** It is final only if the prototype passes the test in `docs/open-questions.md`, question 4. Discuss any other engine, language or large dependency with the project owner first.
- Only the requirements listed as "Confirmed" come from the project owner. The others are proposals: don't present them as decisions.

## Rules

- Simulation logic goes in `crates/soaring-core`, which must never depend on Godot, so it can be tested without a display and kept if the engine changes.
- Positions are earth-centred and in double precision. Nothing may assume a single area.
- Glider data gives its source, or says "estimated". Behaviour such as adverse yaw must come from the physics, never from a special case.
- Lift and clouds are never placed by hand: they come from the simulated air in `crates/soaring-core/src/atmosphere`. After changing its physics, raise `SAVED_VERSION` in `live.rs`, or old saved air will be used.
- Published figures of gliders are in `crates/soaring-core/data/gliders.csv`, their shapes in `shapes.csv`, for both the flight model and the drawing, and what test pilots reported in `handling.csv`. After changing them or the forces on the wing or tail, replace `fitted.csv` with what the `fit` example prints.
- Colours, letters, icons and spacing of the interface are in `game/look.gd` only, and mean what question 47 of `docs/open-questions.md` says. After changing a page, run `godot --headless --path game -s tests/pages.gd`.
- Detailed models in `game/models` are built by `tools/models`, never changed by hand. After changing one, or the hull of its glider in `shapes.csv`, build it again and run `godot --headless --path game -s tests/cockpits.gd`. Every instrument stays an object of its own.
- Words shown to the player go through `Words.say`, with their translation in `game/languages`. After changing any, run `python3 tools/words.py`: it must find nothing.
- After changing how controls are read (`rig.gd`, `rig_guide.gd`, `pilot.gd`), run `godot --headless --path game -s tests/controls.gd`.
- OpenStreetMap data stays in `landmarks.csv`, apart from the rest, because of its licence.
- After changing the flight model, glider data or air, run `cargo test --release -p soaring-core`: it compares the glider with its published polar, and the air with theory and measurements.
- After changing the headset (`headset.gd`), the camera or a shader of the sky, try it with Monado's simulated headset: see `CONTRIBUTING.md`. Both eyes must agree, and the ordinary picture must not change.
- The version is changed with `tools/version.py` only. Say in `CHANGELOG.md` what players will notice. Never move or reuse a published tag.
- The repository is meant for the public: nothing private in files, pictures, logs or commit messages. Write for any cockpit, screen and headset, and never describe a particular installation.
- Linux and Windows are both supported. After changing how files are read or a dependency, run `python3 tools/package.py test-windows`.
- This project stands alone. Don't link it to other projects on this computer unless asked.
- Record each decision in `docs/open-questions.md` with its date and reason, and update the requirements it affects.
- Keep requirements about what the simulator does, not how it is built.
- The licence is GPL 3 or later. Only use code, models and data that may be redistributed with it, and credit their source.
