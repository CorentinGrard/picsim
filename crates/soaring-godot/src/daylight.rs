//! The light in a cockpit, and its pieces made ready to be drawn. See `soaring_core::daylight`.

use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture3D, mesh};
use godot::prelude::*;
use soaring_core::daylight::{RAYS, Surfaces, Triangle, join, plate};

type V = glam::Vec3;

fn triangles(faces: &PackedVector3Array) -> impl Iterator<Item = Triangle> {
    faces.as_slice().as_chunks::<3>().0.iter().map(|t| t.map(|p| V::new(p.x, p.y, p.z)))
}

/// Add everything that light can fall on, then ask for the pieces.
#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct Daylight {
    given: Vec<(Triangle, f32)>,
    surfaces: Option<Surfaces>,
    /// Whether a rough guess of the light is enough, for a small picture. Set it first.
    #[var]
    rough: bool,
}

#[godot_api]
impl Daylight {
    /// `bright`: the part of the light that these triangles send back.
    #[func]
    fn add(&mut self, faces: PackedVector3Array, bright: f32) {
        self.given.extend(triangles(&faces).map(|t| (t, bright)));
        self.surfaces = None;
    }

    fn surfaces(&mut self) -> &Surfaces {
        let (given, bounces) = (&self.given, if self.rough { 0 } else { 2 });
        self.surfaces.get_or_insert_with(|| Surfaces::new(given, bounces))
    }

    fn rays(&self) -> usize {
        if self.rough { RAYS / 4 } else { RAYS }
    }

    /// The arrays of a mesh for these triangles, with the light on each point as its colour: its square root, so that dark
    /// places are finer. `moved`: where the piece is while the light is worked out. `sharp`: degrees.
    #[func]
    fn finish(&mut self, faces: PackedVector3Array, sharp: f32, moved: Transform3D) -> VarArray {
        let skin = join(&triangles(&faces).collect::<Vec<_>>(), sharp.to_radians());
        let give = |v: &V| Vector3::new(v.x, v.y, v.z);
        let there = |v: Vector3| V::new(v.x, v.y, v.z);
        let places: Vec<(V, V)> = skin
            .points
            .iter()
            .zip(&skin.normals)
            .map(|(p, n)| (there(moved * give(p)), there(moved.basis * give(n)).normalize_or_zero()))
            .collect();
        let rays = self.rays();
        let lights = self.surfaces().lights(&places, rays);
        let mut arrays = VarArray::new();
        arrays.resize(mesh::ArrayType::MAX.ord() as usize, &Variant::nil());
        let mut set = |kind: mesh::ArrayType, what: Variant| arrays.set(kind.ord() as usize, &what);
        set(
            mesh::ArrayType::VERTEX,
            skin.points.iter().map(give).collect::<PackedVector3Array>().to_variant(),
        );
        set(
            mesh::ArrayType::NORMAL,
            skin.normals.iter().map(give).collect::<PackedVector3Array>().to_variant(),
        );
        let colours: PackedColorArray =
            lights.iter().map(|l| l.clamp(0.0, 1.0).sqrt()).map(|l| Color::from_rgb(l, l, l)).collect();
        set(mesh::ArrayType::COLOR, colours.to_variant());
        set(
            mesh::ArrayType::INDEX,
            skin.indices.iter().map(|&i| i as i32).collect::<PackedInt32Array>().to_variant(),
        );
        arrays
    }

    /// The light on one place that faces this way.
    #[func]
    fn at(&mut self, place: Vector3, normal: Vector3) -> f32 {
        let there = |v: Vector3| V::new(v.x, v.y, v.z);
        self.surfaces().lights(&[(there(place), there(normal).normalize_or_zero())], RAYS)[0]
    }

    /// The light on small things anywhere in a box, `x`, `y` and `z` points each way: see `Surfaces::field`.
    #[func]
    fn field(&mut self, from: Vector3, to: Vector3, x: i32, y: i32, z: i32) -> Option<Gd<ImageTexture3D>> {
        let mut points = Vec::new();
        for k in 0..z {
            for j in 0..y {
                for i in 0..x {
                    let part = |i: i32, n: i32| (i as f32 + 0.5) / n as f32;
                    let p = from + (to - from) * Vector3::new(part(i, x), part(j, y), part(k, z));
                    points.push(V::new(p.x, p.y, p.z));
                }
            }
        }
        let light = self.surfaces().field(&points);
        let mut layers: Array<Gd<Image>> = Array::new();
        for layer in light.chunks_exact((x * y) as usize) {
            let bytes: PackedByteArray = layer.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
            let mut image = Image::create_from_data(x, y, false, Format::RGBAF, &bytes)?;
            image.convert(Format::RGBAH);
            layers.push(&image);
        }
        let mut texture = ImageTexture3D::new_gd();
        (texture.create(Format::RGBAH, x, y, z, false, &layers) == godot::global::Error::OK)
            .then_some(texture)
    }

    /// Triangles of a plate with holes, anticlockwise with y up. No edge is longer than `longest`.
    #[func]
    fn plate(
        outline: PackedVector2Array,
        holes: Array<PackedVector2Array>,
        longest: f32,
    ) -> PackedVector2Array {
        let flat = |ring: &PackedVector2Array| {
            ring.as_slice().iter().map(|p| glam::Vec2::new(p.x, p.y)).collect::<Vec<_>>()
        };
        let holes: Vec<_> = holes.iter_shared().map(|h| flat(&h)).collect();
        plate(&flat(&outline), &holes, longest).iter().flatten().map(|p| Vector2::new(p.x, p.y)).collect()
    }
}
