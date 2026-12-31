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
- Published figures of gliders are in `crates/soaring-core/data/gliders.csv`, their shapes in `shapes.csv`, for both the flight model and the drawing, and what test pilots reported in `handling.csv`. After changing them, `polars.csv` or the forces on the wing or tail, replace `fitted.csv` with what the `fit` example prints.
- Polars measured in flight are in `polars.csv` beside them, and win over the figures of the makers. Only published ones that may be used in an open project: don't ask for others. `tests/polars.rs` compares ours with them: its list of types that are not good enough yet may only get shorter. The `sheets` example shows each glider beside the real one, over the pictures that `tools/drawings.py` fetches. Those are not ours to pass on: never add them to the repository.
- Colours, letters, icons and spacing of the interface are in `game/look.gd` only, and mean what question 47 of `docs/open-questions.md` says. After changing a page, run `godot --headless --path game -s tests/pages.gd`.
- Detailed models in `game/models` are built by `tools/models`, never changed by hand. After changing one, or the hull of its glider in `shapes.csv`, build it again and run `godot --headless --path game -s tests/cockpits.gd`. Every instrument stays an object of its own.
- Words shown to the player go through `Words.say`, with their translation in `game/languages`. After changing any, run `python3 tools/words.py`: it must find nothing.
- After changing how controls are read (`rig.gd`, `rig_guide.gd`, `pilot.gd`), run `godot --headless --path game -s tests/controls.gd`.
- OpenStreetMap data stays in `landmarks.csv`, apart from the rest, because of its licence.
- After changing the flight model, glider data or air, run the tests of what changed: they compare the glider with its published polar, and the air with theory and measurements. See "Tests" below.
- After changing the headset (`headset.gd`), the camera or a shader of the sky, try it with Monado's simulated headset: see `CONTRIBUTING.md`. Both eyes must agree, and the ordinary picture must not change.
- The version is changed with `tools/version.py` only. Say in `CHANGELOG.md` what players will notice. Never move or reuse a published tag.
- The repository is meant for the public: nothing private in files, pictures, logs or commit messages. Write for any cockpit, screen and headset, and never describe a particular installation.
- Linux and Windows are both supported. After changing how files are read or a dependency, run `python3 tools/package.py test-windows`.
- This project stands alone. Don't link it to other projects on this computer unless asked.
- Record each decision in `docs/open-questions.md` with its date and reason, and update the requirements it affects.
- Keep requirements about what the simulator does, not how it is built.
- The licence is GPL 3 or later. Only use code, models and data that may be redistributed with it, and credit their source.

## Tests

GitHub runs every test after each push, so don't run them all here. Waiting for tests once took a quarter of the working time.

- **While working**, run only the tests of what changed, in less than a minute: `cargo test --release -p soaring-core --test flight`, or `--lib -- fog` for those inside a file.
- **Before a commit**, once: `cargo fmt`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release -p soaring-core`, `python3 tools/words.py`, `python3 tools/shaders.py`, and the tests in `game/tests` that the rules above ask for. Don't repeat what has passed since the last change that it could notice.
- **Slow tests** are marked `#[ignore = "slow"]`, and `cargo test` leaves them out. After changing the physics that one of them tries, run that one: `cargo test --release -p soaring-core <its name> -- --ignored`. After any change to the physics of the air, run `--test real_day -- --ignored` once before the commit: two of its tests need the real terrain, which GitHub doesn't have. Mark a new test in the same way if it takes more than about 10 seconds.
- **`tests/flying.gd`** once, at the end of a feature that changes how a flight begins, goes on or ends, and only the part concerned, with `--part`. Its limits are in real time: with anything else heavy beside it, it fails for no reason.
- **After a push**, go on with the next task while GitHub checks, with `gh run watch` in the background. Say that something is done only once its checks have passed. If they fail, repair that before anything else.
- **Long measurements**, such as the examples that try many days or places: one or two cases first, then all of them once, in the background.
