//! The piece of the world whose air is simulated: a square that follows the glider.
//!
//! Cells belong to one grid that covers the whole earth, in the projection of the terrain tiles.
//! A cell keeps its place in memory while it is inside the square; when the square moves, the
//! columns left behind are reused on the other side, with the air they hold. The relief fades to
//! its mean height near the sides, so that opposite sides fit together.

use super::grid::{FINE, Grid, Openings};
use super::surface::{Cover, clear_sky};
use crate::geo::{self, EQUATOR, Geodetic, TileId};
use crate::tileset::{LAND_PIXELS, LAND_ZOOM, Relief, Tileset};
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

/// Which cells of the grid of the whole earth a square covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Square {
    /// Cells along its side, and around the earth.
    pub n: usize,
    pub around: i64,
    /// South-west cell: eastwards from longitude 180, northwards from the south edge.
    pub corner: [i64; 2],
}

impl Square {
    /// `n` cells each way around a place, about `dx` metres wide there.
    pub fn centred(place: Geodetic, n: usize, dx: f64) -> Self {
        let around = (EQUATOR * place.lat.cos() / dx / n as f64).round() as i64 * n as i64;
        let (x, y) = geo::square(place.lat, place.lon);
        // Always even, so that a coarser square fits.
        let corner = [x, 1.0 - y].map(|at| (at * around as f64 / 2.0).round() as i64 * 2 - n as i64 / 2);
        Self { n, around, corner }
    }

    /// Where a cell, counted from the south-west one, is in memory.
    pub fn index(&self, [i, j]: [usize; 2]) -> usize {
        let at = |a: usize, i: usize| (self.corner[a] + i as i64).rem_euclid(self.n as i64) as usize;
        at(1, j) * self.n + at(0, i)
    }

    /// Place of a column, in memory order, in the grid of the whole earth: eastwards and northwards.
    pub fn column(&self, c: usize) -> [i64; 2] {
        let n = self.n as i64;
        let at = [c as i64 % n, c as i64 / n];
        [0, 1].map(|a| self.corner[a] + (at[a] - self.corner[a]).rem_euclid(n))
    }

    /// 1 in the middle of the square, falling to 0 at its sides, where opposite sides meet.
    pub fn inside(&self, c: usize) -> f32 {
        let place = self.column(c);
        let part = |axis: usize| fade((place[axis] - self.corner[axis]) as f32 + 0.5, self.n as f32);
        part(0) * part(1)
    }

    /// Middle of a column, as parts of the way around the earth eastwards, and northwards on the square map of it.
    pub fn place(&self, c: usize) -> [f64; 2] {
        self.column(c).map(|a| (a as f64 + 0.5) / self.around as f64)
    }

    /// The same place as `geo::square` gives it, which counts southwards.
    pub fn on_map(&self, c: usize) -> (f64, f64) {
        let [x, y] = self.place(c);
        (x, 1.0 - y)
    }

    /// Latitude and longitude of the middle, radians.
    pub fn middle(&self) -> (f64, f64) {
        let half = self.n as f64 / 2.0;
        let [x, y] = self.corner.map(|c| (c as f64 + half) / self.around as f64);
        geo::from_square(x, 1.0 - y)
    }
}

pub struct Region {
    tiles: Arc<Tileset>,
    /// Cells along the side of the square.
    pub n: usize,
    /// Cells around the earth.
    around: i64,
    /// South-west cell of the square: eastwards from longitude 180, northwards from the south edge.
    pub corner: [i64; 2],
    zoom: u32,
    reliefs: HashMap<TileId, Option<Relief>>,
    lands: HashMap<(u32, u32), Option<Vec<u8>>>,
}

impl Region {
    /// `dx` is the width of a cell at `place`, in metres.
    pub fn new(tiles: Arc<Tileset>, place: Geodetic, n: usize, dx: f64) -> Self {
        let whole = EQUATOR * place.lat.cos() / dx / n as f64;
        let around = whole.round() as i64 * n as i64;
        // Relief samples about as fine as the points where the ground is needed.
        let samples = (around as f64 * FINE as f64 / 128.0 / 1.5).log2().ceil();
        let coarsest = tiles.roots().first().map_or(0, |id| id.z);
        let mut region = Self {
            tiles,
            n,
            around,
            corner: [0, 0],
            zoom: samples.clamp(coarsest as f64, 22.0) as u32,
            reliefs: HashMap::new(),
            lands: HashMap::new(),
        };
        region.corner = region.centred(place);
        region
    }

    /// The same square, with nothing read yet.
    pub fn like(&self) -> Self {
        Self { tiles: self.tiles.clone(), reliefs: HashMap::new(), lands: HashMap::new(), ..*self }
    }

    /// The same square with cells twice as wide.
    pub fn coarser(&self) -> Self {
        let corner = self.corner.map(|c| c.div_euclid(2));
        Self {
            tiles: self.tiles.clone(),
            n: self.n / 2,
            around: self.around / 2,
            corner,
            zoom: self.zoom.saturating_sub(1).max(self.tiles.roots().first().map_or(0, |id| id.z)),
            reliefs: HashMap::new(),
            lands: HashMap::new(),
        }
    }

    pub fn tiles(&self) -> &Arc<Tileset> {
        &self.tiles
    }

    /// The cells that it covers now.
    pub fn square(&self) -> Square {
        Square { n: self.n, around: self.around, corner: self.corner }
    }

    /// See `Square::column`.
    pub fn column(&self, c: usize) -> [i64; 2] {
        self.square().column(c)
    }

    /// See `Square::inside`.
    pub fn inside(&self, c: usize) -> f32 {
        self.square().inside(c)
    }

    /// Cells around the earth.
    pub fn around(&self) -> i64 {
        self.around
    }

    /// Position in cells, eastwards and northwards, in the grid of the whole earth.
    pub fn cells(&self, place: Geodetic) -> [f64; 2] {
        let (x, y) = geo::square(place.lat, place.lon);
        [x * self.around as f64, (1.0 - y) * self.around as f64]
    }

    /// Where the corner should be to have `place` in the middle. Always even, so that a coarser square fits.
    fn centred(&self, place: Geodetic) -> [i64; 2] {
        self.cells(place).map(|c| (c / 2.0).round() as i64 * 2 - self.n as i64 / 2)
    }

    /// Whether the square holds everything within so many cells of `place`.
    pub fn holds(&self, place: Geodetic, reach: i64) -> bool {
        let at = self.cells(place);
        (0..2).all(|a| {
            let from = at[a] as i64 - self.corner[a];
            (reach..=self.n as i64 - reach).contains(&from)
        })
    }

    /// Moves the square under `place` if it has strayed from the middle by more than `slack` cells.
    pub fn follow(&mut self, place: Geodetic, slack: i64) -> bool {
        let wanted = self.centred(place);
        let far = (0..2).any(|a| (wanted[a] - self.corner[a]).abs() > slack);
        if far {
            self.corner = wanted;
        }
        far
    }

    pub fn middle(&self) -> (f64, f64) {
        self.square().middle()
    }

    /// Width of a cell on the ground, metres.
    pub fn width(&self) -> f64 {
        EQUATOR * self.middle().0.cos() / self.around as f64
    }

    /// For each column in memory order along one axis, its place in the grid of the whole earth.
    fn placed(&self, axis: usize, at: usize, per_cell: i64) -> i64 {
        let size = self.n as i64 * per_cell;
        let corner = self.corner[axis] * per_cell;
        corner + (at as i64 - corner).rem_euclid(size)
    }

    fn load(&mut self) {
        let scale =
            |cells: i64, zoom: u32| (cells as f64 / self.around as f64 * (1u64 << zoom) as f64) as u32;
        let (west, south) = (self.corner[0], self.corner[1]);
        let (east, north) = (west + self.n as i64, south + self.n as i64);
        let range = |zoom: u32| {
            let (x0, x1) = (scale(west, zoom), scale(east, zoom));
            let (y0, y1) = (scale(self.around - north, zoom), scale(self.around - south, zoom));
            (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y)))
        };
        let mut wanted: Vec<TileId> = range(self.zoom)
            .map(|(x, y)| {
                let mut id = TileId::new(self.zoom, x, y);
                while self.tiles.height_range(id).is_none() {
                    let Some(parent) = id.parent() else { break };
                    id = parent;
                }
                id
            })
            .collect();
        wanted.sort();
        wanted.dedup();
        let lands: Vec<(u32, u32)> = range(LAND_ZOOM).collect();
        self.reliefs.retain(|id, _| wanted.contains(id));
        self.lands.retain(|id, _| lands.contains(id));
        let tiles = &self.tiles;
        let new: Vec<_> = wanted
            .into_par_iter()
            .filter(|id| !self.reliefs.contains_key(id))
            .map(|id| (id, tiles.read(id).ok().map(|t| t.relief)))
            .collect();
        self.reliefs.extend(new);
        let new: Vec<_> = lands
            .into_par_iter()
            .filter(|id| !self.lands.contains_key(id))
            .map(|id| (id, tiles.read_land(id.0, id.1).ok()))
            .collect();
        self.lands.extend(new);
    }

    /// Height of the ground, or sea level where nothing is known.
    fn height(&self, x: f64, y: f64) -> f32 {
        for zoom in (0..=self.zoom).rev() {
            let n = (1u64 << zoom) as f64;
            let id = TileId::new(zoom, (x * n) as u32, (y * n) as u32);
            if let Some(Some(relief)) = self.reliefs.get(&id) {
                return relief.sample(x * n - id.x as f64, y * n - id.y as f64) as f32;
            }
        }
        0.0
    }

    fn cover(&self, x: f64, y: f64) -> Option<Cover> {
        let n = (1u64 << LAND_ZOOM) as f64;
        let (tx, ty) = ((x * n) as u32, (y * n) as u32);
        let land = self.lands.get(&(tx, ty))?.as_ref()?;
        let pixel = |v: f64| ((v.fract() * LAND_PIXELS as f64) as usize).min(LAND_PIXELS - 1);
        Some(Cover::of(land[pixel(y * n) * LAND_PIXELS + pixel(x * n)]))
    }

    /// The ground under the square, in the order `Openings::new` wants, and the cover of each column.
    pub fn survey(&mut self) -> (Vec<f32>, Vec<Cover>) {
        self.load();
        let side = self.n * FINE;
        let per = FINE as i64;
        let whole = (self.around * per) as f64;
        let mut relief = vec![0.0f32; side * side];
        relief.par_chunks_mut(side).enumerate().for_each(|(b, row)| {
            let y = 1.0 - self.placed(1, b, per) as f64 / whole;
            for (a, height) in row.iter_mut().enumerate() {
                *height = self.height(self.placed(0, a, per) as f64 / whole, y);
            }
        });
        let mean = (relief.par_iter().map(|h| *h as f64).sum::<f64>() / relief.len() as f64) as f32;
        // How much of the true relief to keep: all of it, except near the sides.
        let keep = |axis: usize, at: usize| {
            fade((self.placed(axis, at, per) - self.corner[axis] * per) as f32, side as f32)
        };
        relief.par_chunks_mut(side).enumerate().for_each(|(b, row)| {
            let ky = keep(1, b);
            for (a, height) in row.iter_mut().enumerate() {
                *height = mean + (*height - mean) * ky * keep(0, a);
            }
        });
        let covers = (0..self.n * self.n)
            .into_par_iter()
            .map(|c| {
                let (i, j) = (self.placed(0, c % self.n, 1), self.placed(1, c / self.n, 1));
                let places: [Cover; 9] = std::array::from_fn(|s| {
                    let x = (i as f64 + (0.5 + (s % 3) as f64) / 3.0) / self.around as f64;
                    let y = 1.0 - (j as f64 + (0.5 + (s / 3) as f64) / 3.0) / self.around as f64;
                    // Grass where nothing is known about the cover.
                    self.cover(x, y).unwrap_or(Cover::of(30))
                });
                Cover::mean(&places)
            })
            .collect();
        (relief, covers)
    }
}

/// How much of the relief and of the waves is kept at a distance from one side of a square: all, except near
/// its sides.
fn fade(at: f32, side: f32) -> f32 {
    let inside = at / side;
    let s = (inside.min(1.0 - inside) / 0.12).min(1.0);
    s * s * (3.0 - 2.0 * s)
}

/// Sunlight on each column of ground straight from the sun, per horizontal m², and from the clear
/// sky, W/m², for a direction of the sun (east, north, up).
pub fn sunlight(grid: &Grid, open: &Openings, sun: [f64; 3]) -> (Vec<f32>, f32) {
    let n = grid.n;
    let (direct, sky) = clear_sky(sun[2]);
    let direct = direct as f32;
    let [east, north, up] = sun.map(|s| s as f32);
    let level = (east * east + north * north).sqrt().max(1e-6);
    let climb = up / level * grid.dx;
    let highest = open.height.iter().copied().fold(f32::MIN, f32::max);
    let light = (0..n * n)
        .into_par_iter()
        .map(|c| {
            let [slope_e, slope_n] = open.slope[c];
            // Steep sunny slopes collect more.
            let light = direct * (up - east * slope_e - north * slope_n).max(0.0);
            if light > 0.0 {
                // Walk towards the sun: does the ground hide it?
                let mut z = open.height[c];
                let mut step = 1.0;
                while z < highest && step < n as f32 / 2.0 {
                    z = open.height[c] + climb * step;
                    let i = (c % n) as f32 + east / level * step;
                    let j = (c / n) as f32 + north / level * step;
                    let near = |a: f32| (a.round() as i64).rem_euclid(n as i64) as usize;
                    if open.height[near(j) * n + near(i)] > z + 0.25 * grid.dx {
                        return 0.0;
                    }
                    step += 1.0;
                }
            }
            light
        })
        .collect();
    (light, sky as f32)
}
