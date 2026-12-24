//! Which tiles to show, and which to load next.

use crate::geo::{Geodetic, TileId};
use crate::tileset::Tileset;
use glam::DVec3;

/// Image pixels along one side of a tile.
const TILE_PIXELS: f64 = 512.0;

#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Eye position, earth-centred.
    pub eye: DVec3,
    /// Screen height in pixels divided by twice the tangent of half the vertical field of view.
    pub pixels_per_radian: f64,
    /// Largest size on screen of one image pixel before a finer tile is wanted.
    pub max_error: f64,
}

#[derive(Default, Debug)]
pub struct Selection {
    /// Tiles to draw. Together they cover the whole area exactly once.
    pub show: Vec<TileId>,
    /// Every tile in use, including the coarser ones kept as a fallback.
    pub used: Vec<TileId>,
    /// Tiles to load, most visible first.
    pub load: Vec<TileId>,
}

/// Coarser tiles stay on screen until all four finer ones are ready, so there is never a hole.
///
/// The direction of view is ignored on purpose: looking around quickly, in a
/// headset for instance, must not reveal unloaded ground.
pub fn select(tiles: &Tileset, view: &View, ready: impl Fn(TileId) -> bool) -> Selection {
    let mut out = Selection::default();
    let mut wanted: Vec<(f64, TileId)> = Vec::new();
    let mut stack: Vec<TileId> = Vec::new();
    for &root in tiles.roots() {
        if ready(root) { stack.push(root) } else { wanted.push((f64::INFINITY, root)) }
    }
    let eye = Geodetic::from_ecef(view.eye);
    while let Some(id) = stack.pop() {
        out.used.push(id);
        let error = screen_error(tiles, id, view, eye);
        if error > view.max_error
            && let Some(children) = tiles.children(id)
        {
            let missing = children.iter().filter(|c| !ready(**c)).count();
            if missing == 0 {
                stack.extend(children);
                continue;
            }
            for c in children {
                if ready(c) { out.used.push(c) } else { wanted.push((error, c)) }
            }
        }
        out.show.push(id);
    }
    wanted.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.load = wanted.into_iter().map(|w| w.1).collect();
    out
}

/// Size on screen, in pixels, of one image pixel of the tile at its nearest point.
fn screen_error(tiles: &Tileset, id: TileId, view: &View, eye: Geodetic) -> f64 {
    let (north, west) = id.point(0.0, 0.0);
    let (south, east) = id.point(1.0, 1.0);
    let (low, high) = tiles.height_range(id).unwrap_or((0.0, 0.0));
    let nearest = Geodetic {
        lat: eye.lat.clamp(south, north),
        lon: eye.lon.clamp(west, east),
        height: eye.height.clamp(low as f64, high as f64),
    };
    let distance = (nearest.to_ecef() - view.eye).length().max(1.0);
    id.width() / TILE_PIXELS / distance * view.pixels_per_radian
}
