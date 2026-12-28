//! Weather that differs from one side of the country to the other: the wind, the warmth and the moisture of the air that a
//! weather service gives for several places, or a change that comes from one side.
//!
//! The country is told how the air of the weather differs from that of the flight at a few places, and what is between
//! them. It starts with that air and gets it at its sides. Its own winds then carry these differences. What the weather
//! changes on top of that is added, and above the thermals the air is slowly drawn to that of the weather. Lower down, the
//! sun, the relief and the sea of the country make what differs: only its sides are told.

use super::course::Course;
use super::flow::{Background, Fields};
use super::grid::Grid;
use super::region::Square;
use super::weather::Weather;
use crate::geo;
use rayon::prelude::*;

/// Places each way where the weather is asked for, from one side of the country to the other.
const PLACES: usize = 5;
/// Seconds between two looks at it.
pub const EVERY: f64 = 60.0;
/// Seconds in which the air above the thermals is drawn to that of the weather, and the width of the squares whose averages
/// are, metres. What is smaller, such as waves and storms, is left alone.
const DRAWN: f32 = 7200.0;
const WIDE: f32 = 32_000.0;
/// The lowest air of a place tells more of its hills and of the hour than of the weather: below this height above the
/// ground, metres, what differs is as at this height.
const ABOVE_GROUND: f64 = 300.0;

/// How the air of the weather differs from that of the flight over the country at one time.
pub struct Elsewhere {
    /// Cells of the country each way, and their width, metres.
    n: usize,
    width: f32,
    corner: [i64; 2],
    /// For each place, row by row from the south-west, and each level: wind towards the east and the north, m/s, potential
    /// temperature, K, and water, kg per kg.
    more: Vec<Vec<[f32; 4]>>,
    /// How much of the sky sheets of low cloud cover there, and steady rain, mm/h.
    ground: Vec<[f32; 2]>,
}

impl Elsewhere {
    /// Nothing if the weather is the same everywhere. `home` is that of the flight, `around` its air.
    pub fn new(
        course: &Course,
        hour: f64,
        square: &Square,
        grid: &Grid,
        home: &Weather,
        around: &Background,
    ) -> Option<Self> {
        if !course.differs() {
            return None;
        }
        let n = square.n;
        let (more, ground): (Vec<Vec<[f32; 4]>>, Vec<[f32; 2]>) = (0..PLACES * PLACES)
            .into_par_iter()
            .map(|p| {
                let [x, y] = [p % PLACES, p / PLACES].map(|a| a as f64 / (PLACES - 1) as f64 * n as f64);
                let [x, y] = [square.corner[0] as f64 + x, square.corner[1] as f64 + y]
                    .map(|a| a / square.around as f64);
                let there = geo::from_square(x, 1.0 - y);
                let weather = course.over(there, hour);
                let air = weather.background(grid, there.0);
                let least = weather.station.max(home.station) + ABOVE_GROUND;
                let from = grid.centres.partition_point(|c| (*c as f64) < least).min(grid.nz - 1);
                let more = |k: usize| {
                    let k = k.max(from);
                    [
                        air.u[k] - around.u[k],
                        air.v[k] - around.v[k],
                        air.t[k] - around.t[k],
                        air.q[k] - around.q[k],
                    ]
                };
                ((0..grid.nz).map(more).collect::<Vec<_>>(), [weather.low, weather.rain].map(|v| v as f32))
            })
            .unzip();
        Some(Self { n, width: grid.dx, corner: square.corner, more, ground })
    }

    /// How much of the sky sheets of low cloud cover above a column, and its steady rain, mm/h.
    pub fn ground(&self, c: usize) -> [f32; 2] {
        let near = self.near(c);
        [0, 1].map(|i| near.iter().map(|(place, part, _)| part * self.ground[*place][i]).sum())
    }

    /// The four places around a column, counted in memory: how much each counts there, and how fast that grows towards the
    /// east and the north, 1/m.
    fn near(&self, c: usize) -> [(usize, f32, [f32; 2]); 4] {
        let n = self.n as i64;
        let apart = self.n as f32 / (PLACES - 1) as f32;
        let split = |a: usize, at: i64| {
            let at = ((at - self.corner[a]).rem_euclid(n) as f32 + 0.5) / apart;
            let first = (at as usize).min(PLACES - 2);
            (first, at - first as f32)
        };
        let ((i, x), (j, y)) = (split(0, c as i64 % n), split(1, c as i64 / n));
        let grows = 1.0 / (apart * self.width);
        [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(di, dj)| {
            let part = |d: usize, x: f32| if d == 1 { (x, grows) } else { (1.0 - x, -grows) };
            let ((px, gx), (py, gy)) = (part(di, x), part(dj, y));
            ((j + dj) * PLACES + i + di, px * py, [gx * py, px * gy])
        })
    }

    /// How the air differs above a column, for each level.
    pub fn above(&self, c: usize, out: &mut [[f32; 4]]) {
        out.fill([0.0; 4]);
        for (place, part, _) in self.near(c) {
            for (out, more) in out.iter_mut().zip(&self.more[place]) {
                (0..4).for_each(|i| out[i] += part * more[i]);
            }
        }
    }

    /// Adds these differences to some air.
    pub fn add(&self, air: &mut Fields, nz: usize) {
        each_column(air, nz).for_each_init(
            || vec![[0.0; 4]; nz],
            |more, (c, fields)| {
                self.above(c, more);
                for (i, field) in fields.into_iter().enumerate() {
                    field.iter_mut().zip(more.iter()).for_each(|(value, more)| *value += more[i]);
                }
            },
        );
    }

    /// Turns the wind for `dt` seconds as the earth does. The pressure behind the wind of the flight holds that wind only:
    /// where the weather has another one, another is held.
    ///
    /// The air of such weather also weighs more on one side than on the other. That is left out: counted in, winds near the
    /// ground were further from those of the weather service, and those above no nearer.
    pub fn turn(&self, air: &mut Fields, nz: usize, coriolis: f32, dt: f32) {
        (air.u.par_chunks_mut(nz), air.v.par_chunks_mut(nz)).into_par_iter().enumerate().for_each(
            |(c, (u, v))| {
                for (place, part, _) in self.near(c) {
                    let turns = dt * part * coriolis;
                    for ((u, v), more) in u.iter_mut().zip(v.iter_mut()).zip(&self.more[place]) {
                        *u -= turns * more[1];
                        *v += turns * more[0];
                    }
                }
            },
        );
    }

    /// The weather has gone on for `dt` seconds since it was `before`. What the wind of the weather does not carry along by
    /// itself is added to the air: everywhere to the wind, and to warmth and water at levels where `free` is 1. There, the
    /// averages of wide squares also go a part of the way to the air of the weather, which is `around` for the flight.
    /// Columns are open from level `first` on.
    pub fn goes_on(
        &self,
        before: &Self,
        air: &mut Fields,
        around: &Background,
        free: &[f32],
        first: &[u32],
        dt: f32,
    ) {
        let nz = free.len();
        each_column(air, nz).for_each(|(c, fields)| {
            let near = self.near(c);
            // The wind of the weather there.
            let mut wind: Vec<[f32; 2]> = around.u.iter().zip(&around.v).map(|(u, v)| [*u, *v]).collect();
            for (place, part, _) in near {
                for (wind, more) in wind.iter_mut().zip(&before.more[place]) {
                    wind[0] += part * more[0];
                    wind[1] += part * more[1];
                }
            }
            let mut gains = vec![[0.0f32; 4]; nz];
            for (place, part, grows) in near {
                for (k, gain) in gains.iter_mut().enumerate() {
                    let (now, old) = (self.more[place][k], before.more[place][k]);
                    let comes = dt * (wind[k][0] * grows[0] + wind[k][1] * grows[1]);
                    (0..4).for_each(|i| gain[i] += part * (now[i] - old[i]) + comes * old[i]);
                }
            }
            for (i, field) in fields.into_iter().enumerate() {
                for (k, value) in field.iter_mut().enumerate() {
                    *value += gains[k][i] * if i < 2 { 1.0 } else { free[k] };
                }
            }
        });
        self.draw(air, around, free, first, (dt / DRAWN).min(1.0));
    }

    /// Takes the averages of wide squares a `part` of the way to the air of the weather, at levels where `free` is 1.
    fn draw(&self, air: &mut Fields, around: &Background, free: &[f32], first: &[u32], part: f32) {
        let (n, nz) = (self.n, free.len());
        let side = ((n as f32 * self.width / WIDE).round() as usize).clamp(2, n);
        let across = n as f32 / side as f32;
        // Counted from the south-west corner, not in memory.
        let at = |c: usize| {
            [(c % n, 0), (c / n, 1)]
                .map(|(a, axis)| (a as i64 - self.corner[axis]).rem_euclid(n as i64) as f32)
        };
        let empty = || vec![[0.0f32; 5]; side * side * nz];
        let fields = [&air.u, &air.v, &air.t, &air.q];
        let sums = (0..n * n)
            .into_par_iter()
            .fold(
                || (empty(), vec![[0.0; 4]; nz]),
                |(mut sums, mut more), c| {
                    self.above(c, &mut more);
                    let [i, j] = at(c).map(|a| ((a / across) as usize).min(side - 1));
                    let sums_here = &mut sums[(j * side + i) * nz..][..nz];
                    let wanted = [&around.u, &around.v, &around.t, &around.q];
                    for k in first[c] as usize..nz {
                        for f in 0..4 {
                            sums_here[k][f] += wanted[f][k] + more[k][f] - fields[f][c * nz + k];
                        }
                        sums_here[k][4] += 1.0;
                    }
                    (sums, more)
                },
            )
            .map(|(sums, _)| sums)
            .reduce(empty, |mut a, b| {
                for (a, b) in a.iter_mut().zip(b) {
                    (0..5).for_each(|i| a[i] += b[i]);
                }
                a
            });
        let lacks: Vec<[f32; 4]> =
            sums.iter().map(|s| std::array::from_fn(|i| s[i] / s[4].max(1.0) * part)).collect();
        each_column(air, nz).for_each(|(c, fields)| {
            let split = at(c).map(|a| {
                let a = ((a + 0.5) / across - 0.5).clamp(0.0, side as f32 - 1.001);
                (a as usize, a.fract())
            });
            let [(i, x), (j, y)] = split;
            let corners = [
                (i, j, (1.0 - x) * (1.0 - y)),
                (i + 1, j, x * (1.0 - y)),
                (i, j + 1, (1.0 - x) * y),
                (i + 1, j + 1, x * y),
            ];
            let mut fields = fields;
            for (i, j, part) in corners {
                let lacks = &lacks[(j * side + i) * nz..][..nz];
                for (f, field) in fields.iter_mut().enumerate() {
                    for (k, value) in field.iter_mut().enumerate() {
                        *value += part * free[k] * lacks[k][f];
                    }
                }
            }
            // The driest air of a square may hold less than the square has too much on average.
            fields[3].iter_mut().for_each(|water| *water = water.max(0.0));
        });
    }
}

/// Wind, warmth and water of each column.
fn each_column(
    air: &mut Fields,
    nz: usize,
) -> impl IndexedParallelIterator<Item = (usize, [&mut [f32]; 4])> + '_ {
    (air.u.par_chunks_mut(nz), air.v.par_chunks_mut(nz), air.t.par_chunks_mut(nz), air.q.par_chunks_mut(nz))
        .into_par_iter()
        .map(|(u, v, t, q)| [u, v, t, q])
        .enumerate()
}
