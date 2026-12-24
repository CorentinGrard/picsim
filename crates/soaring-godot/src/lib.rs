//! Connects the simulation to Godot. Logic belongs in `soaring-core`.

mod loader;
mod terrain;

use godot::prelude::*;

struct SoaringExtension;

#[gdextension]
unsafe impl ExtensionLibrary for SoaringExtension {}
