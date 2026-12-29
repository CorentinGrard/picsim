//! The relief of a whole terrain, small enough to draw a map of it, and to cut through it.

use crate::geo::TileId;
use crate::tileset::Tileset;
use rayon::prelude::*;

/// Tiles of this level tell where the relief is known in some detail, rather than as a far horizon.
const KNOWN: u32 = 13;
/// So many more of them are shown on each side.
const AROUND: u32 = 4;

/// Heights on a square grid of the Web Mercator map, rows from north to south.
pub struct Chart {
    /// Corner in the north-west and corner in the south-east (see `geo::square`).
    pub corners: [(f64, f64); 2],
    pub width: usize,
    pub height: usize,
    /// Metres above the sea.
    pub heights: Vec<f32>,
}

impl Chart {
    /// Everything that is known in some detail and a little of what is around, in at most so many points along each side.
    /// Nothing if nothing is known.
    pub fn new(tiles: &Tileset, most: usize) -> Option<Self> {
        let known = Self::known(tiles);
        let first = |of: fn(&TileId) -> u32| known.iter().map(of).min().map(|v| v.saturating_sub(AROUND));
        let last =
            |of: fn(&TileId) -> u32| known.iter().map(of).max().map(|v| (v + 1 + AROUND).min(1 << KNOWN));
        let (west, north, east, south) = (first(|t| t.x)?, first(|t| t.y)?, last(|t| t.x)?, last(|t| t.y)?);
        let across = (east - west).max(south - north) as usize;
        // Whole points in each tile, so that neighbours meet.
        let each = (most / across).max(1);
        let (width, height) = ((east - west) as usize * each, (south - north) as usize * each);
        // The coarsest level that has about one sample for each point.
        let coarser = (128.0 / each as f64).log2().floor().max(0.0) as u32;
        let zoom = KNOWN - coarser.min(KNOWN);
        let mut heights = vec![0.0; width * height];
        heights.par_chunks_mut(width * each).enumerate().for_each(|(row, strip)| {
            let mut last: Option<(TileId, Option<_>)> = None;
            for column in 0..(east - west) as usize {
                let tile = TileId::new(KNOWN, west + column as u32, north + row as u32);
                // The finest tile there is that covers it.
                let mut id = tile;
                while id.z > zoom || (id.z > 0 && tiles.height_range(id).is_none()) {
                    id = id.parent().unwrap();
                }
                if last.as_ref().is_none_or(|(was, _)| *was != id) {
                    last = Some((id, tiles.read(id).ok()));
                }
                let Some((_, Some(read))) = &last else { continue };
                let part = 1.0 / (1u32 << (KNOWN - id.z)) as f64;
                let from = [tile.x as f64 * part - id.x as f64, tile.y as f64 * part - id.y as f64];
                for y in 0..each {
                    for x in 0..each {
                        let at = [x, y].map(|p| (p as f64 + 0.5) / each as f64 * part);
                        strip[y * width + column * each + x] =
                            read.relief.sample(from[0] + at[0], from[1] + at[1]) as f32;
                    }
                }
            }
        });
        let n = (1u64 << KNOWN) as f64;
        let corners = [(west as f64 / n, north as f64 / n), (east as f64 / n, south as f64 / n)];
        Some(Self { corners, width, height, heights })
    }

    fn known(tiles: &Tileset) -> Vec<TileId> {
        let mut level: Vec<TileId> = tiles.roots().to_vec();
        while level.first().is_some_and(|id| id.z < KNOWN) {
            level = level.into_iter().filter_map(|id| tiles.children(id)).flatten().collect();
        }
        level.retain(|id| id.z == KNOWN && tiles.height_range(*id).is_some());
        level
    }
}
