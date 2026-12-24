//! Compares the simulated air with theory and measurements.

use soaring_core::air::Air;
use soaring_core::atmosphere::flow::{Background, Flow, Ground, REFERENCE};
use soaring_core::atmosphere::grid::{FINE, Grid, Openings};
use soaring_core::atmosphere::live::{Atmosphere, Detail, LiveAir, Patch, Weather, Wind};
use soaring_core::atmosphere::region::Region;
use soaring_core::flight::Flight;
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::twin_iii;
use soaring_core::tileset::Tileset;
use std::path::PathBuf;
use std::sync::Arc;

fn calm(grid: &Grid, u: f32, v: f32) -> Background {
    let nz = grid.nz;
    Background { u: vec![u; nz], v: vec![v; nz], t: vec![0.0; nz], coriolis: 0.0, sponge: vec![0.0; nz] }
}

/// A long ridge across the wind. Its outline is a streamline of the flow around a cylinder of
/// radius `r`, `depth` metres above its axis far away, so the flow over it is known exactly.
/// Returns the height of the ridge, its steepest slope, the strongest lift and the largest error.
fn ridge(eastward: bool, r: f64, depth: f64, dx: f64, dz: f32) -> [f64; 4] {
    const WIND: f64 = 8.0;
    const BASE: f64 = 100.0;
    let n = 160;
    let middle = n as f64 * dx / 2.0;
    // Height above the axis: z (1 - r² / (x² + z²)) = depth.
    let outline = |x: f64| {
        let (mut low, mut high) = (depth, depth + 2.0 * r);
        for _ in 0..50 {
            let z = 0.5 * (low + high);
            if z * (1.0 - r * r / (x * x + z * z)) < depth { low = z } else { high = z }
        }
        low
    };
    let grid = Grid::new(n, dx as f32, Grid::levels(0.0, dz, 1000.0, 5000.0));
    let nz = grid.nz;
    let side = n * FINE;
    let relief: Vec<f32> = (0..side * side)
        .map(|a| {
            let along = if eastward { a % side } else { a / side };
            (outline(along as f64 * dx / FINE as f64 - middle) - depth + BASE) as f32
        })
        .collect();
    let open = Openings::new(&grid, &relief);
    let wind = if eastward { (WIND as f32, 0.0) } else { (0.0, WIND as f32) };
    let (background, ground) = (calm(&grid, wind.0, wind.1), Ground::even(&grid, 0.0, 0.0));
    let flow = Flow::new(grid, open, background, ground);
    let (mut worst, mut strongest, mut steepest) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..n {
        let c = if eastward { 40 * n + i } else { i * n + 40 };
        let x = (i as f64 + 0.5) * dx - middle;
        steepest = steepest.max((outline(x + 1.0) - outline(x - 1.0)).abs() / 2.0);
        for k in 1..nz {
            let z = flow.grid.faces[k] as f64 - BASE + depth;
            if x.abs() < 1000.0 && z > outline(x) + dz as f64 && z < outline(0.0) + 800.0 {
                let exact = -WIND * z * r * r * 2.0 * x / (x * x + z * z).powi(2);
                worst = worst.max((flow.now.w[c * nz + k] as f64 - exact).abs());
                strongest = strongest.max(exact);
            }
        }
    }
    let height = outline(0.0) - depth;
    println!(
        "{height:.0} m ridge, slope {:.0}%, cells {dx} m: lift up to {strongest:.2} m/s, largest error {worst:.2}",
        steepest * 100.0
    );
    [height, steepest, strongest, worst]
}

#[test]
fn wind_over_a_ridge_rises_as_theory_says() {
    for eastward in [true, false] {
        // The worst error is in the lowest cell; two cells up it is 1 to 4%, most of which is real:
        // the exact solution ignores that air gets thinner with height.
        for (radius, depth, slope) in [(150.0, 300.0, 0.1), (250.0, 150.0, 0.4), (300.0, 80.0, 0.7)] {
            let [_, steepest, strongest, worst] = ridge(eastward, radius, depth, 40.0, 25.0);
            assert!(steepest > slope && worst < 0.15 * strongest);
        }
    }
}

#[test]
fn air_warms_by_the_heat_it_receives() {
    let (n, dx) = (32, 100.0);
    let grid = Grid::new(n, dx, Grid::levels(0.0, 50.0, 1500.0, 2500.0));
    let nz = grid.nz;
    let side = n * FINE;
    // Steep hills, so that many cells are cut by the ground.
    let relief: Vec<f32> = (0..side * side)
        .map(|a| {
            let wave = |x: usize| (x as f32 / side as f32 * 4.0 * std::f32::consts::PI).sin();
            130.0 + 60.0 * wave(a % side) + 60.0 * wave(a / side)
        })
        .collect();
    let open = Openings::new(&grid, &relief);
    let (background, ground) = (calm(&grid, 3.0, 2.0), Ground::even(&grid, 200.0, 0.1));
    let mut flow = Flow::new(grid, open, background, ground);
    let content = |flow: &Flow| -> f64 {
        let g = &flow.grid;
        (0..g.cells())
            .map(|a| {
                let k = a % nz;
                let volume = flow.open.volume[a] as f64 * g.dz[k] as f64;
                flow.now.t[a] as f64 * volume * g.rho[k] as f64 * 1004.7
            })
            .sum::<f64>()
            / (n * n) as f64
    };
    let before = content(&flow);
    while flow.time < 900.0 {
        flow.step();
    }
    let (received, gained) = (200.0 * flow.time, content(&flow) - before);
    println!("received {received:.0} J/m², gained {gained:.0}");
    assert!((gained / received - 1.0).abs() < 0.02);
    assert!(flow.worst_outflow() < 2e-3, "air piles up: {}", flow.worst_outflow());
}

/// Lenschow, Wyngaard and Pennell (1980) measured thermals from aircraft over flat ground.
#[test]
fn thermals_are_as_strong_as_measured() {
    let (n, dx, heat) = (64, 80.0, 240.0);
    let grid = Grid::new(n, dx, Grid::levels(0.0, 50.0, 1800.0, 2600.0));
    let nz = grid.nz;
    let mut background = calm(&grid, 1.0, 0.0);
    for (t, z) in background.t.iter_mut().zip(&grid.centres) {
        *t = if *z < 1000.0 { 0.0 } else { (0.008 * (z - 1000.0)).min(4.0) + 0.003 * (z - 1000.0) };
    }
    let (open, ground) = (Openings::flat(&grid, 0.0), Ground::even(&grid, heat, 0.1));
    let mut flow = Flow::new(grid, open, background, ground);
    for c in 0..n * n {
        for k in 0..5 {
            flow.now.t[c * nz + k] += ((c * 7919 + k * 104_729) % 1009) as f32 / 1009.0 * 0.2 - 0.1;
        }
    }
    let (mut variance, mut carried, mut samples) = (vec![0.0f64; nz], vec![0.0f64; nz], 0);
    while flow.time < 5400.0 {
        flow.step();
        if flow.time < 3000.0 {
            continue;
        }
        samples += n * n;
        for a in 0..flow.grid.cells() {
            if a % nz > 0 {
                let w = flow.now.w[a] as f64;
                variance[a % nz] += w * w;
                carried[a % nz] += w * 0.5 * (flow.now.t[a] + flow.now.t[a - 1]) as f64;
            }
        }
    }
    let top = (1..nz).min_by(|&a, &b| carried[a].total_cmp(&carried[b])).unwrap();
    let depth = flow.grid.faces[top] as f64;
    let star = (9.81 / REFERENCE as f64 * heat as f64 / (1004.7 * flow.grid.rho[0] as f64) * depth).cbrt();
    for k in 1..nz {
        let z = flow.grid.faces[k] as f64 / depth;
        if (0.15..0.7).contains(&z) {
            let measured = 1.8 * z.powf(2.0 / 3.0) * (1.0 - 0.8 * z).powi(2);
            let simulated = variance[k] / samples as f64 / star.powi(2);
            println!("z/zi {z:.2}: {simulated:.3}, measured {measured:.3}");
            assert!((simulated / measured - 1.0).abs() < 0.35);
        }
    }
    assert!((950.0..1300.0).contains(&depth), "thermals reach {depth} m");
}

/// A flat, unknown world: no tiles at all, so everything is grass at sea level.
fn nowhere() -> Arc<Tileset> {
    Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap())
}

#[test]
fn the_square_of_air_follows_the_glider_without_a_jump() {
    let start = Geodetic::from_degrees(43.8, 3.8, 600.0);
    let region = Region::new(nowhere(), start, 32, 100.0);
    let weather = Weather { wind_speed: 5.0, wind_from: 270.0, ..Default::default() };
    let wind = Wind::new(&weather, region.width());
    let mut air = Atmosphere::new(region, weather, 60.0, 12.0);
    while air.flow.time < 900.0 {
        air.step(start);
    }
    let feel = |air: &Atmosphere| {
        let patch = Arc::new(Patch::new(air, start));
        let near = wind.near([patch.clone(), patch], air.flow.time, start);
        near.velocity(start.to_ecef())
    };
    // West wind blows east, whatever the frame.
    let local = Frame::at(start).axes.transpose() * feel(&air);
    assert!((2.0..8.0).contains(&local.x) && local.y.abs() < 5.0, "{local}");

    // One step with the square in place, and one after moving it by a kilometre: same air here.
    let corner = air.region.corner;
    let elsewhere = Geodetic::from_degrees(43.8, 3.8125, 600.0);
    let before = feel(&air);
    let dt = air.step(elsewhere) as f64;
    assert!(air.region.corner[0] > corner[0]);
    let change = (feel(&air) - before).length();
    println!(
        "moved {} cells, wind changed by {change:.2} m/s in {dt:.1} s",
        air.region.corner[0] - corner[0]
    );
    assert!(change < 0.6);
}

#[test]
fn the_air_runs_in_the_background() {
    let place = Geodetic::from_degrees(43.8, 3.8, 500.0);
    let detail = Detail { cells: 32, width: 120.0, thickness: 90.0, threads: 2, saved: None };
    let mut air = LiveAir::start(nowhere(), Weather::default(), detail, place);
    while !air.is_ready() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let near = air.advance(0.0, place).expect("ready");
    let mut flight = Flight::new(twin_iii(), place, 0.0, 100.0 / 3.6, &near);
    // The glider starts at its airspeed relative to the wind.
    assert!((flight.readings.true_airspeed * 3.6 - 100.0).abs() < 5.0);
    let first = air.conditions().0;
    for _ in 0..1200 {
        let place = Geodetic::from_ecef(flight.state.position);
        let near = air.advance(0.05, place).unwrap();
        flight.advance(0.05, &near);
        std::thread::sleep(std::time::Duration::from_micros(300));
    }
    assert!(flight.state.position.is_finite());
    assert!(air.conditions().0 > first, "the air stands still");
}
