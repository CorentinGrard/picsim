//! Blades of grass around the camera, on the ground that `terrain.rs` shows.

use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{Mesh, MultiMesh, MultiMeshInstance3D};
use godot::prelude::*;
use soaring_core::cover::Cover;
use soaring_core::geo::TileId;
use soaring_core::mesh;
use soaring_core::tileset::Relief;

/// Grass is made by squares, as wide as a tile of this zoom: 14 m in France.
pub const SQUARE: u32 = 21;
/// Tufts for each square metre next to the camera, and how far there are any, metres.
const TUFTS: f32 = 30.0;
pub const REACH: f32 = 42.0;
/// Numbers that Godot wants for each tuft: where it stands, then those of its own.
const NUMBERS: usize = 16;

/// How high grass stands in a meadow and on a strip, metres. Estimated.
const MEADOW: f32 = 0.16;
const MOWN: f32 = 0.07;

/// The part of a tile that a square covers: its north-west corner, then its width.
fn part(tile: TileId, square: TileId) -> ([f32; 2], f32) {
    let n = 1u32 << (square.z - tile.z);
    let start = |s: u32, t: u32| (s - t * n) as f32 / n as f32;
    ([start(square.x, tile.x), start(square.y, tile.y)], 1.0 / n as f32)
}

/// The middle of a square, from the origin of the tile that holds it.
pub fn middle(tile: TileId, relief: &Relief, step: usize, square: TileId) -> Vector3 {
    let ([u, v], wide) = part(tile, square);
    place(tile, relief, step, [u + wide / 2.0, v + wide / 2.0])
}

/// A tile is small enough for the earth to be flat below it.
fn place(tile: TileId, relief: &Relief, step: usize, [u, v]: [f32; 2]) -> Vector3 {
    let width = tile.width() as f32;
    let height = mesh::height(relief, step, u, v) - relief.sample(0.5, 0.5) as f32;
    Vector3::new((u - 0.5) * width, height, (v - 0.5) * width)
}

/// Numbers from 0 to 1, always the same for the same square.
struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        // Xorshift, by George Marsaglia.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// The grass of a square, in the axes of the tile that holds it. Tufts are in no order, so showing only the first ones
/// thins them out evenly.
pub fn grow(
    tuft: &Gd<Mesh>,
    cover: &Cover,
    tile: TileId,
    relief: &Relief,
    step: usize,
    square: TileId,
) -> Option<Gd<MultiMeshInstance3D>> {
    let ([u, v], wide) = part(tile, square);
    let across = square.width() as f32;
    let count = (across * across * TUFTS) as usize;
    let mut dice = Dice((square.x.wrapping_mul(73_856_093) ^ square.y.wrapping_mul(19_349_663)) | 1);
    let places: Vec<[f32; 2]> =
        (0..count).map(|_| [u + dice.roll() * wide, v + dice.roll() * wide]).collect();
    let mut numbers = Vec::with_capacity(count * NUMBERS);
    for (at, [meadow, field, wild, trees]) in places.iter().zip(cover.at(tile, &places)) {
        // The image has the last word, in the shader: see `grass.gdshader`.
        let grown = if cover.is_strip(tile, *at) {
            MOWN
        } else {
            MEADOW * (meadow + 0.6 * field + 0.9 * wild + 0.7 * trees)
        };
        let (turn, more, own) = (dice.roll() * std::f32::consts::TAU, dice.roll(), dice.roll());
        if grown * meadow.max(field).max(wild).max(trees) < 0.02 {
            continue;
        }
        let foot = place(tile, relief, step, *at);
        let high = grown * (0.6 + 0.8 * more);
        let broad = 0.10 + 0.5 * high;
        let (sin, cos) = turn.sin_cos();
        numbers.extend([broad * cos, 0.0, broad * sin, foot.x]);
        numbers.extend([0.0, high, 0.0, foot.y]);
        numbers.extend([-broad * sin, 0.0, broad * cos, foot.z]);
        numbers.extend([at[0], at[1], own, high]);
    }
    if numbers.is_empty() {
        return None;
    }
    let mut many = MultiMesh::new_gd();
    many.set_transform_format(TransformFormat::TRANSFORM_3D);
    many.set_use_custom_data(true);
    many.set_mesh(tuft);
    many.set_instance_count((numbers.len() / NUMBERS) as i32);
    many.set_buffer(&PackedFloat32Array::from(numbers));
    let mut node = MultiMeshInstance3D::new_alloc();
    node.set_multimesh(&many);
    node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    Some(node)
}

/// How many tufts of a square to show from so far: fewer and fewer, as they get too small to tell apart.
pub fn thin_out(node: &Gd<MultiMeshInstance3D>, distance: f32) {
    let Some(mut many) = node.get_multimesh() else { return };
    let part = (1.25 - distance / REACH).clamp(0.2, 1.0);
    let shown = (many.get_instance_count() as f32 * part) as i32;
    many.set_visible_instance_count(shown);
}
