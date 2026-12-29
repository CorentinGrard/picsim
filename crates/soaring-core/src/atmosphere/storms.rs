//! Showers and storms of the country, and the rain of fronts, for a glider that comes near them and for the eyes.
//!
//! `Country` makes them in cells of 2 km. The detailed simulation is too small to hold one, so what their air does more
//! than that of the weather around is added to its wind, as it is. What such cells are too coarse to show, small gusts,
//! follows from how much the wind differs between them, as in Kolmogorov's turbulence.
//!
//! They are known every five minutes. In between, they move as they did from one time to the next.

use super::clouds::{passes, stops};
use super::country::Country;
use super::flow::REFERENCE;
use super::fog::whole;
use super::rain::{drops, hides, liquid};
use crate::geo::{self, Geodetic};
use rayon::prelude::*;
use std::sync::Arc;

/// What makes a storm of a column: air that rises or sinks faster than this, m/s, in or below a cloud, or more rain than
/// this on the ground, mm/h.
const RISES: f32 = 4.0;
const RAINS: f32 = 0.5;
/// Cells around such a column where its wind counts fully, and where it no longer does.
const REACH: (f32, f32) = (3.0, 7.0);
/// The same for its clouds: low down, and higher up, where they spread far, and the heights between which that changes,
/// metres. Where no thermals make cumulus, low clouds count as theirs as far as their wind does: the front of their cold
/// air lifts them. Clouds elsewhere are drawn in other ways.
const STANDS: (f32, f32) = (1.0, 3.0);
const SPREADS: (f32, f32) = (10.0, 16.0);
const HIGH: (f32, f32) = (4500.0, 7000.0);
/// The same for the rain of a front: snow falls for a quarter of an hour, and the wind carries it far meanwhile.
const DRIFTS: (f32, f32) = (9.0, 12.0);
/// Less light than this stopped by what falls does not show, 1/m: 0.002 mm/h of rain.
const FAINT: f32 = 1e-5;
/// Heights of the pictures: levels, and their thickness, metres.
pub const LEVELS: usize = 48;
pub const THICK: f32 = 320.0;
/// Light stopped per metre by what pictures can still tell from more: by cloud, and by what falls.
pub const MOST: (f32, f32) = (0.5, 0.02);
/// Part of the light around a cloud that comes from the sky, as in clouds.rs.
const SKY: f32 = 0.45;
/// Furthest that storms go from one picture to the next, cells.
const FURTHEST: i64 = 6;
/// The strongest gusts, m^(2/3)/s: the cube root of what turbulence turns into heat. Pilots call 0.45 severe and more than
/// 0.7 extreme (Sharman and others 2014, J. Appl. Meteor. Climatol. 53).
const ROUGHEST: f32 = 0.9;

/// Cells after which the shapes of storms repeat, in both directions.
pub const REPEATS: f64 = 512.0;
/// The country knows storms in cells of 2 km, whose sides would show as straight walls. Waves of three sizes, of 9, 4.5 and
/// 2.5 km, bend them. For each: how often it goes round in `REPEATS` cells eastwards and northwards, radians for each metre
/// up, and how far it moves the storm at most, cells: eastwards for the first three, northwards for the others. By eye.
pub const BENDS: [[f32; 4]; 6] = [
    [101.0, 48.0, 7.0e-4, 0.28],
    [-93.0, 202.0, -1.21e-3, 0.13],
    [377.0, -163.0, 2.17e-3, 0.05],
    [-57.0, 95.0, -6.1e-4, 0.28],
    [211.0, 71.0, 1.33e-3, 0.13],
    [149.0, 383.0, -2.3e-3, 0.05],
];

/// By how many cells they are bent at a point of their shapes, see `Stormy::shapes`, and a height, metres. `storm_bend` in
/// clouds.gdshader does the same.
fn bend(shapes: [f64; 2], z: f32) -> [f64; 2] {
    let wave = |[east, north, up, far]: [f32; 4]| {
        let turns = (east as f64 * shapes[0] + north as f64 * shapes[1]) / REPEATS;
        far as f64 * (std::f64::consts::TAU * turns + (up * z) as f64).sin()
    };
    let [a, b, c, d, e, f] = BENDS.map(wave);
    [a + b + c, d + e + f]
}

/// The storms of the country at one instant.
pub struct Storms {
    /// Hour of the day, UTC.
    pub hour: f64,
    /// Cells around the earth, the south-west one, and how many there are each way.
    around: f64,
    corner: [i64; 2],
    pub n: usize,
    /// Cells that they have moved eastwards and northwards since the time before.
    came: [f64; 2],
    /// The same since the first of all these pictures.
    drift: [f64; 2],
    /// Heights of the middles and of the lower sides of the levels of the country, metres.
    centres: Vec<f32>,
    faces: Vec<f32>,
    /// Column by column from the south-west, at each level: how much faster the wind is than in the weather around,
    /// eastwards and northwards, how fast air rises at the lower side, m/s, and how rough it is, m^(2/3)/s. Empty if
    /// there are no storms.
    moves: Vec<[f32; 4]>,
    /// In the same cells: rain, hail and droplets of cloud, kg/m³.
    water: Vec<[f32; 3]>,
    /// What reaches the ground in each column: all of it and hail, mm/h, and flashes of lightning each second.
    pub ground: Vec<[f32; 3]>,
    /// Water that falls through each column, kg/m²: what shows where a storm is.
    falls: Vec<f32>,
    /// How much of the low clouds of each column is part of the picture, from 0 to 1.
    pub own: Vec<f32>,
    /// Pictures for the graphics card, level by level: light stopped by cloud and by what falls, both as the square root
    /// of the part of `MOST`, sunlight, and light from around.
    pub cells: Vec<[u8; 4]>,
    /// Part of the sunlight that reaches the ground of each column, and columns to cross before the next cloud.
    pub shade: Vec<f32>,
    pub empty: Vec<u8>,
    /// Lowest and highest of what there is to draw, metres.
    pub extent: (f32, f32),
}

/// A number for each column that is 1 up to some cells from those that `are` something, and fades to 0 further away.
fn around(are: &[bool], n: usize, (full, none): (f32, f32)) -> Vec<f32> {
    let mut parts = vec![0.0f32; n * n];
    let far = none.ceil() as i64;
    for (c, _) in are.iter().enumerate().filter(|(_, is)| **is) {
        let (i, j) = ((c % n) as i64, (c / n) as i64);
        for y in (j - far).max(0)..=(j + far).min(n as i64 - 1) {
            for x in (i - far).max(0)..=(i + far).min(n as i64 - 1) {
                let away = ((x - i) as f32).hypot((y - j) as f32);
                let part = ((none - away) / (none - full)).clamp(0.0, 1.0);
                let there = &mut parts[y as usize * n + x as usize];
                *there = there.max(part * part * (3.0 - 2.0 * part));
            }
        }
    }
    parts
}

/// How much of the low clouds of each column belongs to storms: those `beside` them, and others `near` them that thermals
/// don't break into cumulus and that don't lie on the ground as fog.
fn owned(country: &Country, mut beside: Vec<f32>, near: &[f32]) -> Vec<f32> {
    let (flow, square) = (country.flow(), country.square());
    let (n, nz) = (square.n, flow.grid.nz);
    beside.par_iter_mut().zip(near).enumerate().filter(|(_, (_, near))| **near > 0.0).for_each(
        |(c, (own, near))| {
            let c = square.index([c % n, c / n]);
            let lowest = (flow.open.first[c] as usize).min(nz - 1);
            let (t, q) = (flow.now.t[c * nz + lowest], flow.now.q[c * nz + lowest]);
            if q < flow.vapour.holds(lowest, t) {
                *own = own.max(near * whole(country.mixing().thermals[c]));
            }
        },
    );
    beside
}

/// A value of a field of `n` by `n` numbers, `nothing` outside.
fn there(field: &[f32], n: usize, x: f32, y: f32, nothing: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let of = |i: f32, j: f32| {
        let inside = (0.0..n as f32).contains(&i) && (0.0..n as f32).contains(&j);
        if inside { field[j as usize * n + i as usize] } else { nothing }
    };
    let (fx, fy) = (x - i, y - j);
    (of(i, j) * (1.0 - fx) + of(i + 1.0, j) * fx) * (1.0 - fy)
        + (of(i, j + 1.0) * (1.0 - fx) + of(i + 1.0, j + 1.0) * fx) * fy
}

impl Storms {
    /// Those of the country now. `usual` tells the wind of the weather around, for a column counted from the south-west
    /// and a level.
    pub fn of(country: &Country, usual: impl Fn(usize, usize) -> [f32; 2] + Sync) -> Self {
        let (flow, rain, square) = (country.flow(), country.rain(), country.square());
        let (g, n, nz) = (&flow.grid, square.n, flow.grid.nz);
        let place = |c: usize| square.index([c % n, c / n]);
        let mut storms = Self {
            hour: country.hour(),
            around: square.around as f64,
            corner: square.corner,
            n,
            came: [0.0; 2],
            drift: [0.0; 2],
            centres: g.centres.clone(),
            faces: g.faces[..nz].to_vec(),
            moves: Vec::new(),
            water: Vec::new(),
            ground: Vec::new(),
            falls: Vec::new(),
            own: Vec::new(),
            cells: Vec::new(),
            shade: Vec::new(),
            empty: Vec::new(),
            extent: (0.0, 0.0),
        };
        if !rain.is_any() {
            return storms;
        }
        // The rain of a front makes no storm, and its clouds are layers: see `layers.rs`.
        let steady = if rain.comes.is_empty() {
            vec![0.0; n * n]
        } else {
            let comes: Vec<bool> = (0..n * n).map(|c| rain.comes[place(c)] > 0.0).collect();
            around(&comes, n, DRIFTS)
        };
        let are: Vec<bool> = (0..n * n)
            .into_par_iter()
            .map_init(
                || vec![0.0; nz],
                |drops, c| {
                    let front = steady[c] > 0.0;
                    let c = place(c);
                    if 3600.0 * rain.reaches[c][0] > RAINS && !front {
                        return true;
                    }
                    let own = c * nz..(c + 1) * nz;
                    let fastest = flow.now.w[own.clone()].iter().fold(0.0f32, |most, w| most.max(w.abs()));
                    if fastest < RISES {
                        return false;
                    }
                    flow.vapour.cloud(&flow.now.t[own.clone()], &flow.now.q[own], drops);
                    drops.iter().any(|d| *d > 1e-5)
                },
            )
            .collect();
        if !are.iter().any(|is| *is) && rain.comes.is_empty() {
            return storms;
        }
        storms.ground = (0..n * n)
            .map(|c| {
                let c = place(c);
                let [all, hail] = rain.reaches[c].map(|r| 3600.0 * r);
                [all, hail, rain.flashes[c] * g.dx * g.dx * 1e-6]
            })
            .collect();
        storms.falls = (0..n * n)
            .into_par_iter()
            .map(|c| {
                let own = place(c) * nz;
                (0..nz).map(|k| (rain.falls[own + k] + rain.hail[own + k]) * g.rho[k] * g.dz[k]).sum()
            })
            .collect();
        let near = around(&are, n, REACH);
        storms.blow(country, &near, usual);
        storms.wet(country, &near, &steady);
        storms.own = owned(country, around(&are, n, STANDS), &near);
        storms.paint(country, &around(&are, n, SPREADS), &steady);
        storms
    }

    pub fn is_any(&self) -> bool {
        !self.moves.is_empty()
    }

    /// Works out the wind in the parts of the country that have storms.
    fn blow(&mut self, country: &Country, parts: &[f32], usual: impl Fn(usize, usize) -> [f32; 2] + Sync) {
        let (flow, square) = (country.flow(), country.square());
        let (n, nz, now) = (self.n, flow.grid.nz, &flow.now);
        // Wind at the middles of the cells of a column counted from the south-west, or of the nearest one inside.
        let wind = |i: i64, j: i64, k: usize| -> [f32; 3] {
            let [i, j] = [i, j].map(|a| a.clamp(0, n as i64 - 1) as usize);
            let c = square.index([i, j]);
            let (east, north) =
                (square.index([(i + 1).min(n - 1), j]), square.index([i, (j + 1).min(n - 1)]));
            let up = now.w[c * nz + k] + if k + 1 < nz { now.w[c * nz + k + 1] } else { 0.0 };
            [
                0.5 * (now.u[c * nz + k] + now.u[east * nz + k]),
                0.5 * (now.v[c * nz + k] + now.v[north * nz + k]),
                0.5 * up,
            ]
        };
        // In Kolmogorov's turbulence, the square of the difference across a distance r is 2.1 (ε r)^(2/3).
        let rough = 1.0 / (2.1f32.sqrt() * flow.grid.dx.cbrt());
        self.moves = vec![[0.0; 4]; n * n * nz];
        self.moves.par_chunks_mut(nz).enumerate().filter(|(c, _)| parts[*c] > 0.0).for_each(|(c, column)| {
            let (i, j) = ((c % n) as i64, (c / n) as i64);
            let first = flow.open.first[square.index([c % n, c / n])] as usize;
            for (k, value) in column.iter_mut().enumerate().skip(first) {
                let here = wind(i, j, k);
                let less = usual(c, k);
                let sides = [wind(i - 1, j, k), wind(i + 1, j, k), wind(i, j - 1, k), wind(i, j + 1, k)];
                let differs = [0, 1, 2]
                    .map(|a| {
                        // What differs steadily over a long way is a slope, not an eddy: the mean of both ways.
                        let [x, y] = [0.5 * (sides[1][a] - sides[0][a]), 0.5 * (sides[3][a] - sides[2][a])];
                        x * x + y * y
                    })
                    .iter()
                    .sum::<f32>()
                    .sqrt();
                let w = now.w[square.index([c % n, c / n]) * nz + k];
                *value = [here[0] - less[0], here[1] - less[1], w, (rough * differs).min(ROUGHEST)]
                    .map(|v| v * parts[c]);
            }
        });
    }

    /// Works out the water in the air in the same parts, and what falls also in others.
    fn wet(&mut self, country: &Country, parts: &[f32], steady: &[f32]) {
        let (flow, rain, square) = (country.flow(), country.rain(), country.square());
        let (g, v, n, nz) = (&flow.grid, &flow.vapour, self.n, flow.grid.nz);
        self.water = vec![[0.0; 3]; n * n * nz];
        let columns = self.water.par_chunks_mut(nz).enumerate();
        columns.filter(|(c, _)| parts[*c] > 0.0 || steady[*c] > 0.0).for_each(|(c, column)| {
            let own = square.index([c % n, c / n]) * nz;
            let falls = parts[c].max(steady[c]);
            let (t, mut cloud) = (&flow.now.t[own..own + nz], vec![0.0; nz]);
            v.cloud(t, &flow.now.q[own..own + nz], &mut cloud);
            for (k, value) in column.iter_mut().enumerate() {
                let kelvin = v.exner[k] * (REFERENCE + t[k]) + v.heat(k) * cloud[k];
                let [wet, hard] = drops(kelvin, rain.falls[own + k], rain.hail[own + k]);
                *value = [wet * falls, hard * falls, cloud[k] * liquid(kelvin) * parts[c]]
                    .map(|water| water * g.rho[k]);
            }
        });
    }

    /// Paints their clouds and their rain, with the light on them.
    fn paint(&mut self, country: &Country, wide: &[f32], steady: &[f32]) {
        let low = &self.own;
        let sun = country.sun().map(|s| s as f32);
        let (flow, rain, square) = (country.flow(), country.rain(), country.square());
        let (g, v, n, nz) = (&flow.grid, &flow.vapour, self.n, flow.grid.nz);
        // Light stopped per metre by cloud and by what falls, column by column.
        let columns: Vec<[[f32; LEVELS]; 2]> = (0..n * n)
            .into_par_iter()
            .map_init(
                || (vec![0.0; nz], vec![[0.0f32; 2]; nz]),
                |(drops, hidden), c| {
                    let mut levels = [[0.0; LEVELS]; 2];
                    if wide[c] <= 0.0 && steady[c] <= 0.0 {
                        return levels;
                    }
                    let own = square.index([c % n, c / n]) * nz;
                    v.cloud(&flow.now.t[own..own + nz], &flow.now.q[own..own + nz], drops);
                    for k in 0..nz {
                        let kelvin = v.exner[k] * (REFERENCE + flow.now.t[own + k]) + v.heat(k) * drops[k];
                        hidden[k] = [
                            stops(drops[k] * g.rho[k], liquid(kelvin)),
                            hides(g.rho[k], kelvin, rain.falls[own + k], rain.hail[own + k]),
                        ];
                    }
                    for (level, z) in (0..LEVELS).map(|l| (l, (l as f32 + 0.5) * THICK)) {
                        let k = g.centres.partition_point(|c| *c <= z).clamp(1, nz - 1) - 1;
                        let part = ((z - g.centres[k]) / (g.centres[k + 1] - g.centres[k])).clamp(0.0, 1.0);
                        let high = ((z - HIGH.0) / (HIGH.1 - HIGH.0)).clamp(0.0, 1.0);
                        let shown = low[c] + (wide[c] - low[c]) * high;
                        for (i, shown) in [shown, shown.max(steady[c])].into_iter().enumerate() {
                            let stops = (hidden[k][i] * (1.0 - part) + hidden[k + 1][i] * part) * shown;
                            levels[i][level] = if i == 1 && stops < FAINT { 0.0 } else { stops };
                        }
                    }
                    levels
                },
            )
            .collect();
        let all = |l: usize| -> Vec<f32> { columns.iter().map(|c| c[0][l] + c[1][l]).collect() };
        // Light on its way down from the sun, then straight down and straight up. By night, there is only the rest.
        let steep = sun[2].max(0.05);
        let shift = [0, 1].map(|a| sun[a] / steep * THICK / g.dx);
        let mut sunny = vec![vec![0.0f32; n * n]; LEVELS + 1];
        let mut over = sunny.clone();
        for l in (0..LEVELS).rev() {
            let hidden = all(l);
            let depth = |c: usize| {
                let (x, y) = ((c % n) as f32 + shift[0], (c / n) as f32 + shift[1]);
                there(&sunny[l + 1], n, x, y, 0.0) + hidden[c] * THICK / steep
            };
            let depths = (0..n * n).into_par_iter().map(depth).collect();
            sunny[l] = depths;
            over[l] = over[l + 1].iter().zip(&hidden).map(|(above, s)| above + s * THICK).collect();
        }
        let day = if sun[2] > 0.05 { 1.0 } else { 0.0 };
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.cells = vec![[0; 4]; n * n * LEVELS];
        self.cells.par_chunks_mut(n * n).enumerate().for_each(|(l, cells)| {
            for (c, cell) in cells.iter_mut().enumerate() {
                let [cloud, falls] = columns[c].each_ref().map(|c| c[l]);
                let light = passes(0.5 * (sunny[l][c] + sunny[l + 1][c]));
                let up = 0.5 * (over[l][c] + over[l + 1][c]);
                let sky = SKY * passes(up) + (1.0 - SKY) * passes(over[0][c] - up);
                *cell = [(cloud / MOST.0).sqrt(), (falls / MOST.1).sqrt(), light * day, sky].map(byte);
            }
        });
        self.shade = sunny[0].iter().map(|depth| passes(*depth)).collect();
        let cells = &self.cells;
        let shown = |c: usize| (0..LEVELS).filter(move |l| cells[l * n * n + c][..2] != [0, 0]);
        let any: Vec<bool> = (0..n * n).map(|c| shown(c).next().is_some()).collect();
        let highest = (0..n * n).filter_map(|c| shown(c).next_back()).max().unwrap_or(0);
        let lowest = (0..n * n).filter_map(|c| shown(c).next()).min().unwrap_or(0);
        self.extent = (lowest as f32 * THICK, (highest as f32 + 1.5) * THICK);
        // Columns to cross before the next cloud, counting diagonals as one.
        let mut empty: Vec<u8> = any.iter().map(|any| if *any { 0 } else { 200 }).collect();
        let mut look = |c: usize, near: [(i64, i64); 4]| {
            let (i, j) = ((c % n) as i64, (c / n) as i64);
            for (x, y) in near.map(|(x, y)| (i + x, j + y)) {
                if (0..n as i64).contains(&x) && (0..n as i64).contains(&y) {
                    empty[c] = empty[c].min(empty[y as usize * n + x as usize] + 1);
                }
            }
        };
        (0..n * n).for_each(|c| look(c, [(-1, 0), (-1, -1), (0, -1), (1, -1)]));
        (0..n * n).rev().for_each(|c| look(c, [(1, 0), (1, 1), (0, 1), (-1, 1)]));
        self.empty = empty;
    }

    /// Finds how far they have come since `before`: the shift that lays what falls now on what fell then.
    pub fn after(mut self, before: &Self) -> Self {
        self.drift = before.drift;
        if !self.is_any() || !before.is_any() {
            return self;
        }
        let n = self.n as i64;
        let moved = [0, 1].map(|a| self.corner[a] - before.corner[a]);
        let alike = |x: i64, y: i64| -> f32 {
            (0..n * n)
                .into_par_iter()
                .map(|c| {
                    let now = self.falls[c as usize];
                    // Where that was then.
                    let (i, j) = (c % n - x + moved[0], c / n - y + moved[1]);
                    if now < 0.1 || !(0..n).contains(&i) || !(0..n).contains(&j) {
                        return 0.0;
                    }
                    (now * before.falls[(j * n + i) as usize]).sqrt()
                })
                .sum()
        };
        let mut best = (0.0, 0, 0);
        for y in -FURTHEST..=FURTHEST {
            for x in -FURTHEST..=FURTHEST {
                let likeness = alike(x, y);
                if likeness > best.0 {
                    best = (likeness, x, y);
                }
            }
        }
        let (most, x, y) = best;
        if most > 0.0 {
            // Between cells, as the top of a parabola.
            let top = |less: f32, more: f32| {
                let bends = 2.0 * most - less - more;
                if bends > 1e-6 { (0.5 * (more - less) / bends).clamp(-0.5, 0.5) as f64 } else { 0.0 }
            };
            self.came = [
                x as f64 + top(alike(x - 1, y), alike(x + 1, y)),
                y as f64 + top(alike(x, y - 1), alike(x, y + 1)),
            ];
            self.drift = [0, 1].map(|a| before.drift[a] + self.came[a]);
        }
        self
    }

    /// Where a place (see `geo::square`) is, in cells from the south-west corner.
    pub fn cells_at(&self, (x, y): (f64, f64)) -> [f64; 2] {
        [x * self.around - self.corner[0] as f64, (1.0 - y) * self.around - self.corner[1] as f64]
    }

    /// Width of the country, as a part of the way around the earth.
    pub fn wide(&self) -> f64 {
        self.n as f64 / self.around
    }

    /// The mean of something at some cells, weighted by how near they are. Nothing outside.
    fn near<const M: usize>(&self, cells: [f64; 2], of: impl Fn(usize) -> [f32; M]) -> [f32; M] {
        let [x, y] = cells.map(|a| a - 0.5);
        let mut sum = [0.0; M];
        if !(0.0..self.n as f64 - 1.0).contains(&x) || !(0.0..self.n as f64 - 1.0).contains(&y) {
            return sum;
        }
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract() as f32, y.fract() as f32);
        for (di, dj, part) in [
            (0, 0, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ] {
            let there = of((j + dj) * self.n + i + di);
            (0..M).for_each(|m| sum[m] += there[m] * part);
        }
        sum
    }

    /// The level below a height, out of the middles or the lower sides of all, and how far it is to the next one.
    fn level(of: &[f32], z: f32) -> (usize, f32) {
        let k = of.partition_point(|&f| f <= z).clamp(1, of.len() - 1) - 1;
        (k, ((z - of[k]) / (of[k + 1] - of[k])).clamp(0.0, 1.0))
    }

    fn moves(&self, cells: [f64; 2], z: f32) -> [f32; 4] {
        let nz = self.centres.len();
        let (middle, face) = (Self::level(&self.centres, z), Self::level(&self.faces, z));
        self.near(cells, |c| {
            let own = &self.moves[c * nz..(c + 1) * nz];
            std::array::from_fn(|i| {
                let (k, part) = if i == 2 { face } else { middle };
                own[k][i] * (1.0 - part) + own[k + 1][i] * part
            })
        })
    }
}

/// Rain that stops so much light per metre, mm/h (Atlas 1953, J. Meteor. 10): one sees 11.6 km far in 1 mm/h.
pub fn rain_for(stops: f32) -> f32 {
    (stops * 11_600.0 / 3.912).powf(1.0 / 0.63)
}

/// Storms at two times, to know them at any time between.
#[derive(Clone)]
pub struct Stormy(pub [Arc<Storms>; 2]);

impl Stormy {
    pub fn is_any(&self) -> bool {
        self.0.iter().any(|s| s.is_any())
    }

    /// How far the second time is, from 0 to 1, and for both how many cells storms were further on in the first and
    /// further back in the second.
    pub fn moved(&self, hour: f64) -> (f64, [[f64; 2]; 2]) {
        let [a, b] = &self.0;
        let part = if b.hour > a.hour { ((hour - a.hour) / (b.hour - a.hour)).clamp(0.0, 1.0) } else { 1.0 };
        (part, [b.came.map(|c| -c * part), b.came.map(|c| c * (1.0 - part))])
    }

    /// Where a place (see `geo::square`) is among the shapes of storms, which go with them, in cells. They repeat after
    /// `REPEATS`.
    pub fn shapes(&self, (x, y): (f64, f64), hour: f64) -> [f64; 2] {
        let (after, (_, [_, moved])) = (&self.0[1], self.moved(hour));
        let whole = [x * after.around, (1.0 - y) * after.around];
        [0, 1].map(|a| (whole[a] + moved[a] - after.drift[a]).rem_euclid(REPEATS))
    }

    /// The mean of both times of something at a place, bent as at a height, metres.
    fn bent<const M: usize>(
        &self,
        place: (f64, f64),
        z: f32,
        hour: f64,
        of: impl Fn(&Storms, [f64; 2]) -> [f32; M],
    ) -> [f32; M] {
        let bend = bend(self.shapes(place, hour), z);
        self.mix(place, hour, |storms, cells| of(storms, [cells[0] + bend[0], cells[1] + bend[1]]))
    }

    fn mix<const M: usize>(
        &self,
        place: (f64, f64),
        hour: f64,
        of: impl Fn(&Storms, [f64; 2]) -> [f32; M],
    ) -> [f32; M] {
        let (part, moved) = self.moved(hour);
        let mut sum = [0.0; M];
        for ((storms, moved), part) in self.0.iter().zip(moved).zip([1.0 - part, part]) {
            if storms.is_any() && part > 0.0 {
                let [x, y] = storms.cells_at(place);
                let there = of(storms, [x + moved[0], y + moved[1]]);
                (0..M).for_each(|m| sum[m] += there[m] * part as f32);
            }
        }
        sum
    }

    /// What storms add to the wind at a place (see `geo::square`) and a height, metres: eastwards, northwards and upwards,
    /// m/s, then how rough they make it, m^(2/3)/s.
    pub fn wind(&self, place: (f64, f64), z: f32, hour: f64) -> [f32; 4] {
        self.bent(place, z, hour, |storms, cells| storms.moves(cells, z))
    }

    /// Rain, hail and droplets of cloud there, kg/m³.
    pub fn water(&self, place: (f64, f64), z: f32, hour: f64) -> [f32; 3] {
        self.bent(place, z, hour, |storms, cells| {
            let (nz, (k, part)) = (storms.centres.len(), Storms::level(&storms.centres, z));
            storms.near(cells, |c| {
                let [low, high] = [k, k + 1].map(|k| storms.water[c * nz + k]);
                std::array::from_fn(|i| low[i] * (1.0 - part) + high[i] * part)
            })
        })
    }

    /// What falls on the ground there: all of it and hail, mm/h, and flashes each second from a square of 2 km.
    pub fn ground(&self, place: (f64, f64), hour: f64) -> [f32; 3] {
        self.bent(place, 0.0, hour, |storms, cells| storms.near(cells, |c| storms.ground[c]))
    }

    /// Part of the sunlight that reaches the ground there.
    pub fn sunlight(&self, place: (f64, f64), hour: f64) -> f32 {
        1.0 - self.mix(place, hour, |storms, cells| storms.near(cells, |c| [1.0 - storms.shade[c]]))[0]
    }

    /// Light stopped per metre by cloud, and by what falls, at a height, metres, and the part of the sunlight left there.
    pub fn look(&self, place: (f64, f64), z: f32, hour: f64) -> [f32; 3] {
        let level = ((z / THICK - 0.5).max(0.0) as usize).min(LEVELS - 1);
        let [cloud, falls, dark] = self.bent(place, z, hour, |storms, cells| {
            storms.near(cells, |c| {
                let [cloud, falls, light, _] =
                    storms.cells[level * storms.n * storms.n + c].map(|v| v as f32 / 255.0);
                [cloud * cloud * MOST.0, falls * falls * MOST.1, 1.0 - light]
            })
        });
        [cloud, falls, 1.0 - dark]
    }
}

/// Of so many flashes, one reaches the ground (Boccippio and others 2001, Mon. Wea. Rev. 129: about three stay in the
/// clouds for each that does not).
const GROUNDED: f64 = 4.0;
/// Heights between which they begin, metres: where it is about -15 °C, among ice that falls and ice that rises.
const BEGINS: (f64, f64) = (5500.0, 7500.0);
/// Their length sideways, at most, metres.
const LONG: f64 = 5000.0;

/// A flash of lightning.
pub struct Strike {
    /// Its way, from one end to the other.
    pub channel: Vec<Geodetic>,
    /// Those that leave it and end in the air.
    pub branches: Vec<Vec<Geodetic>>,
    /// Whether it ends on the ground.
    pub grounded: bool,
}

/// Decides when and where lightning strikes, as often as storms make it.
pub struct Lightning(u64);

impl Default for Lightning {
    fn default() -> Self {
        Self(0x9e37_79b9_7f4a_7c15)
    }
}

impl Lightning {
    /// From 0 to 1.
    fn chance(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    /// The flashes that begin within some `seconds`. `ground` tells how high it is at a place.
    pub fn strike(
        &mut self,
        stormy: &Stormy,
        hour: f64,
        seconds: f64,
        ground: impl Fn(Geodetic) -> f64,
    ) -> Vec<Strike> {
        let (part, moved) = stormy.moved(hour);
        let mut strikes = Vec::new();
        for ((storms, moved), part) in stormy.0.iter().zip(moved).zip([1.0 - part, part]) {
            let often = part * seconds * storms.ground.iter().map(|g| g[2] as f64).sum::<f64>();
            let many = (often + self.chance()).floor() as usize;
            for _ in 0..many {
                let mut left = self.chance() * often;
                let Some(c) = storms.ground.iter().position(|g| {
                    left -= part * seconds * g[2] as f64;
                    left < 0.0
                }) else {
                    continue;
                };
                let cells = [c % storms.n, c / storms.n].map(|a| a as f64 + self.chance());
                let place = [0, 1].map(|i| cells[i] - moved[i] + storms.corner[i] as f64);
                strikes.push(self.channel(place.map(|a| a / storms.around), &ground));
            }
        }
        strikes
    }

    /// The way of one that begins above a place: a part of the way around the earth, eastwards and northwards.
    fn channel(&mut self, from: [f64; 2], ground: impl Fn(Geodetic) -> f64) -> Strike {
        let at = |[x, y]: [f64; 2], height: f64| {
            let (lat, lon) = geo::from_square(x, 1.0 - y);
            Geodetic { lat, lon, height }
        };
        let metre = 1.0 / (geo::EQUATOR * at(from, 0.0).lat.cos());
        let grounded = self.chance() * GROUNDED < 1.0;
        let high = BEGINS.0 + (BEGINS.1 - BEGINS.0) * self.chance();
        let aside = [0, 1]
            .map(|i| from[i] + (self.chance() - 0.5) * 2.0 * LONG * metre * if grounded { 0.4 } else { 1.0 });
        let end = if grounded { ground(at(aside, 0.0)) } else { high + 1500.0 * (self.chance() - 0.3) };
        let ends = [[0.0, 0.0, high], [(aside[0] - from[0]) / metre, (aside[1] - from[1]) / metre, end]];
        let main = self.bent(ends, 7);
        // Branches leave a channel on its way down.
        let mut branches = Vec::new();
        for _ in 0..if grounded { 5 } else { 0 } {
            let start = main[(self.chance() * 0.85 * main.len() as f64) as usize];
            let down = (start[2] - end) * (0.2 + 0.5 * self.chance());
            let turn = std::f64::consts::TAU * self.chance();
            let tip =
                [start[0] + 0.7 * down * turn.cos(), start[1] + 0.7 * down * turn.sin(), start[2] - down];
            branches.push(self.bent([start, tip], 5));
        }
        let place = |p: &[f64; 3]| at([from[0] + p[0] * metre, from[1] + p[1] * metre], p[2]);
        Strike {
            channel: main.iter().map(place).collect(),
            branches: branches.iter().map(|b| b.iter().map(place).collect()).collect(),
            grounded,
        }
    }

    /// A crooked way between two points: bent in the middle, then between these bends, and so on.
    fn bent(&mut self, ends: [[f64; 3]; 2], times: usize) -> Vec<[f64; 3]> {
        let mut points = ends.to_vec();
        for _ in 0..times {
            let bent = points.windows(2).flat_map(|w| {
                let far = (0..3).map(|i| (w[1][i] - w[0][i]).powi(2)).sum::<f64>().sqrt();
                let middle =
                    [0, 1, 2].map(|i| 0.5 * (w[0][i] + w[1][i]) + 0.32 * far * (self.chance() - 0.5));
                [w[0], middle]
            });
            let mut bent: Vec<_> = bent.collect();
            bent.push(ends[1]);
            points = bent;
        }
        points
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: usize = 40;

    /// A round storm around some cells of a country in the south of France.
    fn storm(hour: f64, middle: [f64; 2], corner: [i64; 2]) -> Storms {
        let around = 14_500.0;
        let centres = vec![500.0, 1500.0, 3000.0, 6000.0, 9000.0];
        let nz = centres.len();
        let near = |c: usize| {
            let off = [c % N, c / N].map(|a| a as f64);
            (-((off[0] - middle[0]).powi(2) + (off[1] - middle[1]).powi(2)) / 18.0).exp() as f32
        };
        Storms {
            hour,
            around,
            corner,
            n: N,
            came: [0.0; 2],
            drift: [0.0; 2],
            faces: vec![0.0, 1000.0, 2000.0, 4000.0, 8000.0],
            centres,
            moves: (0..N * N * nz).map(|i| [near(i / nz), 0.0, 20.0 * near(i / nz), 0.3]).collect(),
            water: (0..N * N * nz).map(|i| [1e-3 * near(i / nz), 0.0, 0.0]).collect(),
            ground: (0..N * N).map(|c| [50.0 * near(c), 0.0, 0.02 * near(c)]).collect(),
            falls: (0..N * N).map(|c| 10.0 * near(c)).collect(),
            own: Vec::new(),
            cells: vec![[0; 4]; N * N * LEVELS],
            shade: (0..N * N).map(|c| 1.0 - near(c)).collect(),
            empty: vec![0; N * N],
            extent: (0.0, 10_000.0),
        }
    }

    /// Where the updraught at 4 km is strongest, in cells from the first corner.
    fn strongest(stormy: &Stormy, hour: f64) -> [f64; 2] {
        let mut best = (0.0, [0.0; 2]);
        for i in 0..4 * N * N * 4 {
            let cells = [(i % (4 * N)) as f64 / 4.0, (i / (4 * N)) as f64 / 4.0];
            let first = &stormy.0[0];
            let place = [0, 1].map(|a| (cells[a] + first.corner[a] as f64) / first.around);
            let up = stormy.wind((place[0], 1.0 - place[1]), 4000.0, hour)[2];
            if up > best.0 {
                best = (up, cells);
            }
        }
        best.1
    }

    #[test]
    fn storms_move_steadily_between_two_times() {
        let before = storm(15.0, [15.0, 18.0], [7000, 9000]);
        // Three cells further east and one south, in a country cut two cells further east.
        let after = storm(15.1, [16.0, 17.0], [7002, 9000]).after(&before);
        assert!((after.came[0] - 3.0).abs() < 0.1 && (after.came[1] + 1.0).abs() < 0.1, "{:?}", after.came);
        let stormy = Stormy([Arc::new(before), Arc::new(after)]);
        // Its shapes bend it, by as much all the way.
        let first = strongest(&stormy, 15.0);
        assert!((first[0] - 15.5).abs() < 0.8 && (first[1] - 18.5).abs() < 0.8, "{first:?}");
        for part in [0.25, 0.5, 0.75, 1.0] {
            let [x, y] = strongest(&stormy, 15.0 + 0.1 * part);
            let [x, y] = [x - first[0] - 3.0 * part, y - first[1] + part];
            assert!(x.abs() < 0.4 && y.abs() < 0.4, "{part}: {x} {y}");
        }
    }

    /// Their shapes may not jump when the next picture comes.
    #[test]
    fn shapes_go_with_the_storms() {
        let first = storm(15.0, [15.0, 18.0], [7000, 9000]);
        let second = Arc::new(storm(15.1, [16.0, 17.0], [7002, 9000]).after(&first));
        let third = Arc::new(storm(15.2, [13.0, 19.0], [7007, 8999]).after(&second));
        let place = ((16.0 + 7000.0) / 14_500.0, 1.0 - (18.0 + 9000.0) / 14_500.0);
        let pairs = [Stormy([Arc::new(first), second.clone()]), Stormy([second, third])];
        let [[a, b], [c, d]] = [0, 1].map(|i| pairs[i].shapes(place, 15.1));
        assert!((a - c).abs() < 1e-9 && (b - d).abs() < 1e-9, "{a} {b} became {c} {d}");
        // A storm that comes three cells eastwards brings shapes from the west.
        let [before, _] = pairs[0].shapes(place, 15.0);
        assert!((before - a - 3.0).abs() < 0.1, "{before} became {a}");
    }

    /// `STORM_BENT` in clouds.gdshader says how much further one must look for them.
    #[test]
    fn waves_bend_them_by_half_a_cell_at_most() {
        let most = |waves: &[[f32; 4]]| waves.iter().map(|w| w[3]).sum::<f32>();
        assert!(most(&BENDS[..3]) < 0.5 && most(&BENDS[3..]) < 0.5);
        // The picture may not fold: a step to the side moves by less than itself.
        let steep = |waves: &[[f32; 4]]| {
            waves.iter().map(|w| w[3] * w[0].hypot(w[1])).sum::<f32>() * std::f32::consts::TAU
                / REPEATS as f32
        };
        println!("steepest: {:.2} and {:.2}", steep(&BENDS[..3]), steep(&BENDS[3..]));
        assert!(steep(&BENDS[..3]) < 1.0 && steep(&BENDS[3..]) < 1.0);
        let ends = [0.0, REPEATS].map(|x| bend([x + 3.3, 7.7], 2000.0));
        assert!((ends[0][0] - ends[1][0]).abs() < 1e-4 && (ends[0][1] - ends[1][1]).abs() < 1e-4);
    }

    /// The wind of a storm may not jump, or gliders would feel a blow.
    #[test]
    fn their_wind_changes_smoothly() {
        let before = storm(15.0, [15.0, 18.0], [7000, 9000]);
        let after = storm(15.1, [17.0, 18.0], [7000, 9000]).after(&before);
        let stormy = Stormy([Arc::new(before), Arc::new(after)]);
        let mut last: Option<[f32; 4]> = None;
        for i in 0..2000 {
            // 60 m/s through it, for ten minutes.
            let part = i as f64 / 2000.0;
            let cells = [6.0 + 18.0 * part, 10.0 + 16.0 * part];
            let place = ((cells[0] + 7000.0) / 14_500.0, 1.0 - (cells[1] + 9000.0) / 14_500.0);
            let wind = stormy.wind(place, 2000.0 + 4000.0 * part as f32, 15.0 + 0.1 * part);
            if let Some(last) = last {
                assert!((0..4).all(|a| (wind[a] - last[a]).abs() < 0.1), "{last:?} {wind:?}");
            }
            last = Some(wind);
        }
    }

    #[test]
    fn lightning_strikes_as_often_as_storms_say() {
        let one = Arc::new(storm(15.0, [20.0, 20.0], [7000, 9000]));
        let often: f64 = one.ground.iter().map(|g| g[2] as f64).sum();
        let stormy = Stormy([one.clone(), one]);
        let mut lightning = Lightning::default();
        let (mut all, mut grounded) = (0, 0);
        for _ in 0..20_000 {
            for strike in lightning.strike(&stormy, 15.0, 0.1, |_| 300.0) {
                all += 1;
                if strike.grounded {
                    grounded += 1;
                    assert!((strike.channel.last().unwrap().height - 300.0).abs() < 1.0);
                }
            }
        }
        println!("{all} flashes, {:.0} expected, {grounded} to the ground", 2000.0 * often);
        assert!((all as f64 / (2000.0 * often) - 1.0).abs() < 0.12);
        assert!((0.18..0.32).contains(&(grounded as f64 / all as f64)));
    }
}
