//! What grows on the ground that `terrain.rs` shows and is too small for its images: grass and vines. It is made by
//! squares around the camera, in the axes of the tile that holds each.

use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{Mesh, MultiMesh, MultiMeshInstance3D};
use godot::prelude::*;
use soaring_core::geo::TileId;
use soaring_core::mesh;
use soaring_core::tileset::Relief;

/// Numbers that Godot wants for each plant: where it stands, then those of its own.
pub const NUMBERS: usize = 16;

/// How a kind of plants is spread.
pub struct Spread {
    /// Each square is as wide as a tile of this zoom.
    pub square: u32,
    /// How far there are any, metres.
    pub reach: f32,
    /// Whether to show fewer and fewer of them, as they get too small to tell apart.
    pub thins_out: bool,
}

/// The ground that plants stand on.
pub struct Ground<'a> {
    pub tile: TileId,
    pub relief: &'a Relief,
    /// See `mesh::build`.
    pub step: usize,
}

impl Ground<'_> {
    /// The part of the tile that a square covers: its north-west corner, then its width.
    pub fn part(&self, square: TileId) -> ([f32; 2], f32) {
        let n = 1u32 << (square.z - self.tile.z);
        let start = |s: u32, t: u32| (s - t * n) as f32 / n as f32;
        ([start(square.x, self.tile.x), start(square.y, self.tile.y)], 1.0 / n as f32)
    }

    /// The middle of a square.
    pub fn middle(&self, square: TileId) -> Vector3 {
        let ([u, v], wide) = self.part(square);
        self.place([u + wide / 2.0, v + wide / 2.0])
    }

    /// A tile is small enough for the earth to be flat below it.
    pub fn place(&self, [u, v]: [f32; 2]) -> Vector3 {
        let width = self.tile.width() as f32;
        let height = mesh::height(self.relief, self.step, u, v) - self.relief.sample(0.5, 0.5) as f32;
        Vector3::new((u - 0.5) * width, height, (v - 0.5) * width)
    }
}

/// Numbers from 0 to 1, always the same for the same square.
pub struct Dice(u32);

impl Dice {
    pub fn of(square: TileId) -> Self {
        Self((square.x.wrapping_mul(73_856_093) ^ square.y.wrapping_mul(19_349_663)) | 1)
    }

    pub fn roll(&mut self) -> f32 {
        // Xorshift, by George Marsaglia.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// Copies of a plant, `NUMBERS` for each. `None` without any.
pub fn stand(plant: &Gd<Mesh>, numbers: Vec<f32>) -> Option<Gd<MultiMeshInstance3D>> {
    if numbers.is_empty() {
        return None;
    }
    let mut many = MultiMesh::new_gd();
    many.set_transform_format(TransformFormat::TRANSFORM_3D);
    many.set_use_custom_data(true);
    many.set_mesh(plant);
    many.set_instance_count((numbers.len() / NUMBERS) as i32);
    many.set_buffer(&PackedFloat32Array::from(numbers));
    let mut node = MultiMeshInstance3D::new_alloc();
    node.set_multimesh(&many);
    node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    Some(node)
}

impl Spread {
    /// Shows as many plants of a square as can be told apart from so far.
    pub fn thin_out(&self, node: &Gd<MultiMeshInstance3D>, distance: f32) {
        if !self.thins_out {
            return;
        }
        let Some(mut many) = node.get_multimesh() else { return };
        let part = (1.25 - distance / self.reach).clamp(0.2, 1.0);
        let shown = (many.get_instance_count() as f32 * part) as i32;
        many.set_visible_instance_count(shown);
    }
}
