//! The clouds of the simulated air: what they hide from the sun, and what to draw.

use super::flow::Flow;
use super::region::Region;
use crate::geo::{self, Geodetic};
use rayon::prelude::*;

/// Radius of the droplets, metres. Fair-weather cumulus over land have 5 to 10 µm (Miles and others 2000).
const DROPLET: f32 = 8e-6;
/// Density of liquid water, kg/m³.
const WATER: f32 = 1000.0;
/// Droplets scatter light mostly forwards: average cosine of the angle.
pub const FORWARD: f32 = 0.85;

/// Light stopped per metre and per kg/m³ of droplets.
pub const EXTINCTION: f32 = 1.5 / (WATER * DROPLET);

/// The same for ice crystals: they are larger than droplets, about 40 µm (Heymsfield and others 2014, J. Appl. Meteor.
/// Climatol. 53).
const CRYSTALS: f32 = 1.5 / (917.0 * 40e-6);

/// Light stopped per metre by so much cloud, kg/m³, of which a part is water and the rest is ice.
pub fn stops(dense: f32, water: f32) -> f32 {
    dense * (water * EXTINCTION + (1.0 - water) * CRYSTALS)
}

/// Part of the sunlight that leaves the lower side of a cloud, for its optical depth. Most of it has
/// bounced between droplets (two-stream solution without absorption, Bohren 1987).
pub fn passes(depth: f32) -> f32 {
    2.0 / (2.0 + (1.0 - FORWARD) * depth)
}

/// The optical depth of a cloud that lets a part of the sunlight through: `passes` the other way round.
pub fn depth_of(passes: f32) -> f32 {
    (2.0 / passes.max(1e-3) - 2.0) / (1.0 - FORWARD)
}

/// How much infrared a kg/m² of droplets stops: the part exp(-ABSORBS × kg) is left (Stephens 1978, J. Atmos. Sci. 35).
pub const ABSORBS: f32 = 130.0;

/// How much of the infrared that the ground loses under a clear sky it still loses under a cloud with an optical `depth`.
/// Low clouds are a little colder than the ground, so that some is always lost. Estimated: 10 to 25 W/m² are usual.
pub fn opens(depth: f32) -> f32 {
    const LEFT: f32 = 0.2;
    LEFT + (1.0 - LEFT) * (-ABSORBS / EXTINCTION * depth).exp()
}

/// How far above the levels of the same thickness clouds are looked for too, metres: some cumulus shoot higher than thermals
/// are expected to go.
const HIGHER: f32 = 1500.0;

/// The levels between which clouds are looked for. They all have the same thickness. Those above get thicker and thicker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    pub from: usize,
    pub to: usize,
}

/// Clouds above the whole simulated square at one instant.
///
/// The square wraps around, and stays in place in the world while it follows the glider. So the
/// same clouds can also be drawn beyond its sides: they are those the glider will find there.
pub struct Clouds {
    pub time: f64,
    pub n: usize,
    pub levels: usize,
    /// Cells around the earth, and the width of one, metres.
    around: i64,
    pub width: f32,
    /// Lower side of the lowest level and thickness of each, metres.
    pub base: f32,
    pub thickness: f32,
    /// Direction of the sun: east, north, up.
    pub sun: [f32; 3],
    /// Droplets, kg/m³, level by level. Negative where water is missing for a cloud.
    pub water: Vec<f32>,
    /// Droplets that air gains from the level below to the level above when it rises without mixing, kg/m³.
    gains: Vec<f32>,
    /// Lowest level with cloud, and the one above the highest.
    cloudy: (usize, usize),
    /// Optical depth from the lower side of each cloudy level to the sun.
    depths: Vec<f32>,
    /// Part of the sunlight that reaches the ground of each column.
    pub shade: Vec<f32>,
}

/// Values of a level seen from places `shift` cells further east and north, wrapping around.
struct Shifted<'a> {
    level: &'a [f32],
    n: usize,
    whole: [usize; 2],
    part: [f32; 2],
}

impl<'a> Shifted<'a> {
    fn new(level: &'a [f32], n: usize, shift: [f32; 2]) -> Self {
        let whole = shift.map(|s| (s.floor() as i64).rem_euclid(n as i64) as usize);
        Self { level, n, whole, part: shift.map(|s| s - s.floor()) }
    }

    fn at(&self, c: usize) -> f32 {
        let n = self.n;
        let wrap = |a: usize| if a >= n { a - n } else { a };
        let (i, j) = (wrap(c % n + self.whole[0]), wrap(c / n + self.whole[1]));
        let (east, north) = (wrap(i + 1), wrap(j + 1));
        let [x, y] = self.part;
        let of = |i: usize, j: usize| self.level[j * n + i];
        (of(i, j) * (1.0 - x) + of(east, j) * x) * (1.0 - y)
            + (of(i, north) * (1.0 - x) + of(east, north) * x) * y
    }
}

impl Clouds {
    pub fn new(flow: &Flow, region: &Region, layer: Layer, sun: [f64; 3]) -> Self {
        let (g, n) = (&flow.grid, flow.grid.n);
        let (nz, even, thickness) = (g.nz, layer.to - layer.from, g.dz[layer.from]);
        // Further levels of the same thickness, between two of the air: the lower one and how close they are to the other.
        let further: Vec<(usize, f32)> = (0..(HIGHER / thickness) as usize)
            .map(|a| g.faces[layer.to] + (a as f32 + 0.5) * thickness)
            .map_while(|z| {
                let k = g.centres.partition_point(|c| *c <= z);
                (k < nz).then(|| (k - 1, (z - g.centres[k - 1]) / (g.centres[k] - g.centres[k - 1])))
            })
            .collect();
        let most = even + further.len();
        // One column after the other, like the air, then turned around: light goes from level to level.
        let mut columns = vec![0.0f32; n * n * most];
        let highest = columns.par_chunks_mut(most).enumerate().map_init(
            || vec![0.0; nz],
            |room, (c, column)| {
                let own = c * nz..(c + 1) * nz;
                flow.vapour.excess(&flow.now.t[own.clone()], &flow.now.q[own], room);
                let (evenly, above) = column.split_at_mut(even);
                for (k, water) in (layer.from..layer.to).zip(evenly) {
                    // Cells inside a mountain hold no cloud.
                    *water = if k < flow.open.first[c] as usize { -DRIEST } else { room[k] * g.rho[k] };
                }
                for ((k, part), water) in further.iter().zip(above) {
                    let [low, high] = [*k, k + 1].map(|k| room[k] * g.rho[k]);
                    *water = low + (high - low) * part;
                }
                column.iter().rposition(|w| *w > 0.0).unwrap_or(0)
            },
        );
        // One level more than there are clouds, where their edges fade.
        let levels = (highest.max().unwrap_or(0) + 2).clamp(even, most);
        let mut water = vec![0.0f32; n * n * levels];
        water.par_chunks_mut(n * n).enumerate().for_each(|(k, level)| {
            for (value, column) in level.iter_mut().zip(columns.chunks_exact(most)) {
                *value = column[k];
            }
        });
        let any: Vec<bool> = water.par_chunks(n * n).map(|level| level.iter().any(|w| *w > 0.0)).collect();
        let low = any.iter().position(|a| *a).unwrap_or(0);
        let high = any.iter().rposition(|a| *a).map_or(low, |k| k + 1);
        let mut clouds = Self {
            time: flow.time,
            n,
            levels,
            around: region.around(),
            width: g.dx,
            base: g.faces[layer.from],
            thickness,
            sun: sun.map(|s| s as f32),
            water,
            gains: (0..levels)
                .map(|a| {
                    let k = if a < even { layer.from + a } else { further[a - even].0 };
                    let (below, above) = (k.saturating_sub(1).max(layer.from), (k + 1).min(nz - 1));
                    let [low, high] = flow.vapour.lifted(k, below, above);
                    // There is none below the first.
                    let apart = if a == 0 { thickness } else { 2.0 * thickness };
                    (high * g.rho[above] - low * g.rho[below]) * apart / (g.centres[above] - g.centres[below])
                })
                .collect(),
            cloudy: (low, high),
            depths: Vec::new(),
            shade: vec![1.0; n * n],
        };
        // Close to sunset, shadows would stretch around the whole square.
        if clouds.sun[2] > 0.05 && high > low {
            clouds.cast(&flow.open.height);
        }
        clouds
    }

    /// Cells crossed eastwards and northwards on the way to the sun while climbing `height` metres.
    fn slant(&self, height: f32) -> [f32; 2] {
        [0, 1].map(|i| self.sun[i] / self.sun[2] * height / self.width)
    }

    /// Follows sunlight down through the clouds, then to the ground.
    fn cast(&mut self, ground: &[f32]) {
        let (n, (low, high)) = (self.n, self.cloudy);
        let shift = self.slant(self.thickness);
        let across = self.thickness / self.sun[2] * EXTINCTION;
        let mut depths = vec![0.0f32; n * n * (high - low + 1)];
        for k in (low..high).rev() {
            let (now, above) = depths[(k - low) * n * n..].split_at_mut(n * n);
            let above = Shifted::new(&above[..n * n], n, shift);
            let water = &self.water[k * n * n..(k + 1) * n * n];
            now.par_chunks_mut(n).enumerate().for_each(|(j, row)| {
                for (i, depth) in row.iter_mut().enumerate() {
                    let c = j * n + i;
                    *depth = above.at(c) + water[c].max(0.0) * across;
                }
            });
        }
        let level = |k: usize| self.base + k as f32 * self.thickness;
        let shade = (0..n * n).into_par_iter().map(|c| {
            let k = (low..high).find(|&k| level(k) >= ground[c]).unwrap_or(high);
            let depths = &depths[(k - low) * n * n..(k - low + 1) * n * n];
            passes(Shifted::new(depths, n, self.slant(level(k) - ground[c])).at(c))
        });
        self.shade = shade.collect();
        self.depths = depths;
    }

    fn level(&self, k: usize) -> &[f32] {
        &self.water[k * self.n * self.n..(k + 1) * self.n * self.n]
    }

    /// Part of the sky hidden, seen from straight below.
    pub fn cover(&self) -> f32 {
        let (columns, (low, high)) = (self.n * self.n, self.cloudy);
        let hidden = (0..columns).into_par_iter().filter(|&c| {
            let water: f32 = (low..high).map(|k| self.level(k)[c].max(0.0)).sum();
            water * self.thickness * EXTINCTION > 1.0
        });
        hidden.count() as f32 / columns as f32
    }

    /// Lowest and highest cloud, metres above sea level.
    pub fn extent(&self) -> Option<(f32, f32)> {
        let (low, high) = self.cloudy;
        let at = |k: usize| self.base + k as f32 * self.thickness;
        (high > low).then(|| (at(low), at(high)))
    }

    /// The clouds as pictures for the graphics card, or nothing under a blue sky.
    pub fn picture(&self) -> Option<Picture> {
        let (n, columns) = (self.n, self.n * self.n);
        let (low, high) = self.cloudy;
        if high == low {
            return None;
        }
        // One level more on each side, where edges fade.
        let (from, to) = (low.saturating_sub(1), (high + 1).min(self.levels));
        let half = 0.5 * self.thickness * EXTINCTION;
        let drops = |k: usize, c: usize| self.level(k)[c].max(0.0);
        // Optical depth from the middle of each cell straight up and straight down.
        let mut up = vec![0.0f32; columns * (to - from)];
        let mut down = up.clone();
        for k in from + 1..to {
            let (before, now) = down[(k - from - 1) * columns..].split_at_mut(columns);
            now[..columns].par_iter_mut().enumerate().for_each(|(c, depth)| {
                *depth = before[c] + half * (drops(k - 1, c) + drops(k, c));
            });
        }
        for k in (from..to - 1).rev() {
            let (now, above) = up[(k - from) * columns..].split_at_mut(columns);
            now.par_iter_mut().enumerate().for_each(|(c, depth)| {
                *depth = above[c] + half * (drops(k + 1, c) + drops(k, c));
            });
        }
        let mut cells = vec![[0u8; 4]; columns * (to - from)];
        cells.par_chunks_mut(columns).enumerate().for_each(|(a, cells)| {
            let k = from + a;
            let (own, below) = (self.level(k), self.level(k.saturating_sub(1)));
            let above = self.level((k + 1).min(self.levels - 1));
            // Light at the middle of the level is between that at its lower and upper sides.
            let side = |k: usize| {
                let k = k.clamp(low, high) - low;
                (!self.depths.is_empty()).then(|| &self.depths[k * columns..(k + 1) * columns])
            };
            let sun = side(k).zip(side(k + 1));
            for (c, cell) in cells.iter_mut().enumerate() {
                let (i, j) = (c % n, c / n);
                let of = |i: usize, j: usize| own[j * n + i];
                let range = |a: f32, b: f32| (a.max(-DRIEST) - b.max(-DRIEST)).abs();
                let spread = range(of((i + 1) % n, j), of((i + n - 1) % n, j))
                    .max(range(of(i, (j + 1) % n), of(i, (j + n - 1) % n)))
                    .max(range(above[c], below[c] + self.gains[k]))
                    .max(ROUGH);
                let light = sun.map_or(0.0, |(low, high)| passes(0.5 * (low[c] + high[c])));
                let (up, down) = (up[a * columns + c], down[a * columns + c]);
                let sky = SKY * passes(up) + (1.0 - SKY) * passes(down);
                *cell = [(own[c] + DRIEST) / (DRIEST + WETTEST), 0.5 * spread / SPREAD, light, sky]
                    .map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        });
        let wet = 255.0 / (DRIEST + WETTEST);
        let clear = clearance(&cells, n, |[own, spread, ..]| {
            own as f32 / wet - DRIEST + (spread as f32 + 1.0) / 255.0 * SPREAD > 0.0
        });
        cells.extend(packed(&clear, n));
        Some(Picture {
            time: self.time,
            n,
            levels: to - from,
            around: self.around,
            width: self.width,
            base: self.base + from as f32 * self.thickness,
            thickness: self.thickness,
            cells,
            shade: self.shade.iter().map(|s| (s * 255.0).round() as u8).collect(),
        })
    }
}

/// How far the blocks of 2 × 2 × 2 cells are from the nearest that `may` hold cloud, in blocks, counting diagonals as one.
/// Level by level. Each level has `n` × `n` cells, wraps around, and `n` is even.
fn clearance(cells: &[[u8; 4]], n: usize, may: impl Fn([u8; 4]) -> bool + Sync) -> Vec<u8> {
    let (side, levels) = (n / 2, cells.len() / (n * n));
    let blocks = side * side;
    let mut level_by_level = vec![FARTHEST; blocks * levels.div_ceil(2)];
    level_by_level.par_chunks_mut(blocks).enumerate().for_each(|(level, far)| {
        for k in 2 * level..(2 * level + 2).min(levels) {
            for (c, cell) in cells[k * n * n..(k + 1) * n * n].iter().enumerate() {
                if may(*cell) {
                    far[c / n / 2 * side + c % n / 2] = 0;
                }
            }
        }
        // Twice around, because the square has no beginning.
        for a in 0..2 * blocks {
            let (i, j) = (a % side, a / side % side);
            let (west, east, south) = ((i + side - 1) % side, (i + 1) % side, (j + side - 1) % side * side);
            let near = [j * side + west, south + west, south + i, south + east].map(|c| far[c]);
            let near = near.into_iter().min().unwrap().saturating_add(1);
            far[j * side + i] = far[j * side + i].min(near);
        }
        for a in (0..2 * blocks).rev() {
            let (i, j) = (a % side, a / side % side);
            let (west, east, north) = ((i + side - 1) % side, (i + 1) % side, (j + 1) % side * side);
            let near = [j * side + east, north + west, north + i, north + east].map(|c| far[c]);
            let near = near.into_iter().min().unwrap().saturating_add(1);
            far[j * side + i] = far[j * side + i].min(near);
        }
    });
    // The nearest may be on another level.
    let mut all = level_by_level.clone();
    all.par_chunks_mut(blocks).enumerate().for_each(|(level, far)| {
        for (other, there) in level_by_level.chunks_exact(blocks).enumerate() {
            let away = level.abs_diff(other) as u8;
            for (far, there) in far.iter_mut().zip(there) {
                *far = (*far).min(away.max(*there));
            }
        }
    });
    all
}

/// These distances in the form of further levels of cells. Each holds 16 levels of blocks: four side by side, in each of the
/// four numbers of a cell.
fn packed(clear: &[u8], n: usize) -> Vec<[u8; 4]> {
    let side = n / 2;
    let levels = clear.len() / (side * side);
    let mut cells = vec![[0u8; 4]; n * n * levels.div_ceil(BLOCKS_IN_CELLS)];
    cells.par_chunks_mut(n * n).zip(clear.par_chunks(BLOCKS_IN_CELLS * side * side)).for_each(
        |(cells, clear)| {
            for (level, far) in clear.chunks_exact(side * side).enumerate() {
                let (east, north) = (level / 4 % 2 * side, level / 8 * side);
                for (c, far) in far.iter().enumerate() {
                    cells[(north + c / side) * n + east + c % side][level % 4] = *far;
                }
            }
        },
    );
    cells
}

/// Levels of blocks that a level of cells has room for.
const BLOCKS_IN_CELLS: usize = 16;

/// Range of droplets that pictures keep, kg/m³: beyond, air is simply dry, or cloud simply opaque.
pub const DRIEST: f32 = 0.7e-3;
pub const WETTEST: f32 = 1.8e-3;
/// Largest variation inside a cell that pictures keep, kg/m³.
pub const SPREAD: f32 = 1.0e-3;
/// Least difference between the sides of a cell, kg/m³: air is never perfectly even. Just above the bases of simulated
/// cumulus, places 40 m apart differ by 1.1e-4 on average, and turbulence (differences grow like the cube root of the
/// distance) gives nearly the same from those 160 m apart. Without it, wide clouds have a smooth ceiling as underside.
const ROUGH: f32 = 1.1e-4;
/// Part of the light around a cloud that comes from the sky; the rest comes back from the ground,
/// which reflects about a fifth of the sunshine.
const SKY: f32 = 0.45;
const FARTHEST: u8 = 200;

/// Clouds ready to be drawn, one byte per number.
pub struct Picture {
    pub time: f64,
    pub n: usize,
    pub levels: usize,
    around: i64,
    pub width: f32,
    /// Lower side of the lowest level and thickness of each, metres.
    pub base: f32,
    pub thickness: f32,
    /// Level by level, for each cell: droplets from `-DRIEST` to `WETTEST`; how much they vary inside
    /// the cell, up to `SPREAD`; sunlight; light from the sky and the ground.
    ///
    /// Eddies too small for the grid mix the air of neighbouring cells, so the variation inside a
    /// cell follows the differences around it (Sommeria and Deardorff 1977). What air gains by rising is not
    /// one of them: without mixing, all of it condenses at the same height. That makes the bases flat.
    ///
    /// After the last level comes how far away clouds are, see `packed`.
    pub cells: Vec<[u8; 4]>,
    /// Sunlight that reaches the ground of each column.
    pub shade: Vec<u8>,
}

/// After so many squares, those of `Picture::square_at` are the same again.
pub const SQUARES: f64 = 64.0;

impl Picture {
    /// Levels to send to the graphics card: those of the clouds, and those with the distances to them.
    pub fn slices(&self) -> usize {
        self.cells.len() / (self.n * self.n)
    }

    /// Where a place is in the picture, in cells eastwards and northwards.
    pub fn cells_at(&self, place: Geodetic) -> [f64; 2] {
        let (x, y) = geo::square(place.lat, place.lon);
        [x, 1.0 - y].map(|a| (a * self.around as f64).rem_euclid(self.n as f64))
    }

    /// Part of the way around the earth that the picture takes.
    pub fn part_of_world(&self) -> f64 {
        self.n as f64 / self.around as f64
    }

    /// Which square of the world, of those that all show this picture, a place is on, eastwards and northwards. Counted
    /// from 0 to `SQUARES`, again and again.
    pub fn square_at(&self, place: Geodetic) -> [f64; 2] {
        let (x, y) = geo::square(place.lat, place.lon);
        [x, 1.0 - y].map(|a| (a * self.around as f64 / self.n as f64).floor().rem_euclid(SQUARES))
    }

    /// Droplets, kg/m³, and part of the sunlight at a point given in cells and metres of height.
    /// `ground` is the height of the ground there.
    pub fn at(&self, [x, y]: [f64; 2], height: f32) -> (f32, f32) {
        let (n, columns) = (self.n, self.n * self.n);
        let wrap = |a: f64| (a.floor() as i64).rem_euclid(n as i64) as usize;
        let c = wrap(y) * n + wrap(x);
        let level = ((height - self.base) / self.thickness).floor();
        if level >= self.levels as f32 {
            return (0.0, 1.0);
        }
        if level < 0.0 {
            // Shadows move a little on the way down, which is left out.
            return (0.0, self.shade[c] as f32 / 255.0);
        }
        let [water, _, sun, _] = self.cells[level as usize * columns + c].map(|x| x as f32 / 255.0);
        ((water * (DRIEST + WETTEST) - DRIEST).max(0.0), sun)
    }
}

/// Width of the block of `billows`, metres.
pub const BILLOWS: f64 = 512.0;

/// Eddies too small for the grid, to draw the edges of clouds: `side`³ numbers whose average is 127.
///
/// Rising air makes round bumps with sharp creases between them, like the square of the distance to the nearest
/// of many scattered points. Each size has the strength that turbulence gives it, the cube root of its
/// length. The block repeats without a seam.
pub fn billows(side: usize) -> Vec<u8> {
    const SIZES: [usize; 4] = [5, 11, 23, 47];
    let point = |size: usize, cell: [usize; 3]| {
        let mut x = (cell[0] + size * (cell[1] + size * cell[2]) + 7919 * size) as u64;
        // SplitMix64: scatters whole numbers evenly.
        [0; 3].map(|_: i32| {
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
        })
    };
    let mut sum = vec![0.0f32; side * side * side];
    for size in SIZES {
        let points: Vec<[f32; 3]> = (0..size * size * size)
            .map(|a| point(size, [a % size, a / size % size, a / size / size]))
            .collect();
        let strength = (1.0 / size as f32).cbrt();
        sum.par_chunks_mut(side * side).enumerate().for_each(|(z, sheet)| {
            for (a, value) in sheet.iter_mut().enumerate() {
                let at = [a % side, a / side, z].map(|x| (x as f32 + 0.5) * size as f32 / side as f32);
                let mut nearest = f32::MAX;
                for b in 0..27 {
                    let cell = [b % 3, b / 3 % 3, b / 9];
                    let whole: [usize; 3] = std::array::from_fn(|i| at[i] as usize + cell[i] + size - 1);
                    let index = whole.map(|w| w % size);
                    let p = points[index[0] + size * (index[1] + size * index[2])];
                    let distance =
                        (0..3).map(|i| (whole[i] as f32 - size as f32 + p[i] - at[i]).powi(2)).sum::<f32>();
                    nearest = nearest.min(distance);
                }
                *value -= strength * nearest;
            }
        });
    }
    let count = sum.len() as f32;
    let mean = sum.par_iter().sum::<f32>() / count;
    let spread = (sum.par_iter().map(|v| (v - mean).powi(2)).sum::<f32>() / count).sqrt();
    sum.iter().map(|v| (127.0 + (v - mean) / spread * 50.0).clamp(0.0, 255.0) as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rays_never_jump_over_a_cloud() {
        // Few clouds scattered at random, in more levels than one slice has room for.
        let (n, levels) = (24, 37);
        let mut x = 1u64;
        let mut cells: Vec<[u8; 4]> = (0..n * n * levels)
            .map(|_| {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                [u8::from((x >> 33).is_multiple_of(4000)); 4]
            })
            .collect();
        let known: Vec<[usize; 3]> = (0..cells.len())
            .filter(|&c| cells[c][0] > 0)
            .map(|c| [c % n / 2, c / n % n / 2, c / n / n / 2])
            .collect();
        assert!((3..30).contains(&known.len()), "{}", known.len());
        let clear = clearance(&cells, n, |[own, ..]| own > 0);
        cells.extend(packed(&clear, n));
        // The same way to read them as in clouds.gdshader.
        let side = n / 2;
        let read = |[i, j, k]: [usize; 3]| {
            let part = k % 16 / 4;
            let slice = levels + k / 16;
            cells[(slice * n + j + part / 2 * side) * n + i + part % 2 * side][k % 4]
        };
        for c in 0..clear.len() {
            let block = [c % side, c / side % side, c / side / side];
            let away = |other: &[usize; 3]| {
                let around = |a: usize| block[a].abs_diff(other[a]).min(side - block[a].abs_diff(other[a]));
                around(0).max(around(1)).max(block[2].abs_diff(other[2]))
            };
            assert_eq!(read(block) as usize, known.iter().map(away).min().unwrap(), "{block:?}");
        }
    }

    #[test]
    fn billows_repeat_without_a_seam() {
        let side = 64;
        let b = billows(side);
        let mean = b.iter().map(|v| *v as f64).sum::<f64>() / b.len() as f64;
        assert!((mean - 127.0).abs() < 4.0, "{mean}");
        let step = |i: usize| {
            let of = |a: usize| b[a * side + i % side] as f64;
            let next = |a: usize| b[a * side + (i + 1) % side] as f64;
            (0..side * side).map(|a| (of(a) - next(a)).abs()).sum::<f64>()
        };
        let usual = (0..side - 1).map(step).sum::<f64>() / (side - 1) as f64;
        println!("across the seam {:.0}, elsewhere {usual:.0}", step(side - 1));
        assert!((step(side - 1) / usual - 1.0).abs() < 0.3);
    }
}
