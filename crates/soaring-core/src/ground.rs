//! The ground the glider can touch: how high it is and what it is made of.

use crate::geo::{self, EQUATOR, Geodetic, TileId};
use crate::scenery::{Obstacle, SCENERY_ZOOM, Scenery, Shape};
use crate::tileset::{LAND_PIXELS, LAND_ZOOM, Relief, Tileset};
use crate::ways::{WAYS_ZOOM, Ways};
use glam::DVec3;
use std::cell::RefCell;
use std::sync::Arc;

/// What a wheel or the hull rubs against.
///
/// Rolling and braking follow the tables of aircraft design textbooks for hard surfaces and turf.
/// The rest is estimated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub name: &'static str,
    /// Force that slows a free wheel, for each newton it carries.
    pub rolling: f64,
    /// The most a tyre can hold, sideways or braking, for each newton it carries.
    pub grip: f64,
    /// Bushes, trees or water: speed above which they wreck a glider, m/s.
    pub safe_speed: f64,
}

const ALWAYS: f64 = f64::INFINITY;
pub const ASPHALT: Surface = Surface { name: "asphalt", rolling: 0.02, grip: 0.8, safe_speed: ALWAYS };
pub const SHORT_GRASS: Surface = Surface { name: "grass", rolling: 0.05, grip: 0.45, safe_speed: ALWAYS };
const MEADOW: Surface = Surface { name: "a meadow", rolling: 0.08, grip: 0.4, safe_speed: ALWAYS };
const CROPS: Surface = Surface { name: "a field", rolling: 0.12, grip: 0.4, safe_speed: ALWAYS };
const BARE: Surface = Surface { name: "bare ground", rolling: 0.05, grip: 0.5, safe_speed: ALWAYS };
const SHRUBS: Surface = Surface { name: "scrub", rolling: 0.4, grip: 0.5, safe_speed: 8.0 };
/// Below trees that stand by themselves.
const UNDERGROWTH: Surface = Surface { name: "the undergrowth", rolling: 0.4, grip: 0.5, safe_speed: 8.0 };
const TREES: Surface = Surface { name: "the trees", rolling: 1.5, grip: 0.5, safe_speed: 0.0 };
/// Rows of posts and wires, which catch the wings and stop a glider within its own length or two.
const VINES: Surface = Surface { name: "the vines", rolling: 1.0, grip: 0.5, safe_speed: 5.0 };
const WATER: Surface = Surface { name: "the water", rolling: 0.8, grip: 0.1, safe_speed: 0.0 };

impl Surface {
    /// From the classes of ESA WorldCover.
    pub fn of(class: u8) -> Self {
        match class {
            10 | 95 => TREES,
            20 => SHRUBS,
            30 | 100 => MEADOW,
            40 => CROPS,
            // Roads and yards. Buildings stop the glider by themselves.
            50 => ASPHALT,
            60 | 70 => BARE,
            90 => SHRUBS,
            _ => WATER,
        }
    }
}

/// Ground that can be asked about around a place.
pub trait Ground {
    /// Height above sea level, metres, `east` and `south` metres away from `place`.
    fn height(&self, place: Geodetic, east: f64, south: f64) -> f64;
    fn surface(&self, place: Geodetic, east: f64, south: f64) -> Surface;

    /// What stands within `reach` metres of a place, seen from it.
    fn obstacles(&self, _place: Geodetic, _reach: f64) -> Vec<Obstacle> {
        Vec::new()
    }
}

/// The same height and the same surface everywhere.
pub struct Plain {
    pub height: f64,
    pub surface: Surface,
}

impl Ground for Plain {
    fn height(&self, _: Geodetic, _: f64, _: f64) -> f64 {
        self.height
    }

    fn surface(&self, _: Geodetic, _: f64, _: f64) -> Surface {
        self.surface
    }
}

/// A prepared strip.
#[derive(Clone, Debug)]
pub struct Runway {
    /// Middle of each end.
    pub ends: [Geodetic; 2],
    /// Metres.
    pub width: f64,
    pub surface: Surface,
}

impl Runway {
    /// Whether it covers a position on the Web Mercator square (see `geo::square`).
    pub fn holds(&self, x: f64, y: f64) -> bool {
        let [a, b] = self.ends.map(|e| geo::square(e.lat, e.lon));
        let (along, across) = ((b.0 - a.0, b.1 - a.1), (x - a.0, y - a.1));
        let length = along.0.hypot(along.1);
        let forwards = (across.0 * along.0 + across.1 * along.1) / length;
        let sideways = (across.0 * along.1 - across.1 * along.0) / length;
        let metres = EQUATOR * self.ends[0].lat.cos();
        (0.0..=length).contains(&forwards) && sideways.abs() * metres <= self.width / 2.0
    }

    /// Whether some of it may lie on a tile, or right next to it.
    pub fn is_near(&self, id: TileId) -> bool {
        let n = (1u64 << id.z) as f64;
        let [a, b] = self.ends.map(|e| geo::square(e.lat, e.lon));
        let room = self.width / (EQUATOR * self.ends[0].lat.cos()) * n;
        let reaches = |a: f64, b: f64, tile: u32| {
            a.min(b) * n - room <= tile as f64 + 1.0 && a.max(b) * n + room >= tile as f64
        };
        reaches(a.0, b.0, id.x) && reaches(a.1, b.1, id.y)
    }
}

type Kept<K, V> = RefCell<Vec<(K, V)>>;

/// The ground of the terrain tiles, read as the glider comes near.
pub struct Terrain {
    tiles: Arc<Tileset>,
    runways: Vec<Runway>,
    /// The last tiles used, the most recent at the end.
    reliefs: Kept<TileId, Option<Relief>>,
    lands: Kept<(u32, u32), Option<Vec<u8>>>,
    ways: Kept<(u32, u32), Option<Ways>>,
    sceneries: Kept<TileId, Scenery>,
}

const FINEST: u32 = 20;
/// Enough for the glider's surroundings, where four tiles may meet.
const KEPT: usize = 12;

/// Finds something among the last used, or fetches it.
fn recall<K: PartialEq + Copy, V, R>(
    kept: &Kept<K, V>,
    key: K,
    fetch: impl FnOnce() -> V,
    ask: impl FnOnce(&V) -> R,
) -> R {
    let mut kept = kept.borrow_mut();
    match kept.iter().rposition(|(k, _)| *k == key) {
        Some(i) if i + 1 == kept.len() => {}
        Some(i) => {
            let found = kept.remove(i);
            kept.push(found);
        }
        None => {
            if kept.len() == KEPT {
                kept.remove(0);
            }
            kept.push((key, fetch()));
        }
    }
    ask(&kept.last().unwrap().1)
}

impl Terrain {
    pub fn new(tiles: Arc<Tileset>, runways: Vec<Runway>) -> Self {
        Self {
            tiles,
            runways,
            reliefs: RefCell::default(),
            lands: RefCell::default(),
            ways: RefCell::default(),
            sceneries: RefCell::default(),
        }
    }

    /// Whether the relief is known in some detail at a place, rather than as a far horizon.
    pub fn knows(&self, place: Geodetic) -> bool {
        const DETAILED: u32 = 13;
        let (x, y) = Self::square(place, 0.0, 0.0);
        let n = (1u64 << DETAILED) as f64;
        self.tiles.height_range(TileId::new(DETAILED, (x * n) as u32, (y * n) as u32)).is_some()
    }

    /// Position on the Mercator square, a few metres away from a place.
    fn square(place: Geodetic, east: f64, south: f64) -> (f64, f64) {
        let (x, y) = geo::square(place.lat, place.lon);
        let metre = 1.0 / (EQUATOR * place.lat.cos());
        (x + east * metre, y + south * metre)
    }
}

impl Ground for Terrain {
    /// Sea level where nothing is known.
    fn height(&self, place: Geodetic, east: f64, south: f64) -> f64 {
        let (x, y) = Self::square(place, east, south);
        for zoom in (0..=FINEST).rev() {
            let n = (1u64 << zoom) as f64;
            let id = TileId::new(zoom, (x * n) as u32, (y * n) as u32);
            if self.tiles.height_range(id).is_none() {
                continue;
            }
            let read = || self.tiles.read(id).ok().map(|t| t.relief);
            let (u, v) = (x * n - id.x as f64, y * n - id.y as f64);
            if let Some(height) = recall(&self.reliefs, id, read, |r| r.as_ref().map(|r| r.sample(u, v))) {
                return height;
            }
        }
        0.0
    }

    fn surface(&self, place: Geodetic, east: f64, south: f64) -> Surface {
        let (x, y) = Self::square(place, east, south);
        if let Some(runway) = self.runways.iter().find(|r| r.holds(x, y)) {
            return runway.surface;
        }
        if let Some(way) = self.way(x, y, place.lat) {
            return way;
        }
        let n = (1u64 << LAND_ZOOM) as f64;
        let id = ((x * n) as u32, (y * n) as u32);
        let pixel = |v: f64| ((v.fract() * LAND_PIXELS as f64) as usize).min(LAND_PIXELS - 1);
        let read = || self.tiles.read_land(id.0, id.1).ok();
        let class = recall(&self.lands, id, read, |land| {
            land.as_ref().map(|l| l[pixel(y * n) * LAND_PIXELS + pixel(x * n)])
        });
        // Without land cover, any land will do.
        let surface = class.map_or(MEADOW, Surface::of);
        // Land cover is only known every 10 m or so, which is too coarse beside a hedge. Where each tree is
        // known, only the trees themselves are in the way.
        if surface == TREES && self.knows_trees(x, y) { UNDERGROWTH } else { surface }
    }

    fn obstacles(&self, place: Geodetic, reach: f64) -> Vec<Obstacle> {
        /// Nothing sticks out further than this from the tile that holds it, metres.
        const OUTSIDE: f64 = 60.0;
        let n = (1u64 << SCENERY_ZOOM) as f64;
        let metres = EQUATOR * place.lat.cos() / n;
        let (x, y) = Self::square(place, 0.0, 0.0);
        let (x, y) = (x * n, y * n);
        let around = (reach + OUTSIDE) / metres;
        let mut found = Vec::new();
        for ty in (y - around) as u32..=(y + around) as u32 {
            for tx in (x - around) as u32..=(x + around) as u32 {
                let id = TileId::new(SCENERY_ZOOM, tx, ty);
                let read = || self.tiles.read_scenery(id).unwrap_or_default();
                recall(&self.sceneries, id, read, |s| {
                    let to_metres = |at: [f32; 2]| {
                        [(at[0] as f64 + tx as f64 - x) * metres, (at[1] as f64 + ty as f64 - y) * metres]
                    };
                    self.gather(s, place, reach, to_metres, &mut found);
                });
            }
        }
        // Rows of vines are many, and hardly higher than the ground.
        if place.height - self.height(place, 0.0, 0.0) < 2.0 * reach {
            self.gather_vines(place, reach, &mut found);
        }
        found
    }
}

/// A cable, a mast or the like, unless it is further away than `reach`.
fn line(found: &mut Vec<Obstacle>, reach: f64, name: &'static str, [from, to]: [DVec3; 2], radius: f64) {
    // Closest point to the glider, which is at zero.
    let part = (-from.dot(to - from) / (to - from).length_squared().max(1e-9)).clamp(0.0, 1.0);
    if from.lerp(to, part).length() < reach {
        found.push(Obstacle { name, shape: Shape::Line { from, to, radius } });
    }
}

impl Terrain {
    /// Rows of vines stop a glider with their posts and wires, so each is like a cable.
    fn gather_vines(&self, place: Geodetic, reach: f64, found: &mut Vec<Obstacle>) {
        /// Metres: of row that is taken as straight and level, how high its middle is and how thick. Estimated.
        const PIECE: f64 = 4.0;
        const HEIGHT: f64 = 1.1;
        const RADIUS: f64 = 0.3;
        let n = (1u64 << WAYS_ZOOM) as f64;
        let metres = EQUATOR * place.lat.cos() / n;
        let (x, y) = Self::square(place, 0.0, 0.0);
        let (x, y) = (x * n, y * n);
        let around = (reach + PIECE) / metres;
        for ty in (y - around) as u32..=(y + around) as u32 {
            for tx in (x - around) as u32..=(x + around) as u32 {
                let within = |side: f64| {
                    [x + side * around - tx as f64, y + side * around - ty as f64]
                        .map(|v| v.clamp(0.0, 1.0) as f32)
                };
                let read = || self.tiles.read_ways(tx, ty).ok().flatten();
                let rows = recall(&self.ways, (tx, ty), read, |ways| {
                    let vines = |w: &Ways| w.vines(within(-1.0), within(1.0), metres as f32, PIECE as f32);
                    ways.as_ref().map(vines).unwrap_or_default()
                });
                for row in rows {
                    let end = |side: f64| {
                        let on = |axis: usize| side * PIECE / 2.0 * row.along[axis] as f64;
                        let east = (row.at[0] as f64 + tx as f64 - x) * metres + on(0);
                        let south = (row.at[1] as f64 + ty as f64 - y) * metres + on(1);
                        DVec3::new(east, self.height(place, east, south) - place.height + HEIGHT, south)
                    };
                    line(found, reach, VINES.name, [end(-1.0), end(1.0)], RADIUS);
                }
            }
        }
    }

    /// The road, the water or the vineyard at a position on the Mercator square.
    fn way(&self, x: f64, y: f64, lat: f64) -> Option<Surface> {
        let n = (1u64 << WAYS_ZOOM) as f64;
        let id = ((x * n) as u32, (y * n) as u32);
        let read = || self.tiles.read_ways(id.0, id.1).ok().flatten();
        let (edges, vines) = recall(&self.ways, id, read, |ways| {
            let at = [(x * n).fract() as f32, (y * n).fract() as f32];
            ways.as_ref().map(|w| (w.at(at, (EQUATOR * lat.cos() / n) as f32, 1.0), w.is_vineyard(at)))
        })?;
        // A road over water is a bridge.
        match edges {
            e if e.paved < 0.0 => Some(ASPHALT),
            e if e.water < 0.0 => Some(WATER),
            e if e.bare < 0.0 => Some(BARE),
            _ => vines.then_some(VINES),
        }
    }

    fn knows_trees(&self, x: f64, y: f64) -> bool {
        let n = (1u64 << SCENERY_ZOOM) as f64;
        let id = TileId::new(SCENERY_ZOOM, (x * n) as u32, (y * n) as u32);
        let read = || self.tiles.read_scenery(id).unwrap_or_default();
        recall(&self.sceneries, id, read, |s| !s.trees.is_empty())
    }

    fn gather(
        &self,
        s: &Scenery,
        place: Geodetic,
        reach: f64,
        to_metres: impl Fn([f32; 2]) -> [f64; 2],
        found: &mut Vec<Obstacle>,
    ) {
        let point = |at: [f32; 2], height: f64| {
            let [east, south] = to_metres(at);
            DVec3::new(east, self.height(place, east, south) - place.height + height, south)
        };
        for tree in &s.trees {
            let [east, south] = to_metres(tree.at);
            let (radius, height) = (tree.radius as f64, tree.height as f64);
            if east.hypot(south) < reach + radius {
                let shape = Shape::Crown {
                    middle: point(tree.at, height * 0.55),
                    radius,
                    half_height: height * 0.45,
                };
                found.push(Obstacle { name: "a tree", shape });
            }
        }
        for b in &s.buildings {
            let corners: Vec<_> = b.corners.iter().map(|c| to_metres(*c)).collect();
            let near = |axis: usize| {
                let (low, high) = corners
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(low, high), c| (low.min(c[axis]), high.max(c[axis])));
                low < reach && high > -reach
            };
            if near(0) && near(1) {
                let ground = point(b.middle(), 0.0).y;
                let width = to_metres([1.0, 0.0])[0] - to_metres([0.0, 0.0])[0];
                let planes = b.roof(to_metres(b.middle()), ground, width);
                found.push(Obstacle { name: "a building", shape: Shape::Block { corners, planes } });
            }
        }
        for c in &s.cables {
            // Thicker than real, so that nothing jumps over it between two steps.
            let ends = [0, 1].map(|i| point(c.ends[i], c.heights[i] as f64));
            line(found, reach, "a power line", ends, 0.2);
        }
        for p in &s.pylons {
            let (name, radius) = if p.is_pole() { ("a pole", 0.3) } else { ("a pylon", 1.5) };
            line(found, reach, name, [point(p.at, 0.0), point(p.at, p.height as f64)], radius);
        }
        for t in &s.towers {
            line(
                found,
                reach,
                t.kind.name(),
                [point(t.at, 0.0), point(t.at, t.height as f64)],
                t.kind.radius(),
            );
        }
    }
}
