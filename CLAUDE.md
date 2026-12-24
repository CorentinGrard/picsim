# Soaring Sim

An open-source glider simulator, comparable in purpose to Condor. Read `README.md`, `docs/requirements.md` and `docs/open-questions.md` first.

## Current state

- Prototype: the Twin III flies in still air over the terrain around LFNL. Godot 4.8 for display, Rust for the simulation, Python for terrain preparation. `README.md` explains how to build and run it.
- **The stack is on trial.** It is final only if the prototype passes the test in `docs/open-questions.md`, question 4. Discuss any other engine, language or large dependency with the project owner first.
- Only the requirements listed as "Confirmed" come from the project owner. The others are proposals: don't present them as decisions.

## Rules

- Simulation logic goes in `crates/soaring-core`, which must never depend on Godot, so it can be tested without a display and kept if the engine changes.
- Positions are earth-centred and in double precision. Nothing may assume a single area.
- Glider data gives its source, or says "estimated". Behaviour such as adverse yaw must come from the physics, never from a special case.
- After changing the flight model or glider data, run `cargo test --release -p soaring-core`: it flies the glider and compares it with the published polar.
- This project stands alone. Don't link it to other projects on this computer unless asked.
- Record each decision in `docs/open-questions.md` with its date and reason, and update the requirements it affects.
- Keep requirements about what the simulator does, not how it is built.
- Only use data that may be redistributed, and credit its source.
