//! Finds the pressure that keeps air from piling up anywhere.
//!
//! Multigrid that merges cells sideways only and solves each column exactly. Columns alternate like
//! the squares of a chessboard. This copes with steep ground and with cells of any proportions.

use super::grid::{Grid, Openings};
use rayon::prelude::*;

/// Lets threads write different columns of one array at the same time.
#[derive(Clone, Copy)]
struct Columns(*mut f32, usize);

// SAFETY: every use below writes a column from one thread only, and reads only columns of the
// other colour, which nobody writes meanwhile.
unsafe impl Send for Columns {}
unsafe impl Sync for Columns {}

impl Columns {
    unsafe fn read<'a>(self, c: usize) -> &'a [f32] {
        unsafe { std::slice::from_raw_parts(self.0.add(c * self.1), self.1) }
    }

    unsafe fn write<'a>(self, c: usize) -> &'a mut [f32] {
        unsafe { std::slice::from_raw_parts_mut(self.0.add(c * self.1), self.1) }
    }
}

struct Level {
    n: usize,
    nz: usize,
    /// Links to the west, south and lower neighbour; valid below `clear`.
    west: Vec<f32>,
    south: Vec<f32>,
    down: Vec<f32>,
    /// Factors of the column solution; valid below `clear`.
    pivot: Vec<f32>,
    carry: Vec<f32>,
    /// The same for columns free of ground, one value per level.
    side: Vec<f32>,
    free_down: Vec<f32>,
    free_pivot: Vec<f32>,
    free_carry: Vec<f32>,
    first: Vec<u32>,
    clear: Vec<u32>,
    p: Vec<f32>,
    rhs: Vec<f32>,
    rest: Vec<f32>,
}

impl Level {
    fn neighbours(n: usize, c: usize) -> [usize; 4] {
        let (i, j) = (c % n, c / n);
        [j * n + (i + n - 1) % n, j * n + (i + 1) % n, ((j + n - 1) % n) * n + i, ((j + 1) % n) * n + i]
    }

    fn factorise(&mut self) {
        let (n, nz) = (self.n, self.nz);
        let mut above = 0.0;
        for k in (0..nz).rev() {
            let up = if k + 1 < nz { self.free_down[k + 1] } else { 0.0 };
            let down = if k > 0 { self.free_down[k] } else { 0.0 };
            self.free_pivot[k] = 1.0 / (4.0 * self.side[k] + up + down - up * above);
            self.free_carry[k] = down * self.free_pivot[k];
            above = self.free_carry[k];
        }
        let (west, south, down) = (&self.west, &self.south, &self.down);
        let (free_carry, clear) = (&self.free_carry, &self.clear);
        (self.pivot.par_chunks_mut(nz), self.carry.par_chunks_mut(nz)).into_par_iter().enumerate().for_each(
            |(c, (pivot, carry))| {
                let [_, e, _, no] = Self::neighbours(n, c);
                let top = clear[c] as usize;
                let mut above = if top < nz { free_carry[top] } else { 0.0 };
                for k in (0..top).rev() {
                    // The link above the last cut cell is a free one, and is stored too.
                    let up = if k + 1 < nz { down[c * nz + k + 1] } else { 0.0 };
                    let below = down[c * nz + k];
                    let sides = west[c * nz + k] + west[e * nz + k] + south[c * nz + k] + south[no * nz + k];
                    let sum = sides + up + below - up * above;
                    pivot[k] = if sum > 1e-6 * free_carry[k].max(1e-6) { 1.0 / sum } else { 0.0 };
                    carry[k] = below * pivot[k];
                    above = carry[k];
                }
            },
        );
    }

    fn coarser(&self) -> Self {
        let (n, nz) = (self.n / 2, self.nz);
        let children = |c: usize| {
            let (i, j) = (c % n * 2, c / n * 2);
            let m = self.n;
            [j * m + i, j * m + i + 1, (j + 1) * m + i, (j + 1) * m + i + 1]
        };
        let merge = |from: &[f32], which: [usize; 4], scale: f32, used: usize| {
            let mut to = vec![0.0; n * n * nz];
            to.par_chunks_mut(nz).enumerate().for_each(|(c, to)| {
                let all = children(c);
                for &w in &which[..used] {
                    for (t, f) in to.iter_mut().zip(&from[all[w] * nz..]) {
                        *t += scale * f;
                    }
                }
            });
            to
        };
        let clear: Vec<u32> =
            (0..n * n).map(|c| children(c).iter().map(|&f| self.clear[f]).max().unwrap()).collect();
        let around = |c: usize| Self::neighbours(n, c).iter().map(|&m| clear[m]).max().unwrap().max(clear[c]);
        let mut level = Self {
            n,
            nz,
            west: merge(&self.west, [0, 2, 0, 0], 0.5, 2),
            south: merge(&self.south, [0, 1, 0, 0], 0.5, 2),
            down: merge(&self.down, [0, 1, 2, 3], 1.0, 4),
            pivot: vec![0.0; n * n * nz],
            carry: vec![0.0; n * n * nz],
            side: self.side.clone(),
            free_down: self.free_down.iter().map(|d| 4.0 * d).collect(),
            free_pivot: vec![0.0; nz],
            free_carry: vec![0.0; nz],
            first: (0..n * n).map(|c| children(c).iter().map(|&f| self.first[f]).min().unwrap()).collect(),
            clear: (0..n * n).map(around).collect(),
            p: vec![0.0; n * n * nz],
            rhs: vec![0.0; n * n * nz],
            rest: vec![0.0; n * n * nz],
        };
        level.factorise();
        level
    }

    /// Solves every column of one colour, given its neighbours.
    fn relax(&mut self, colour: usize) {
        let (n, nz) = (self.n, self.nz);
        let p = Columns(self.p.as_mut_ptr(), nz);
        let level = &*self;
        (0..n).into_par_iter().for_each(|j| {
            let mut y = vec![0.0f32; nz + 1];
            for i in ((j + colour) % 2..n).step_by(2) {
                let c = j * n + i;
                let around = Self::neighbours(n, c);
                // SAFETY: neighbours have the other colour, and only this thread has column c.
                let ([pw, pe, ps, pn], own) = unsafe { (around.map(|m| p.read(m)), p.write(c)) };
                level.gather(c, around, [pw, pe, ps, pn], &mut y);
                let (first, clear) = (level.first[c] as usize, level.clear[c] as usize);
                let mut above = 0.0;
                for k in (clear..nz).rev() {
                    above = (y[k] + level.free_down_at(k + 1) * above) * level.free_pivot[k];
                    y[k] = above;
                }
                let (down, pivot) = (&level.down[c * nz..(c + 1) * nz], &level.pivot[c * nz..(c + 1) * nz]);
                for k in (first..clear).rev() {
                    let up = if k + 1 < nz { down[k + 1] } else { 0.0 };
                    above = (y[k] + up * above) * pivot[k];
                    y[k] = above;
                }
                let mut below = 0.0;
                let carry = &level.carry[c * nz..(c + 1) * nz];
                for k in first..clear {
                    below = y[k] + carry[k] * below;
                    own[k] = below;
                }
                for k in clear..nz {
                    below = y[k] + level.free_carry[k] * below;
                    own[k] = below;
                }
                let lowest = own[first.min(nz - 1)];
                own[..first].fill(lowest);
            }
        });
    }

    #[inline(always)]
    fn free_down_at(&self, k: usize) -> f32 {
        if k < self.nz { self.free_down[k] } else { 0.0 }
    }

    /// Right-hand side plus what the four neighbours contribute.
    #[inline(always)]
    fn gather(&self, c: usize, around: [usize; 4], p: [&[f32]; 4], out: &mut [f32]) {
        let nz = self.nz;
        let clear = self.clear[c] as usize;
        let rhs = &self.rhs[c * nz..(c + 1) * nz];
        let link = |v: &[f32], m: usize, k: usize| v[m * nz + k];
        for k in self.first[c] as usize..clear {
            out[k] = rhs[k]
                + link(&self.west, c, k) * p[0][k]
                + link(&self.west, around[1], k) * p[1][k]
                + link(&self.south, c, k) * p[2][k]
                + link(&self.south, around[3], k) * p[3][k];
        }
        let [pw, pe, ps, pn] = p.map(|v| &v[clear..nz]);
        let (out, rhs, side) = (&mut out[clear..nz], &rhs[clear..], &self.side[clear..]);
        for k in 0..out.len() {
            out[k] = rhs[k] + side[k] * (pw[k] + pe[k] + ps[k] + pn[k]);
        }
    }

    /// What the present pressure leaves unsolved.
    fn residual(&mut self) {
        let (n, nz) = (self.n, self.nz);
        let mut rest = std::mem::take(&mut self.rest);
        let level = &*self;
        rest.par_chunks_mut(nz).enumerate().for_each(|(c, rest)| {
            let around = Self::neighbours(n, c);
            let of = |m: usize| &level.p[m * nz..(m + 1) * nz];
            level.gather(c, around, around.map(of), rest);
            let p = of(c);
            let (first, clear) = (level.first[c] as usize, level.clear[c] as usize);
            rest[..first].fill(0.0);
            for k in first..clear {
                let up = if k + 1 < nz { level.down[c * nz + k + 1] } else { 0.0 };
                let below = level.down[c * nz + k];
                let sides = level.west[c * nz + k]
                    + level.west[around[1] * nz + k]
                    + level.south[c * nz + k]
                    + level.south[around[3] * nz + k];
                rest[k] -= (sides + up + below) * p[k];
                if k + 1 < nz {
                    rest[k] += up * p[k + 1];
                }
                if k > 0 {
                    rest[k] += below * p[k - 1];
                }
            }
            for k in clear.max(1)..nz - 1 {
                let (up, below) = (level.free_down[k + 1], level.free_down[k]);
                rest[k] += up * (p[k + 1] - p[k]) + below * (p[k - 1] - p[k]) - 4.0 * level.side[k] * p[k];
            }
            if clear < nz {
                let k = nz - 1;
                rest[k] += level.free_down[k] * (p[k - 1] - p[k]) - 4.0 * level.side[k] * p[k];
            }
        });
        self.rest = rest;
    }

    fn restrict_from(&mut self, fine: &Level) {
        let (n, nz, m) = (self.n, self.nz, fine.n);
        self.p.par_chunks_mut(nz).for_each(|p| p.fill(0.0));
        self.rhs.par_chunks_mut(nz).enumerate().for_each(|(c, rhs)| {
            let (i, j) = (c % n * 2, c / n * 2);
            let part = |a: usize| &fine.rest[a * nz..(a + 1) * nz];
            let (a, b) = (part(j * m + i), part(j * m + i + 1));
            let (d, e) = (part((j + 1) * m + i), part((j + 1) * m + i + 1));
            for k in 0..nz {
                rhs[k] = a[k] + b[k] + d[k] + e[k];
            }
        });
    }

    /// Adds the coarse correction, interpolated between coarse columns.
    fn add_from(&mut self, coarse: &Level) {
        let (n, nz, m) = (self.n, self.nz, coarse.n);
        self.p.par_chunks_mut(nz).enumerate().for_each(|(c, p)| {
            let (i, j) = (c % n, c / n);
            let near =
                |a: usize| (a / 2, if a.is_multiple_of(2) { (a / 2 + m - 1) % m } else { (a / 2 + 1) % m });
            let ((i0, i1), (j0, j1)) = (near(i), near(j));
            let part = |i: usize, j: usize| &coarse.p[(j * m + i) * nz..(j * m + i + 1) * nz];
            let (a, b, d, e) = (part(i0, j0), part(i1, j0), part(i0, j1), part(i1, j1));
            for k in 0..nz {
                p[k] += 0.5625 * a[k] + 0.1875 * (b[k] + d[k]) + 0.0625 * e[k];
            }
        });
    }
}

pub struct Pressure {
    levels: Vec<Level>,
}

impl Pressure {
    pub fn new(grid: &Grid, open: &Openings) -> Self {
        let (n, nz) = (grid.n, grid.nz);
        assert!(n >= 4 && n.is_multiple_of(2), "the grid needs an even number of cells");
        let side: Vec<f32> = (0..nz).map(|k| grid.dz[k] * grid.rho[k]).collect();
        let free_down: Vec<f32> = (0..nz)
            .map(|k| if k == 0 { 0.0 } else { grid.dx * grid.dx / grid.dzf[k] * grid.rhof[k] })
            .collect();
        let scaled = |from: &[f32], by: &[f32]| {
            let mut to = from.to_vec();
            to.par_chunks_mut(nz).for_each(|column| column.iter_mut().zip(by).for_each(|(t, s)| *t *= s));
            to
        };
        let mut top = Level {
            n,
            nz,
            west: scaled(&open.west, &side),
            south: scaled(&open.south, &side),
            down: scaled(&open.bottom, &free_down),
            pivot: vec![0.0; n * n * nz],
            carry: vec![0.0; n * n * nz],
            side,
            free_down,
            free_pivot: vec![0.0; nz],
            free_carry: vec![0.0; nz],
            first: open.first.clone(),
            clear: open.clear.clone(),
            p: vec![0.0; n * n * nz],
            rhs: vec![0.0; n * n * nz],
            rest: vec![0.0; n * n * nz],
        };
        top.factorise();
        let mut levels = vec![top];
        while levels.last().unwrap().n.is_multiple_of(4) {
            levels.push(levels.last().unwrap().coarser());
        }
        Self { levels }
    }

    /// Where to write the net outflow of each cell (with its sign changed) before solving.
    pub fn rhs(&mut self) -> &mut [f32] {
        &mut self.levels[0].rhs
    }

    pub fn solution(&self) -> &[f32] {
        &self.levels[0].p
    }

    /// Each cycle cuts the error roughly tenfold.
    pub fn solve(&mut self, cycles: usize) {
        self.levels[0].p.par_chunks_mut(4096).for_each(|p| p.fill(0.0));
        for _ in 0..cycles {
            self.cycle(0);
        }
    }

    fn cycle(&mut self, at: usize) {
        if at + 1 == self.levels.len() {
            for _ in 0..12 {
                self.levels[at].relax(0);
                self.levels[at].relax(1);
            }
            return;
        }
        self.levels[at].relax(0);
        self.levels[at].relax(1);
        self.levels[at].residual();
        let (fine, coarse) = self.levels.split_at_mut(at + 1);
        coarse[0].restrict_from(&fine[at]);
        self.cycle(at + 1);
        let (fine, coarse) = self.levels.split_at_mut(at + 1);
        fine[at].add_from(&coarse[0]);
        self.levels[at].relax(1);
        self.levels[at].relax(0);
    }

    /// Size of what is left unsolved, root mean square.
    pub fn error(&mut self) -> f32 {
        self.levels[0].residual();
        let rest = &self.levels[0].rest;
        (rest.par_iter().map(|r| (*r as f64).powi(2)).sum::<f64>() / rest.len() as f64).sqrt() as f32
    }
}

#[cfg(test)]
mod tests {
    use super::super::grid::FINE;
    use super::*;

    #[test]
    fn multigrid_converges_over_cliffs() {
        let grid = Grid::new(64, 40.0, Grid::levels(0.0, 25.0, 1000.0, 3500.0));
        let fine = 64 * FINE;
        // A plateau with vertical sides, a steep cone, and noise.
        let relief: Vec<f32> = (0..fine * fine)
            .map(|a| {
                let (x, y) = ((a % fine) as f32 * 10.0, (a / fine) as f32 * 10.0);
                let plateau: f32 =
                    if x > 600.0 && x < 1100.0 && y > 500.0 && y < 1900.0 { 420.0 } else { 90.0 };
                let cone = 700.0 - 1.5 * ((x - 1800.0).powi(2) + (y - 1300.0).powi(2)).sqrt();
                plateau.max(cone) + 15.0 * ((a * 7919 % 101) as f32 / 101.0)
            })
            .collect();
        let open = Openings::new(&grid, &relief);
        let mut pressure = Pressure::new(&grid, &open);
        // Any set of flows between open cells gives a right-hand side that has a solution.
        let (n, nz) = (grid.n, grid.nz);
        for c in 0..n * n {
            let west = Level::neighbours(n, c)[0];
            for k in 0..nz {
                let flow = open.west[c * nz + k] * (((c * 31 + k * 17) % 97) as f32 - 48.0);
                pressure.rhs()[c * nz + k] += flow;
                pressure.rhs()[west * nz + k] -= flow;
            }
        }
        pressure.solve(0);
        let mut before = pressure.error();
        let start = before;
        for cycle in 0..5 {
            pressure.cycle(0);
            let now = pressure.error();
            println!("cycle {cycle}: {now:.3e}, factor {:.3}", now / before);
            before = now;
        }
        assert!(before < 1e-3 * start, "only reached {:.1e}", before / start);
    }
}
