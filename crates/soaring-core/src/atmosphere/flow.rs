//! Moves the air forward in time.

use super::grid::{Grid, Openings};
use super::pressure::Pressure;
use rayon::prelude::*;

pub const GRAVITY: f32 = 9.80665;
/// Temperatures are stored as differences from this one, to keep all digits useful, K.
pub const REFERENCE: f32 = 300.0;
const HEAT_CAPACITY: f32 = 1004.7;
const KARMAN: f32 = 0.4;
const SMAGORINSKY: f32 = 0.18;
/// Turbulent Prandtl number: small eddies carry heat three times better than momentum.
const PRANDTL: f32 = 1.0 / 3.0;
/// Fraction of the grid crossed in one time step. The scheme allows about 1.4.
const COURANT: f32 = 1.25;
const LONGEST_STEP: f32 = 8.0;

/// Wind and potential temperature. West, south and bottom faces hold the wind; centres the temperature.
#[derive(Clone)]
pub struct Fields {
    pub u: Vec<f32>,
    pub v: Vec<f32>,
    pub w: Vec<f32>,
    pub t: Vec<f32>,
}

impl Fields {
    pub fn zero(cells: usize) -> Self {
        Self { u: vec![0.0; cells], v: vec![0.0; cells], w: vec![0.0; cells], t: vec![0.0; cells] }
    }
}

/// The air far above and around, one value per level.
#[derive(Clone)]
pub struct Background {
    /// Wind that the large-scale pressure difference sustains (geostrophic), m/s.
    pub u: Vec<f32>,
    pub v: Vec<f32>,
    /// Potential temperature minus `REFERENCE`, K.
    pub t: Vec<f32>,
    /// Coriolis parameter, 1/s.
    pub coriolis: f32,
    /// How fast the top of the grid absorbs waves, 1/s.
    pub sponge: Vec<f32>,
}

/// What the ground does to the air, one value per column.
pub struct Ground {
    /// Heat given to the air, W per horizontal m².
    pub heat: Vec<f32>,
    /// Height of the roughness, metres.
    pub roughness: Vec<f32>,
    /// Friction, as a speed: stress = -exchange × wind.
    exchange: Vec<f32>,
}

impl Ground {
    pub fn even(grid: &Grid, heat: f32, roughness: f32) -> Self {
        let columns = grid.n * grid.n;
        Self { heat: vec![heat; columns], roughness: vec![roughness; columns], exchange: vec![0.0; columns] }
    }
}

pub struct Flow {
    pub grid: Grid,
    pub open: Openings,
    pub now: Fields,
    pub background: Background,
    pub ground: Ground,
    /// Viscosity of the small eddies, m²/s.
    pub viscosity: Vec<f32>,
    pub time: f64,
    /// Convective velocity used for gusts at the ground, m/s.
    pub gusts: f32,
    /// Pressure divided by density, m²/s².
    p: Vec<f32>,
    pressure: Pressure,
    first: Fields,
    second: Fields,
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
        let even = 37.0 * (c[k] + d[k]) - 8.0 * (b[k] + e[k]) + (a[k] + f[k]);
        let odd = 10.0 * (d[k] - c[k]) - 5.0 * (e[k] - b[k]) + (f[k] - a[k]);
        out[k] = (mass[k] * even - mass[k].abs() * odd) * (1.0 / 60.0) - mixing[k] * (d[k] - c[k]);
    }
}

/// `out = scale × (a × open_a + b × open_b)`; everything is open from `clear` up.
#[inline(always)]
fn blend(out: &mut [f32], scale: f32, a: &[f32], oa: &[f32], b: &[f32], ob: &[f32], clear: usize) {
    let len = out.len();
    let (a, b) = (&a[..len], &b[..len]);
    for k in 0..clear.min(len) {
        out[k] = scale * (a[k] * oa[k] + b[k] * ob[k]);
    }
    for k in clear.min(len)..len {
        out[k] = scale * (a[k] + b[k]);
    }
}

/// Small arrays each thread works in.
struct Bench {
    /// Fluxes through the west faces, then the east ones: u, v, w, t.
    west: [Vec<f32>; 4],
    east: [Vec<f32>; 4],
    /// Fluxes through the south faces of a whole row, then the north ones.
    south: [Vec<f32>; 4],
    north: [Vec<f32>; 4],
    mass: Vec<f32>,
    mixing: Vec<f32>,
    vertical: Vec<f32>,
    padded: Vec<f32>,
    gain: Vec<f32>,
    /// Net outflow of the cells of this row and of the one south of it.
    out: Vec<f32>,
    out_south: Vec<f32>,
}

impl Bench {
    fn new(n: usize, nz: usize) -> Self {
        let column = || std::array::from_fn(|_| vec![0.0; nz]);
        let row = || std::array::from_fn(|_| vec![0.0; n * nz]);
        Self {
            west: column(),
            east: column(),
            south: row(),
            north: row(),
            mass: vec![0.0; nz + 1],
            mixing: vec![0.0; nz + 1],
            vertical: vec![0.0; nz + 1],
            padded: vec![0.0; nz + 6],
            gain: vec![0.0; nz],
            out: vec![0.0; n * nz],
            out_south: vec![0.0; n * nz],
        }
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
    ground: &'a Ground,
    dt: f32,
}

impl Stage<'_> {
    #[inline(always)]
    fn column<'b>(&self, field: &'b [f32], c: usize) -> &'b [f32] {
        part(field, c, self.grid.nz)
    }

    /// Fluxes through the faces on the east side of column `at`, or on its north side.
    #[inline(always)]
    fn sideways(&self, at: Place, north: bool, out: [&mut [f32]; 4], mass: &mut [f32], mixing: &mut [f32]) {
        let nz = self.grid.nz;
        let (mass, mixing) = (&mut mass[..nz], &mut mixing[..nz]);
        // `step` crosses the face, `other` is the horizontal direction along it.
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
        let [out_u, out_v, out_w, out_t] = out;
        let (out_through, out_along) = if north { (out_v, out_u) } else { (out_u, out_v) };
        let next = go(1, 0);
        let (vel, area) = (self.column(through.0, next), self.column(through.1, next));

        // Temperature: the face itself.
        mass.copy_from_slice(vel);
        for k in 0..nz {
            mixing[k] = 0.5 * (k0[k] + k1[k]) * inverse * (1.0 / PRANDTL);
        }
        for k in 0..clear {
            mass[k] *= area[k];
            mixing[k] *= area[k];
        }
        flux(out_t, mass, mixing, stencil(&self.from.t));

        // Vertical wind: between two of these faces, one above the other.
        for k in (1..nz).rev() {
            mass[k] = 0.5 * (mass[k] + mass[k - 1]);
            mixing[k] = 0.5 * (mixing[k] + mixing[k - 1]) * PRANDTL;
        }
        mass[0] = 0.0;
        mixing[0] = 0.0;
        flux(out_w, mass, mixing, stencil(&self.from.w));

        // Wind along the face: shared with the neighbour on the west (or south).
        let (n0, n1) = (go(0, -1), go(1, -1));
        let (vel2, area2) = (self.column(through.0, n1), self.column(through.1, n1));
        blend(mass, 0.5, vel, area, vel2, area2, clear);
        let (k2, k3) = (self.column(self.viscosity, n0), self.column(self.viscosity, n1));
        for k in 0..nz {
            mixing[k] = 0.25 * (k0[k] + k1[k] + k2[k] + k3[k]) * inverse;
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
        let (rhof, rho, dz) = (&g.rhof[..nz], &g.rho[..nz], &g.dz[..nz]);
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
            out[k] += (above[k] - below[k]) / (rho[k] * dz[k]);
        }
    }

    /// Fluxes through horizontal faces; `out[k]` is the face below cell `k`, times its density.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn upwards(
        &self,
        c: usize,
        other: usize,
        q: &[f32],
        prandtl: f32,
        clear: usize,
        mass: &mut [f32],
        mixing: &mut [f32],
        padded: &mut [f32],
        out: &mut [f32],
    ) {
        let g = self.grid;
        let nz = g.nz;
        let (w0, w1) = (self.column(&self.from.w, c), self.column(&self.from.w, other));
        let (a0, a1) = (self.column(&self.open.bottom, c), self.column(&self.open.bottom, other));
        let (k0, k1) = (self.column(self.viscosity, c), self.column(self.viscosity, other));
        blend(&mut mass[..nz], 0.5, w0, a0, w1, a1, clear);
        mixing[0] = 0.0;
        for k in 1..nz {
            let a = if k < clear { 0.5 * (a0[k] + a1[k]) } else { 1.0 };
            mixing[k] = 0.25 * (k0[k] + k0[k - 1] + k1[k] + k1[k - 1]) * a / (g.dzf[k] * prandtl);
        }
        padded[..3].fill(q[0]);
        padded[3..nz + 3].copy_from_slice(q);
        padded[nz + 3..].fill(q[nz - 1]);
        let six: [&[f32]; 6] = std::array::from_fn(|s| &padded[s..s + nz]);
        flux(&mut out[..nz], &mass[..nz], &mixing[..nz], six);
        for k in 0..nz {
            out[k] *= g.rhof[k];
        }
        out[0] = 0.0;
        out[nz] = 0.0;
    }

    #[inline(always)]
    fn rows(&self, start: usize, to: [&mut [f32]; 4]) {
        let (g, open, bg) = (self.grid, self.open, self.background);
        let (n, nz, dt) = (g.n, g.nz, self.dt);
        let mut b = Bench::new(n, nz);
        let [to_u, to_v, to_w, to_t] = to;
        let rows = to_u.len() / (n * nz);
        for i in 0..n {
            let at = Place { n, i, j: (start + n - 1) % n };
            let out = columns(&mut b.north, i, nz);
            self.sideways(at, true, out, &mut b.mass, &mut b.mixing);
            self.outflow(at, &mut b.vertical, part_mut(&mut b.out, i, nz));
        }
        for row in 0..rows {
            let j = start + row;
            std::mem::swap(&mut b.south, &mut b.north);
            std::mem::swap(&mut b.out_south, &mut b.out);
            for i in 0..n {
                self.outflow(Place { n, i, j }, &mut b.vertical, part_mut(&mut b.out, i, nz));
            }
            let out = columns(&mut b.east, 0, nz);
            self.sideways(Place { n, i: n - 1, j }, false, out, &mut b.mass, &mut b.mixing);
            for i in 0..n {
                let at = Place { n, i, j };
                let c = at.at(0, 0);
                let (west, south) = (at.at(-1, 0), at.at(0, -1));
                std::mem::swap(&mut b.west, &mut b.east);
                let out = columns(&mut b.east, 0, nz);
                self.sideways(at, false, out, &mut b.mass, &mut b.mixing);
                let out = columns(&mut b.north, i, nz);
                self.sideways(at, true, out, &mut b.mass, &mut b.mixing);

                let clear = open.clear[c] as usize;
                let first = open.first[c] as usize;
                let own = row * n + i;
                let inverse = 1.0 / g.dx;
                let volume = self.column(&open.volume, c);
                let bottom = self.column(&open.bottom, c);
                let p = self.column(self.p, c);
                let (u, v, w, t) = (
                    self.column(&self.from.u, c),
                    self.column(&self.from.v, c),
                    self.column(&self.from.w, c),
                    self.column(&self.from.t, c),
                );
                let i_west = (i + n - 1) % n;

                // Temperature.
                {
                    let sums = [&b.west[3], &b.east[3], part(&b.south[3], i, nz), part(&b.north[3], i, nz)];
                    self.upwards(
                        c,
                        c,
                        t,
                        PRANDTL,
                        clear,
                        &mut b.mass,
                        &mut b.mixing,
                        &mut b.padded,
                        &mut b.vertical,
                    );
                    gather(&mut b.gain, sums, &b.vertical, inverse, g);
                    let out = part(&b.out, i, nz);
                    add_product(&mut b.gain, 1.0, t, out);
                    let heat = self.ground.heat[c] / HEAT_CAPACITY;
                    for k in first..clear {
                        let up = if k + 1 < nz { bottom[k + 1] } else { 1.0 };
                        b.gain[k] =
                            (b.gain[k] + heat * (up - bottom[k]) / (g.rho[k] * g.dz[k])) / volume[k].max(0.1);
                    }
                    let (to, base) = (part_mut(to_t, own, nz), self.column(&self.base.t, c));
                    advance(to, base, dt, &b.gain, &bg.sponge, &bg.t);
                }

                // Eastward and northward wind.
                for north in [false, true] {
                    let (which, other) = if north { (1, south) } else { (0, west) };
                    let wind = if north { v } else { u };
                    let sums = [
                        &b.west[which],
                        &b.east[which],
                        part(&b.south[which], i, nz),
                        part(&b.north[which], i, nz),
                    ];
                    self.upwards(
                        c,
                        other,
                        wind,
                        1.0,
                        clear,
                        &mut b.mass,
                        &mut b.mixing,
                        &mut b.padded,
                        &mut b.vertical,
                    );
                    gather(&mut b.gain, sums, &b.vertical, inverse, g);
                    let out = part(&b.out, i, nz);
                    let beside = if north { part(&b.out_south, i, nz) } else { part(&b.out, i_west, nz) };
                    add_product(&mut b.gain, 0.5, wind, out);
                    add_product(&mut b.gain, 0.5, wind, beside);
                    let (volume2, bottom2) =
                        (self.column(&open.volume, other), self.column(&open.bottom, other));
                    let exchange = 0.5 * (self.ground.exchange[c] + self.ground.exchange[other]);
                    for k in 0..clear {
                        let up = if k + 1 < nz { bottom[k + 1] + bottom2[k + 1] } else { 2.0 };
                        let ground = 0.5 * (up - bottom[k] - bottom2[k]);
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
                    let [x0, x1, x2, x3] = corners.map(|m| self.column(cross, m));
                    let (calm, turn) = if north { (&bg.u, -bg.coriolis) } else { (&bg.v, bg.coriolis) };
                    let p2 = self.column(self.p, other);
                    let (to, base, target) = if north {
                        (part_mut(to_v, own, nz), self.column(&self.base.v, c), &bg.v)
                    } else {
                        (part_mut(to_u, own, nz), self.column(&self.base.u, c), &bg.u)
                    };
                    force(&mut b.gain, turn, [x0, x1, x2, x3], calm, p, p2, inverse);
                    advance(to, base, dt, &b.gain, &bg.sponge, target);
                }

                // Vertical wind, on the faces below each cell.
                {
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
                            mixing[k] = viscosity[k] / dz[k];
                        }
                        for k in 0..clear {
                            let (a0, a1) = (bottom[k], if k + 1 < nz { bottom[k + 1] } else { 0.0 });
                            mass[k] = 0.5 * (w[k] * a0 + above[k] * a1);
                            mixing[k] *= 0.5 * (a0 + a1);
                        }
                    }
                    let six: [&[f32]; 6] = std::array::from_fn(|s| &b.padded[s..s + nz]);
                    flux(&mut b.vertical[..nz], &b.mass[..nz], &b.mixing[..nz], six);
                    let (e, no) = (&b.east[2][..nz], part(&b.north[2], i, nz));
                    let (we, so) = (&b.west[2][..nz], part(&b.south[2], i, nz));
                    let (to, base) = (part_mut(to_w, own, nz), self.column(&self.base.w, c));
                    // Everything from here on pairs a cell with the one below it.
                    let len = nz - 1;
                    let (f0, f1) = (&b.vertical[..len], &b.vertical[1..nz]);
                    let (r0, r1) = (&g.rho[..len], &g.rho[1..nz]);
                    let (rhof, dzf) = (&g.rhof[1..nz], &g.dzf[1..nz]);
                    let out = part(&b.out, i, nz);
                    let (o0, o1) = (&out[..len], &out[1..nz]);
                    let gain = &mut b.gain[..len];
                    let (e, we, no, so) = (&e[1..], &we[1..], &no[1..nz], &so[1..nz]);
                    let own = &w[1..];
                    for k in 0..len {
                        gain[k] = own[k] * 0.5 * (o0[k] + o1[k])
                            - (e[k] - we[k] + no[k] - so[k]) * inverse
                            - (f1[k] * r1[k] - f0[k] * r0[k]) / (rhof[k] * dzf[k]);
                    }
                    for k in 1..clear {
                        gain[k - 1] /= (0.5 * (volume[k] + volume[k - 1])).max(0.1);
                    }
                    let (t0, t1) = (&t[..len], &t[1..]);
                    let (c0, c1) = (&bg.t[..len], &bg.t[1..nz]);
                    let (p0, p1) = (&p[..len], &p[1..]);
                    let (sponge, base) = (&bg.sponge[1..nz], &base[1..]);
                    to[0] = 0.0;
                    let to = &mut to[1..];
                    for k in 0..len {
                        let warm = 0.5 * (t1[k] - c1[k] + t0[k] - c0[k]);
                        let lift = GRAVITY * warm / (REFERENCE + 0.5 * (c1[k] + c0[k]));
                        let s = dt * sponge[k];
                        to[k] = (base[k] + dt * (gain[k] + lift - (p1[k] - p0[k]) / dzf[k])) / (1.0 + s);
                    }
                }
            }
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    fn rows_fast(&self, start: usize, to: [&mut [f32]; 4]) {
        self.rows(start, to);
    }

    fn run(&self, start: usize, to: [&mut [f32]; 4]) {
        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("avx2") {
            // SAFETY: the processor has these instructions.
            return unsafe { self.rows_fast(start, to) };
        }
        self.rows(start, to);
    }
}

#[inline(always)]
fn add_product(to: &mut [f32], scale: f32, a: &[f32], b: &[f32]) {
    let (a, b) = (&a[..to.len()], &b[..to.len()]);
    for (k, to) in to.iter_mut().enumerate() {
        *to += scale * a[k] * b[k];
    }
}

/// One column of each of four arrays.
#[inline(always)]
fn columns(of: &mut [Vec<f32>; 4], c: usize, nz: usize) -> [&mut [f32]; 4] {
    let [a, b, d, e] = of;
    [part_mut(a, c, nz), part_mut(b, c, nz), part_mut(d, c, nz), part_mut(e, c, nz)]
}

/// One time step for a column, then a pull towards `target` where the sponge acts.
#[inline(always)]
fn advance(to: &mut [f32], base: &[f32], dt: f32, gain: &[f32], sponge: &[f32], target: &[f32]) {
    let len = to.len();
    let (base, gain, sponge, target) = (&base[..len], &gain[..len], &sponge[..len], &target[..len]);
    for k in 0..len {
        let s = dt * sponge[k];
        to[k] = (base[k] + dt * gain[k] + s * target[k]) / (1.0 + s);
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
    let (rho, dz) = (&g.rho[..nz], &g.dz[..nz]);
    for k in 0..nz {
        gain[k] = -(e[k] - w[k] + n[k] - s[k]) * inverse - (above[k] - below[k]) / (rho[k] * dz[k]);
    }
}

impl Flow {
    pub fn new(grid: Grid, open: Openings, background: Background, ground: Ground) -> Self {
        let (cells, nz) = (grid.cells(), grid.nz);
        let mut now = Fields::zero(cells);
        for (field, profile) in
            [(&mut now.u, &background.u), (&mut now.v, &background.v), (&mut now.t, &background.t)]
        {
            field.par_chunks_mut(nz).for_each(|column| column.copy_from_slice(profile));
        }
        let pressure = Pressure::new(&grid, &open);
        let mut flow = Self {
            first: now.clone(),
            second: now.clone(),
            now,
            background,
            ground,
            viscosity: vec![0.0; cells],
            time: 0.0,
            gusts: 0.0,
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
        flow.time = self.time;
        flow.gusts = self.gusts;
        fill(&flow.grid, &flow.open, &mut flow.now);
        flow.project(1.0, 4);
        flow.p.fill(0.0);
        flow
    }

    /// Advances by one time step and returns its length in seconds.
    pub fn step(&mut self) -> f32 {
        let fastest = self.mix();
        let dt = (COURANT / fastest).min(LONGEST_STEP);
        self.rub();
        self.stage(0, dt / 3.0);
        self.stage(1, dt / 2.0);
        self.stage(2, dt);
        std::mem::swap(&mut self.now, &mut self.first);
        self.project(dt, 1);
        self.time += dt as f64;
        dt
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
            ground: &self.ground,
            dt,
        };
        let n = self.grid.n;
        let rows = 8.min(n);
        let size = rows * n * self.grid.nz;
        (
            to.u.par_chunks_mut(size),
            to.v.par_chunks_mut(size),
            to.w.par_chunks_mut(size),
            to.t.par_chunks_mut(size),
        )
            .into_par_iter()
            .enumerate()
            .for_each(|(chunk, (u, v, w, t))| stage.run(chunk * rows, [u, v, w, t]));
        fill(&self.grid, &self.open, to);
    }

    /// Removes the part of the wind that would pile air up, and updates the pressure.
    fn project(&mut self, dt: f32, cycles: usize) {
        let g = &self.grid;
        let (n, nz) = (g.n, g.nz);
        let (open, now) = (&self.open, &self.now);
        let area = g.dx * g.dx;
        self.pressure.rhs().par_chunks_mut(nz).enumerate().for_each(|(c, rhs)| {
            let at = Place { n, i: c % n, j: c / n };
            let (e, no) = (at.at(1, 0), at.at(0, 1));
            let clear = open.clear[c] as usize;
            let part = |f: &[f32], o: &[f32], c: usize, k: usize| {
                f[c * nz + k] * if k < clear { o[c * nz + k] } else { 1.0 }
            };
            for k in 0..nz {
                let sides = part(&now.u, &open.west, e, k) - part(&now.u, &open.west, c, k)
                    + part(&now.v, &open.south, no, k)
                    - part(&now.v, &open.south, c, k);
                let top = if k + 1 < nz { part(&now.w, &open.bottom, c, k + 1) * g.rhof[k + 1] } else { 0.0 };
                let bottom = if k > 0 { part(&now.w, &open.bottom, c, k) * g.rhof[k] } else { 0.0 };
                // Divided by dt when the correction is applied.
                rhs[k] = -(sides * g.dx * g.dz[k] * g.rho[k] + (top - bottom) * area);
            }
        });
        self.pressure.solve(cycles);
        let q = self.pressure.solution();
        let now = &mut self.now;
        let column = |c: usize| &q[c * nz..(c + 1) * nz];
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
                let (own, west, south) = (column(c), column(at.at(-1, 0)), column(at.at(0, -1)));
                for k in 0..nz {
                    u[k] -= (own[k] - west[k]) / g.dx;
                    v[k] -= (own[k] - south[k]) / g.dx;
                    p[k] += own[k] / dt;
                }
                for k in 1..nz {
                    w[k] -= (own[k] - own[k - 1]) / g.dzf[k];
                }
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

    /// Viscosity from how the air is being deformed. Returns the fastest crossing of a cell, 1/s.
    fn mix(&mut self) -> f32 {
        let (g, open, now, bg) = (&self.grid, &self.open, &self.now, &self.background);
        let (n, nz) = (g.n, g.nz);
        let length: Vec<f32> = g.dz.iter().map(|dz| SMAGORINSKY * (g.dx * g.dx * dz).cbrt()).collect();
        self.viscosity
            .par_chunks_mut(nz)
            .enumerate()
            .map(|(c, out)| {
                let at = Place { n, i: c % n, j: c / n };
                let of = |f: &'_ [f32], di: isize, dj: isize| -> std::ops::Range<usize> {
                    let _ = f;
                    let c = at.at(di, dj);
                    c * nz..(c + 1) * nz
                };
                let u = |di, dj| &now.u[of(&now.u, di, dj)];
                let v = |di, dj| &now.v[of(&now.v, di, dj)];
                let w = |di, dj| &now.w[of(&now.w, di, dj)];
                let (u0, ue, un, une, us, use_) = (u(0, 0), u(1, 0), u(0, 1), u(1, 1), u(0, -1), u(1, -1));
                let (v0, vn, ve, vne, vw, vnw) = (v(0, 0), v(0, 1), v(1, 0), v(1, 1), v(-1, 0), v(-1, 1));
                let (w0, we, ww, wn, ws) = (w(0, 0), w(1, 0), w(-1, 0), w(0, 1), w(0, -1));
                let t = &now.t[of(&now.t, 0, 0)];
                let (height, first) = (open.height[c], open.first[c] as usize);
                let (d, d4) = (1.0 / g.dx, 0.25 / g.dx);
                let mut fastest = 1e-3f32;
                out[..first].fill(0.0);
                for k in first..nz {
                    let (down, up) = (if k > first { k - 1 } else { k }, (k + 1).min(nz - 1));
                    let lid = if k + 1 < nz { 1.0 } else { 0.0 };
                    let dz = 1.0 / (g.centres[up] - g.centres[down]).max(g.dz[k]);
                    let ux = (ue[k] - u0[k]) * d;
                    let vy = (vn[k] - v0[k]) * d;
                    let wz = (lid * w0[up] - w0[k]) / g.dz[k];
                    let uy = (un[k] + une[k] - us[k] - use_[k]) * d4;
                    let vx = (ve[k] + vne[k] - vw[k] - vnw[k]) * d4;
                    let uz = 0.5 * (u0[up] + ue[up] - u0[down] - ue[down]) * dz;
                    let vz = 0.5 * (v0[up] + vn[up] - v0[down] - vn[down]) * dz;
                    let wx = (we[k] + lid * we[up] - ww[k] - lid * ww[up]) * d4;
                    let wy = (wn[k] + lid * wn[up] - ws[k] - lid * ws[up]) * d4;
                    let shear = 2.0 * (ux * ux + vy * vy + wz * wz)
                        + (uy + vx).powi(2)
                        + (uz + wx).powi(2)
                        + (vz + wy).powi(2);
                    let stable = GRAVITY / (REFERENCE + bg.t[k]) * (t[up] - t[down]) * dz;
                    let near = KARMAN * (g.centres[k] - height).max(0.5 * g.dz[k]);
                    let l2 = 1.0 / (1.0 / (length[k] * length[k]) + 1.0 / (near * near));
                    out[k] = l2 * (shear - stable / PRANDTL).max(0.0).sqrt();
                    let rate = u0[k].abs().max(ue[k].abs()) * d
                        + v0[k].abs().max(vn[k].abs()) * d
                        + w0[k].abs().max(lid * w0[up].abs()) / g.dz[k];
                    fastest = fastest.max(rate);
                }
                fastest
            })
            .reduce(|| 1e-3, f32::max)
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

/// Gives cells inside the ground the values just above it, so that nearby air doesn't see zeros.
fn fill(g: &Grid, open: &Openings, fields: &mut Fields) {
    let (n, nz) = (g.n, g.nz);
    // A face between two columns opens at the higher of their first cells.
    let first = |c: usize, other: usize| open.first[c].max(open.first[other]) as usize;
    (
        fields.u.par_chunks_mut(nz),
        fields.v.par_chunks_mut(nz),
        fields.w.par_chunks_mut(nz),
        fields.t.par_chunks_mut(nz),
    )
        .into_par_iter()
        .enumerate()
        .for_each(|(c, (u, v, w, t))| {
            let at = Place { n, i: c % n, j: c / n };
            for (q, from) in
                [(&mut *u, first(c, at.at(-1, 0))), (&mut *v, first(c, at.at(0, -1))), (t, first(c, c))]
            {
                let lowest = q[from.min(nz - 1)];
                q[..from].fill(lowest);
            }
            // At the ground, the wind follows the slope.
            let own = open.first[c] as usize;
            let k = own.min(nz - 1);
            let along = u[k] * open.slope[c][0] + v[k] * open.slope[c][1];
            w[..=k].fill(along.clamp(-8.0, 8.0));
            w[0] = 0.0;
        });
}
