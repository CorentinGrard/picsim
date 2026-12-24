# Soaring Sim

An open-source glider simulator, comparable in purpose to Condor. Read `README.md`, `docs/requirements.md` and `docs/open-questions.md` first.

## Current state

- Terrain prototype: Godot 4.8 for display, Rust for the simulation, Python for terrain preparation. `README.md` explains how to build and run it.
- **The stack is on trial.** It is final only if the prototype passes the test in `docs/open-questions.md`, question 4. Discuss any other engine, language or large dependency with the project owner first.
- Only the requirements listed as "Confirmed" come from the project owner. The others are proposals: don't present them as decisions.

## Rules

- Simulation logic goes in `crates/soaring-core`, which must never depend on Godot, so it can be tested without a display and kept if the engine changes.
- Positions are earth-centred and in double precision. Nothing may assume a single area.
- This project stands alone. Don't link it to other projects on this computer unless asked.
- Record each decision in `docs/open-questions.md` with its date and reason, and update the requirements it affects.
- Keep requirements about what the simulator does, not how it is built.
- Only use data that may be redistributed, and credit its source.
