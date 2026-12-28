//! Connects the simulation to Godot. Logic belongs in `soaring-core`.

mod blocks;
mod clouds;
mod flights;
mod fog;
mod glider;
mod grass;
mod launches;
mod layers;
mod lessons;
mod loader;
mod scenery;
mod sky;
mod sound;
mod storm;
mod terrain;
mod threads;

use godot::prelude::*;

struct SoaringExtension;

#[gdextension]
unsafe impl ExtensionLibrary for SoaringExtension {}
