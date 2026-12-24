//! Thermals over flat ground, compared with measurements.
//!
//! `cargo run --release -p soaring-core --example convection -- [cells] [width] [minutes]`

use soaring_core::atmosphere::flow::{Background, Flow, Ground, REFERENCE};
use soaring_core::atmosphere::grid::{Grid, Openings};
use std::time::Instant;

fn main() {
    let args: Vec<f32> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let option = |i: usize, other: f32| args.get(i).copied().unwrap_or(other);
    let (n, dx, minutes) = (option(0, 128.0) as usize, option(1, 50.0), option(2, 60.0));
    let grid = Grid::new(n, dx, Grid::levels(0.0, 0.8 * dx, 1900.0, 2800.0));
    let nz = grid.nz;
    let t = grid
        .centres
        .iter()
        .map(|&z| if z < 1000.0 { 0.0 } else { (0.008 * (z - 1000.0)).min(4.0) + 0.003 * (z - 1000.0) });
    let background = Background {
        u: vec![1.0; nz],
        v: vec![0.0; nz],
        t: t.collect(),
        q: vec![0.0; nz],
        pressure: 101_325.0,
        slow: None,
        coriolis: 1e-4,
        sponge: grid.centres.iter().map(|&z| 0.01 * ((z - 2200.0) / 600.0).clamp(0.0, 1.0).powi(2)).collect(),
    };
    let heat = 240.0;
    let (open, ground) = (Openings::flat(&grid, 0.0), Ground::even(&grid, heat, 0.1));
    let mut flow = Flow::new(grid, open, background, ground);
    // Something uneven to start from.
    let mut seed = 1u32;
    for c in 0..n * n {
        for k in 0..6 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            flow.now.t[c * nz + k] += 0.2 * (seed as f32 / u32::MAX as f32 - 0.5);
        }
    }
    println!("{n} x {n} x {nz} = {:.1} M cells of {dx} m", flow.grid.cells() as f32 / 1e6);
    let (clock, mut steps) = (Instant::now(), 0);
    let mut sums = vec![[0.0f64; 6]; nz];
    let mut samples = 0;
    while flow.time < minutes as f64 * 60.0 {
        flow.step();
        steps += 1;
        if flow.time > minutes as f64 * 40.0 && steps % 10 == 0 {
            samples += 1;
            for k in 0..nz {
                let mean = |f: &[f32]| (0..n * n).map(|c| f[c * nz + k] as f64).sum::<f64>() / (n * n) as f64;
                let warm = mean(&flow.now.t);
                for c in 0..n * n {
                    let w = flow.now.w[c * nz + k] as f64;
                    let below = if k > 0 { flow.now.t[c * nz + k - 1] } else { flow.now.t[c * nz] };
                    let t = 0.5 * (flow.now.t[c * nz + k] + below) as f64;
                    sums[k][0] += w * w;
                    sums[k][1] += w * w * w;
                    sums[k][2] += w * t;
                    sums[k][5] += flow.dissipation(c, k) as f64;
                    sums[k][3] += if w > 0.0 { 1.0 } else { 0.0 };
                }
                sums[k][4] += warm * (n * n) as f64;
            }
        }
    }
    let spent = clock.elapsed().as_secs_f64();
    println!(
        "{steps} steps of {:.1} s, {:.0} ms each: {:.0} times faster than real time; worst outflow {:.1e} /s",
        flow.time / steps as f64,
        spent * 1000.0 / steps as f64,
        flow.time / spent,
        flow.worst_outflow()
    );
    let all = (samples * n * n) as f64;
    let g = &flow.grid;
    let flux = |k: usize| sums[k][2] / all;
    let top = (1..nz).min_by(|&a, &b| flux(a).total_cmp(&flux(b))).unwrap();
    let zi = g.faces[top] as f64;
    let surface = heat as f64 / (1004.7 * g.rho[0] as f64);
    let star = (9.81 * surface * zi / REFERENCE as f64).cbrt();
    println!(
        "thermal layer {zi:.0} m deep ({:.0} cells), w* = {star:.2} m/s, flux at its top {:.2} of the ground's (measured: about -0.2)",
        zi / dx as f64,
        flux(top) / surface
    );
    println!(
        "  z/zi   var(w)/w*²  Lenschow   skewness  area rising  flux   temperature  dissipation zi/w*³ (measured: about 0.5)"
    );
    let mut next = 0.05;
    for k in 1..nz {
        let z = g.faces[k] as f64 / zi;
        if z >= next && z < 1.25 {
            next = z + 0.09;
            let variance = sums[k][0] / all;
            let expected = 1.8 * z.powf(2.0 / 3.0) * (1.0 - 0.8 * z).powi(2);
            println!(
                "  {z:.2}   {:.3}       {expected:.3}      {:+.2}     {:.2}         {:+.2}  {:+.2}        {:.2}",
                variance / star.powi(2),
                sums[k][1] / all / variance.powf(1.5),
                sums[k][3] / all,
                flux(k) / surface,
                sums[k][4] / all,
                sums[k][5] / all * zi / star.powi(3),
            );
        }
    }
}
