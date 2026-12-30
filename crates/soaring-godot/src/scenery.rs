use crate::loader::{self, Loader, add_smaller_versions, enlarge};
use crate::terrain::{Terrain, placement};
use glam::DVec3;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::image::Format;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, Image, ImageTexture, Material, Mesh, MeshInstance3D, MultiMesh, MultiMeshInstance3D,
    ShaderMaterial,
};
use godot::prelude::*;
use soaring_core::canopy::{self, Canopy, MARGIN, POINTS};
use soaring_core::geo::{Frame, Geodetic, TileId};
use soaring_core::models::{self, Material as Stuff, Plot, Solid};
use soaring_core::paint::{Sheet, paint};
use soaring_core::scenery::{Outline, SCENERY_ZOOM, Tree, Wood};
use soaring_core::tileset::{LAND_ZOOM, TILE_PIXELS, Tileset, WOOD_PIXELS};
use std::collections::HashMap;
use std::sync::Arc;

/// Numbers that Godot wants for each tree: where it stands, then its colour.
const NUMBERS: usize = 16;
/// What casts shadows is on this layer, which the sun looks at.
const CASTERS: u32 = 4;
/// The camera may move this far before the detailed trees are chosen again, metres.
const STRIDE: f32 = 12.0;
/// The finest images of roofs are of this many zooms more than their tile: 0.2 m per pixel in France.
const FINER: u32 = 2;
/// Roofs are only made again for finer images that have come this close to the camera, metres, and after so many pictures
/// without another one.
const RENEWED_TO: f32 = 700.0;
const SETTLED: u32 = 40;

/// One tile, ready to show.
struct Prepared {
    frame: Frame,
    trees: Vec<f32>,
    /// How many of the first ones don't stand in a closed wood.
    alone: usize,
    canopy: Canopy,
    solid: Solid,
    /// Three corners of `solid` for each of its triangles.
    triangles: Vec<i32>,
    /// The images of its roofs, followed by every smaller version.
    roofs: Option<Sheet>,
    /// How many images from a service they are made from.
    finer: usize,
    /// Highest and lowest point of the trees above the frame.
    heights: (f32, f32),
}

struct Shown {
    frame: Frame,
    trees: PackedFloat32Array,
    alone: usize,
    heights: (f32, f32),
    /// Trees as photographs.
    forest: Option<Gd<MultiMeshInstance3D>>,
    /// The surface over closed woods, and how much larger than the tile the image that it takes its colour from is.
    canopy: Option<(Gd<MeshInstance3D>, u32)>,
    /// What it is made from, kept in ordinary memory where it doesn't show.
    woods: Canopy,
    /// The same trees, seen by the sun only.
    shade: Option<Gd<MultiMeshInstance3D>>,
    solid: Option<Gd<MeshInstance3D>>,
    /// How many images from a service its roofs are made from, if it has any, and how many there were at the last look.
    finer: Option<usize>,
    there: usize,
    distance: f32,
}

impl Shown {
    fn nodes(&self) -> impl Iterator<Item = Gd<Node3D>> + use<> {
        let trees = [&self.forest, &self.shade].map(|n| n.clone().map(|n| n.upcast::<Node3D>()));
        let canopy = self.canopy.as_ref().map(|(n, _)| n.clone().upcast::<Node3D>());
        trees.into_iter().flatten().chain(canopy).chain(self.solid.clone().map(|n| n.upcast::<Node3D>()))
    }
}

/// Streams trees, buildings and power lines around the camera.
///
/// Trees have leaves close to the camera, and are photographs further away, both drawn many at a time. The shaders
/// choose between them tree by tree, from the distance, so that no line shows in the landscape. Far away, closed woods
/// are one surface instead (see `canopy.rs`), in the colours of the ground's own image.
#[derive(GodotClass)]
#[class(init, base=Node3D)]
pub struct Scenery {
    /// A tree of radius 1 and height 1, with leaves, and its photograph for further away.
    #[export]
    leafy: Option<Gd<Mesh>>,
    #[export]
    photo: Option<Gd<Mesh>>,
    /// The simplest one, to cast shadows.
    #[export]
    shading: Option<Gd<Mesh>>,
    /// How closed woods look from afar. Each tile gets a copy.
    #[export]
    canopy_material: Option<Gd<ShaderMaterial>>,
    #[export]
    building_material: Option<Gd<Material>>,
    #[export]
    cable_material: Option<Gd<Material>>,
    /// How far trees are drawn, how far they have leaves, and how far buildings are drawn, metres.
    #[export]
    #[init(val = 2000.0)]
    trees_to: f32,
    #[export]
    #[init(val = 90.0)]
    leaves_to: f32,
    /// Where closed woods become one surface, metres.
    #[export]
    #[init(val = 500.0)]
    woods_from: f32,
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
    pictures: u32,
    /// Tiles whose roofs can be made from finer images than they were.
    renewed: Vec<TileId>,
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
    let ground = tiles.read(id).map_err(|e| e.to_string())?;
    let plot = Plot::new(id, &ground.relief);
    let within = 1u32 << (SCENERY_ZOOM - LAND_ZOOM);
    let woods = tiles.read_woods(id.x / within, id.y / within).map_err(|e| e.to_string())?;
    let wood = |[u, v]: [f32; 2]| {
        let pixel = |tile: u32, part: f32| {
            let at = ((tile % within) as f32 + part) / within as f32 * WOOD_PIXELS as f32;
            (at as usize).min(WOOD_PIXELS - 1)
        };
        woods.as_ref().map_or(Wood::None, |w| Wood::of(w[pixel(id.y, v) * WOOD_PIXELS + pixel(id.x, u)]))
    };
    let mut around = scenery.trees.clone();
    around.extend(beyond(tiles, id));
    let closed = canopy::closed(&around, plot.width() as f32);
    let own = scenery.trees.len();
    let mut trees = Vec::with_capacity(own * NUMBERS);
    let mut heights = (f32::MIN, f32::MAX);
    let lone = scenery.trees.iter().zip(&closed).filter(|(_, closed)| !**closed);
    let alone = lone.clone().count();
    let others = scenery.trees.iter().zip(&closed).filter(|(_, closed)| **closed);
    for (tree, &closed) in lone.chain(others) {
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
        let kind = outline as u32 + if closed { Outline::COUNT } else { 0 };
        trees.extend([red, green, blue, kind as f32 + own.min(0.999)]);
        heights = (heights.0.max(foot.y + h), heights.1.min(foot.y));
    }
    let woods: Vec<Tree> = around.iter().zip(&closed).filter(|(_, c)| **c).map(|(t, _)| *t).collect();
    let canopy = Canopy::new(&woods, &plot, [id.x, id.y]);
    let mut solid = models::build(&scenery, &plot);
    // Counted first: what comes meanwhile then has its turn later.
    let finer = finer_there(tiles, id);
    let roofs = roofs(tiles, id, &mut solid);
    let triangles = solid.share_corners();
    Ok(Prepared { frame: plot.frame, trees, alone, canopy, solid, triangles, roofs, finer, heights })
}

/// The tiles inside one that are so many zooms finer.
fn inside(id: TileId, finer: u32) -> impl Iterator<Item = TileId> {
    let n = 1u32 << finer;
    (0..n * n).map(move |i| TileId::new(id.z + finer, (id.x << finer) + i % n, (id.y << finer) + i / n))
}

/// How many images from a service there are for the roofs of a tile.
fn finer_there(tiles: &Tileset, id: TileId) -> usize {
    (0..=FINER).flat_map(|finer| inside(id, finer)).filter(|t| tiles.has_finer(*t)).count()
}

/// Cuts the roofs of a tile out of the finest images there.
fn roofs(tiles: &Tileset, id: TileId, solid: &mut Solid) -> Option<Sheet> {
    if solid.patches.is_empty() {
        return None;
    }
    let known = |finer: &u32| inside(id, *finer).any(|t| tiles.has_image(t) || tiles.has_finer(t));
    let finer = (1..=FINER).rev().find(known).unwrap_or(0);
    let (mut own, size) = if finer == 0 {
        let (_, own, size) = loader::read(tiles, id).ok()?;
        (Some(own), size)
    } else {
        (None, TILE_PIXELS)
    };
    let image = |[col, row]: [i32; 2]| {
        if finer == 0 && [col, row] == [0, 0] {
            return own.take();
        }
        let place = |v: u32, i: i32| (v << finer).checked_add_signed(i);
        let id = TileId::new(id.z + finer, place(id.x, col)?, place(id.y, row)?);
        let (_, pixels, side) = loader::read(tiles, id).ok()?;
        // Not all of the finer ones may be there.
        Some(if side < size { enlarge(&pixels, side, size) } else { pixels })
    };
    let mut sheet = paint(solid, 1 << finer, size, image)?;
    add_smaller_versions(&mut sheet.pixels, sheet.width, sheet.height);
    Some(sheet)
}

/// The trees of the tiles around that stand close to this one, as parts of this one.
fn beyond(tiles: &Tileset, id: TileId) -> Vec<Tree> {
    let mut found = Vec::new();
    for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
        let next = TileId::new(id.z, id.x.wrapping_add_signed(dx), id.y.wrapping_add_signed(dy));
        // Without it, the wood just ends there.
        let Ok(scenery) = tiles.read_scenery(next) else { continue };
        found.extend(scenery.trees.iter().filter_map(|tree| {
            let at = [tree.at[0] + dx as f32, tree.at[1] + dy as f32];
            let near = at.iter().all(|v| (-MARGIN..1.0 + MARGIN).contains(v));
            near.then_some(Tree { at, ..*tree })
        }));
    }
    found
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

/// The look of buildings, with the images of the roofs of one tile.
fn with_roofs(look: &Option<Gd<Material>>, roofs: Option<Sheet>) -> Option<Gd<Material>> {
    let (Some(look), Some(sheet)) = (look, roofs) else { return look.clone() };
    let pixels = PackedByteArray::from(sheet.pixels);
    let (width, height) = (sheet.width as i32, sheet.height as i32);
    let texture = Image::create_from_data(width, height, true, Format::RGBA8, &pixels)
        .and_then(|image| ImageTexture::create_from_image(&image));
    let mut own = look.clone().try_cast::<ShaderMaterial>().ok()?.duplicate_resource();
    own.set_shader_parameter("roofs", &texture.to_variant());
    Some(own.upcast())
}

fn mesh_of(
    solid: &Solid,
    triangles: &[i32],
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
        let pairs =
            |v: &[[f32; 2]]| v.iter().map(|&[u, v]| Vector2::new(u, v)).collect::<PackedVector2Array>();
        let colours: PackedColorArray = solid
            .colours
            .iter()
            .map(|(c, stuff)| {
                // In the middle, as the graphics card rounds it.
                let stuff = (*stuff as u32 as f32 + 0.5) / Stuff::COUNT as f32;
                Color::from_rgba(linear(c[0]), linear(c[1]), linear(c[2]), stuff)
            })
            .collect();
        let parts = [
            (ArrayType::VERTEX, vectors(&solid.positions).to_variant()),
            (ArrayType::NORMAL, vectors(&solid.normals).to_variant()),
            (ArrayType::TEX_UV, pairs(&solid.uvs).to_variant()),
            (ArrayType::TEX_UV2, pairs(&solid.cells).to_variant()),
            (ArrayType::COLOR, colours.to_variant()),
            (ArrayType::INDEX, PackedInt32Array::from(triangles).to_variant()),
        ];
        add(PrimitiveType::TRIANGLES, &parts, building);
    }
    if !solid.lines.is_empty() {
        add(PrimitiveType::LINES, &[(ArrayType::VERTEX, vectors(&solid.lines).to_variant())], cable);
    }
    Some(mesh)
}

/// The surface over the woods of a tile, without its colours.
fn canopy_node(canopy: &Canopy, look: &Gd<ShaderMaterial>, width: f32) -> Gd<MeshInstance3D> {
    let vectors =
        |v: &[[f32; 3]]| v.iter().map(|&[x, y, z]| Vector3::new(x, y, z)).collect::<PackedVector3Array>();
    let uvs: PackedVector2Array = canopy.uvs.iter().map(|&[u, v]| Vector2::new(u, v)).collect();
    // Metres above the ground, so that the shader can let it sink.
    let last = (POINTS - 1) as f32;
    let above = |&[u, v]: &[f32; 2]| canopy.heights[(v * last) as usize * POINTS + (u * last) as usize];
    let heights: PackedVector2Array = canopy.uvs.iter().map(|at| Vector2::new(above(at), 0.0)).collect();
    let indices: PackedInt32Array = canopy.indices.iter().map(|&i| i as i32).collect();
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    for (what, values) in [
        (ArrayType::VERTEX, vectors(&canopy.positions).to_variant()),
        (ArrayType::NORMAL, vectors(&canopy.normals).to_variant()),
        (ArrayType::TEX_UV, uvs.to_variant()),
        (ArrayType::TEX_UV2, heights.to_variant()),
        (ArrayType::INDEX, indices.to_variant()),
    ] {
        arrays.set(what.ord() as usize, &values);
    }
    let mut mesh = ArrayMesh::new_gd();
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    let quarters: Vec<u8> = canopy.heights.iter().map(|h| (h * 4.0) as u8).collect();
    let size = POINTS as i32;
    let crowns = Image::create_from_data(size, size, false, Format::R8, &PackedByteArray::from(quarters))
        .and_then(|mut image| {
            image.generate_mipmaps();
            ImageTexture::create_from_image(&image)
        });
    let mut look = look.duplicate_resource();
    if let Some(crowns) = crowns {
        look.set_shader_parameter("crowns", &crowns.to_variant());
    }
    look.set_shader_parameter("wide", &width.to_variant());
    let mut node = MeshInstance3D::new_alloc();
    node.set_mesh(&mesh);
    node.set_material_override(&look);
    node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    node
}

#[godot_api]
impl Scenery {
    /// Shows what stands on the land that the terrain has open, instead of any other. Does nothing much when it holds no
    /// scenery.
    #[func]
    fn open(&mut self, terrain: Gd<Terrain>) {
        let Some(tiles) = terrain.bind().land() else { return };
        for (_, old) in self.tiles.drain() {
            old.nodes().for_each(|mut node| node.queue_free());
        }
        self.chosen_at = None;
        self.missing = 0;
        self.renewed.clear();
        let read = tiles.clone();
        self.source = Some(Source { loader: Loader::new(2, move |id| prepare(&read, id)), tiles });
        if self.near.is_none() {
            let near = forest(&self.leafy, &PackedFloat32Array::new(), Aabb::default());
            self.base_mut().add_child(&near);
            self.near = Some(near);
        }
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
        self.show_woods(&frame, &terrain.bind());
        let moved = self.chosen_at.is_none_or(|at| (at - eye).length() > STRIDE as f64);
        if changed || moved {
            self.show_leaves(&frame, camera);
            self.chosen_at = Some(eye);
        }
    }

    /// Counters: `tiles` loaded and still `missing` or without their trees or woods, `trees` drawn and those with `leaves`.
    #[func]
    fn stats(&self) -> VarDictionary {
        let trees: usize = self.tiles.values().filter(|t| t.forest.is_some()).map(|t| t.alone).sum();
        let bare = |t: &&Shown| {
            let trees = !t.trees.is_empty() && t.forest.is_none();
            t.distance < self.trees_to && (trees || !t.woods.is_empty() && t.canopy.is_none())
        };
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
                Prepared {
                    frame: relief,
                    trees: vec![],
                    alone: 0,
                    canopy: Canopy::default(),
                    solid: Solid::default(),
                    triangles: vec![],
                    roofs: None,
                    finer: 0,
                    heights: (0.0, 0.0),
                }
            }
        };
        let has_roofs = tile.roofs.is_some();
        let look = with_roofs(&self.building_material, tile.roofs);
        let solid = mesh_of(&tile.solid, &tile.triangles, &look, &self.cable_material).map(|mesh| {
            let mut node = MeshInstance3D::new_alloc();
            node.set_mesh(&mesh);
            node.set_layer_mask(1 | CASTERS);
            node.set_transform(placement(frame, &tile.frame));
            node
        });
        if let Some(node) = &solid {
            self.base_mut().add_child(node);
        }
        if let Some(old) = self.tiles.get_mut(&id) {
            // Only its roofs are new.
            self.renewed.retain(|t| *t != id);
            old.finer = has_roofs.then_some(tile.finer);
            if let Some(mut before) = std::mem::replace(&mut old.solid, solid) {
                before.queue_free();
            }
            return false;
        }
        let shown = Shown {
            frame: tile.frame,
            trees: PackedFloat32Array::from(tile.trees),
            alone: tile.alone,
            heights: tile.heights,
            forest: None,
            canopy: None,
            woods: tile.canopy,
            shade: None,
            solid,
            finer: has_roofs.then_some(tile.finer),
            there: tile.finer,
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
            let (low, high) = tiles.heights_around(id).filter(|_| tiles.has_scenery(id))?;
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
        self.pictures = (self.pictures + 1) % SETTLED;
        if self.pictures == 0 {
            self.renewed.clear();
            for (id, tile) in &mut self.tiles {
                let Some(finer) = tile.finer.filter(|_| tile.distance < RENEWED_TO) else { continue };
                let there = finer_there(tiles, *id);
                // Not while more of them come.
                if there > finer && there == tile.there {
                    self.renewed.push(*id);
                }
                tile.there = there;
            }
        }
        let mut wanted: Vec<TileId> = wanted.into_iter().map(|w| w.1).collect();
        wanted.extend(self.renewed.iter().filter(|id| self.tiles.contains_key(id)));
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
        let woods_from = self.woods_from;
        for tile in self.tiles.values_mut() {
            if tile.distance > reach * 1.1
                && let Some(mut node) = tile.forest.take()
            {
                node.queue_free();
            }
            if tile.distance > reach * 1.1
                && let Some((mut node, _)) = tile.canopy.take()
            {
                node.queue_free();
            }
            // Further away, the surface shows all the others.
            let shown =
                if tile.distance < woods_from { tile.trees.len() / NUMBERS } else { tile.alone } as i32;
            if let Some(mut trees) = tile.forest.as_ref().and_then(|n| n.get_multimesh())
                && trees.get_visible_instance_count() != shown
            {
                trees.set_visible_instance_count(shown);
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
            let node = place(tile, &self.photo);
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

    /// Shows the surfaces within reach, one more each time, in the colours of the finest image that the ground has there.
    fn show_woods(&mut self, frame: &Frame, terrain: &Terrain) {
        let lacks = |t: &Shown| t.canopy.is_none() && !t.woods.is_empty() && t.distance < self.trees_to;
        let nearest = self.tiles.iter().filter(|(_, t)| lacks(t));
        let next = nearest.min_by(|(_, a), (_, b)| a.distance.total_cmp(&b.distance)).map(|(id, _)| *id);
        if let (Some(id), Some(look)) = (next, self.canopy_material.clone()) {
            let tile = self.tiles.get_mut(&id).unwrap();
            let mut node = canopy_node(&tile.woods, &look, id.width() as f32);
            node.set_transform(placement(frame, &tile.frame));
            // Until its colours are known.
            node.set_visible(false);
            tile.canopy = Some((node.clone(), u32::MAX));
            self.base_mut().add_child(&node);
        }
        for (id, tile) in &mut self.tiles {
            let Some((node, coarser)) = &mut tile.canopy else { continue };
            if *coarser > 0
                && let Some((image, up)) = terrain.image_around(*id)
                && up < *coarser
                && let Some(mut look) =
                    node.get_material_override().and_then(|m| m.try_cast::<ShaderMaterial>().ok())
            {
                let size = 1.0 / (1u32 << up) as f32;
                let from = |v: u32| (v % (1 << up)) as f32 * size;
                look.set_shader_parameter("image", &image.to_variant());
                look.set_shader_parameter(
                    "image_part",
                    &Vector3::new(from(id.x), from(id.y), size).to_variant(),
                );
                *coarser = up;
            }
            let shown = *coarser != u32::MAX && tile.distance < self.trees_to;
            if node.is_visible() != shown {
                node.set_visible(shown);
            }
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
