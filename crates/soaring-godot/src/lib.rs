//! Connects the simulation to Godot. Logic belongs in `soaring-core`.

mod blocks;
mod clouds;
mod computer;
mod daylight;
mod devices;
mod flights;
mod fog;
mod glider;
mod grass;
mod land;
mod launches;
mod layers;
#[cfg(target_os = "linux")]
mod leaving;
mod lessons;
mod loader;
mod plants;
mod program;
mod scenery;
mod sky;
mod sound;
mod storm;
mod terrain;
mod threads;
mod vines;

use godot::prelude::*;

struct SoaringExtension;

#[gdextension]
unsafe impl ExtensionLibrary for SoaringExtension {
    #[cfg(target_os = "linux")]
    fn on_stage_deinit(stage: InitStage) {
        if stage == InitStage::Scene {
            leaving::watch();
        }
    }
}
