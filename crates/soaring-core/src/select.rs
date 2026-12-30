//! Which tiles to show, and which to load next.

use crate::geo::{Geodetic, TileId};
use crate::tileset::{TILE_PIXELS, Tileset};
use glam::DVec3;

#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Eye position, earth-centred.
    pub eye: DVec3,
    /// Screen height in pixels divided by twice the tangent of half the vertical field of view.
    pub pixels_per_radian: f64,
    /// Largest size on screen of one image pixel before a finer tile is wanted.
    pub max_error: f64,
    /// Where a narrow view looks, if it is one.
    pub narrow: Option<Narrow>,
}

/// A view narrower than that of the eyes, as through binoculars. Only what it shows needs all its detail. The rest
/// is kept as the eyes would see it, ready for when they look around.
#[derive(Clone, Copy, Debug)]
pub struct Narrow {
    /// Direction, of length 1, and the cosine and sine of the angle to the corners of the picture.
    pub towards: DVec3,
    pub cos: f64,
    pub sin: f64,
    /// `pixels_per_radian` for the rest.
    pub elsewhere: f64,
}

impl Narrow {
    /// Whether any of a ball may show. `to` goes from the eye to its middle.
    fn shows(&self, to: DVec3, radius: f64) -> bool {
        let along = to.dot(self.towards);
        let off = (to.length_squared() - along * along).max(0.0).sqrt();
        // Distance to the side of the cone, or to the eye when it lies behind.
        off * self.cos - along * self.sin < radius && (along > 0.0 || to.length() < radius)
    }
}

#[derive(Default, Debug)]
pub struct Selection {
    /// Tiles to draw. Together they cover the whole area exactly once.
    pub show: Vec<TileId>,
    /// Every tile in use, including the coarser ones kept as a fallback.
    pub used: Vec<TileId>,
    /// Tiles to load, most visible first.
    pub load: Vec<TileId>,
    /// Tiles whose images a service should send, most visible first.
    pub wish: Vec<TileId>,
}

/// Images come from a service a little before they are needed: at this part of `max_error`.
const AHEAD: f64 = 0.75;

/// Coarser tiles stay on screen until all four finer ones are ready, so there is never a hole.
///
/// The direction of view is ignored on purpose: looking around quickly, in a
/// headset for instance, must not reveal unloaded ground. Except for what only a `Narrow` view needs, or a
/// telephoto lens would load its detail all around, more than a graphics card can hold.
pub fn select(tiles: &Tileset, view: &View, ready: impl Fn(TileId) -> bool) -> Selection {
    let mut out = Selection::default();
    let mut wanted: Vec<(f64, TileId)> = Vec::new();
    let mut wishes: Vec<(f64, TileId)> = Vec::new();
    let mut stack: Vec<TileId> = Vec::new();
    for &root in tiles.roots() {
        if ready(root) { stack.push(root) } else { wanted.push((f64::INFINITY, root)) }
    }
    let eye = Geodetic::from_ecef(view.eye);
    while let Some(id) = stack.pop() {
        out.used.push(id);
        let error = screen_error(tiles, id, view, eye);
        if error > view.max_error * AHEAD {
            wishes.extend(id.children().into_iter().filter(|c| tiles.wants(*c)).map(|c| (error, c)));
        }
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
    out.load = by_need(wanted);
    out.wish = by_need(wishes);
    out
}

fn by_need(mut tiles: Vec<(f64, TileId)>) -> Vec<TileId> {
    tiles.sort_by(|a, b| b.0.total_cmp(&a.0));
    tiles.into_iter().map(|t| t.1).collect()
}

/// Size on screen, in pixels, of one image pixel of the tile at its nearest point.
fn screen_error(tiles: &Tileset, id: TileId, view: &View, eye: Geodetic) -> f64 {
    let (north, west) = id.point(0.0, 0.0);
    let (south, east) = id.point(1.0, 1.0);
    let (low, high) = tiles.heights_around(id).unwrap_or((0.0, 0.0));
    let nearest = Geodetic {
        lat: eye.lat.clamp(south, north),
        lon: eye.lon.clamp(west, east),
        height: eye.height.clamp(low as f64, high as f64),
    };
    let distance = (nearest.to_ecef() - view.eye).length().max(1.0);
    let scale = match &view.narrow {
        Some(narrow) => {
            let corner = |lat, lon, height| Geodetic { lat, lon, height }.to_ecef();
            let ends = [corner(south, west, low as f64), corner(north, east, high as f64)];
            let to = (ends[0] + ends[1]) / 2.0 - view.eye;
            // The earth is round: the middle of a wide tile bulges out of the line between its corners.
            let radius = ends[0].distance(ends[1]) / 2.0 * 1.05;
            if narrow.shows(to, radius) { view.pixels_per_radian } else { narrow.elsewhere }
        }
        None => view.pixels_per_radian,
    };
    id.width() / TILE_PIXELS as f64 / distance * scale
}
