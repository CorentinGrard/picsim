//! Rows of vines around the camera, each where the aerial images show it.

use crate::plants::{Dice, Ground, NUMBERS, Spread};
use soaring_core::cover::Cover;
use soaring_core::geo::TileId;

/// By squares of 55 m in France. Further away, the ground takes the colour of their leaves: `vine_leaves.gdshaderinc` has
/// the same reach.
pub const SPREAD: Spread = Spread { square: 19, reach: 170.0, thins_out: false };
/// How long the piece of a row is that is repeated, metres, as on the picture of `tools/vines.py`.
const LENGTH: f32 = 2.0;

/// The rows of a square.
pub fn grow(cover: &Cover, ground: &Ground, square: TileId) -> Vec<f32> {
    let ([u, v], wide) = ground.part(square);
    let half = LENGTH / 2.0 / ground.tile.width() as f32;
    let mut dice = Dice::of(square);
    let mut numbers = Vec::new();
    for piece in cover.vines(square, LENGTH) {
        let at = [u + piece.at[0] * wide, v + piece.at[1] * wide];
        let foot = ground.place(at);
        // It follows the ground along its row.
        let end = |side: f32| {
            ground.place([0, 1].map(|axis| (at[axis] + side * half * piece.along[axis]).clamp(0.0, 1.0))).y
        };
        let climb = end(1.0) - end(-1.0);
        let [east, south] = piece.along;
        // Some grew more than others.
        let high = 0.88 + 0.24 * dice.roll();
        // Seen from either side, so that pieces look less alike.
        let way = if dice.roll() < 0.5 { 1.0 } else { -1.0 };
        numbers.reserve(NUMBERS);
        numbers.extend([way * LENGTH * east, 0.0, -way * south, foot.x]);
        numbers.extend([way * climb, high, 0.0, foot.y]);
        numbers.extend([way * LENGTH * south, 0.0, way * east, foot.z]);
        numbers.extend([at[0], at[1], dice.roll(), high]);
    }
    numbers
}
