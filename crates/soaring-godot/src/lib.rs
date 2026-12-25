//! Connects the simulation to Godot. Logic belongs in `soaring-core`.

mod clouds;
mod glider;
mod loader;
mod scenery;
mod sky;
mod sound;
mod terrain;
mod threads;

use godot::prelude::*;

struct SoaringExtension;

#[gdextension]
unsafe impl ExtensionLibrary for SoaringExtension {}
