//! Moves the air forward in time.

use super::fast::{Columns, fast};
use super::grid::{Grid, Openings};
use super::pressure::Pressure;
use super::surface::{Cover, sea_gives};
use super::vapour::Vapour;
pub use super::vapour::{HEAT_CAPACITY, LATENT_HEAT};
use rayon::ThreadPool;
use rayon::prelude::*;
use std::ops::Range;
use std::sync::Arc;

pub const GRAVITY: f32 = 9.80665;
/// Temperatures are stored as differences from this one, to keep all digits useful, K.
pub const REFERENCE: f32 = 300.0;
const KARMAN: f32 = 0.4;
const SMAGORINSKY: f32 = 0.18;
/// Turbulent Prandtl number: small eddies carry heat three times better than momentum.
const PRANDTL: f32 = 1.0 / 3.0;
/// Share of a cell's air replaced in one time step. The scheme allows about 1.4.
const COURANT: f32 = 1.25;
const LONGEST_STEP: f32 = 8.0;
/// The same with cells a few kilometres wide. Air of the stratosphere bobs up and down at up to 0.024 rad/s, and the
/// scheme can follow that for steps shorter than 70 s.
const LONGEST_WIDE_STEP: f32 = 40.0;
/// Cold air pushed up into warm air swings back like a spring. A step may be this part of the time in which it turns by one
/// radian, at most: from 1.73 on, each swing would be wider than the last (three stages of Runge and Kutta). The pressure,
/// which slows these swings down, is only worked out between steps.
const SWINGS: f32 = 1.4;
/// Smagorinsky's constant for the sideways mixing of such cells: between those of weather services (0.15 to 0.25).
const WIDE_MIXING: f32 = 0.18;
/// How much more air that rises beside air that sinks mixes. Estimated: updraughts of storms then reach a little more than
/// half the speed that their energy allows, as Weisman and Klemp found (1982, Mon. Wea. Rev. 110).
const TOWERS: f32 = 2.0;
/// Cells cut by the ground may take shorter steps than the others, down to this share.
const SHORTEST: f32 = 0.6;
/// Columns along the side of the squares that threads work on. Their data fits in the fast memory
/// next to each processor core.
const TILE: usize = 32;

/// Wind, temperature and water. West, south and bottom faces hold the wind; centres the rest.
#[derive(Clone)]
pub struct Fields {
    pub u: Vec<f32>,
    pub v: Vec<f32>,
    pub w: Vec<f32>,
    /// Potential temperature that the air would have without its droplets, minus `REFERENCE`, K.
    pub t: Vec<f32>,
    /// All water, vapour and droplets, kg per kg.
    pub q: Vec<f32>,
}

impl Fields {
    pub fn zero(cells: usize) -> Self {
        let field = || vec![0.0; cells];
        Self { u: field(), v: field(), w: field(), t: field(), q: field() }
    }

    fn each(&mut self) -> [&mut Vec<f32>; 5] {
        [&mut self.u, &mut self.v, &mut self.w, &mut self.t, &mut self.q]
    }
}

/// The air far above and around, one value per level.
#[derive(Clone)]
pub struct Background {
    /// Wind that the large-scale pressure difference sustains (geostrophic), m/s.
    pub u: Vec<f32>,
    pub v: Vec<f32>,
    /// Potential temperature minus `REFERENCE`, K, and water, kg per kg.
    pub t: Vec<f32>,
    pub q: Vec<f32>,
    /// Pressure at sea level, Pa.
    pub pressure: f32,
    /// Coriolis parameter, 1/s.
    pub coriolis: f32,
    /// How fast the top of the grid absorbs waves, 1/s.
    pub sponge: Vec<f32>,
    pub slow: Option<Slow>,
}

/// Slow changes that come from the weather far around, one value per level.
#[derive(Clone)]
pub struct Slow {
    /// Sinking of the whole air mass, m/s.
    pub sinking: Vec<f32>,
    /// Warming, K/s, and moistening, 1/s.
    pub warming: Vec<f32>,
    pub moistening: Vec<f32>,
}

/// What the ground does to the air, one value per column.
pub struct Ground {
    /// Heat given to the air, W per horizontal m².
    pub heat: Vec<f32>,
    /// Water given to the air, kg per horizontal m² and second.
    pub moisture: Vec<f32>,
    /// Height of the roughness, metres.
    pub roughness: Vec<f32>,
    /// Friction, as a speed: stress = -exchange × wind.
    pub(super) exchange: Vec<f32>,
}

impl Ground {
    pub fn even(grid: &Grid, heat: f32, roughness: f32) -> Self {
        let columns = grid.n * grid.n;
        Self {
            heat: vec![heat; columns],
            moisture: vec![0.0; columns],
            roughness: vec![roughness; columns],
            exchange: vec![0.0; columns],
        }
    }
}

pub struct Flow {
    pub grid: Grid,
    pub open: Openings,
    pub now: Fields,
    pub background: Background,
    pub vapour: Vapour,
    pub ground: Ground,
    /// Viscosity of the small eddies, m²/s.
    pub viscosity: Vec<f32>,
    pub time: f64,
    /// Convective velocity used for gusts at the ground, m/s.
    pub gusts: f32,
    /// Whether cells are kilometres wide. No thermal fits in them, so they mix sideways only: `Mixing` does the rest.
    pub wide: bool,
    /// What falls through the air and weighs on it, kg per kg. Empty if nothing does.
    pub weight: Vec<f32>,
    /// Where `alone` works, if there is time for that.
    pub single: Option<Arc<ThreadPool>>,
    /// Pressure divided by density, m²/s².
    p: Vec<f32>,
    pressure: Pressure,
    first: Fields,
    second: Fields,
    /// Columns with cells that take shorter steps, and the share of the step each cell takes.
    hasty: Vec<bool>,
    share: Vec<f32>,
}

/// Columns around one column, with the grid wrapping around.
#[derive(Clone, Copy)]
struct Place {
    n: usize,
    i: usize,
    j: usize,
}

impl Place {
    #[inline(always)]
    fn at(self, di: isize, dj: isize) -> usize {
        let wrap = |a: usize, d: isize| {
            let a = a as isize + d;
            let n = self.n as isize;
            (if a < 0 {
                a + n
            } else if a >= n {
                a - n
            } else {
                a
            }) as usize
        };
        wrap(self.j, dj) * self.n + wrap(self.i, di)
    }
}

/// Column `c` of an array. Written so that the compiler sees its length.
#[inline(always)]
fn part(field: &[f32], c: usize, nz: usize) -> &[f32] {
    &field[c * nz..][..nz]
}

#[inline(always)]
fn part_mut(field: &mut [f32], c: usize, nz: usize) -> &mut [f32] {
    &mut field[c * nz..][..nz]
}

/// Fifth-order upwind flux through the face between `q[2]` and `q[3]`, plus mixing by small eddies.
#[inline(always)]
fn flux(out: &mut [f32], mass: &[f32], mixing: &[f32], q: [&[f32]; 6]) {
    let len = out.len();
    let (mass, mixing) = (&mass[..len], &mixing[..len]);
    let [a, b, c, d, e, f] = q.map(|x| &x[..len]);
    for k in 0..len {
        let across = d[k] - c[k];
        let even = (c[k] + d[k]).mul_add(37.0, (b[k] + e[k]).mul_add(-8.0, a[k] + f[k]));
        let odd = across.mul_add(10.0, (e[k] - b[k]).mul_add(-5.0, f[k] - a[k]));
        let carried = mass[k].mul_add(even, -mass[k].abs() * odd);
        out[k] = carried.mul_add(1.0 / 60.0, -mixing[k] * across);
    }
}

/// `out = scale × (a × open_a + b × open_b)`; everything is open from `clear` up.
#[inline(always)]
fn blend(out: &mut [f32], scale: f32, a: &[f32], oa: &[f32], b: &[f32], ob: &[f32], clear: usize) {
    let len = out.len();
    let (a, b) = (&a[..len], &b[..len]);
    for k in 0..len {
        out[k] = scale * (a[k] + b[k]);
    }
    for k in 0..clear.min(len) {
        out[k] = scale * (a[k] * oa[k] + b[k] * ob[k]);
    }
}

/// Small arrays each thread works in. Fluxes are in the order u, v, w, t, q.
struct Bench {
    /// Fluxes through the west faces, then the east ones.
    west: [Vec<f32>; 5],
    east: [Vec<f32>; 5],
    /// Fluxes through the south faces of a whole row, then the north ones.
    south: [Vec<f32>; 5],
    north: [Vec<f32>; 5],
    mass: Vec<f32>,
    mixing: Vec<f32>,
    mass2: Vec<f32>,
    mixing2: Vec<f32>,
    vertical: Vec<f32>,
    padded: Vec<f32>,
    gain: Vec<f32>,
    rises: Vec<f32>,
    /// Net outflow of the cells of this row and of the one south of it, starting one column to the west.
    out: Vec<f32>,
    out_south: Vec<f32>,
}

impl Bench {
    fn new(width: usize, nz: usize) -> Self {
        let row = || std::array::from_fn(|_| vec![0.0; width * nz]);
        let column = || std::array::from_fn(|_| vec![0.0; nz]);
        let one = || vec![0.0; nz + 1];
        Self {
            west: column(),
            east: column(),
            south: row(),
            north: row(),
            mass: one(),
            mixing: one(),
            mass2: one(),
            mixing2: one(),
            vertical: one(),
            padded: vec![0.0; nz + 6],
            gain: vec![0.0; nz],
            rises: vec![0.0; nz],
            out: vec![0.0; (width + 1) * nz],
            out_south: vec![0.0; (width + 1) * nz],
        }
    }
}

/// How the sponge at the top acts in one time step: what is kept, and what is added.
struct Pull {
    keep: Vec<f32>,
    /// For u, v, t and q.
    add: [Vec<f32>; 4],
}

impl Pull {
    fn new(b: &Background, dt: f32) -> Self {
        let keep: Vec<f32> = b.sponge.iter().map(|s| 1.0 / (1.0 + dt * s)).collect();
        let add = [&b.u, &b.v, &b.t, &b.q].map(|target| {
            target.iter().zip(&b.sponge).zip(&keep).map(|((t, s), keep)| dt * s * t * keep).collect()
        });
        Self { keep, add }
    }
}

/// Everything one stage reads.
struct Stage<'a> {
    grid: &'a Grid,
    open: &'a Openings,
    base: &'a Fields,
    from: &'a Fields,
    p: &'a [f32],
    viscosity: &'a [f32],
    background: &'a Background,
    vapour: &'a Vapour,
    ground: &'a Ground,
    weight: &'a [f32],
    hasty: &'a [bool],
    share: &'a [f32],
    pull: Pull,
    /// Part of the viscosity that acts up and down.
    upright: f32,
    dt: f32,
}

impl Stage<'_> {
    #[inline(always)]
    fn column<'b>(&self, field: &'b [f32], c: usize) -> &'b [f32] {
        part(field, c, self.grid.nz)
    }

    /// Fluxes through the faces on the east side of column `at`, or on its north side.
    #[inline(always)]
    fn sideways(&self, at: Place, north: bool, out: [&mut [f32]; 5], room: [&mut [f32]; 4]) {
        let nz = self.grid.nz;
        let [mass, mixing, mass2, mixing2] = room.map(|r| &mut r[..nz]);
        // The first number crosses the face, the second goes along it.
        let go = |across: isize, along: isize| {
            if north { at.at(along, across) } else { at.at(across, along) }
        };
        let clear = self.open.clear[go(0, 0)].max(self.open.clear[go(1, 0)]) as usize;
        let (through, along) = if north {
            ((&self.from.v, &self.open.south), (&self.from.u, &self.open.west))
        } else {
            ((&self.from.u, &self.open.west), (&self.from.v, &self.open.south))
        };
        let inverse = 1.0 / self.grid.dx;
        let around: [usize; 6] = std::array::from_fn(|s| go(s as isize - 2, 0));
        let stencil = |f| around.map(|c| self.column(f, c));
        let k0 = self.column(self.viscosity, go(0, 0));
        let k1 = self.column(self.viscosity, go(1, 0));
        let [out_u, out_v, out_w, out_t, out_q] = out;
        let (out_through, out_along) = if north { (out_v, out_u) } else { (out_u, out_v) };
        let next = go(1, 0);
        let (vel, area) = (self.column(through.0, next), self.column(through.1, next));

        // Temperature and water: the face itself.
        mass.copy_from_slice(vel);
        for k in 0..nz {
            mixing[k] = (0.5 / PRANDTL * inverse) * (k0[k] + k1[k]);
        }
        for k in 0..clear {
            mass[k] *= area[k];
            mixing[k] *= area[k];
        }
        flux(out_t, mass, mixing, stencil(&self.from.t));
        flux(out_q, mass, mixing, stencil(&self.from.q));

        // Vertical wind: between two of these faces, one above the other.
        mass2[0] = 0.0;
        mixing2[0] = 0.0;
        {
            let (m, x) = (&mut mass2[1..], &mut mixing2[1..]);
            let ((m0, m1), (x0, x1)) = ((&mass[..nz - 1], &mass[1..]), (&mixing[..nz - 1], &mixing[1..]));
            for k in 0..nz - 1 {
                m[k] = 0.5 * (m0[k] + m1[k]);
                x[k] = (0.5 * PRANDTL) * (x0[k] + x1[k]);
            }
        }
        flux(out_w, mass2, mixing2, stencil(&self.from.w));

        // Wind along the face: shared with the neighbour on the west (or south).
        let (n0, n1) = (go(0, -1), go(1, -1));
        let (vel2, area2) = (self.column(through.0, n1), self.column(through.1, n1));
        blend(mass, 0.5, vel, area, vel2, area2, clear);
        let (k2, k3) = (self.column(self.viscosity, n0), self.column(self.viscosity, n1));
        for k in 0..nz {
            mixing[k] = (0.25 * inverse) * (k0[k] + k1[k] + k2[k] + k3[k]);
        }
        for k in 0..clear {
            mixing[k] *= 0.5 * (area[k] + area2[k]);
        }
        flux(out_along, mass, mixing, stencil(along.0));

        // Wind through the face: at the centre of the cell.
        let here = go(0, 0);
        let (vel0, area0) = (self.column(through.0, here), self.column(through.1, here));
        blend(mass, 0.5, vel, area, vel0, area0, clear);
        for k in 0..nz {
            mixing[k] = k0[k] * inverse;
        }
        for k in 0..clear {
            mixing[k] *= 0.5 * (area[k] + area0[k]);
        }
        flux(out_through, mass, mixing, stencil(through.0));
    }

    /// Net flow out of each cell of a column, 1/s. Close to zero, but not exactly between two projections.
    #[inline(always)]
    fn outflow(&self, at: Place, through: &mut [f32], out: &mut [f32]) {
        let g = self.grid;
        let nz = g.nz;
        let (c, e, n) = (at.at(0, 0), at.at(1, 0), at.at(0, 1));
        let clear = self.open.clear[c] as usize;
        let (u0, u1) = (self.column(&self.from.u, c), self.column(&self.from.u, e));
        let (v0, v1) = (self.column(&self.from.v, c), self.column(&self.from.v, n));
        let (w, bottom) = (self.column(&self.from.w, c), self.column(&self.open.bottom, c));
        let (rhof, thin) = (&g.rhof[..nz], &g.thin[..nz]);
        let inverse = 1.0 / g.dx;
        let (through, out) = (&mut through[..nz + 1], &mut out[..nz]);
        for k in 0..nz {
            through[k] = w[k] * rhof[k];
        }
        for k in 0..clear {
            through[k] *= bottom[k];
        }
        through[nz] = 0.0;
        for k in 0..nz {
            out[k] = (u1[k] - u0[k] + v1[k] - v0[k]) * inverse;
        }
        let (w0, w1) = (self.column(&self.open.west, c), self.column(&self.open.west, e));
        let (s0, s1) = (self.column(&self.open.south, c), self.column(&self.open.south, n));
        for k in 0..clear {
            out[k] = (u1[k] * w1[k] - u0[k] * w0[k] + v1[k] * s1[k] - v0[k] * s0[k]) * inverse;
        }
        let (below, above) = (&through[..nz], &through[1..nz + 1]);
        for k in 0..nz {
            out[k] += (above[k] - below[k]) * thin[k];
        }
    }

    /// What crosses the horizontal faces between two columns' worth of air: movement, then mixing.
    #[inline(always)]
    fn rising(
        &self,
        c: usize,
        other: usize,
        easier: f32,
        clear: usize,
        mass: &mut [f32],
        mixing: &mut [f32],
    ) {
        let g = self.grid;
        let nz = g.nz;
        let (w0, w1) = (self.column(&self.from.w, c), self.column(&self.from.w, other));
        let (a0, a1) = (self.column(&self.open.bottom, c), self.column(&self.open.bottom, other));
        let (k0, k1) = (self.column(self.viscosity, c), self.column(self.viscosity, other));
        blend(&mut mass[..nz], 0.5, w0, a0, w1, a1, clear);
        mixing[0] = 0.0;
        {
            let (mixing, across) = (&mut mixing[1..nz], &g.across[1..nz]);
            let ((b0, b1), (t0, t1)) = ((&k0[..nz - 1], &k1[..nz - 1]), (&k0[1..], &k1[1..]));
            for k in 0..nz - 1 {
                mixing[k] = (0.25 * easier * self.upright) * (b0[k] + b1[k] + t0[k] + t1[k]) * across[k];
            }
        }
        for k in 1..clear.min(nz) {
            mixing[k] *= 0.5 * (a0[k] + a1[k]);
        }
    }

    /// Fluxes through horizontal faces; `out[k]` is the face below cell `k`, times its density.
    #[inline(always)]
    fn upwards(&self, q: &[f32], mass: &[f32], mixing: &[f32], padded: &mut [f32], out: &mut [f32]) {
        let nz = self.grid.nz;
        padded[..3].fill(q[0]);
        padded[3..nz + 3].copy_from_slice(q);
        padded[nz + 3..].fill(q[nz - 1]);
        let six: [&[f32]; 6] = std::array::from_fn(|s| &padded[s..s + nz]);
        flux(&mut out[..nz], &mass[..nz], &mixing[..nz], six);
        let rhof = &self.grid.rhof[..nz];
        for (out, rhof) in out[..nz].iter_mut().zip(rhof) {
            *out *= rhof;
        }
        out[0] = 0.0;
        out[nz] = 0.0;
    }

    /// Sinking of the whole air mass brings down what is above.
    #[inline(always)]
    fn sink(&self, gain: &mut [f32], x: &[f32], added: Option<&[f32]>) {
        let Some(slow) = &self.background.slow else { return };
        let nz = self.grid.nz;
        for k in 0..nz - 1 {
            gain[k] += slow.sinking[k] * (x[k + 1] - x[k]) * self.grid.across[k + 1];
        }
        if let Some(added) = added {
            for (gain, added) in gain.iter_mut().zip(added) {
                *gain += added;
            }
        }
    }

    /// Cells cut by the ground can hold so little air that it is replaced too often for the time
    /// step. They move forward by less than the others. Air that has settled there is not affected.
    #[inline(always)]
    fn hold_back(&self, gain: &mut [f32], c: usize, other: usize) {
        if !(self.hasty[c] || self.hasty[other]) {
            return;
        }
        let clear = self.open.clear[c].max(self.open.clear[other]) as usize;
        let of = |c: usize, k: usize| if self.hasty[c] { self.share[c * self.grid.nz + k] } else { 1.0 };
        for (k, gain) in gain[..clear].iter_mut().enumerate() {
            *gain *= of(c, k).min(of(other, k));
        }
    }

    /// Advances a square of columns. `to` holds u, v, w, t and q.
    #[inline(always)]
    fn tile(&self, across: Range<usize>, along: Range<usize>, to: [Columns; 5]) {
        let (g, open, bg) = (self.grid, self.open, self.background);
        let (n, nz, dt) = (g.n, g.nz, self.dt);
        let inverse = 1.0 / g.dx;
        let mut b = Bench::new(across.len(), nz);
        for (own, i) in across.clone().enumerate() {
            let at = Place { n, i, j: (along.start + n - 1) % n };
            let room = [&mut b.mass[..], &mut b.mixing[..], &mut b.mass2[..], &mut b.mixing2[..]];
            self.sideways(at, true, columns(&mut b.north, own, nz), room);
            self.outflow(at, &mut b.vertical, part_mut(&mut b.out, own + 1, nz));
        }
        for j in along {
            std::mem::swap(&mut b.south, &mut b.north);
            std::mem::swap(&mut b.out_south, &mut b.out);
            let before = (across.start + n - 1) % n;
            for (own, i) in std::iter::once(before).chain(across.clone()).enumerate() {
                self.outflow(Place { n, i, j }, &mut b.vertical, part_mut(&mut b.out, own, nz));
            }
            let room = [&mut b.mass[..], &mut b.mixing[..], &mut b.mass2[..], &mut b.mixing2[..]];
            self.sideways(Place { n, i: before, j }, false, columns(&mut b.east, 0, nz), room);
            for (i, x) in across.clone().enumerate() {
                let at = Place { n, i: x, j };
                let c = at.at(0, 0);
                let (west, south) = (at.at(-1, 0), at.at(0, -1));
                std::mem::swap(&mut b.west, &mut b.east);
                let room = [&mut b.mass[..], &mut b.mixing[..], &mut b.mass2[..], &mut b.mixing2[..]];
                self.sideways(at, false, columns(&mut b.east, 0, nz), room);
                let room = [&mut b.mass[..], &mut b.mixing[..], &mut b.mass2[..], &mut b.mixing2[..]];
                self.sideways(at, true, columns(&mut b.north, i, nz), room);
                // SAFETY: tiles don't overlap, so this column is written here only.
                let [to_u, to_v, to_w, to_t, to_q] = unsafe { to.map(|field| field.write(c)) };

                let clear = open.clear[c] as usize;
                let first = open.first[c] as usize;
                let volume = self.column(&open.volume, c);
                let bottom = self.column(&open.bottom, c);
                let p = self.column(self.p, c);
                let out = part(&b.out, i + 1, nz);
                let up = |bottom: &[f32], k: usize| if k + 1 < nz { bottom[k + 1] } else { 1.0 };

                // Temperature and water.
                self.rising(c, c, 1.0 / PRANDTL, clear, &mut b.mass, &mut b.mixing);
                for water in [false, true] {
                    let which = if water { 4 } else { 3 };
                    let (from, base, to, pull) = if water {
                        (&self.from.q, &self.base.q, &mut *to_q, &self.pull.add[3])
                    } else {
                        (&self.from.t, &self.base.t, &mut *to_t, &self.pull.add[2])
                    };
                    let x = self.column(from, c);
                    self.upwards(x, &b.mass, &b.mixing, &mut b.padded, &mut b.vertical);
                    let sums = [
                        &b.west[which],
                        &b.east[which],
                        part(&b.south[which], i, nz),
                        part(&b.north[which], i, nz),
                    ];
                    gather(&mut b.gain, sums, &b.vertical, inverse, g);
                    add_product(&mut b.gain, 1.0, x, out);
                    let given =
                        if water { self.ground.moisture[c] } else { self.ground.heat[c] / HEAT_CAPACITY };
                    for k in first..clear {
                        let given = given * (up(bottom, k) - bottom[k]) * g.thin[k];
                        b.gain[k] = (b.gain[k] + given) / volume[k].max(0.1);
                    }
                    let added = bg.slow.as_ref().map(|s| if water { &s.moistening } else { &s.warming });
                    self.sink(&mut b.gain, x, added.map(|a| &a[..]));
                    self.hold_back(&mut b.gain, c, c);
                    advance(to, self.column(base, c), dt, &b.gain, &self.pull.keep, pull);
                }

                // Eastward and northward wind.
                for north in [false, true] {
                    let (which, other) = if north { (1, south) } else { (0, west) };
                    let wind = self.column(if north { &self.from.v } else { &self.from.u }, c);
                    self.rising(c, other, 1.0, clear, &mut b.mass, &mut b.mixing);
                    self.upwards(wind, &b.mass, &b.mixing, &mut b.padded, &mut b.vertical);
                    let sums = [
                        &b.west[which],
                        &b.east[which],
                        part(&b.south[which], i, nz),
                        part(&b.north[which], i, nz),
                    ];
                    gather(&mut b.gain, sums, &b.vertical, inverse, g);
                    let beside = if north { part(&b.out_south, i + 1, nz) } else { part(&b.out, i, nz) };
                    add_product(&mut b.gain, 0.5, wind, out);
                    add_product(&mut b.gain, 0.5, wind, beside);
                    let (volume2, bottom2) =
                        (self.column(&open.volume, other), self.column(&open.bottom, other));
                    let exchange = 0.5 * (self.ground.exchange[c] + self.ground.exchange[other]);
                    for k in 0..clear {
                        let ground = 0.5 * (up(bottom, k) + up(bottom2, k) - bottom[k] - bottom2[k]);
                        let v = (0.5 * (volume[k] + volume2[k])).max(0.1);
                        b.gain[k] = (b.gain[k] - exchange * ground * wind[k] / g.dz[k]) / v;
                    }
                    // The other wind component, averaged around this face, turned by the earth.
                    let cross = if north { &self.from.u } else { &self.from.v };
                    let corners = if north {
                        [c, at.at(1, 0), south, at.at(1, -1)]
                    } else {
                        [c, at.at(0, 1), west, at.at(-1, 1)]
                    };
                    let around = corners.map(|m| self.column(cross, m));
                    let (calm, turn) = if north { (&bg.u, -bg.coriolis) } else { (&bg.v, bg.coriolis) };
                    force(&mut b.gain, turn, around, calm, p, self.column(self.p, other), inverse);
                    self.sink(&mut b.gain, wind, None);
                    self.hold_back(&mut b.gain, c, other);
                    let (to, base, pull) = if north {
                        (&mut *to_v, &self.base.v, &self.pull.add[1])
                    } else {
                        (&mut *to_u, &self.base.u, &self.pull.add[0])
                    };
                    advance(to, self.column(base, c), dt, &b.gain, &self.pull.keep, pull);
                }

                // Vertical wind, on the faces below each cell.
                let w = self.column(&self.from.w, c);
                // Fluxes at the centres of cells: `vertical[k]` is at the centre of cell k - 1.
                let viscosity = self.column(self.viscosity, c);
                b.padded[..2].fill(w[0]);
                b.padded[2..nz + 2].copy_from_slice(w);
                b.padded[nz + 2..].fill(0.0);
                {
                    let above = &b.padded[3..nz + 3];
                    let (mass, mixing, dz) = (&mut b.mass[..nz], &mut b.mixing[..nz], &g.dz[..nz]);
                    for k in 0..nz {
                        mass[k] = 0.5 * (w[k] + above[k]);
                        mixing[k] = self.upright * viscosity[k] / dz[k];
                    }
                    for k in 0..clear {
                        let (a0, a1) = (bottom[k], if k + 1 < nz { bottom[k + 1] } else { 0.0 });
                        mass[k] = 0.5 * (w[k] * a0 + above[k] * a1);
                        mixing[k] *= 0.5 * (a0 + a1);
                    }
                }
                let six: [&[f32]; 6] = std::array::from_fn(|s| &b.padded[s..s + nz]);
                flux(&mut b.vertical[..nz], &b.mass[..nz], &b.mixing[..nz], six);
                for (v, rho) in b.vertical[..nz].iter_mut().zip(&g.rho[..nz]) {
                    *v *= rho;
                }
                self.vapour.buoyancy(
                    self.column(&self.from.t, c),
                    self.column(&self.from.q, c),
                    &mut b.rises,
                );
                if !self.weight.is_empty() {
                    for (rises, weight) in b.rises.iter_mut().zip(self.column(self.weight, c)) {
                        *rises -= REFERENCE * weight;
                    }
                }
                b.gain[0] = 0.0;
                {
                    let (e, no) = (&b.east[2][1..nz], &part(&b.north[2], i, nz)[1..]);
                    let (we, so) = (&b.west[2][1..nz], &part(&b.south[2], i, nz)[1..]);
                    // Everything from here on pairs a cell with the one below it.
                    let len = nz - 1;
                    let (f0, f1) = (&b.vertical[..len], &b.vertical[1..nz]);
                    let (thin, across) = (&g.thin_face[1..nz], &g.across[1..nz]);
                    let (o0, o1) = (&out[..len], &out[1..nz]);
                    let (gain, own) = (&mut b.gain[1..nz], &w[1..]);
                    for k in 0..len {
                        gain[k] = (0.5 * own[k]).mul_add(
                            o0[k] + o1[k],
                            -((e[k] - we[k] + no[k] - so[k]) * inverse + (f1[k] - f0[k]) * thin[k]),
                        );
                    }
                    for k in 1..clear {
                        gain[k - 1] /= (0.5 * (volume[k] + volume[k - 1])).max(0.1);
                    }
                    let (r0, r1) = (&b.rises[..len], &b.rises[1..nz]);
                    let (p0, p1) = (&p[..len], &p[1..nz]);
                    for k in 0..len {
                        let lift = (0.5 * GRAVITY / REFERENCE) * (r0[k] + r1[k]);
                        gain[k] += lift - (p1[k] - p0[k]) * across[k];
                    }
                }
                if self.hasty[c] {
                    let share = self.column(self.share, c);
                    for k in 1..nz {
                        b.gain[k] *= share[k].min(share[k - 1]);
                    }
                }
                let (base, keep) = (self.column(&self.base.w, c), &self.pull.keep[..nz]);
                for k in 0..nz {
                    to_w[k] = (base[k] + dt * b.gain[k]) * keep[k];
                }
                to_w[0] = 0.0;
            }
        }
    }
}

fast! {
    fn run_tile(stage: &Stage, across: Range<usize>, along: Range<usize>, to: [Columns; 5]) =
        stage.tile(across, along, to);
}

#[inline(always)]
fn add_product(to: &mut [f32], scale: f32, a: &[f32], b: &[f32]) {
    let (a, b) = (&a[..to.len()], &b[..to.len()]);
    for (k, to) in to.iter_mut().enumerate() {
        *to = (scale * a[k]).mul_add(b[k], *to);
    }
}

/// One column of each of the arrays of fluxes.
#[inline(always)]
fn columns(of: &mut [Vec<f32>; 5], c: usize, nz: usize) -> [&mut [f32]; 5] {
    of.each_mut().map(|f| part_mut(f, c, nz))
}

/// One time step for a column, with the pull of the sponge.
#[inline(always)]
fn advance(to: &mut [f32], base: &[f32], dt: f32, gain: &[f32], keep: &[f32], add: &[f32]) {
    let len = to.len();
    let (base, gain, keep, add) = (&base[..len], &gain[..len], &keep[..len], &add[..len]);
    for k in 0..len {
        to[k] = dt.mul_add(gain[k], base[k]).mul_add(keep[k], add[k]);
    }
}

/// Adds the turning of the earth and the push of the pressure.
#[inline(always)]
fn force(
    gain: &mut [f32],
    turn: f32,
    around: [&[f32]; 4],
    calm: &[f32],
    p0: &[f32],
    p1: &[f32],
    inverse: f32,
) {
    let len = gain.len();
    let [a, b, c, d] = around.map(|x| &x[..len]);
    let (calm, p0, p1) = (&calm[..len], &p0[..len], &p1[..len]);
    for k in 0..len {
        gain[k] += turn * (0.25 * (a[k] + b[k] + c[k] + d[k]) - calm[k]) - (p0[k] - p1[k]) * inverse;
    }
}

/// Turns fluxes through the six sides of each cell into a rate of change.
#[inline(always)]
fn gather(gain: &mut [f32], sides: [&[f32]; 4], vertical: &[f32], inverse: f32, g: &Grid) {
    let nz = gain.len();
    let [w, e, s, n] = sides.map(|x| &x[..nz]);
    let (below, above) = (&vertical[..nz], &vertical[1..nz + 1]);
    let thin = &g.thin[..nz];
    for k in 0..nz {
        gain[k] = -(e[k] - w[k] + n[k] - s[k]) * inverse - (above[k] - below[k]) * thin[k];
    }
}

/// Does work that computes little, but reads and writes the whole air: on a single thread if there is one, or else on
/// all. Several threads would crowd the memory, so that others get to it up to fifteen times as slowly, and pictures of
/// the game come late.
pub(super) fn alone(single: &Option<Arc<ThreadPool>>, work: impl FnOnce() + Send) {
    match single {
        Some(pool) => pool.install(work),
        None => work(),
    }
}

impl Flow {
    pub fn new(grid: Grid, open: Openings, background: Background, ground: Ground) -> Self {
        let (cells, nz) = (grid.cells(), grid.nz);
        let mut now = Fields::zero(cells);
        for (field, profile) in [
            (&mut now.u, &background.u),
            (&mut now.v, &background.v),
            (&mut now.t, &background.t),
            (&mut now.q, &background.q),
        ] {
            field.par_chunks_mut(nz).for_each(|column| column.copy_from_slice(profile));
        }
        let pressure = Pressure::new(&grid, &open);
        let vapour = Vapour::new(&grid, &background.t, &background.q, background.pressure);
        let mut flow = Self {
            hasty: vec![false; grid.n * grid.n],
            share: vec![1.0; cells],
            vapour,
            first: now.clone(),
            second: now.clone(),
            now,
            background,
            ground,
            viscosity: vec![0.0; cells],
            time: 0.0,
            gusts: 0.0,
            wide: false,
            weight: Vec::new(),
            single: None,
            p: vec![0.0; cells],
            pressure,
            grid,
            open,
        };
        fill(&flow.grid, &flow.open, &mut flow.now);
        flow.project(1.0, 4);
        flow.p.fill(0.0);
        flow
    }

    /// Makes it one of cells kilometres wide, that reach so high that clouds turn to ice.
    pub fn widen(&mut self) {
        let b = &self.background;
        self.wide = true;
        self.vapour = Vapour::icy(&self.grid, &b.t, &b.q, b.pressure);
    }

    /// Puts other ground under the same air. The width of the cells may change slightly too.
    pub fn reshape(&mut self, dx: f32, open: Openings) {
        self.grid.dx = dx;
        self.pressure = Pressure::new(&self.grid, &open);
        self.open = open;
        fill(&self.grid, &self.open, &mut self.now);
    }

    /// The same air on a grid with cells half as wide, and any levels.
    pub fn refined(&self, grid: Grid, open: Openings, background: Background, ground: Ground) -> Self {
        let mut flow = Self::new(grid, open, background, ground);
        let (coarse, g) = (&self.grid, &flow.grid);
        let (n, nz, m) = (g.n, g.nz, coarse.n);
        assert_eq!(n, 2 * m);
        // For each new level, the old one below it and how far it is towards the next.
        let between = |old: &[f32], z: f32| {
            let k = old.partition_point(|&a| a <= z).clamp(1, old.len() - 1) - 1;
            (k, ((z - old[k]) / (old[k + 1] - old[k])).clamp(0.0, 1.0))
        };
        let centres: Vec<_> = g.centres.iter().map(|&z| between(&coarse.centres, z)).collect();
        let old_faces = &coarse.faces[..coarse.nz];
        let faces: Vec<_> = g.faces[..nz].iter().map(|&z| between(old_faces, z)).collect();
        let resample =
            |to: &mut [f32], from: &[f32], on_west: bool, on_south: bool, levels: &[(usize, f32)]| {
                to.par_chunks_mut(nz).enumerate().for_each(|(c, to)| {
                    // Faces fall on old faces or halfway; centres a quarter of the way.
                    let near = |a: usize, on_face: bool| {
                        let (old, second) = (a / 2, a % 2 == 1);
                        match (on_face, second) {
                            (true, false) => (old, old, 0.0),
                            (true, true) => (old, (old + 1) % m, 0.5),
                            (false, false) => (old, (old + m - 1) % m, 0.25),
                            (false, true) => (old, (old + 1) % m, 0.25),
                        }
                    };
                    let ((i0, i1, x), (j0, j1, y)) = (near(c % n, on_west), near(c / n, on_south));
                    for (to, &(k, z)) in to.iter_mut().zip(levels) {
                        let at = |i: usize, j: usize| {
                            let a = (j * m + i) * coarse.nz + k;
                            from[a] * (1.0 - z) + from[a + 1] * z
                        };
                        let south = at(i0, j0) * (1.0 - x) + at(i1, j0) * x;
                        let north = at(i0, j1) * (1.0 - x) + at(i1, j1) * x;
                        *to = south * (1.0 - y) + north * y;
                    }
                });
            };
        resample(&mut flow.now.u, &self.now.u, true, false, &centres);
        resample(&mut flow.now.v, &self.now.v, false, true, &centres);
        resample(&mut flow.now.w, &self.now.w, false, false, &faces);
        resample(&mut flow.now.t, &self.now.t, false, false, &centres);
        resample(&mut flow.now.q, &self.now.q, false, false, &centres);
        flow.time = self.time;
        flow.gusts = self.gusts;
        fill(&flow.grid, &flow.open, &mut flow.now);
        flow.project(1.0, 4);
        flow.p.fill(0.0);
        flow.settle();
        flow
    }

    /// The same air on a grid with cells twice as wide, and any levels.
    pub fn coarser(&self, grid: Grid, open: Openings, background: Background, ground: Ground) -> Self {
        let mut flow = Self::new(grid, open, background, ground);
        let (fine, g) = (&self.grid, &flow.grid);
        let (n, nz, m) = (g.n, g.nz, fine.n);
        assert_eq!(m, 2 * n);
        // For each new level, the old one below it and how far it is towards the next.
        let between = |old: &[f32], z: f32| {
            let k = old.partition_point(|&a| a <= z).clamp(1, old.len() - 1) - 1;
            (k, ((z - old[k]) / (old[k + 1] - old[k])).clamp(0.0, 1.0))
        };
        let centres: Vec<_> = g.centres.iter().map(|&z| between(&fine.centres, z)).collect();
        let faces: Vec<_> = g.faces[..nz].iter().map(|&z| between(&fine.faces[..fine.nz], z)).collect();
        // The average of the old columns that a new one stands for, or of those along its west or south face.
        let average = |to: &mut [f32], from: &[f32], [wide, long]: [usize; 2], levels: &[(usize, f32)]| {
            to.par_chunks_mut(nz).enumerate().for_each(|(c, to)| {
                let (i, j) = (2 * (c % n), 2 * (c / n));
                for (to, &(k, z)) in to.iter_mut().zip(levels) {
                    let at = |a: usize| {
                        let a = ((j + a / wide) * m + i + a % wide) * fine.nz + k;
                        from[a] * (1.0 - z) + from[a + 1] * z
                    };
                    *to = (0..wide * long).map(at).sum::<f32>() / (wide * long) as f32;
                }
            });
        };
        average(&mut flow.now.u, &self.now.u, [1, 2], &centres);
        average(&mut flow.now.v, &self.now.v, [2, 1], &centres);
        average(&mut flow.now.w, &self.now.w, [2, 2], &faces);
        average(&mut flow.now.t, &self.now.t, [2, 2], &centres);
        average(&mut flow.now.q, &self.now.q, [2, 2], &centres);
        flow.time = self.time;
        flow.gusts = self.gusts;
        fill(&flow.grid, &flow.open, &mut flow.now);
        flow.project(1.0, 4);
        flow.p.fill(0.0);
        flow.settle();
        flow
    }

    /// The air far around has become `next`. The wind changes with it everywhere, as the pressure that drives it does.
    /// Temperature and water do so at levels where `above` is 1. The averages of whole levels then go a part of the way
    /// that is left to those of `next`: `drawn` in each level, and `together` for what the others have in common.
    pub fn carry(&mut self, next: Background, above: &[f32], drawn: f32, together: f32) {
        let nz = self.grid.nz;
        let mean = |field: &[f32]| -> Vec<f32> {
            let first = &self.open.first;
            let (sums, counts) = field
                .par_chunks(nz)
                .zip(first)
                .fold(
                    || (vec![0.0f64; nz], vec![0u32; nz]),
                    |(mut sums, mut counts), (column, first)| {
                        for k in *first as usize..nz {
                            sums[k] += column[k] as f64;
                            counts[k] += 1;
                        }
                        (sums, counts)
                    },
                )
                .reduce(
                    || (vec![0.0; nz], vec![0; nz]),
                    |(mut a, mut n), (b, m)| {
                        a.iter_mut().zip(b).for_each(|(a, b)| *a += b);
                        n.iter_mut().zip(m).for_each(|(n, m)| *n += m);
                        (a, n)
                    },
                );
            sums.iter().zip(counts).map(|(s, n)| (s / n.max(1) as f64) as f32).collect()
        };
        let (now, old) = (&self.now, &self.background);
        let fields = [
            (&now.u, &old.u, &next.u),
            (&now.v, &old.v, &next.v),
            (&now.t, &old.t, &next.t),
            (&now.q, &old.q, &next.q),
        ];
        let gains: Vec<Vec<f32>> = fields
            .into_iter()
            .enumerate()
            .map(|(which, (field, old, next))| {
                let moved = |k: usize| (next[k] - old[k]) * if which < 2 { 1.0 } else { above[k] };
                if drawn <= 0.0 {
                    return (0..nz).map(moved).collect();
                }
                let mean = mean(field);
                let left: Vec<f32> = (0..nz).map(|k| next[k] - mean[k] - moved(k)).collect();
                let lowest = self.open.first.iter().copied().min().unwrap_or(0) as usize;
                let mass = |k: usize| (1.0 - above[k]) * self.grid.rho[k] * self.grid.dz[k];
                let low: f32 = (lowest..nz).map(mass).sum();
                let shared = (lowest..nz).map(|k| left[k] * mass(k)).sum::<f32>() / low.max(1.0);
                (0..nz)
                    .map(|k| {
                        let shared = shared * (1.0 - above[k]);
                        moved(k) + (left[k] - shared) * drawn + shared * together
                    })
                    .collect()
            })
            .collect();
        let now = &mut self.now;
        for (field, gain) in [&mut now.u, &mut now.v, &mut now.t, &mut now.q].into_iter().zip(&gains) {
            if gain.iter().any(|g| *g != 0.0) {
                field.par_chunks_mut(nz).for_each(|column| {
                    column.iter_mut().zip(gain).for_each(|(value, gain)| *value += gain);
                });
            }
        }
        // The pressure stays that which saturation was worked out for: a few hPa change it by less than a percent.
        let b = &mut self.background;
        (b.u, b.v, b.t, b.q) = (next.u, next.v, next.t, next.q);
    }

    /// Heat, W/m², and water, kg/m² each second, that the ground of column `c` gives to the air above it under some
    /// sunlight and a sky as `open` as `clouds::opens` says, for the moisture of the soil and the temperature of the sea, °C.
    pub fn given(
        &self,
        c: usize,
        cover: &Cover,
        [sunlight, open]: [f32; 2],
        soil: f32,
        sea: f32,
    ) -> [f32; 2] {
        let (g, now) = (&self.grid, &self.now);
        let at = c * g.nz + (self.open.first[c] as usize).min(g.nz - 1);
        let k = at - c * g.nz;
        let air = (REFERENCE + now.t[at]) * self.vapour.exner[k] - 273.15;
        let land = cover.gives(sunlight, open, soil, air);
        if cover.water <= 0.0 {
            return land;
        }
        let wind = now.u[at].hypot(now.v[at]);
        let water = sea_gives(sea, g.rho[k], wind, air, now.q[at], self.vapour.pressure[k]);
        [0, 1].map(|i| land[i] + (water[i] - land[i]) * cover.water)
    }

    /// Advances by one time step and returns its length in seconds.
    pub fn step(&mut self) -> f32 {
        let dt = self.mix();
        self.go(dt, 1);
        dt
    }

    /// Lets the pressure find its balance, in steps so short that the air hardly moves. Without the pressure that
    /// carries it, cold air would fall during the first long step.
    pub fn settle(&mut self) {
        for _ in 0..3 {
            let dt = self.mix().min(1.0);
            self.go(dt, 4);
        }
    }

    fn go(&mut self, dt: f32, cycles: usize) {
        self.rub();
        self.stage(0, dt / 3.0);
        self.stage(1, dt / 2.0);
        self.stage(2, dt);
        std::mem::swap(&mut self.now, &mut self.first);
        // Cells of a whole country have no sharp edges.
        alone(&self.single.clone(), || {
            if !self.wide {
                drag(&self.grid, &self.open, &mut self.now, dt);
            }
            self.project(dt, cycles);
        });
        self.time += dt as f64;
    }

    fn stage(&mut self, number: usize, dt: f32) {
        let (from, to) = match number {
            0 => (&self.now, &mut self.first),
            1 => (&self.first, &mut self.second),
            _ => (&self.second, &mut self.first),
        };
        let stage = Stage {
            grid: &self.grid,
            open: &self.open,
            base: &self.now,
            from,
            p: &self.p,
            viscosity: &self.viscosity,
            background: &self.background,
            vapour: &self.vapour,
            ground: &self.ground,
            weight: &self.weight,
            hasty: &self.hasty,
            share: &self.share,
            pull: Pull::new(&self.background, dt),
            upright: if self.wide { 0.0 } else { 1.0 },
            dt,
        };
        let (n, nz) = (self.grid.n, self.grid.nz);
        let fields = to.each().map(|field| Columns::new(field, nz));
        let tiles = n.div_ceil(TILE);
        (0..tiles * tiles).into_par_iter().for_each(|tile| {
            let range = |a: usize| a * TILE..((a + 1) * TILE).min(n);
            run_tile(&stage, range(tile % tiles), range(tile / tiles), fields);
        });
        fill(&self.grid, &self.open, to);
    }

    /// Removes the part of the wind that would pile air up, and updates the pressure.
    fn project(&mut self, dt: f32, cycles: usize) {
        let (g, open, now) = (&self.grid, &self.open, &self.now);
        let (n, nz) = (g.n, g.nz);
        self.pressure.rhs().par_chunks_mut(nz).enumerate().for_each(|(c, rhs)| gap(g, open, now, c, rhs));
        self.pressure.solve(cycles);
        let q = self.pressure.solution();
        let now = &mut self.now;
        (
            now.u.par_chunks_mut(nz),
            now.v.par_chunks_mut(nz),
            now.w.par_chunks_mut(nz),
            self.p.par_chunks_mut(nz),
        )
            .into_par_iter()
            .enumerate()
            .for_each(|(c, (u, v, w, p))| {
                let at = Place { n, i: c % n, j: c / n };
                let around = [c, at.at(-1, 0), at.at(0, -1)].map(|c| part(q, c, nz));
                correct(g, around, 1.0 / dt, u, v, w, p);
            });
        fill(&self.grid, &self.open, now);
    }

    /// Net outflow of the worst cell, 1/s. Should stay far below the rates at which the air turns.
    pub fn worst_outflow(&self) -> f32 {
        let (g, open, now) = (&self.grid, &self.open, &self.now);
        let (n, nz) = (g.n, g.nz);
        (0..n * n)
            .into_par_iter()
            .map(|c| {
                let at = Place { n, i: c % n, j: c / n };
                let (e, no) = (at.at(1, 0), at.at(0, 1));
                let through = |f: &[f32], o: &[f32], c: usize, k: usize| f[c * nz + k] * o[c * nz + k];
                (0..nz)
                    .map(|k| {
                        let top = if k + 1 < nz {
                            through(&now.w, &open.bottom, c, k + 1) * g.rhof[k + 1]
                        } else {
                            0.0
                        };
                        let out = (through(&now.u, &open.west, e, k) - through(&now.u, &open.west, c, k)
                            + through(&now.v, &open.south, no, k)
                            - through(&now.v, &open.south, c, k))
                            / g.dx
                            + (top - through(&now.w, &open.bottom, c, k) * g.rhof[k]) / (g.rho[k] * g.dz[k]);
                        out.abs()
                    })
                    .fold(0.0, f32::max)
            })
            .reduce(|| 0.0, f32::max)
    }

    /// Viscosity from how the air is being deformed. Returns the time step that suits this air.
    fn mix(&mut self) -> f32 {
        let (g, open, now) = (&self.grid, &self.open, &self.now);
        let nz = g.nz;
        let square: Vec<f32> =
            g.dz.iter().map(|dz| 1.0 / (SMAGORINSKY * (g.dx * g.dx * dz).cbrt()).powi(2)).collect();
        let wide = self.wide.then(|| (WIDE_MIXING * g.dx).powi(2));
        let deform = Deform { grid: g, open, now, vapour: &self.vapour, square: &square, wide };
        // How often the air of a cell is replaced, 1/s: the worst one in open air, and beside the ground.
        let rates: Vec<[f32; 2]> = (self.viscosity.par_chunks_mut(nz), self.share.par_chunks_mut(nz))
            .into_par_iter()
            .enumerate()
            .map_init(|| Room::new(nz), |room, (c, (out, share))| stir(&deform, c, room, out, share))
            .collect();
        let free = rates.par_iter().map(|r| r[0]).reduce(|| 1e-3, f32::max);
        let mut cut: Vec<f32> = rates.iter().map(|r| r[1]).collect();
        let worst = cut.par_iter().copied().reduce(|| 0.0, f32::max);
        // All but a few cut cells keep up with the open air.
        let at = cut.len() - 1 - cut.len() / 200;
        let usual = *cut.select_nth_unstable_by(at, f32::total_cmp).1;
        let rate = free.max(usual).max(SHORTEST * worst);
        (self.hasty.par_iter_mut(), self.share.par_chunks_mut(nz), &rates, &open.clear)
            .into_par_iter()
            .for_each(|(hasty, share, own, clear)| {
                *hasty = own[1] > rate;
                if *hasty {
                    // `stir` left there the rate of the cells beside the ground.
                    let (cut, free) = share.split_at_mut((*clear as usize).min(nz));
                    cut.iter_mut().for_each(|s| *s = (rate / s.max(1e-6)).min(1.0));
                    free.fill(1.0);
                }
            });
        if !self.wide {
            return (COURANT / rate).min(LONGEST_STEP);
        }
        (COURANT / rate).min(LONGEST_WIDE_STEP).min(SWINGS / self.swings())
    }

    /// The fastest that air pushed up or down anywhere swings back, radians for each second.
    fn swings(&self) -> f32 {
        let (now, across, nz) = (&self.now, &self.grid.across, self.grid.nz);
        let steepest = (now.t.par_chunks(nz), now.q.par_chunks(nz))
            .into_par_iter()
            .map(|(t, q)| {
                let step = |k: usize| t[k] - t[k - 1] + 0.608 * REFERENCE * (q[k] - q[k - 1]);
                (1..nz).map(|k| step(k) * across[k]).fold(0.0, f32::max)
            })
            .reduce(|| 0.0, f32::max);
        (GRAVITY / REFERENCE * steepest).sqrt().max(1e-3)
    }

    /// Size of the eddies the model accounts for, by the stirring length at level `k`.
    fn stirring(&self, c: usize, k: usize) -> f32 {
        let g = &self.grid;
        let free = SMAGORINSKY * (g.dx * g.dx * g.dz[k]).cbrt();
        let near = KARMAN * (g.centres[k] - self.open.height[c]).max(0.5 * g.dz[k]);
        1.0 / (1.0 / (free * free) + 1.0 / (near * near)).sqrt()
    }

    /// Rate at which eddies hand their energy down to smaller ones, m²/s³.
    pub fn dissipation(&self, c: usize, k: usize) -> f32 {
        self.viscosity[c * self.grid.nz + k].powi(3) / self.stirring(c, k).powi(4)
    }

    /// Friction at the ground, from the wind a little above it (Monin-Obukhov similarity).
    fn rub(&mut self) {
        let (g, open, now) = (&self.grid, &self.open, &self.now);
        let (n, nz) = (g.n, g.nz);
        let (heat, roughness, gusts) = (&self.ground.heat, &self.ground.roughness, self.gusts);
        self.ground.exchange.par_iter_mut().enumerate().for_each(|(c, exchange)| {
            let at = Place { n, i: c % n, j: c / n };
            let height = open.height[c];
            let k = g.centres.partition_point(|&z| z < height + 0.4 * g.dz[0]).min(nz - 2);
            let of = |f: &[f32], c: usize| f[c * nz + k];
            let u = 0.5 * (of(&now.u, c) + of(&now.u, at.at(1, 0)));
            let v = 0.5 * (of(&now.v, c) + of(&now.v, at.at(0, 1)));
            let w = 0.5 * (now.w[c * nz + k] + now.w[c * nz + k + 1]);
            let wind = (u * u + v * v + w * w + (1.2 * gusts).powi(2)).sqrt().max(0.1);
            let z = (g.centres[k] - height).max(2.0 * roughness[c]);
            let flux = heat[c] / (g.rho[k] * HEAT_CAPACITY);
            let log = (z / roughness[c]).ln();
            let mut star = KARMAN * wind / log;
            for _ in 0..3 {
                let zeta = -KARMAN * z * GRAVITY * flux / (REFERENCE * star.powi(3).max(1e-6));
                let correction = if zeta < 0.0 {
                    let x = (1.0 - 16.0 * zeta.max(-10.0)).powf(0.25);
                    2.0 * ((1.0 + x) / 2.0).ln() + ((1.0 + x * x) / 2.0).ln() - 2.0 * x.atan()
                        + std::f32::consts::FRAC_PI_2
                } else {
                    -5.0 * zeta.min(1.0)
                };
                star = KARMAN * wind / (log - correction).max(0.3 * log);
            }
            *exchange = star * star / wind;
        });
    }
}

/// Gives cells inside the ground the values just above it, so that nearby air doesn't see zeros. So do faces that the ground
/// closes: the pressure would push on them all the same, up to three times the wind on the edge of a cliff.
fn fill(g: &Grid, open: &Openings, fields: &mut Fields) {
    let nz = g.nz;
    (
        fields.u.par_chunks_mut(nz),
        fields.v.par_chunks_mut(nz),
        fields.w.par_chunks_mut(nz),
        fields.t.par_chunks_mut(nz),
        fields.q.par_chunks_mut(nz),
    )
        .into_par_iter()
        .enumerate()
        .for_each(|(c, (u, v, w, t, q))| {
            let own = open.first[c] as usize;
            let [west, south, floor] = open.sides[c].map(|k| k as usize);
            for (x, from) in [(&mut *u, west), (&mut *v, south), (t, own), (q, own)] {
                let lowest = x[from.min(nz - 1)];
                x[..from].fill(lowest);
            }
            // At the ground, the wind follows the slope.
            let k = own.min(nz - 1);
            let along = u[k] * open.slope[c][0] + v[k] * open.slope[c][1];
            w[..floor.clamp(k + 1, nz)].fill(along.clamp(-8.0, 8.0));
            w[0] = 0.0;
        });
}

/// Faces that are less open than this are narrow.
const NARROW: f32 = 0.5;

/// All the air that comes up a slope goes over a sharp edge through the narrow openings that the grid leaves there, two or
/// three times faster than above. In nature, turbulence shares such a difference out over a few times the thickness of the
/// lowest air. So air in a narrow opening is held back by slower air above it, for `dt` seconds: the more, the thinner it
/// is and the faster. It is a force and no limit: where the ground leaves no other way, the air still goes through.
fn drag(g: &Grid, open: &Openings, fields: &mut Fields, dt: f32) {
    let nz = g.nz;
    let sides = [&open.west, &open.south, &open.bottom];
    (fields.u.par_chunks_mut(nz), fields.v.par_chunks_mut(nz), fields.w.par_chunks_mut(nz))
        .into_par_iter()
        .enumerate()
        .for_each(|(c, (u, v, w))| {
            for ((wind, side), from) in [u, v, w].into_iter().zip(sides).zip(open.sides[c]) {
                let k = from as usize;
                if k + 1 < nz && side[c * nz + k] < NARROW && wind[k].abs() > wind[k + 1].abs() {
                    let faster = wind[k] - wind[k + 1];
                    let thick = side[c * nz + k] * g.dz[k];
                    wind[k] = wind[k + 1] + faster / (1.0 + dt * faster.abs() / thick);
                }
            }
        });
}

fast! {
    fn gap(g: &Grid, open: &Openings, now: &Fields, c: usize, rhs: &mut [f32]) = net_inflow(g, open, now, c, rhs);
}

/// Air that flows into each cell of a column, kg/s, times one over a time step of 1 s.
#[inline(always)]
fn net_inflow(g: &Grid, open: &Openings, now: &Fields, c: usize, rhs: &mut [f32]) {
    let (n, nz) = (g.n, g.nz);
    let at = Place { n, i: c % n, j: c / n };
    let (e, no) = (at.at(1, 0), at.at(0, 1));
    let clear = open.clear[c] as usize;
    let of = |f, c| part(f, c, nz);
    let (u0, u1, v0, v1) = (of(&now.u, c), of(&now.u, e), of(&now.v, c), of(&now.v, no));
    let w = of(&now.w, c);
    let (rho, dz, rhof) = (&g.rho[..nz], &g.dz[..nz], &g.rhof[..nz]);
    let area = g.dx * g.dx;
    let rhs = &mut rhs[..nz];
    for k in 0..nz {
        rhs[k] = -(u1[k] - u0[k] + v1[k] - v0[k]) * g.dx * dz[k] * rho[k];
    }
    for k in 0..nz - 1 {
        rhs[k] -= w[k + 1] * rhof[k + 1] * area;
    }
    for k in 1..nz {
        rhs[k] += w[k] * rhof[k] * area;
    }
    let (w0, w1) = (of(&open.west, c), of(&open.west, e));
    let (s0, s1) = (of(&open.south, c), of(&open.south, no));
    let bottom = of(&open.bottom, c);
    for k in 0..clear {
        let sides = u1[k] * w1[k] - u0[k] * w0[k] + v1[k] * s1[k] - v0[k] * s0[k];
        let top = if k + 1 < nz { w[k + 1] * bottom[k + 1] * rhof[k + 1] } else { 0.0 };
        let below = if k > 0 { w[k] * bottom[k] * rhof[k] } else { 0.0 };
        rhs[k] = -(sides * g.dx * dz[k] * rho[k] + (top - below) * area);
    }
}

fast! {
    fn correct(g: &Grid, q: [&[f32]; 3], per_step: f32, u: &mut [f32], v: &mut [f32], w: &mut [f32], p: &mut [f32]) =
        push(g, q, per_step, u, v, w, p);
}

/// Applies the pressure found for a column, given those on its west and south.
#[inline(always)]
fn push(
    g: &Grid,
    [own, west, south]: [&[f32]; 3],
    per_step: f32,
    u: &mut [f32],
    v: &mut [f32],
    w: &mut [f32],
    p: &mut [f32],
) {
    let nz = g.nz;
    let (own, west, south) = (&own[..nz], &west[..nz], &south[..nz]);
    let (u, v, p, inverse) = (&mut u[..nz], &mut v[..nz], &mut p[..nz], 1.0 / g.dx);
    for k in 0..nz {
        u[k] -= (own[k] - west[k]) * inverse;
        v[k] -= (own[k] - south[k]) * inverse;
        p[k] += own[k] * per_step;
    }
    let (w, across, low, high) = (&mut w[1..nz], &g.across[1..nz], &own[..nz - 1], &own[1..nz]);
    for k in 0..nz - 1 {
        w[k] -= (high[k] - low[k]) * across[k];
    }
}

/// What `stir` reads.
struct Deform<'a> {
    grid: &'a Grid,
    open: &'a Openings,
    now: &'a Fields,
    vapour: &'a Vapour,
    /// One over the square of the stirring length far from the ground.
    square: &'a [f32],
    /// With cells kilometres wide, the square of the length that mixes them sideways.
    wide: Option<f32>,
}

/// The air in a column and in those around it.
struct Neighbours<'a> {
    /// Here, east, north, north-east, south, south-east.
    u: [&'a [f32]; 6],
    /// Here, north, east, north-east, west, north-west.
    v: [&'a [f32]; 6],
    /// Here, east, west, north, south.
    w: [&'a [f32]; 5],
    t: &'a [f32],
    q: &'a [f32],
    drops: &'a [f32],
    centres: &'a [f32],
    sizes: &'a [f32],
    square: &'a [f32],
    per_warmth: &'a [f32],
    per_water: &'a [f32],
    per_metre: f32,
    height: f32,
}

impl Neighbours<'_> {
    /// How fast the air is deformed sideways at level `k`, 1/s.
    #[inline(always)]
    fn sideways(&self, k: usize) -> f32 {
        let ([u0, ue, un, une, us, use_], [v0, vn, ve, vne, vw, vnw]) = (self.u, self.v);
        let (d, d4) = (self.per_metre, 0.25 * self.per_metre);
        let stretch = (ue[k] - u0[k] - vn[k] + v0[k]) * d;
        let shear = (un[k] + une[k] - us[k] - use_[k] + ve[k] + vne[k] - vw[k] - vnw[k]) * d4;
        // Storms are towers a cell or two wide, so much of what mixes them is hidden inside the cells.
        let d4 = d4 * TOWERS;
        let [_, we, ww, wn, ws] = self.w;
        let wx = (we[k] + we[k + 1] - ww[k] - ww[k + 1]) * d4;
        let wy = (wn[k] + wn[k + 1] - ws[k] - ws[k + 1]) * d4;
        (stretch * stretch + shear * shear + wx * wx + wy * wy).sqrt()
    }

    /// Smagorinsky's viscosity at level `k`, given the levels below and above it to compare.
    #[inline(always)]
    fn viscosity(&self, k: usize, down: usize, up: usize) -> f32 {
        let ([u0, ue, un, une, us, use_], [v0, vn, ve, vne, vw, vnw]) = (self.u, self.v);
        let ([w0, we, ww, wn, ws], t, q) = (self.w, self.t, self.q);
        let (d, d4, size) = (self.per_metre, 0.25 * self.per_metre, self.sizes[k]);
        let larger = |a: f32, b: f32| if a > b { a } else { b };
        let dz = 1.0 / larger(self.centres[up] - self.centres[down], size);
        let ux = (ue[k] - u0[k]) * d;
        let vy = (vn[k] - v0[k]) * d;
        let wz = (w0[k + 1] - w0[k]) / size;
        let uy = (un[k] + une[k] - us[k] - use_[k]) * d4;
        let vx = (ve[k] + vne[k] - vw[k] - vnw[k]) * d4;
        let uz = 0.5 * (u0[up] + ue[up] - u0[down] - ue[down]) * dz;
        let vz = 0.5 * (v0[up] + vn[up] - v0[down] - vn[down]) * dz;
        let wx = (we[k] + we[k + 1] - ww[k] - ww[k + 1]) * d4;
        let wy = (wn[k] + wn[k + 1] - ws[k] - ws[k + 1]) * d4;
        let shear = 2.0 * (ux * ux + vy * vy + wz * wz)
            + (uy + vx) * (uy + vx)
            + (uz + wx) * (uz + wx)
            + (vz + wy) * (vz + wy);
        // Mixing inside a cloud also condenses or evaporates water.
        let cloudy = self.drops[k] > 0.0;
        let warmth = if cloudy { self.per_warmth[k] } else { 1.0 };
        let water = if cloudy { self.per_water[k] } else { 0.608 * REFERENCE };
        let steady = warmth * (t[up] - t[down]) + water * (q[up] - q[down]);
        let stable = GRAVITY / REFERENCE * steady * dz;
        let near = KARMAN * larger(self.centres[k] - self.height, 0.5 * size);
        let l2 = 1.0 / (self.square[k] + 1.0 / (near * near));
        l2 * larger(shear - stable * (1.0 / PRANDTL), 0.0).sqrt()
    }
}

struct Room {
    drops: Vec<f32>,
    /// w with one more level, at the lid.
    w: Vec<f32>,
    rate: Vec<f32>,
}

impl Room {
    fn new(nz: usize) -> Self {
        Self { drops: vec![0.0; nz], w: vec![0.0; (nz + 1) * 5], rate: vec![0.0; nz] }
    }
}

fast! {
    fn stir(from: &Deform, c: usize, room: &mut Room, out: &mut [f32], share: &mut [f32]) -> [f32; 2] =
        from.column(c, room, out, share);
}

impl Deform<'_> {
    /// Viscosity of a column, and how often its worst cells are replaced, in open air and beside
    /// the ground. The rate of each cell stays in `share` where the ground cuts cells.
    #[inline(always)]
    fn column(&self, c: usize, room: &mut Room, out: &mut [f32], share: &mut [f32]) -> [f32; 2] {
        let (g, open, now) = (self.grid, self.open, self.now);
        let (n, nz) = (g.n, g.nz);
        let at = Place { n, i: c % n, j: c / n };
        let of = |f, di, dj| part(f, at.at(di, dj), nz);
        let u = |di, dj| of(&now.u, di, dj);
        let v = |di, dj| of(&now.v, di, dj);
        let (u0, ue, un, une, us, use_) = (u(0, 0), u(1, 0), u(0, 1), u(1, 1), u(0, -1), u(1, -1));
        let (v0, vn, ve, vne, vw, vnw) = (v(0, 0), v(0, 1), v(1, 0), v(1, 1), v(-1, 0), v(-1, 1));
        for (w, (di, dj)) in room.w.chunks_exact_mut(nz + 1).zip([(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]) {
            w[..nz].copy_from_slice(of(&now.w, di, dj));
        }
        let tall = |a: usize| &room.w[a * (nz + 1)..][..nz + 1];
        let (w0, we, ww, wn, ws) = (tall(0), tall(1), tall(2), tall(3), tall(4));
        let (t, q) = (of(&now.t, 0, 0), of(&now.q, 0, 0));
        self.vapour.cloud(t, q, &mut room.drops);
        let drops = &room.drops[..nz];
        let (height, first) = (open.height[c], open.first[c] as usize);
        let d = 1.0 / g.dx;
        let (centres, sizes, square) = (&g.centres[..nz], &g.dz[..nz], &self.square[..nz]);
        let [per_warmth, per_water] = self.vapour.cloudy.each_ref().map(|c| &c[..nz]);
        let out = &mut out[..nz];
        let near = Neighbours {
            u: [u0, ue, un, une, us, use_],
            v: [v0, vn, ve, vne, vw, vnw],
            w: [w0, we, ww, wn, ws],
            t,
            q,
            drops,
            centres,
            sizes,
            square,
            per_warmth,
            per_water,
            per_metre: d,
            height,
        };
        // The compiler computes eight levels at once in this form.
        #[allow(clippy::needless_range_loop)]
        for k in 1..nz - 1 {
            out[k] = near.viscosity(k, k - 1, k + 1);
        }
        if first < nz {
            out[first] = near.viscosity(first, first, (first + 1).min(nz - 1));
        }
        out[nz - 1] = near.viscosity(nz - 1, nz - 2, nz - 1);
        if let Some(square) = self.wide {
            for (k, out) in out.iter_mut().enumerate() {
                *out = square * near.sideways(k);
            }
        }
        out[..first.min(nz)].fill(0.0);

        let rate = &mut room.rate[..nz];
        let half = 0.5 * d;
        for k in 0..nz {
            rate[k] = half * (u0[k].abs() + ue[k].abs() + v0[k].abs() + vn[k].abs())
                + 0.5 * (w0[k].abs() + w0[k + 1].abs()) / sizes[k];
        }
        let clear = (open.clear[c] as usize).min(nz);
        let free = rate[clear..].iter().copied().fold(0.0, |a: f32, b| if b > a { b } else { a });
        let (west, east) = (of(&open.west, 0, 0), of(&open.west, 1, 0));
        let (south, north) = (of(&open.south, 0, 0), of(&open.south, 0, 1));
        let (bottom, volume) = (of(&open.bottom, 0, 0), of(&open.volume, 0, 0));
        let mut cut = 0.0f32;
        for k in first..clear {
            let top = if k + 1 < nz { bottom[k + 1] } else { 0.0 };
            let sides = (u0[k] * west[k]).abs()
                + (ue[k] * east[k]).abs()
                + (v0[k] * south[k]).abs()
                + (vn[k] * north[k]).abs();
            let ends = (w0[k] * bottom[k]).abs() + (w0[k + 1] * top).abs();
            rate[k] = (half * sides + 0.5 * ends / sizes[k]) / volume[k].max(0.1);
            cut = cut.max(rate[k]);
        }
        // Written only where someone may read it: this array is as large as the wind.
        share[..first.min(clear)].fill(0.0);
        share[first.min(clear)..clear].copy_from_slice(&rate[first.min(clear)..clear]);
        [free, cut]
    }
}
