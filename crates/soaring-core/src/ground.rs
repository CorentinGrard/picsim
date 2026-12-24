//! The ground the glider can touch: how high it is and what it is made of.

use crate::geo::{self, EQUATOR, Geodetic, TileId};
use crate::tileset::{LAND_PIXELS, LAND_ZOOM, Relief, Tileset};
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
const TREES: Surface = Surface { name: "the trees", rolling: 1.5, grip: 0.5, safe_speed: 0.0 };
const WATER: Surface = Surface { name: "the water", rolling: 0.8, grip: 0.1, safe_speed: 0.0 };

impl Surface {
    /// From the classes of ESA WorldCover.
    pub fn of(class: u8) -> Self {
        match class {
            10 | 95 => TREES,
            20 => SHRUBS,
            30 | 100 => MEADOW,
            40 => CROPS,
            // Roads and yards. Buildings are not drawn, so they don't stop the glider either.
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

type Kept<K, V> = RefCell<Vec<(K, V)>>;

/// The ground of the terrain tiles, read as the glider comes near.
pub struct Terrain {
    tiles: Arc<Tileset>,
    runways: Vec<Runway>,
    /// The last tiles used, the most recent at the end.
    reliefs: Kept<TileId, Option<Relief>>,
    lands: Kept<(u32, u32), Option<Vec<u8>>>,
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
        Self { tiles, runways, reliefs: RefCell::default(), lands: RefCell::default() }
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
        let metres = EQUATOR * place.lat.cos();
        for runway in &self.runways {
            let [a, b] = runway.ends.map(|e| geo::square(e.lat, e.lon));
            let (along, across) = ((b.0 - a.0, b.1 - a.1), (x - a.0, y - a.1));
            let length = along.0.hypot(along.1);
            let forwards = (across.0 * along.0 + across.1 * along.1) / length;
            let sideways = (across.0 * along.1 - across.1 * along.0) / length;
            if (0.0..=length).contains(&forwards) && sideways.abs() * metres <= runway.width / 2.0 {
                return runway.surface;
            }
        }
        let n = (1u64 << LAND_ZOOM) as f64;
        let id = ((x * n) as u32, (y * n) as u32);
        let pixel = |v: f64| ((v.fract() * LAND_PIXELS as f64) as usize).min(LAND_PIXELS - 1);
        let read = || self.tiles.read_land(id.0, id.1).ok();
        let class = recall(&self.lands, id, read, |land| {
            land.as_ref().map(|l| l[pixel(y * n) * LAND_PIXELS + pixel(x * n)])
        });
        // Without land cover, any land will do.
        class.map_or(MEADOW, Surface::of)
    }
}
