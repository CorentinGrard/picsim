//! Blades of grass around the camera.

use crate::plants::{Dice, Ground, Spread};
use soaring_core::cover::Cover;
use soaring_core::geo::TileId;

/// By squares of 14 m in France.
pub const SPREAD: Spread = Spread { square: 21, reach: 42.0, thins_out: true };
/// Tufts for each square metre next to the camera.
const TUFTS: f32 = 30.0;

/// How high grass stands in a meadow and on a strip, metres. Estimated.
const MEADOW: f32 = 0.16;
const MOWN: f32 = 0.07;

/// The tufts of a square. They are in no order, so showing only the first ones thins them out evenly.
pub fn grow(cover: &Cover, ground: &Ground, square: TileId) -> Vec<f32> {
    let ([u, v], wide) = ground.part(square);
    let across = square.width() as f32;
    let count = (across * across * TUFTS) as usize;
    let mut dice = Dice::of(square);
    let places: Vec<[f32; 2]> =
        (0..count).map(|_| [u + dice.roll() * wide, v + dice.roll() * wide]).collect();
    let mut numbers = Vec::with_capacity(count * crate::plants::NUMBERS);
    let bare = cover.are_ways(ground.tile, &places);
    for ((at, [meadow, field, wild, trees]), bare) in
        places.iter().zip(cover.at(ground.tile, &places)).zip(bare)
    {
        // The image has the last word, in the shader: see `grass.gdshader`.
        let grown = if cover.is_strip(ground.tile, *at) {
            MOWN
        } else {
            MEADOW * (meadow + 0.6 * field + 0.9 * wild + 0.7 * trees)
        };
        let (turn, more, own) = (dice.roll() * std::f32::consts::TAU, dice.roll(), dice.roll());
        if bare || grown * meadow.max(field).max(wild).max(trees) < 0.02 {
            continue;
        }
        let foot = ground.place(*at);
        let high = grown * (0.6 + 0.8 * more);
        let broad = 0.10 + 0.5 * high;
        let (sin, cos) = turn.sin_cos();
        numbers.extend([broad * cos, 0.0, broad * sin, foot.x]);
        numbers.extend([0.0, high, 0.0, foot.y]);
        numbers.extend([-broad * sin, 0.0, broad * cos, foot.z]);
        numbers.extend([at[0], at[1], own, high]);
    }
    numbers
}
