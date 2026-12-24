//! Fair-weather cumulus over the ocean near Barbados: the BOMEX case of Siebesma and others (2003),
//! "A large eddy simulation intercomparison study of shallow cumulus convection", J. Atmos. Sci. 60.
//! Ten models simulated it, so ours can be compared with them.

use soaring_core::atmosphere::flow::{Background, Flow, Ground, HEAT_CAPACITY, REFERENCE, Slow};
use soaring_core::atmosphere::grid::{Grid, Openings};

/// Straight lines between points given as (height, value).
fn line(points: &[(f32, f32)], z: f32) -> f32 {
    let i = points.partition_point(|p| p.0 <= z).clamp(1, points.len() - 1);
    let ((z0, a), (z1, b)) = (points[i - 1], points[i]);
    a + (b - a) * ((z - z0) / (z1 - z0)).clamp(0.0, 1.0)
}

/// What the clouds did.
pub struct Report {
    #[allow(dead_code)] // Only the example prints it.
    pub steps: usize,
    /// Minutes, and part of the sky covered then.
    pub covers: Vec<(f64, f64)>,
    /// Second half, per level: height, part of the cells with cloud, with cloud that rises, droplets
    /// in the clouds (kg/kg), speed of the rising ones (m/s) and mean square of all vertical speeds.
    pub levels: Vec<[f64; 6]>,
}

/// Simulates `hours` over `n` by `n` cells of `dx` by `dz` metres.
pub fn run(hours: f64, n: usize, dx: f32, dz: f32) -> Report {
    let grid = Grid::new(n, dx, Grid::levels(0.0, dz, 3000.0, 3000.0));
    let nz = grid.nz;
    let each = |points: &[(f32, f32)]| grid.centres.iter().map(|&z| line(points, z)).collect::<Vec<_>>();
    let day = 86_400.0;
    let background = Background {
        u: each(&[(0.0, -10.0), (3000.0, -4.6)]),
        v: vec![0.0; nz],
        t: each(&[
            (0.0, 298.7 - REFERENCE),
            (520.0, 298.7 - REFERENCE),
            (1480.0, 302.4 - REFERENCE),
            (2000.0, 308.2 - REFERENCE),
            (3000.0, 311.85 - REFERENCE),
        ]),
        q: each(&[(0.0, 0.0170), (520.0, 0.0163), (1480.0, 0.0107), (2000.0, 0.0042), (3000.0, 0.0030)]),
        pressure: 101_500.0,
        coriolis: 0.376e-4,
        sponge: grid.centres.iter().map(|&z| 0.01 * ((z - 2500.0) / 500.0).clamp(0.0, 1.0).powi(2)).collect(),
        slow: Some(Slow {
            sinking: each(&[(0.0, 0.0), (1500.0, 0.0065), (2100.0, 0.0)]),
            warming: each(&[(0.0, -2.0 / day), (1500.0, -2.0 / day), (3000.0, 0.0)]),
            moistening: each(&[(0.0, -1.2e-8), (300.0, -1.2e-8), (500.0, 0.0)]),
        }),
    };
    let wind = each(&[(0.0, -8.75), (700.0, -8.75), (3000.0, -4.61)]);
    let mut ground = Ground::even(&grid, 8e-3 * grid.rho[0] * HEAT_CAPACITY, 5e-5);
    ground.moisture.fill(5.2e-5 * grid.rho[0]);
    let open = Openings::flat(&grid, 0.0);
    let mut flow = Flow::new(grid, open, background, ground);
    let mut seed = 1u32;
    let mut uneven = |size: f32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        size * 2.0 * (seed as f32 / u32::MAX as f32 - 0.5)
    };
    for a in 0..n * n * nz {
        flow.now.u[a] = wind[a % nz];
        if flow.grid.centres[a % nz] < 1600.0 {
            flow.now.t[a] += uneven(0.1);
            flow.now.q[a] += uneven(2.5e-5);
        }
    }
    let (mut steps, mut next) = (0, 0.0);
    let (mut covers, mut samples) = (Vec::new(), 0.0f64);
    // Per level: share of cells with cloud, droplets in them, and the same where cloud also rises.
    let mut sums = vec![[0.0f64; 5]; nz];
    let mut drops = vec![0.0; nz];
    while flow.time < hours * 3600.0 {
        flow.step();
        steps += 1;
        if flow.time < next {
            continue;
        }
        next += 60.0;
        let late = flow.time > hours * 1800.0;
        let mut covered = 0;
        for c in 0..n * n {
            let own = c * nz..(c + 1) * nz;
            flow.vapour.cloud(&flow.now.t[own.clone()], &flow.now.q[own], &mut drops);
            covered += drops.iter().any(|d| *d > 0.0) as usize;
            for k in (0..nz - 1).filter(|_| late) {
                let up = 0.5 * (flow.now.w[c * nz + k] + flow.now.w[c * nz + k + 1]) as f64;
                sums[k][4] += up * up;
                if drops[k] > 0.0 {
                    sums[k][0] += 1.0;
                    sums[k][1] += drops[k] as f64;
                    if up > 0.5 {
                        sums[k][2] += 1.0;
                        sums[k][3] += up;
                    }
                }
            }
        }
        samples += late as u32 as f64 * (n * n) as f64;
        covers.push((flow.time / 60.0, covered as f64 / (n * n) as f64));
    }
    let levels = (0..nz - 1).map(|k| {
        let s = sums[k];
        [
            flow.grid.centres[k] as f64,
            s[0] / samples,
            s[2] / samples,
            s[1] / s[0].max(1.0),
            s[3] / s[2].max(1.0),
            s[4] / samples,
        ]
    });
    Report { steps, covers, levels: levels.collect() }
}
