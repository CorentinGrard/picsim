//! What covers the ground, point by point, to draw it close up. For its effect on wheels, see `ground.rs`.

use crate::geo::TileId;
use crate::ground::{ASPHALT, Runway};
use crate::tileset::{LAND_PIXELS, LAND_ZOOM, Tileset};
use crate::ways::{Grid, Vines, WAYS_ZOOM, Ways};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// How much of the ground is meadow, field, wild and under trees, from 0 to 1. What is left of 1 is hard:
/// roads, roofs and yards. Water counts as hard too.
pub type Shares = [f32; 4];

pub const MEADOW: Shares = [1.0, 0.0, 0.0, 0.0];
const FIELD: Shares = [0.0, 1.0, 0.0, 0.0];
/// Scrub, stones and heath.
const WILD: Shares = [0.0, 0.0, 1.0, 0.0];
const TREES: Shares = [0.0, 0.0, 0.0, 1.0];
const HARD: Shares = [0.0; 4];

/// From the classes of ESA WorldCover.
fn of(class: u8) -> Shares {
    match class {
        10 | 95 => TREES,
        20 | 60 | 90 => WILD,
        30 | 100 => MEADOW,
        40 => FIELD,
        _ => HARD,
    }
}

type Land = Option<Arc<Vec<u8>>>;
type Kept<T> = Mutex<HashMap<(u32, u32), T>>;

/// Reads land cover, roads and water for several threads at once.
pub struct Cover {
    tiles: Arc<Tileset>,
    strips: Vec<Runway>,
    lands: Kept<Land>,
    ways: Kept<Option<Arc<Ways>>>,
}

/// Something that was read before, or reads it. Forgets everything once it holds `most`.
fn recall<T: Clone>(kept: &Kept<T>, most: usize, key: (u32, u32), read: impl FnOnce() -> T) -> T {
    if let Some(found) = kept.lock().unwrap().get(&key) {
        return found.clone();
    }
    let found = read();
    let mut kept = kept.lock().unwrap();
    if kept.len() >= most {
        kept.clear();
    }
    kept.insert(key, found.clone());
    found
}

impl Cover {
    pub fn new(tiles: Arc<Tileset>, strips: Vec<Runway>) -> Self {
        Self { tiles, strips, lands: Mutex::default(), ways: Mutex::default() }
    }

    /// Whether a part of a tile is a strip kept for aircraft.
    pub fn is_strip(&self, id: TileId, [u, v]: [f32; 2]) -> bool {
        let n = (1u64 << id.z) as f64;
        self.strips.iter().any(|s| s.holds((id.x as f64 + u as f64) / n, (id.y as f64 + v as f64) / n))
    }

    fn land(&self, x: u32, y: u32) -> Land {
        /// Each takes 64 kB.
        const KEPT: usize = 64;
        recall(&self.lands, KEPT, (x, y), || self.tiles.read_land(x, y).ok().map(Arc::new))
    }

    fn ways(&self, x: u32, y: u32) -> Option<Arc<Ways>> {
        /// The coarsest tiles need 64 at once. Around LFNL, all those with roads take 84 MB together.
        const KEPT: usize = 128;
        recall(&self.ways, KEPT, (x, y), || self.tiles.read_ways(x, y).ok().flatten().map(Arc::new))
    }

    /// How far the edges of roads and water are, all over a tile: see `Grid::bytes`. `None` if there are none near it.
    pub fn edges(&self, id: TileId) -> Option<Vec<u8>> {
        let up = id.z as i32 - WAYS_ZOOM as i32;
        let first = |v: u32| if up >= 0 { v >> up } else { v << -up };
        let part = |v: u32| if up >= 0 { (v - (first(v) << up)) as f32 / (1u32 << up) as f32 } else { 0.0 };
        let ways = |col, row| self.ways(first(id.x) + col, first(id.y) + row);
        Grid::new(up, [part(id.x), part(id.y)], id.width() as f32, ways).map(|grid| grid.bytes())
    }

    /// The file that knows about a tile, where the tile starts in it and what part of it the tile is wide. Not for coarser
    /// tiles than the files.
    fn ways_of(&self, id: TileId) -> Option<(Arc<Ways>, [f32; 2], f32)> {
        let up = id.z.checked_sub(WAYS_ZOOM)?;
        let part = 1.0 / (1u32 << up) as f32;
        let start = |v: u32| (v & ((1 << up) - 1)) as f32 * part;
        Some((self.ways(id.x >> up, id.y >> up)?, [start(id.x), start(id.y)], part))
    }

    /// Whether parts of a tile are on a road or in water, where nothing grows.
    pub fn are_ways(&self, id: TileId, places: &[[f32; 2]]) -> Vec<bool> {
        let Some((ways, [u, v], part)) = self.ways_of(id) else { return vec![false; places.len()] };
        let width = id.width() as f32 / part;
        let on = |at: &[f32; 2]| {
            let edges = ways.at([u + at[0] * part, v + at[1] * part], width, 1.0);
            edges.paved.min(edges.bare).min(edges.water) < 0.0
        };
        places.iter().map(on).collect()
    }

    /// The rows of vines on a tile, in pieces `length` metres long: see `Ways::vines`. As parts of the tile.
    pub fn vines(&self, id: TileId, length: f32) -> Vec<Vines> {
        let Some((ways, [u, v], part)) = self.ways_of(id) else { return Vec::new() };
        let mut found = ways.vines([u, v], [u + part, v + part], id.width() as f32 / part, length);
        found.iter_mut().for_each(|f| f.at = [(f.at[0] - u) / part, (f.at[1] - v) / part]);
        found
    }

    /// Cover at parts of a tile, from its north-west corner. It changes smoothly, as the survey is coarse.
    pub fn at(&self, id: TileId, places: &[[f32; 2]]) -> Vec<Shares> {
        let n = (1u64 << id.z) as f64;
        let pixels = LAND_PIXELS as f64 * (1u64 << LAND_ZOOM) as f64;
        let near: Vec<&Runway> = self.strips.iter().filter(|s| s.is_near(id)).collect();
        let mut last = None;
        let mut class = |x: f64, y: f64| -> Shares {
            let (x, y) = (x.max(0.0) as usize, y.max(0.0) as usize);
            let tile = ((x / LAND_PIXELS) as u32, (y / LAND_PIXELS) as u32);
            if last.as_ref().is_none_or(|(t, _)| *t != tile) {
                last = Some((tile, self.land(tile.0, tile.1)));
            }
            let land = &last.as_ref().unwrap().1;
            // Without land cover, any land will do.
            land.as_ref().map_or(MEADOW, |l| of(l[y % LAND_PIXELS * LAND_PIXELS + x % LAND_PIXELS]))
        };
        let mut one = |&[u, v]: &[f32; 2]| {
            let (x, y) = ((id.x as f64 + u as f64) / n, (id.y as f64 + v as f64) / n);
            if let Some(strip) = near.iter().find(|s| s.holds(x, y)) {
                return if strip.surface == ASPHALT { HARD } else { MEADOW };
            }
            let (px, py) = (x * pixels - 0.5, y * pixels - 0.5);
            let (fx, fy) = ((px - px.floor()) as f32, (py - py.floor()) as f32);
            let corners = [
                (0.0, 0.0, (1.0 - fx) * (1.0 - fy)),
                (1.0, 0.0, fx * (1.0 - fy)),
                (0.0, 1.0, (1.0 - fx) * fy),
                (1.0, 1.0, fx * fy),
            ];
            let mut sum = HARD;
            for (i, j, share) in corners {
                let kind = class(px.floor() + i, py.floor() + j);
                sum.iter_mut().zip(kind).for_each(|(s, k)| *s += k * share);
            }
            sum
        };
        places.iter().map(&mut one).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::Geodetic;
    use crate::ground::SHORT_GRASS;

    #[test]
    fn a_strip_covers_its_own_ground_only() {
        let end = |lon| Geodetic::from_degrees(43.8, lon, 0.0);
        let strip = |surface| Runway { ends: [end(3.780), end(3.784)], width: 60.0, surface };
        let tiles = || Arc::new(Tileset::from_index("nowhere".into(), b"SSI1\0\0\0\0").unwrap());
        let middle = end(3.782);
        let id = TileId::containing(18, middle.lat, middle.lon);
        let (u, v) = id.fraction(middle.lat, middle.lon);
        // 100 m to the north, on another tile, and right on the strip.
        let aside = v as f32 - (100.0 / id.width()) as f32;
        let at = |surface, v: f32| Cover::new(tiles(), vec![strip(surface)]).at(id, &[[u as f32, v]])[0];
        assert_eq!(at(ASPHALT, v as f32), HARD);
        assert_eq!(at(SHORT_GRASS, v as f32), MEADOW);
        // Nothing is known here, so any land will do.
        assert_eq!(at(ASPHALT, aside), MEADOW);
    }
}
