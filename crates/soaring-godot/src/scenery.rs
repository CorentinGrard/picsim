use crate::loader::Loader;
use crate::terrain::{Terrain, placement};
use glam::DVec3;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, Material, Mesh, MeshInstance3D, MultiMesh, MultiMeshInstance3D};
use godot::prelude::*;
use soaring_core::geo::{Frame, Geodetic, TileId};
use soaring_core::models::{self, Material as Stuff, Plot, Solid};
use soaring_core::scenery::{SCENERY_ZOOM, Tree, Wood};
use soaring_core::tileset::{LAND_ZOOM, Tileset, WOOD_PIXELS};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Numbers that Godot wants for each tree: where it stands, then its colour.
const NUMBERS: usize = 16;
/// What casts shadows is on this layer, which the sun looks at.
const CASTERS: u32 = 4;
/// The camera may move this far before the detailed trees are chosen again, metres.
const STRIDE: f32 = 12.0;

/// One tile, ready to show.
struct Prepared {
    frame: Frame,
    trees: Vec<f32>,
    solid: Solid,
    /// Highest and lowest point of the trees above the frame.
    heights: (f32, f32),
}

struct Shown {
    frame: Frame,
    trees: PackedFloat32Array,
    heights: (f32, f32),
    forest: Option<Gd<MultiMeshInstance3D>>,
    /// The same trees, seen by the sun only.
    shade: Option<Gd<MultiMeshInstance3D>>,
    solid: Option<Gd<MeshInstance3D>>,
    distance: f32,
}

impl Shown {
    fn nodes(&self) -> impl Iterator<Item = Gd<Node3D>> + use<> {
        let trees = [&self.forest, &self.shade].map(|n| n.clone().map(|n| n.upcast::<Node3D>()));
        trees.into_iter().flatten().chain(self.solid.clone().map(|n| n.upcast::<Node3D>()))
    }
}

/// Streams trees, buildings and power lines around the camera.
///
/// Trees come in two shapes, both drawn many at a time. The shaders choose between them tree by tree,
/// from the distance, so that no line shows in the landscape.
#[derive(GodotClass)]
#[class(init, base=Node3D)]
pub struct Scenery {
    /// A tree of radius 1 and height 1, with leaves, and a simple one for far away.
    #[export]
    leafy: Option<Gd<Mesh>>,
    #[export]
    simple: Option<Gd<Mesh>>,
    /// The simplest one, to cast shadows.
    #[export]
    shading: Option<Gd<Mesh>>,
    #[export]
    building_material: Option<Gd<Material>>,
    #[export]
    cable_material: Option<Gd<Material>>,
    /// How far trees are drawn, how far they have leaves, and how far buildings are drawn, metres.
    #[export]
    #[init(val = 2000.0)]
    trees_to: f32,
    #[export]
    #[init(val = 350.0)]
    leaves_to: f32,
    #[export]
    #[init(val = 3500.0)]
    buildings_to: f32,
    /// How far trees and buildings cast shadows, metres. 0 for none.
    #[export]
    shadows_to: f32,

    source: Option<Source>,
    tiles: HashMap<TileId, Shown>,
    near: Option<Gd<MultiMeshInstance3D>>,
    /// Where the camera was when the detailed trees were chosen, earth-centred.
    chosen_at: Option<DVec3>,
    near_count: usize,
    frame: Option<DVec3>,
    missing: usize,
    base: Base<Node3D>,
}

struct Source {
    tiles: Arc<Tileset>,
    loader: Loader<Prepared>,
}

fn linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// The same tree always looks the same way.
fn dice(tree: &Tree) -> u32 {
    let mut h = tree.at[0].to_bits() ^ tree.at[1].to_bits().rotate_left(13);
    h = (h ^ (h >> 16)).wrapping_mul(0x45d9_f3b3);
    h ^ (h >> 15)
}

fn prepare(tiles: &Tileset, id: TileId) -> Result<Prepared, String> {
    let scenery = tiles.read_scenery(id).map_err(|e| e.to_string())?;
    let relief = tiles.read(id).map_err(|e| e.to_string())?.relief;
    let plot = Plot::new(id, &relief);
    let within = 1u32 << (SCENERY_ZOOM - LAND_ZOOM);
    let woods = tiles.read_woods(id.x / within, id.y / within).map_err(|e| e.to_string())?;
    let wood = |[u, v]: [f32; 2]| {
        let pixel = |tile: u32, part: f32| {
            let at = ((tile % within) as f32 + part) / within as f32 * WOOD_PIXELS as f32;
            (at as usize).min(WOOD_PIXELS - 1)
        };
        woods.as_ref().map_or(Wood::None, |w| Wood::of(w[pixel(id.y, v) * WOOD_PIXELS + pixel(id.x, u)]))
    };
    let mut trees = Vec::with_capacity(scenery.trees.len() * NUMBERS);
    let mut heights = (f32::MIN, f32::MAX);
    for tree in &scenery.trees {
        let foot = plot.place(tree.at, 0.0).as_vec3();
        let random = dice(tree);
        let (sin, cos) = ((random & 0xffff) as f32 / 65536.0 * std::f32::consts::TAU).sin_cos();
        let (r, h) = (tree.radius, tree.height);
        let [red, green, blue] = tree.colour.map(|c| linear(c as f32 / 255.0));
        trees.extend([r * cos, 0.0, r * sin, foot.x]);
        trees.extend([0.0, h, 0.0, foot.y]);
        trees.extend([-r * sin, 0.0, r * cos, foot.z]);
        let own = (random >> 16) as f32 / 65536.0;
        // Another number than that one, or all the pines of a mixed wood would be alike.
        let outline = tree.outline(wood(tree.at), (random >> 8 & 0xff) as f32 / 256.0);
        // The shaders take both apart again.
        trees.extend([red, green, blue, outline as u32 as f32 + own.min(0.999)]);
        heights = (heights.0.max(foot.y + h), heights.1.min(foot.y));
    }
    Ok(Prepared { frame: plot.frame, trees, solid: models::build(&scenery, &plot), heights })
}

fn forest(mesh: &Option<Gd<Mesh>>, trees: &PackedFloat32Array, room: Aabb) -> Gd<MultiMeshInstance3D> {
    let mut many = MultiMesh::new_gd();
    many.set_transform_format(TransformFormat::TRANSFORM_3D);
    many.set_use_colors(true);
    if let Some(mesh) = mesh {
        many.set_mesh(mesh);
    }
    many.set_custom_aabb(room);
    many.set_instance_count((trees.len() / NUMBERS) as i32);
    if !trees.is_empty() {
        many.set_buffer(trees);
    }
    let mut node = MultiMeshInstance3D::new_alloc();
    node.set_multimesh(&many);
    node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    node
}

fn mesh_of(
    solid: &Solid,
    building: &Option<Gd<Material>>,
    cable: &Option<Gd<Material>>,
) -> Option<Gd<ArrayMesh>> {
    if solid.positions.is_empty() && solid.lines.is_empty() {
        return None;
    }
    let vectors =
        |v: &[[f32; 3]]| v.iter().map(|&[x, y, z]| Vector3::new(x, y, z)).collect::<PackedVector3Array>();
    let mut mesh = ArrayMesh::new_gd();
    let mut add = |kind: PrimitiveType, parts: &[(ArrayType, Variant)], material: &Option<Gd<Material>>| {
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        for (what, values) in parts {
            arrays.set(what.ord() as usize, values);
        }
        mesh.add_surface_from_arrays(kind, &arrays);
        if let Some(material) = material {
            let last = mesh.get_surface_count() - 1;
            mesh.surface_set_material(last, material);
        }
    };
    if !solid.positions.is_empty() {
        let uvs: PackedVector2Array = solid.uvs.iter().map(|&[u, v]| Vector2::new(u, v)).collect();
        let colours: PackedColorArray = solid
            .colours
            .iter()
            .map(|(c, stuff)| {
                let stuff = match stuff {
                    Stuff::Roof => 0.0,
                    Stuff::HouseWall => 0.25,
                    Stuff::HallWall => 0.5,
                    Stuff::Glass => 0.75,
                    Stuff::Metal => 1.0,
                };
                Color::from_rgba(linear(c[0]), linear(c[1]), linear(c[2]), stuff)
            })
            .collect();
        let parts = [
            (ArrayType::VERTEX, vectors(&solid.positions).to_variant()),
            (ArrayType::NORMAL, vectors(&solid.normals).to_variant()),
            (ArrayType::TEX_UV, uvs.to_variant()),
            (ArrayType::COLOR, colours.to_variant()),
        ];
        add(PrimitiveType::TRIANGLES, &parts, building);
    }
    if !solid.lines.is_empty() {
        add(PrimitiveType::LINES, &[(ArrayType::VERTEX, vectors(&solid.lines).to_variant())], cable);
    }
    Some(mesh)
}

#[godot_api]
impl Scenery {
    /// Opens the same folder as the terrain. Does nothing much when it holds no scenery.
    #[func]
    fn open(&mut self, folder: GString) -> bool {
        let tiles = match Tileset::open(Path::new(&folder.to_string())) {
            Ok(tiles) => Arc::new(tiles),
            Err(e) => {
                godot_error!("Cannot open scenery in {folder}: {e}");
                return false;
            }
        };
        let read = tiles.clone();
        self.source = Some(Source { loader: Loader::new(2, move |id| prepare(&read, id)), tiles });
        let near = forest(&self.leafy, &PackedFloat32Array::new(), Aabb::default());
        self.base_mut().add_child(&near);
        self.near = Some(near);
        true
    }

    /// Loads and shows what stands around the camera. Call it every frame, after the terrain.
    #[func]
    fn update(&mut self, terrain: Gd<Terrain>, camera: Vector3) {
        if self.source.is_none() {
            return;
        }
        let frame = terrain.bind().frame();
        let eye = frame.to_ecef(DVec3::new(camera.x as f64, camera.y as f64, camera.z as f64));
        if self.frame != Some(frame.origin) {
            self.frame = Some(frame.origin);
            for tile in self.tiles.values_mut() {
                let place = placement(&frame, &tile.frame);
                for mut node in tile.nodes() {
                    node.set_transform(place);
                }
            }
            self.chosen_at = None;
        }
        let changed = self.receive(&frame);
        self.choose(eye);
        self.show(&frame);
        let moved = self.chosen_at.is_none_or(|at| (at - eye).length() > STRIDE as f64);
        if changed || moved {
            self.show_leaves(&frame, camera);
            self.chosen_at = Some(eye);
        }
    }

    /// Counters: `tiles` loaded and still `missing` or without their trees, `trees` drawn and those with `leaves`.
    #[func]
    fn stats(&self) -> VarDictionary {
        let trees: usize =
            self.tiles.values().filter(|t| t.forest.is_some()).map(|t| t.trees.len() / NUMBERS).sum();
        let bare = |t: &&Shown| !t.trees.is_empty() && t.distance < self.trees_to && t.forest.is_none();
        let missing = self.missing + self.tiles.values().filter(bare).count();
        vdict! {
            "tiles" => self.tiles.len() as i64,
            "missing" => missing as i64,
            "trees" => trees as i64,
            "leaves" => self.near_count as i64,
        }
    }
}

impl Scenery {
    /// Takes one tile a frame from the loader, which is quick enough and never holds the display up.
    fn receive(&mut self, frame: &Frame) -> bool {
        let Some((id, result)) = self.source.as_ref().unwrap().loader.collect() else { return false };
        let tile = match result {
            Ok(tile) => tile,
            Err(e) => {
                godot_error!("Cannot load scenery {id:?}: {e}");
                let relief = Frame::at(Geodetic { lat: 0.0, lon: 0.0, height: 0.0 });
                Prepared { frame: relief, trees: vec![], solid: Solid::default(), heights: (0.0, 0.0) }
            }
        };
        let solid = mesh_of(&tile.solid, &self.building_material, &self.cable_material).map(|mesh| {
            let mut node = MeshInstance3D::new_alloc();
            node.set_mesh(&mesh);
            node.set_layer_mask(1 | CASTERS);
            node.set_transform(placement(frame, &tile.frame));
            node
        });
        if let Some(node) = &solid {
            self.base_mut().add_child(node);
        }
        let shown = Shown {
            frame: tile.frame,
            trees: PackedFloat32Array::from(tile.trees),
            heights: tile.heights,
            forest: None,
            shade: None,
            solid,
            distance: f32::MAX,
        };
        self.tiles.insert(id, shown);
        true
    }

    /// Asks for the tiles within reach, the nearest first, and drops those left behind.
    fn choose(&mut self, eye: DVec3) {
        let place = Geodetic::from_ecef(eye);
        let tiles = &self.source.as_ref().unwrap().tiles;
        let middle = TileId::containing(SCENERY_ZOOM, place.lat, place.lon);
        let width = middle.width();
        let around = (self.buildings_to as f64 / width).ceil() as i64;
        let distance = |id: TileId| {
            let (low, high) = tiles.height_range(id)?;
            let ((north, west), (south, east)) = (id.point(0.0, 0.0), id.point(1.0, 1.0));
            let nearest = Geodetic {
                lat: place.lat.clamp(south, north),
                lon: place.lon.clamp(west, east),
                height: place.height.clamp(low as f64, high as f64),
            };
            Some((nearest.to_ecef() - eye).length() as f32)
        };
        let mut wanted = Vec::new();
        for y in -around..=around {
            for x in -around..=around {
                let (tx, ty) = (middle.x as i64 + x, middle.y as i64 + y);
                let id = TileId::new(SCENERY_ZOOM, tx.max(0) as u32, ty.max(0) as u32);
                if !self.tiles.contains_key(&id)
                    && let Some(d) = distance(id)
                    && d < self.buildings_to
                {
                    wanted.push((d, id));
                }
            }
        }
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.missing = wanted.len();
        let wanted: Vec<TileId> = wanted.into_iter().map(|w| w.1).collect();
        self.source.as_ref().unwrap().loader.request(&wanted);

        for (id, tile) in &mut self.tiles {
            tile.distance = distance(*id).unwrap_or(f32::MAX);
        }
        let limit = self.buildings_to * 1.15;
        self.tiles.retain(|_, tile| {
            if tile.distance > limit {
                for mut node in tile.nodes() {
                    node.queue_free();
                }
            }
            tile.distance <= limit
        });
    }

    /// Gives a forest to the nearest tile that lacks one, one a frame, and takes back those too far away.
    fn show(&mut self, frame: &Frame) {
        let (reach, shadows) = (self.trees_to, self.shadows_to);
        for tile in self.tiles.values_mut() {
            if tile.distance > shadows * 1.1
                && let Some(mut node) = tile.shade.take()
            {
                node.queue_free();
            }
            let casts =
                if tile.distance < shadows { ShadowCastingSetting::ON } else { ShadowCastingSetting::OFF };
            if let Some(solid) = &mut tile.solid
                && solid.get_cast_shadows_setting() != casts
            {
                solid.set_cast_shadows_setting(casts);
            }
        }
        for tile in self.tiles.values_mut().filter(|t| t.distance > reach * 1.1) {
            if let Some(mut node) = tile.forest.take() {
                node.queue_free();
            }
        }
        let half = 260.0;
        let place = |tile: &Shown, mesh: &Option<Gd<Mesh>>| {
            let (high, low) = tile.heights;
            let room =
                Aabb::new(Vector3::new(-half, low, -half), Vector3::new(2.0 * half, high - low, 2.0 * half));
            let mut node = forest(mesh, &tile.trees, room);
            node.set_transform(placement(frame, &tile.frame));
            node
        };
        let nearest = |tiles: &mut HashMap<TileId, Shown>, lacks: fn(&Shown) -> bool, reach: f32| {
            tiles
                .iter()
                .filter(|(_, t)| lacks(t) && !t.trees.is_empty() && t.distance < reach)
                .min_by(|(_, a), (_, b)| a.distance.total_cmp(&b.distance))
                .map(|(id, _)| *id)
        };
        if let Some(id) = nearest(&mut self.tiles, |t| t.forest.is_none(), reach) {
            let tile = self.tiles.get_mut(&id).unwrap();
            let node = place(tile, &self.simple);
            tile.forest = Some(node.clone());
            self.base_mut().add_child(&node);
        } else if let Some(id) = nearest(&mut self.tiles, |t| t.shade.is_none(), shadows.min(reach)) {
            let tile = self.tiles.get_mut(&id).unwrap();
            let mut node = place(tile, &self.shading);
            node.set_layer_mask(CASTERS);
            node.set_cast_shadows_setting(ShadowCastingSetting::SHADOWS_ONLY);
            tile.shade = Some(node.clone());
            self.base_mut().add_child(&node);
        }
    }

    /// Gathers the trees near the camera, to draw them with leaves.
    fn show_leaves(&mut self, frame: &Frame, camera: Vector3) {
        let reach = self.leaves_to + STRIDE + 5.0;
        let mut chosen: Vec<f32> = Vec::new();
        for tile in self.tiles.values().filter(|t| t.distance < reach) {
            let place = placement(frame, &tile.frame);
            for tree in tile.trees.as_slice().as_chunks::<NUMBERS>().0 {
                let at = place * Vector3::new(tree[3], tree[7], tree[11]);
                if at.distance_to(camera) < reach {
                    let start = chosen.len();
                    chosen.extend_from_slice(tree);
                    (chosen[start + 3], chosen[start + 7], chosen[start + 11]) = (at.x, at.y, at.z);
                }
            }
        }
        self.near_count = chosen.len() / NUMBERS;
        let Some(near) = &mut self.near else { return };
        let Some(mut many) = near.get_multimesh() else { return };
        // Growing is rare: room is kept for later.
        let room = many.get_instance_count() as usize;
        if self.near_count > room {
            many.set_instance_count((self.near_count * 3 / 2) as i32);
        }
        many.set_visible_instance_count(self.near_count as i32);
        near.set_visible(self.near_count > 0);
        if self.near_count > 0 {
            chosen.resize(many.get_instance_count() as usize * NUMBERS, 0.0);
            many.set_buffer(&PackedFloat32Array::from(chosen));
            let half = Vector3::new(reach, reach, reach);
            many.set_custom_aabb(Aabb::new(camera - half, half * 2.0));
        }
    }
}
