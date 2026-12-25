//! What thermals and small eddies do to air whose cells are kilometres wide: they carry heat, water and wind up and
//! down without being seen.
//!
//! Method of Holtslag and Boville (1993, J. Climate 6), used by climate and weather models: thermals mix the air up to
//! the height that air warmed at the ground can reach, all the more as they are strong, and carry heat upwards even where
//! the air above is a little warmer. Elsewhere, mixing depends on how the wind changes with height.

use super::flow::{Flow, GRAVITY, HEAT_CAPACITY, REFERENCE};
use rayon::prelude::*;

const KARMAN: f32 = 0.4;
/// Bulk Richardson number at the top of the mixed air.
const TOP: f32 = 0.3;
/// How much warmer than its surroundings air leaves the ground: times the flux of heat over the speed of eddies.
const WARMER: f32 = 8.5;
/// Heat carried against the difference of temperature.
const AGAINST: f32 = 7.2;
/// Mixing of heat compared with that of wind in thermals.
const EASIER: f32 = 1.0 / 0.85;
/// Largest eddies above the mixed air, metres.
const FREE_EDDIES: f32 = 30.0;
/// Weakest and strongest mixing, m²/s.
const LEAST: f32 = 0.05;
const MOST: f32 = 1000.0;
/// Vapour makes air lighter by this much more than its share.
const LIGHTER: f32 = 0.608;

/// How strongly the air of each column is mixed, and how high.
pub struct Mixing {
    /// Mixing of heat and water, m²/s, through the face below each cell.
    pub strength: Vec<f32>,
    /// The same for wind.
    wind: Vec<f32>,
    /// Height above the ground up to which thermals or wind mix the air, metres.
    pub top: Vec<f32>,
    /// Speed of thermals (Deardorff's convective velocity), m/s.
    pub thermals: Vec<f32>,
}

/// What a column needs while it is worked out.
struct Room {
    speed: [Vec<f32>; 2],
    drops: Vec<f32>,
    warm: Vec<f32>,
    carry: Vec<f32>,
    source: Vec<f32>,
}

impl Room {
    fn new(nz: usize) -> Self {
        let one = || vec![0.0; nz + 1];
        Self { speed: [one(), one()], drops: vec![0.0; nz], warm: one(), carry: one(), source: one() }
    }
}

impl Mixing {
    pub fn new(columns: usize, nz: usize) -> Self {
        Self {
            strength: vec![0.0; columns * nz],
            wind: vec![0.0; columns * nz],
            top: vec![100.0; columns],
            thermals: vec![0.0; columns],
        }
    }

    /// Mixes the air for `dt` seconds. The ground has already given its heat and water to the lowest cells.
    pub fn mix(&mut self, flow: &mut Flow, dt: f32) {
        let (n, nz) = (flow.grid.n, flow.grid.nz);
        let Flow { now, grid, open, ground, vapour, .. } = flow;
        let (u, v) = (&now.u, &now.v);
        (
            now.t.par_chunks_mut(nz),
            now.q.par_chunks_mut(nz),
            self.strength.par_chunks_mut(nz),
            self.wind.par_chunks_mut(nz),
            &mut self.top,
            &mut self.thermals,
        )
            .into_par_iter()
            .enumerate()
            .for_each_init(
                || Room::new(nz),
                |room, (c, (t, q, heat, wind, top, thermals))| {
                    let (i, j) = (c % n, c / n);
                    let (east, north) = (j * n + (i + 1) % n, (j + 1) % n * n + i);
                    let first = open.first[c] as usize;
                    if first + 1 >= nz {
                        return;
                    }
                    // Heights are counted from the lowest ground of the column: thermals start there too.
                    let volume = &open.volume[c * nz..(c + 1) * nz];
                    let height = (grid.faces[first + 1] - volume[first] * grid.dz[first]).min(open.height[c]);
                    for k in first..nz {
                        room.speed[0][k] = 0.5 * (u[c * nz + k] + u[east * nz + k]);
                        room.speed[1][k] = 0.5 * (v[c * nz + k] + v[north * nz + k]);
                        room.warm[k] = t[k] + LIGHTER * REFERENCE * q[k];
                    }
                    vapour.cloud(t, q, &mut room.drops);
                    let above = |k: usize| (grid.centres[k] - height).max(0.25 * grid.dz[k]);
                    let [e, no] = room.speed.each_ref();
                    let slow = e[first].hypot(no[first]);
                    let rho = grid.rho[first];
                    let warmth = ground.heat[c] / (rho * HEAT_CAPACITY);
                    let water = ground.moisture[c] / rho;
                    let rise = warmth + LIGHTER * REFERENCE * water;
                    let star = (ground.exchange[c] * slow).sqrt().max(0.02);
                    // The height that air from the ground reaches, first without, then with what it is warmer by.
                    let reach = |warmer: f32| {
                        let start = room.warm[first] + warmer;
                        let mut before = (above(first), 0.0f32);
                        for k in first + 1..nz {
                            let z = above(k);
                            let gust =
                                (e[k] - e[first]).powi(2) + (no[k] - no[first]).powi(2) + 100.0 * star * star;
                            let number = GRAVITY / REFERENCE * (room.warm[k] - start) * z / gust.max(0.01);
                            if number > TOP {
                                let part = ((TOP - before.1) / (number - before.1)).clamp(0.0, 1.0);
                                return before.0 + part * (z - before.0);
                            }
                            before = (z, number.max(0.0));
                        }
                        before.0
                    };
                    let mut h = reach(0.0).max(0.5 * grid.dz[0]);
                    let speeds = |h: f32| {
                        let thermal = (GRAVITY / REFERENCE * rise.max(0.0) * h).cbrt();
                        (thermal, (star.powi(3) + 0.6 * thermal.powi(3)).cbrt())
                    };
                    if rise > 0.0 {
                        let (_, eddies) = speeds(h);
                        h = reach((WARMER * rise / eddies).min(3.0)).max(h);
                    }
                    let (thermal, eddies) = speeds(h);
                    (*top, *thermals) = ((h - (open.height[c] - height)).max(0.0), thermal);
                    // Monin and Obukhov's length, for stable air.
                    let steady =
                        if rise < 0.0 { -KARMAN * GRAVITY / REFERENCE * rise / star.powi(3) } else { 0.0 };
                    heat[..=first.min(nz - 1)].fill(0.0);
                    wind[..=first.min(nz - 1)].fill(0.0);
                    for k in first + 1..nz {
                        let z = grid.faces[k] - height;
                        let across = grid.across[k];
                        let shear =
                            ((e[k] - e[k - 1]).powi(2) + (no[k] - no[k - 1]).powi(2)) * across * across;
                        let wet = room.drops[k] > 0.0 && room.drops[k - 1] > 0.0;
                        let (a, b) = if wet {
                            (vapour.cloudy[0][k], vapour.cloudy[1][k])
                        } else {
                            (1.0, LIGHTER * REFERENCE)
                        };
                        let steps = a * (t[k] - t[k - 1]) + b * (q[k] - q[k - 1]);
                        let stable = GRAVITY / REFERENCE * steps * across;
                        let length = 1.0 / (1.0 / (KARMAN * z.max(1.0)) + 1.0 / FREE_EDDIES);
                        let number = stable / shear.max(1e-8);
                        let free = length
                            * length
                            * if number < 0.0 {
                                (shear - 18.0 * stable).max(0.0).sqrt()
                            } else {
                                shear.sqrt() / (1.0 + 10.0 * number * (1.0 + 8.0 * number))
                            };
                        let (mut own_wind, mut own_heat) = (free, free);
                        if z < h {
                            let shape = z * (1.0 - z / h).powi(2);
                            if rise > 0.0 {
                                own_wind = own_wind.max(KARMAN * eddies * shape);
                                own_heat = own_heat.max(EASIER * KARMAN * eddies * shape);
                            } else {
                                let k = KARMAN * star * shape / (1.0 + 5.0 * z * steady).max(1.0);
                                (own_wind, own_heat) = (own_wind.max(k), own_heat.max(k));
                            }
                        }
                        (wind[k], heat[k]) = (own_wind.clamp(LEAST, MOST), own_heat.clamp(LEAST, MOST));
                    }
                    // Heat and water that thermals carry even against the difference, per metre.
                    let against = if rise > 0.0 { AGAINST * thermal / (eddies * eddies * h) } else { 0.0 };
                    let clear = open.clear[c] as usize;
                    for (field, flux) in [(t, warmth), (q, water)] {
                        for k in first + 1..nz {
                            let z = grid.faces[k] - height;
                            // By thermals only, not by other eddies.
                            let thermals = EASIER * KARMAN * eddies * z * (1.0 - z / h).max(0.0).powi(2);
                            room.source[k] = thermals * against * flux * grid.rhof[k];
                        }
                        (room.source[first], room.source[nz]) = (0.0, 0.0);
                        for k in first..nz {
                            let open = if k < clear { volume[k].max(0.1) } else { 1.0 };
                            field[k] -= dt * (room.source[k + 1] - room.source[k]) * grid.thin[k] / open;
                        }
                        let share = |k: usize| if k < clear { volume[k].max(0.1) } else { 1.0 };
                        spread(
                            field,
                            first,
                            dt,
                            |k| heat[k] * grid.rhof[k] * grid.across[k],
                            |k| grid.thin[k] / share(k),
                            &mut room.carry,
                        );
                    }
                },
            );
        // Each wind component lies between two columns.
        for (field, north) in [(&mut now.u, false), (&mut now.v, true)] {
            let (wind, first) = (&self.wind, &open.first);
            field.par_chunks_mut(nz).enumerate().for_each_init(
                || vec![0.0f32; nz + 1],
                |carry, (c, column)| {
                    let (i, j) = (c % n, c / n);
                    let other = if north { (j + n - 1) % n * n + i } else { j * n + (i + n - 1) % n };
                    let first = first[c].max(first[other]) as usize;
                    if first + 1 >= nz {
                        return;
                    }
                    let strength = |k: usize| {
                        0.5 * (wind[c * nz + k] + wind[other * nz + k]) * grid.rhof[k] * grid.across[k]
                    };
                    spread(column, first, dt, strength, |k| grid.thin[k], carry);
                },
            );
        }
    }
}

/// Spreads a quantity up and down a column from level `first`, in one step that stays stable however long it is.
/// `link(k)` is the mass exchanged each second between cells `k - 1` and `k`, and `thin` one over the mass of a cell.
fn spread(
    x: &mut [f32],
    first: usize,
    dt: f32,
    link: impl Fn(usize) -> f32,
    thin: impl Fn(usize) -> f32,
    carry: &mut [f32],
) {
    let nz = x.len();
    let mut below = 0.0;
    for k in first..nz {
        let up = if k + 1 < nz { link(k + 1) } else { 0.0 };
        let own = dt * thin(k);
        let (lower, before) = if k > first { (carry[k - 1], x[k - 1]) } else { (0.0, 0.0) };
        let pivot = 1.0 / (1.0 + own * (below + up) - own * below * lower);
        x[k] = (x[k] + own * below * before) * pivot;
        carry[k] = own * up * pivot;
        below = up;
    }
    for k in (first..nz - 1).rev() {
        x[k] += carry[k] * x[k + 1];
    }
}
