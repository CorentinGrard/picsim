//! The grid, and how the ground cuts it.

use crate::air;
use rayon::prelude::*;

/// Points per cell side at which the relief is known.
pub const FINE: usize = 4;
/// Cells with less open volume than this are treated as ground.
const SMALLEST: f32 = 0.05;
/// Sides of cells that are less open than this are closed: the wind through a slit has little to do with that around it.
const SLIT: f32 = 0.1;

/// Sizes of the cells. All columns share the same levels.
#[derive(Clone, Debug)]
pub struct Grid {
    /// Cells along each horizontal side.
    pub n: usize,
    pub nz: usize,
    /// Width of a cell, metres.
    pub dx: f32,
    /// Height above sea level of the horizontal faces, `nz + 1` values.
    pub faces: Vec<f32>,
    pub centres: Vec<f32>,
    pub dz: Vec<f32>,
    /// Distance between the centres on both sides of each face.
    pub dzf: Vec<f32>,
    /// Density of the standard atmosphere at centres and faces, kg/m³.
    pub rho: Vec<f32>,
    pub rhof: Vec<f32>,
    /// One over the mass of air per m² in each cell, one over that between the centres on both
    /// sides of each face, and one over `dzf`.
    pub thin: Vec<f32>,
    pub thin_face: Vec<f32>,
    pub across: Vec<f32>,
}

/// Values the processor handles at once. Columns are a multiple of it, so none is left over.
const LANES: usize = 8;

impl Grid {
    pub fn new(n: usize, dx: f32, faces: Vec<f32>) -> Self {
        let nz = faces.len() - 1;
        let centres: Vec<f32> = faces.windows(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        let dz: Vec<f32> = faces.windows(2).map(|f| f[1] - f[0]).collect();
        let mut dzf = vec![dz[0]; nz + 1];
        for k in 1..nz {
            dzf[k] = centres[k] - centres[k - 1];
        }
        dzf[nz] = dz[nz - 1];
        let density = |z: &f32| air::density(*z as f64) as f32;
        let rho: Vec<f32> = centres.iter().map(density).collect();
        let rhof: Vec<f32> = faces.iter().map(density).collect();
        let over = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| 1.0 / (a * b)).collect::<Vec<f32>>();
        let (thin, thin_face) = (over(&rho, &dz), over(&rhof, &dzf));
        let across = dzf.iter().map(|d| 1.0 / d).collect();
        Self { n, nz, dx, faces, centres, dz, dzf, rho, rhof, thin, thin_face, across }
    }

    /// Levels of equal thickness up to `even`, then growing by a tenth each until `top`.
    pub fn levels(base: f32, dz: f32, even: f32, top: f32) -> Vec<f32> {
        let (mut faces, mut step) = (vec![base], dz);
        while *faces.last().unwrap() < top || !(faces.len() - 1).is_multiple_of(LANES) {
            let z = faces.last().unwrap() + step;
            faces.push(z);
            if z >= even {
                step = (step * 1.1).min(5.0 * dz);
            }
        }
        faces
    }

    pub fn cells(&self) -> usize {
        self.n * self.n * self.nz
    }
}

/// What the ground leaves open in each cell, from 0 (ground) to 1 (air).
///
/// West, south and bottom faces belong to the cell. Above `clear`, everything in a column and
/// around it is open and these values need not be read.
pub struct Openings {
    pub west: Vec<f32>,
    pub south: Vec<f32>,
    pub bottom: Vec<f32>,
    /// Volume used to share out what enters a cell. Slightly enlarged in sliver cells for stability.
    pub volume: Vec<f32>,
    /// First cell with air in it.
    pub first: Vec<u32>,
    /// First cells whose west, south and bottom faces are open. A crest between two columns closes the first two higher than
    /// the ground of either.
    pub sides: Vec<[u32; 3]>,
    pub clear: Vec<u32>,
    /// Mean height of the ground in each column.
    pub height: Vec<f32>,
    /// Slope of the ground eastwards and northwards.
    pub slope: Vec<[f32; 2]>,
}

impl Openings {
    /// Those of no cell at all.
    pub fn none() -> Self {
        let none = Vec::new;
        Self {
            west: none(),
            south: none(),
            bottom: none(),
            volume: none(),
            first: Vec::new(),
            sides: Vec::new(),
            clear: Vec::new(),
            height: none(),
            slope: Vec::new(),
        }
    }

    /// `relief` holds heights every `dx / FINE`, row by row from the south-west corner, wrapping around.
    pub fn new(grid: &Grid, relief: &[f32]) -> Self {
        let (n, nz) = (grid.n, grid.nz);
        let fine = n * FINE;
        assert_eq!(relief.len(), fine * fine);
        let at = |a: usize, b: usize| relief[(b % fine) * fine + a % fine];
        let weight = |s: usize| if s == 0 || s == FINE { 0.5 / FINE as f32 } else { 1.0 / FINE as f32 };
        let mut open = Self {
            west: vec![0.0; n * n * nz],
            south: vec![0.0; n * n * nz],
            bottom: vec![0.0; n * n * nz],
            volume: vec![0.0; n * n * nz],
            first: vec![0; n * n],
            sides: vec![[0; 3]; n * n],
            clear: vec![0; n * n],
            height: vec![0.0; n * n],
            slope: vec![[0.0; 2]; n * n],
        };
        let mut tops = vec![0u32; n * n];
        (
            open.west.par_chunks_mut(nz),
            open.south.par_chunks_mut(nz),
            open.bottom.par_chunks_mut(nz),
            open.volume.par_chunks_mut(nz),
            open.height.par_iter_mut(),
            tops.par_iter_mut(),
            open.first.par_iter_mut(),
        )
            .into_par_iter()
            .enumerate()
            .for_each(|(c, (west, south, bottom, volume, height, top, first))| {
                let (a, b) = (c % n * FINE, c / n * FINE);
                let mut highest = f32::MIN;
                for t in 0..=FINE {
                    for s in 0..=FINE {
                        let (h, w) = (at(a + s, b + t), weight(s) * weight(t));
                        *height += w * h;
                        highest = highest.max(h);
                        for k in 0..nz {
                            let part = ((grid.faces[k + 1] - h) / grid.dz[k]).clamp(0.0, 1.0);
                            volume[k] += w * part;
                            if s == 0 {
                                west[k] += weight(t) * part;
                            }
                            if t == 0 {
                                south[k] += weight(s) * part;
                            }
                            if grid.faces[k] > h {
                                bottom[k] += w;
                            }
                        }
                    }
                }
                *top = grid.faces.partition_point(|&z| z <= highest).min(nz) as u32;
                *first = volume.iter().position(|&v| v >= SMALLEST).unwrap_or(nz) as u32;
            });
        let first = open.first.clone();
        let around = |c: usize| {
            let (i, j) = (c % n, c / n);
            let (w, e, s, no) = ((i + n - 1) % n, (i + 1) % n, (j + n - 1) % n, (j + 1) % n);
            [s * n + w, s * n + i, s * n + e, j * n + w, c, j * n + e, no * n + w, no * n + i, no * n + e]
        };
        let height = open.height.clone();
        (
            open.west.par_chunks_mut(nz),
            open.south.par_chunks_mut(nz),
            open.bottom.par_chunks_mut(nz),
            open.volume.par_chunks_mut(nz),
            open.clear.par_iter_mut(),
            open.slope.par_iter_mut(),
            open.sides.par_iter_mut(),
        )
            .into_par_iter()
            .enumerate()
            .for_each(|(c, (west, south, bottom, volume, clear, slope, sides))| {
                let near = around(c);
                let own = first[c] as usize;
                west[..own.max(first[near[3]] as usize)].fill(0.0);
                south[..own.max(first[near[1]] as usize)].fill(0.0);
                bottom[..(own + 1).min(nz)].fill(0.0);
                for side in [&mut *west, &mut *south] {
                    side.iter_mut().filter(|part| **part < SLIT).for_each(|part| *part = 0.0);
                }
                *sides = [&*west, &*south, &*bottom]
                    .map(|side| side.iter().position(|&part| part > 0.0).unwrap_or(nz) as u32);
                volume[..own].fill(0.0);
                for v in &mut volume[own..] {
                    *v = v.max(0.3);
                }
                *clear = near.iter().map(|&m| tops[m].max(first[m] + 1)).max().unwrap().min(nz as u32);
                let d = 2.0 * grid.dx;
                *slope = [(height[near[5]] - height[near[3]]) / d, (height[near[7]] - height[near[1]]) / d];
            });
        open
    }

    pub fn flat(grid: &Grid, height: f32) -> Self {
        Self::new(grid, &vec![height; (grid.n * FINE).pow(2)])
    }
}
