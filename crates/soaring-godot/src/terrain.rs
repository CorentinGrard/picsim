use crate::glider::{strips, tiles_of};
use crate::loader::{Loader, Prepared, prepare};
use crate::plants::{self, Ground, Spread};
use crate::{grass, vines};
use glam::{DMat3, DVec3};
use godot::classes::image::Format;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    ArrayMesh, Image, ImageTexture, Mesh, MeshInstance3D, MultiMeshInstance3D, RenderingServer,
    ShaderMaterial,
};
use godot::prelude::*;
use soaring_core::cover::Cover;
use soaring_core::finer::{Finer, of_quarters};
use soaring_core::geo::{self, Frame, Geodetic, TileId};
use soaring_core::ground::{ASPHALT, Runway};
use soaring_core::mesh;
use soaring_core::select::{Narrow, View, select};
use soaring_core::squares;
use soaring_core::tileset::{Relief, Tileset};
use soaring_core::ways::POINTS;
use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Godot positions are single precision, exact to a fraction of a millimetre
/// only near its origin. Past this distance the origin moves to the camera.
const RECENTRE_DISTANCE: f64 = 4000.0;
/// Half the height at one metre of a view that needs no more detail in front than elsewhere: 60 degrees tall.
const EYES: f32 = 0.577;

struct Shown {
    node: Gd<MeshInstance3D>,
    frame: Frame,
    relief: Relief,
    last_used: u64,
    image: Option<Gd<ImageTexture>>,
    /// The tile that the image was made for: this one, or one around it.
    image_of: TileId,
    /// How far the edges of roads and water are, where there are any.
    edges: Option<Gd<ImageTexture>>,
    look: Gd<ShaderMaterial>,
    /// Made the first time that the camera comes close, and whether it is used now.
    close_look: Option<Gd<ShaderMaterial>>,
    close: bool,
    /// `GRASS`, then `VINES`.
    plants: [Plants; 2],
}

const GRASS: usize = 0;
const VINES: usize = 1;
const SPREADS: [Spread; 2] = [grass::SPREAD, vines::SPREAD];

/// The plants of one kind on a tile.
#[derive(Default)]
struct Plants {
    look: Option<Gd<ShaderMaterial>>,
    /// By square, `None` where nothing grows.
    squares: HashMap<TileId, Option<Gd<MultiMeshInstance3D>>>,
}

/// Streams terrain tiles around the camera.
///
/// Call `open` once, then `update_view` every frame.
#[derive(GodotClass)]
#[class(init, base=Node3D)]
pub struct Terrain {
    /// How the ground looks. Each tile gets a copy, with its `image`. Where there are roads or water, it also gets their
    /// `edges`, and how many metres `wide` it is. For images of satellites, see `Source::add_more`.
    #[export]
    look: Option<Gd<ShaderMaterial>>,
    /// The same for tiles close to the camera, which also know how many `patches` they are wide. It is slower, even
    /// where it shows nothing more.
    #[export]
    close_look: Option<Gd<ShaderMaterial>>,
    /// A tuft of grass, 1 high and of radius 1, and how it looks. Each tile gives it its `image`.
    #[export]
    tuft: Option<Gd<Mesh>>,
    #[export]
    grass_look: Option<Gd<ShaderMaterial>>,
    /// A piece of a row of vines, 1 long along x and in metres otherwise, and how it looks, in the same way.
    #[export]
    vine: Option<Gd<Mesh>>,
    #[export]
    vine_look: Option<Gd<ShaderMaterial>>,
    /// Largest size on screen, in pixels, of an image pixel before loading finer tiles.
    #[export]
    #[init(val = 1.5)]
    max_error: f64,
    /// Relief samples per triangle side: 1 for full detail, 2 for a quarter of the triangles.
    #[export]
    #[init(val = 2)]
    mesh_step: i64,
    /// Time allowed per frame to send new tiles to the graphics card.
    #[export]
    #[init(val = 2.0)]
    upload_ms: f64,
    /// Tiles kept in memory before the oldest unused ones are dropped.
    #[export]
    #[init(val = 900)]
    max_tiles: i64,

    /// How far to draw what the images are too coarse for, metres.
    detailed_to: f32,
    grass: bool,
    source: Option<Source>,
    #[init(val = Frame::at(Geodetic::from_degrees(0.0, 0.0, 0.0)))]
    frame: Frame,
    tiles: HashMap<TileId, Shown>,
    visible: HashSet<TileId>,
    failed: HashSet<TileId>,
    /// Images from a service, and those that one should send, most visible first.
    finer: Option<Arc<Finer>>,
    wishes: Vec<TileId>,
    /// Tiles with a coarser image than has come since.
    renewed: Vec<TileId>,
    indices: PackedInt32Array,
    tick: u64,
    missing: usize,
    base: Base<Node3D>,
}

struct Source {
    tiles: Arc<Tileset>,
    cover: Arc<Cover>,
    loader: Loader<Prepared>,
    /// The strips for aircraft that lie on images of satellites, which are too coarse to show them.
    strips: Vec<Runway>,
}

/// The finest zoom of images of satellites, where a pixel is 4 m wide or more. They have pixels of 10 m.
const SATELLITE: u32 = 14;

impl Source {
    /// Tells a look what to add to an image of a satellite: bushes, tufts and furrows, and the strips for aircraft.
    fn add_more(&self, look: &mut Gd<ShaderMaterial>, id: TileId) {
        /// See `MOST_STRIPS` in ground.gdshaderinc.
        const MOST: usize = 8;
        /// How often the picture of small things repeats on a tile of this zoom.
        const REPEATS: i32 = 17;
        let n = (1u64 << id.z) as f64;
        let middle = ((id.x as f64 + 0.5) / n, (id.y as f64 + 0.5) / n);
        if self.tiles.finest_image(middle).is_some_and(|z| z <= SATELLITE) {
            look.set_shader_parameter("coarse", &(id.width() as f32).to_variant());
            look.set_shader_parameter("repeats", &2f32.powi(REPEATS - id.z as i32).to_variant());
        }
        let near: Vec<&Runway> = self.strips.iter().filter(|s| s.is_near(id)).take(MOST).collect();
        if near.is_empty() {
            return;
        }
        let (mut places, mut sizes) = (PackedVector4Array::new(), PackedVector4Array::new());
        for strip in &near {
            let [a, b] = strip.ends.map(|e| id.fraction(e.lat, e.lon));
            let (along, down) = (b.0 - a.0, b.1 - a.1);
            let long = along.hypot(down);
            let of = |v: [f64; 4]| Vector4::new(v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32);
            places.push(of([(a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, along / long, down / long]));
            let paved = if strip.surface == ASPHALT { 1.0 } else { 0.0 };
            sizes.push(of([long * id.width() / 2.0, strip.width / 2.0, paved, 0.0]));
        }
        // Godot wants all of them.
        places.resize(MOST);
        sizes.resize(MOST);
        look.set_shader_parameter("strips", &(near.len() as i32).to_variant());
        look.set_shader_parameter("strips_wide", &(id.width() as f32).to_variant());
        look.set_shader_parameter("strip_places", &places.to_variant());
        look.set_shader_parameter("strip_sizes", &sizes.to_variant());
    }
}

#[godot_api]
impl Terrain {
    /// Opens land (see `tiles_of`) instead of any other, and puts Godot's origin at the given place. `runways` are those
    /// that somebody measured (see `strips`).
    #[func]
    fn open(&mut self, land: PackedStringArray, latitude: f64, longitude: f64, runways: VarArray) -> bool {
        let finer = self.finer.clone();
        let with_finer = |tiles: Tileset| match finer {
            Some(finer) => tiles.with_finer(finer),
            None => tiles,
        };
        let tiles = match tiles_of(&land).map(with_finer) {
            Ok(tiles) => Arc::new(tiles),
            Err(e) => {
                godot_error!("Cannot open the terrain {:?}: {e}", land.get(0));
                return false;
            }
        };
        for (_, mut old) in self.tiles.drain() {
            old.node.queue_free();
        }
        self.visible.clear();
        self.failed.clear();
        self.wishes.clear();
        self.renewed.clear();
        self.missing = 0;
        let step = if self.mesh_step == 1 { 1 } else { 2 };
        self.indices = PackedInt32Array::from(mesh::indices(128 / step));
        // Leave cores free for the display and, later, the flight and air simulation.
        let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 3).clamp(1, 4));
        let read = tiles.clone();
        let more = tiles.landmarks.runways.iter().map(|(_, runway)| runway.clone());
        let mut strips: Vec<Runway> = strips(&runways).into_iter().chain(more).collect();
        let cover = Arc::new(Cover::new(tiles.clone(), strips.clone()));
        strips.retain(|strip| {
            let [a, b] = strip.ends.map(|e| geo::square(e.lat, e.lon));
            let middle = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            tiles.finest_image(middle).is_some_and(|z| z <= SATELLITE)
        });
        let known = cover.clone();
        let loader = Loader::new(threads, move |id| prepare(&read, &known, id, step));
        self.source = Some(Source { loader, tiles, cover, strips });
        self.frame = Frame::at(Geodetic::from_degrees(latitude, longitude, 0.0));
        true
    }

    /// Also shows finer images of the ground that services sent, and keeps them in a folder, at most so many bytes. Call it
    /// before `open`. If it cannot, it says why: "used" if another game has the folder.
    #[func]
    fn keep_finer(&mut self, folder: GString, most: i64) -> GString {
        self.finer = None;
        match Finer::open(Path::new(&folder.to_string()), most.max(0) as u64) {
            Ok(finer) => self.finer = Some(Arc::new(finer)),
            Err(e) if e.kind() == ErrorKind::WouldBlock => return "used".into(),
            Err(e) => return e.to_string().as_str().into(),
        }
        GString::new()
    }

    /// Which squares a service has finer images of, by name, and down to which zoom of the tiles here. Without any, the
    /// images that are there still show, and `finer_wishes` stays empty.
    #[func]
    fn serve_finer(&mut self, squares: VarDictionary) {
        let one = |(name, zoom): (Variant, Variant)| {
            let (id, _) = squares::name(&name.to_string())?;
            Some((id, zoom.try_to::<i64>().ok()?.clamp(0, 20) as u32))
        };
        if let Some(finer) = &self.finer {
            finer.serve(squares.iter_shared().filter_map(one).collect());
        }
    }

    /// The tiles whose finer images should come, most visible first: column, row and zoom. At most so many.
    #[func]
    fn finer_wishes(&self, most: i64) -> Array<Vector3i> {
        let place = |id: &TileId| Vector3i::new(id.x as i32, id.y as i32, id.z as i32);
        self.wishes.iter().take(most.max(0) as usize).map(place).collect()
    }

    /// A service sent the quarters of an image: north-west, north-east, south-west and south-east. Or none, if it has none.
    #[func]
    fn take_finer(&mut self, tile: Vector3i, quarters: Array<PackedByteArray>) {
        let (Some(finer), Ok(z)) = (&self.finer, u32::try_from(tile.z)) else { return };
        let id = TileId::new(z, tile.x as u32, tile.y as u32);
        if z > 20 || id.x >> z != 0 || id.y >> z != 0 {
            return;
        }
        let four: Vec<Vec<u8>> = quarters.iter_shared().map(|q| q.to_vec()).collect();
        match &four[..] {
            // Four times the same is how a service shows that it has nothing.
            [a, b, c, d] if !(a == b && b == c && c == d) => finer.keep(id, of_quarters([a, b, c, d])),
            _ => finer.give_up(id),
        }
    }

    /// Keeps at most so many bytes of finer images from now on.
    #[func]
    fn limit_finer(&mut self, most: i64) {
        if let Some(finer) = &self.finer {
            finer.limit(most.max(0) as u64);
        }
    }

    /// Deletes all finer images.
    #[func]
    fn clear_finer(&mut self) {
        if let Some(finer) = &self.finer {
            finer.clear();
        }
    }

    /// About finer images: how many `bytes` they take, `why` the last one could not be kept, and how many are `wished` for.
    #[func]
    fn finer_stats(&self) -> VarDictionary {
        let (bytes, why) = self.finer.as_ref().map_or((0, None), |finer| (finer.bytes(), finer.why()));
        vdict! {
            "bytes" => bytes as i64,
            "why" => why.unwrap_or_default().as_str(),
            "wished" => self.wishes.len() as i64,
        }
    }

    /// How carefully to draw the ground close up: 0 as photographed, 1 with what is too small for the image and with rows
    /// of vines, 2 with blades of grass too.
    #[func]
    fn show_ground(&mut self, care: i64) {
        /// Further away, the images show as much, metres.
        const FURTHEST: f32 = 350.0;
        self.detailed_to = if care > 0 { FURTHEST } else { 0.0 };
        RenderingServer::singleton().global_shader_parameter_set("ground_to", &self.detailed_to.to_variant());
        self.grass = care > 1;
    }

    /// Loads and shows what the camera needs. `lens` is half the size of its view at one metre. When the
    /// origin moves, returns the transform to apply to everything else in the scene; otherwise the identity.
    #[func]
    fn update_view(&mut self, camera: Transform3D, lens: Vector2, pixels_per_radian: f64) -> Transform3D {
        let Some(source) = &self.source else { return Transform3D::IDENTITY };
        let tiles = source.tiles.clone();
        self.tick += 1;
        self.receive_tiles();

        let double = |v: Vector3| DVec3::new(v.x as f64, v.y as f64, v.z as f64);
        let local = double(camera.origin);
        let eye = self.frame.to_ecef(local);
        let narrow = (lens.y < EYES).then(|| {
            // A little more than the picture shows, for small movements.
            let corner = (lens.length() as f64).atan() + 0.05;
            Narrow {
                towards: (self.frame.axes * double(-camera.basis.col_c())).normalize(),
                cos: corner.cos(),
                sin: corner.sin(),
                elsewhere: pixels_per_radian * (lens.y / EYES) as f64,
            }
        });
        let moved =
            if local.length() > RECENTRE_DISTANCE { self.recentre(eye) } else { Transform3D::IDENTITY };

        let view = View { eye, pixels_per_radian, max_error: self.max_error, narrow };
        let chosen = select(&tiles, &view, |t| self.tiles.contains_key(&t));
        for id in &chosen.used {
            self.tiles.get_mut(id).unwrap().last_used = self.tick;
        }
        let show: HashSet<TileId> = chosen.show.into_iter().collect();
        for id in self.visible.symmetric_difference(&show) {
            if let Some(tile) = self.tiles.get_mut(id) {
                tile.node.set_visible(show.contains(id));
            }
        }
        self.visible = show;
        self.wishes = chosen.wish;

        let mut load: Vec<TileId> = chosen.load.into_iter().filter(|t| !self.failed.contains(t)).collect();
        self.missing = load.len();
        /// Pictures between two looks at what has come. This also tells which finer images are still looked at.
        const LOOK: u64 = 16;
        if self.finer.is_some() && self.tick.is_multiple_of(LOOK) {
            let came = |id: &TileId| tiles.has_finer(*id) && self.tiles[id].image_of != *id;
            self.renewed = chosen.used.iter().copied().filter(came).collect();
        }
        load.extend(self.renewed.iter().filter(|id| self.tiles.contains_key(id)));
        self.source.as_ref().unwrap().loader.request(&load);
        self.drop_unused();
        self.show_detail(moved * camera.origin);
        self.show_plants(moved * camera.origin, GRASS);
        self.show_plants(moved * camera.origin, VINES);
        moved
    }

    /// Latitude and longitude in degrees, and height above sea level.
    #[func]
    fn to_geographic(&self, position: Vector3) -> PackedFloat64Array {
        let g = self.geodetic(position);
        PackedFloat64Array::from([g.lat.to_degrees(), g.lon.to_degrees(), g.height])
    }

    #[func]
    fn position_at(&self, latitude: f64, longitude: f64, height: f64) -> Vector3 {
        vector(self.frame.to_local(Geodetic::from_degrees(latitude, longitude, height).to_ecef()))
    }

    /// Height of the ground below a position, from the finest tile loaded there. NAN if none is.
    #[func]
    fn ground_height(&self, position: Vector3) -> f64 {
        let g = self.geodetic(position);
        (0..=20)
            .rev()
            .map(|z| TileId::containing(z, g.lat, g.lon))
            .find_map(|id| self.tiles.get(&id).map(|t| t.relief.sample_at(id, g)))
            .unwrap_or(f64::NAN)
    }

    /// Counters: tiles `known` on disk, `loaded`, `shown` and still `missing`, and `finest` zoom shown.
    #[func]
    fn stats(&self) -> VarDictionary {
        vdict! {
            "known" => self.source.as_ref().map_or(0, |s| s.tiles.len()) as i64,
            "loaded" => self.tiles.len() as i64,
            "shown" => self.visible.len() as i64,
            "missing" => self.missing as i64,
            "failed" => self.failed.len() as i64,
            "finest" => self.visible.iter().map(|t| t.z).max().unwrap_or(0) as i64,
        }
    }
}

/// A copy of a look for one tile, with its image.
fn look_of(look: &Option<Gd<ShaderMaterial>>, image: &Option<Gd<ImageTexture>>) -> Gd<ShaderMaterial> {
    let mut look = look.as_ref().map_or_else(ShaderMaterial::new_gd, |look| look.duplicate_resource());
    if let Some(image) = image {
        look.set_shader_parameter("image", &image.to_variant());
    }
    look
}

/// Tells a look where the roads and the water of a tile are, if it has any.
fn add_ways(look: &mut Gd<ShaderMaterial>, edges: &Option<Gd<ImageTexture>>, id: TileId) {
    if let Some(edges) = edges {
        look.set_shader_parameter("edges", &edges.to_variant());
        look.set_shader_parameter("wide", &id.width().to_variant());
    }
}

impl Terrain {
    pub fn frame(&self) -> Frame {
        self.frame
    }

    /// The land that is open.
    pub fn land(&self) -> Option<Arc<Tileset>> {
        self.source.as_ref().map(|source| source.tiles.clone())
    }

    /// The image of a tile, or of the smallest loaded one around it, and how many zooms coarser that is.
    pub fn image_around(&self, id: TileId) -> Option<(Gd<ImageTexture>, u32)> {
        let around = std::iter::successors(Some(id), |t| t.parent());
        around.zip(0..).find_map(|(t, up)| Some((self.tiles.get(&t)?.image.clone()?, up)))
    }

    fn geodetic(&self, p: Vector3) -> Geodetic {
        Geodetic::from_ecef(self.frame.to_ecef(DVec3::new(p.x as f64, p.y as f64, p.z as f64)))
    }

    fn recentre(&mut self, eye: DVec3) -> Transform3D {
        let old = self.frame;
        self.frame = Frame::at(Geodetic::from_ecef(eye));
        for tile in self.tiles.values_mut() {
            tile.node.set_transform(placement(&self.frame, &tile.frame));
        }
        placement(&self.frame, &old)
    }

    fn receive_tiles(&mut self) {
        let limit = Duration::from_secs_f64(self.upload_ms.max(0.1) / 1000.0);
        let start = Instant::now();
        while start.elapsed() < limit {
            let Some((id, result)) = self.source.as_ref().and_then(|s| s.loader.collect()) else { break };
            match result {
                Ok(prepared) if self.tiles.contains_key(&id) => self.renew(id, prepared),
                Ok(prepared) => self.add_tile(id, prepared),
                Err(e) => {
                    godot_error!("Cannot load terrain tile {id:?}: {e}");
                    self.failed.insert(id);
                }
            }
        }
    }

    fn add_tile(&mut self, id: TileId, tile: Prepared) {
        let as_vectors =
            |v: &[[f32; 3]]| v.iter().map(|&[x, y, z]| Vector3::new(x, y, z)).collect::<PackedVector3Array>();
        let uvs: PackedVector2Array = tile.mesh.uvs.iter().map(|&[u, v]| Vector2::new(u, v)).collect();
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &as_vectors(&tile.mesh.positions).to_variant());
        arrays.set(ArrayType::NORMAL.ord() as usize, &as_vectors(&tile.mesh.normals).to_variant());
        arrays.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
        let cover: PackedColorArray =
            tile.cover.iter().map(|&[r, g, b, a]| Color::from_rgba(r, g, b, a)).collect();
        arrays.set(ArrayType::COLOR.ord() as usize, &cover.to_variant());
        arrays.set(ArrayType::INDEX.ord() as usize, &self.indices.to_variant());
        let mut array_mesh = ArrayMesh::new_gd();
        array_mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);

        let texture = texture_of(tile.image_size, tile.pixels);
        let edges = tile.edges.and_then(|edges| {
            let (size, pixels) = (POINTS as i32, PackedByteArray::from(edges));
            let image = Image::create_from_data(size, size, false, Format::RGBA8, &pixels)?;
            ImageTexture::create_from_image(&image)
        });
        let mut look = look_of(&self.look, &texture);
        add_ways(&mut look, &edges, id);
        if let Some(source) = &self.source {
            source.add_more(&mut look, id);
        }

        let mut node = MeshInstance3D::new_alloc();
        node.set_mesh(&array_mesh);
        node.set_material_override(&look);
        node.set_visible(false);
        node.set_transform(placement(&self.frame, &tile.mesh.frame));
        self.base_mut().add_child(&node);
        let shown = Shown {
            node,
            frame: tile.mesh.frame,
            relief: tile.relief,
            last_used: self.tick,
            image: texture,
            image_of: tile.image_of,
            edges,
            look,
            close_look: None,
            close: false,
            plants: Default::default(),
        };
        self.tiles.insert(id, shown);
    }

    /// Gives a tile the finer image that has come since. Everything else on it stays.
    fn renew(&mut self, id: TileId, prepared: Prepared) {
        self.renewed.retain(|t| *t != id);
        let Some(tile) = self.tiles.get_mut(&id) else { return };
        if prepared.image_of.z <= tile.image_of.z {
            return;
        }
        tile.image_of = prepared.image_of;
        tile.image = texture_of(prepared.image_size, prepared.pixels);
        let plants = tile.plants.iter_mut().filter_map(|p| p.look.as_mut());
        for look in [&mut tile.look].into_iter().chain(&mut tile.close_look).chain(plants) {
            look.set_shader_parameter("image", &tile.image.to_variant());
        }
    }

    /// Gives the tiles close to the camera the look that shows what their image is too coarse for.
    fn show_detail(&mut self, camera: Vector3) {
        for id in &self.visible {
            let Some(tile) = self.tiles.get_mut(id) else { continue };
            // Its corners are at most this far from its middle.
            let corner = id.width() as f32 * 0.8;
            let close = tile.node.get_position().distance_to(camera) < self.detailed_to + corner
                && self.detailed_to > 0.0;
            if close == tile.close {
                continue;
            }
            tile.close = close;
            let look = if close {
                &*tile.close_look.get_or_insert_with(|| {
                    let mut look = look_of(&self.close_look, &tile.image);
                    add_ways(&mut look, &tile.edges, *id);
                    if let Some(source) = &self.source {
                        source.add_more(&mut look, *id);
                    }
                    look.set_shader_parameter("patches", &patches(id.z).to_variant());
                    look
                })
            } else {
                &tile.look
            };
            tile.node.set_material_override(look);
        }
    }

    /// Grows the nearest square of grass or of vines that is missing, one a frame, and drops those left behind.
    fn show_plants(&mut self, camera: Vector3, kind: usize) {
        let step = if self.mesh_step == 1 { 1 } else { 2 };
        let some = [self.grass, self.detailed_to > 0.0][kind];
        let spread = &SPREADS[kind];
        let mut nearest: Option<(f32, TileId, TileId)> = None;
        for (&id, tile) in &mut self.tiles {
            let squares = &mut tile.plants[kind].squares;
            let wanted = some && self.visible.contains(&id) && id.z <= spread.square;
            if !wanted && squares.is_empty() {
                continue;
            }
            let place = tile.node.get_transform();
            // Its corners are at most this far from its middle.
            let nearby = place.origin.distance_to(camera) < id.width() as f32 * 0.8 + spread.reach * 1.2;
            if !nearby && squares.is_empty() {
                continue;
            }
            let eye = place.affine_inverse() * camera;
            let ground = Ground { tile: id, relief: &tile.relief, step };
            let distance = |square: TileId| {
                (ground.middle(square).distance_to(eye) - square.width() as f32 * 0.7).max(0.0)
            };
            squares.retain(|&square, node| {
                let far = distance(square);
                let keep = wanted && far < spread.reach * 1.2;
                if let Some(node) = node {
                    if keep { spread.thin_out(node, far) } else { node.queue_free() }
                }
                keep
            });
            if !wanted {
                continue;
            }
            // The squares within reach, by their place in the tile.
            let n = 1i64 << (spread.square - id.z);
            let wide = id.width() as f32 / n as f32;
            let half = id.width() as f32 / 2.0;
            let within = |at: f32| {
                let first = ((at + half - spread.reach) / wide).floor() as i64;
                let last = ((at + half + spread.reach) / wide).floor() as i64;
                first.max(0)..(last + 1).min(n)
            };
            for row in within(eye.z) {
                for col in within(eye.x) {
                    let (x, y) = (id.x as i64 * n + col, id.y as i64 * n + row);
                    let square = TileId::new(spread.square, x as u32, y as u32);
                    let far = distance(square);
                    if far < nearest.map_or(spread.reach, |n| n.0) && !squares.contains_key(&square) {
                        nearest = Some((far, id, square));
                    }
                }
            }
        }
        let (plant, look) = [(&self.tuft, &self.grass_look), (&self.vine, &self.vine_look)][kind];
        let (Some((far, id, square)), Some(source), Some(plant)) = (nearest, &self.source, plant) else {
            return;
        };
        let Some(tile) = self.tiles.get_mut(&id) else { return };
        let ground = Ground { tile: id, relief: &tile.relief, step };
        let grow = [grass::grow, vines::grow][kind];
        let mut node = plants::stand(plant, grow(&source.cover, &ground, square));
        let kept = &mut tile.plants[kind];
        if let Some(node) = &mut node {
            let look = kept.look.get_or_insert_with(|| {
                let mut look = look_of(look, &tile.image);
                look.set_shader_parameter("reach", &spread.reach.to_variant());
                look
            });
            node.set_material_override(&*look);
            spread.thin_out(node, far);
            tile.node.add_child(&*node);
        }
        kept.squares.insert(square, node);
    }

    fn drop_unused(&mut self) {
        let extra = self.tiles.len().saturating_sub(self.max_tiles.max(0) as usize);
        if extra == 0 {
            return;
        }
        let mut old: Vec<_> = self
            .tiles
            .iter()
            .filter(|(_, t)| t.last_used < self.tick)
            .map(|(id, t)| (t.last_used, *id))
            .collect();
        old.sort();
        for (_, id) in old.into_iter().take(extra) {
            self.tiles.remove(&id).unwrap().node.queue_free();
        }
    }
}

/// An image with its smaller versions, so many pixels wide.
fn texture_of(side: usize, pixels: Vec<u8>) -> Option<Gd<ImageTexture>> {
    let (side, pixels) = (side as i32, PackedByteArray::from(pixels));
    let image = Image::create_from_data(side, side, true, Format::RGBA8, &pixels)?;
    ImageTexture::create_from_image(&image)
}

/// How many patches of ground, as wide as a tile of this zoom, a tile is wide. Whole numbers for coarser tiles, so
/// that patterns made of whole parts of a patch go on from one tile to the next.
fn patches(zoom: u32) -> f32 {
    const PATCH: i32 = 20;
    2f32.powi(PATCH - zoom as i32)
}

fn vector(v: DVec3) -> Vector3 {
    Vector3::new(v.x as f32, v.y as f32, v.z as f32)
}

/// Transform that puts something built in the frame `item` into Godot's frame.
pub fn placement(world: &Frame, item: &Frame) -> Transform3D {
    let (axes, origin): (DMat3, DVec3) = world.from_other(item);
    Transform3D::new(
        Basis::from_cols(vector(axes.x_axis), vector(axes.y_axis), vector(axes.z_axis)),
        vector(origin),
    )
}
