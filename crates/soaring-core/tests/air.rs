//! Compares the simulated air with theory and measurements.

mod bomex;

use glam::DVec3;
use soaring_core::air::Air;
use soaring_core::atmosphere::clouds::{DRIEST, SPREAD, WETTEST};
use soaring_core::atmosphere::flow::{Background, Flow, Ground, REFERENCE};
use soaring_core::atmosphere::grid::{FINE, Grid, Openings};
use soaring_core::atmosphere::live::{Atmosphere, Detail, LiveAir, Patch, Weather, Wind};
use soaring_core::atmosphere::region::Region;
use soaring_core::atmosphere::threads::{APART, FASTER, POINTS, Threads};
use soaring_core::flight::Flight;
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::twin_iii;
use soaring_core::tileset::Tileset;
use std::path::PathBuf;
use std::sync::Arc;

fn calm(grid: &Grid, u: f32, v: f32) -> Background {
    let nz = grid.nz;
    Background {
        u: vec![u; nz],
        v: vec![v; nz],
        t: vec![0.0; nz],
        q: vec![0.0; nz],
        pressure: 101_325.0,
        coriolis: 0.0,
        sponge: vec![0.0; nz],
        slow: None,
    }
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

/// Wind over hills that were measured reaches up to about twice that far away (Askervein: 1.9 times, Taylor and Teunissen
/// 1987). Here it comes up a cliff whose edge lies everywhere in the cells, and must not squeeze through what they leave open.
#[test]
#[ignore = "slow"]
fn the_edge_of_a_cliff_is_no_jet() {
    const WIND: f32 = 12.0;
    let (n, dx) = (64, 32.0);
    let grid = Grid::new(n, dx, Grid::levels(0.0, 24.0, 900.0, 3000.0));
    let nz = grid.nz;
    let side = n * FINE;
    let relief: Vec<f32> = (0..side * side)
        .map(|a| {
            let [x, y] = [a % side, a / side].map(|i| i as f32 * dx / FINE as f32);
            let edge = 900.0 + 60.0 * (y / (n as f32 * dx) * std::f32::consts::TAU).sin();
            // From below, 60° steep, then falling gently behind the edge.
            let up = 400.0 + 1.7 * (x - edge);
            let down = 400.0 - 0.35 * (x - edge);
            up.min(down).max(150.0)
        })
        .collect();
    let open = Openings::new(&grid, &relief);
    let (background, ground) = (calm(&grid, WIND, 0.0), Ground::even(&grid, 0.0, 0.1));
    let mut flow = Flow::new(grid, open, background, ground);
    let mut most = (0.0f32, 0.0, 0.0);
    let mut lift = (0.0f32, 0.0);
    while flow.time < 600.0 {
        flow.step();
        // It begins with the same wind everywhere, which is a shock.
        for c in (0..n * n).filter(|_| flow.time > 200.0) {
            for k in flow.open.first[c] as usize..nz / 2 {
                let speed = flow.now.u[c * nz + k].hypot(flow.now.v[c * nz + k]);
                if speed > most.0 {
                    most = (speed, flow.grid.centres[k] - flow.open.height[c], flow.time as f32);
                }
                let up = flow.now.w[c * nz + k];
                if up > lift.0 {
                    lift = (up, flow.grid.faces[k] - flow.open.height[c]);
                }
            }
        }
    }
    println!(
        "up to {:.1} times the wind, {:.0} m above the ground, after {:.0} s",
        most.0 / WIND,
        most.1,
        most.2
    );
    println!("lift of up to {:.1} times the wind, {:.0} m above the ground", lift.0 / WIND, lift.1);
    assert!((1.2..2.1).contains(&(most.0 / WIND)));
    assert!((0.5..1.7).contains(&(lift.0 / WIND)));
}

#[test]
fn air_keeps_the_heat_and_water_it_receives() {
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
    let (background, mut ground) = (calm(&grid, 3.0, 2.0), Ground::even(&grid, 200.0, 0.1));
    ground.moisture.fill(1e-4);
    let mut flow = Flow::new(grid, open, background, ground);
    let content = |flow: &Flow, of: &[f32]| -> f64 {
        let g = &flow.grid;
        (0..g.cells())
            .map(|a| {
                let k = a % nz;
                let volume = flow.open.volume[a] as f64 * g.dz[k] as f64;
                of[a] as f64 * volume * g.rho[k] as f64
            })
            .sum::<f64>()
            / (n * n) as f64
    };
    let before = content(&flow, &flow.now.t);
    while flow.time < 900.0 {
        flow.step();
    }
    let (received, gained) = (200.0 * flow.time, (content(&flow, &flow.now.t) - before) * 1004.7);
    println!("received {received:.0} J/m², gained {gained:.0}");
    assert!((gained / received - 1.0).abs() < 0.02);
    let (received, gained) = (1e-4 * flow.time, content(&flow, &flow.now.q));
    println!("received {received:.4} kg/m² of water, gained {gained:.4}");
    assert!((gained / received - 1.0).abs() < 0.02);
    assert!(flow.worst_outflow() < 2e-3, "air piles up: {}", flow.worst_outflow());
}

/// Lenschow, Wyngaard and Pennell (1980) measured thermals from aircraft over flat ground.
#[test]
#[ignore = "slow"]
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
#[ignore = "slow"]
fn cumulus_cover_the_sky_as_in_other_models() {
    // One hour and a half instead of six, on slightly thicker cells.
    let report = bomex::run(1.5, 64, 100.0, 50.0);
    let late: Vec<f64> = report.covers.iter().filter(|c| c.0 > 45.0).map(|c| c.1).collect();
    let cover = late.iter().sum::<f64>() / late.len() as f64;
    let most = report.levels.iter().max_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
    println!("{:.1}% covered, most at {:.0} m with {:.1}%", cover * 100.0, most[0], most[1] * 100.0);
    assert!((0.08..0.17).contains(&cover));
    assert!((500.0..750.0).contains(&most[0]) && (0.04..0.09).contains(&most[1]));
}

/// Forty minutes of a day over flat grass at sea level.
fn grassland(dew_point: f64) -> Atmosphere {
    let place = Geodetic::from_degrees(43.8, 3.8, 600.0);
    let weather = Weather { dew_point, station: 0.0, wind_speed: 3.0, ..Default::default() };
    let mut air = Atmosphere::new(Region::new(nowhere(), place, 64, 100.0), weather, 60.0, 11.0);
    while air.flow.time < 2400.0 {
        air.step(place);
    }
    air
}

#[test]
#[ignore = "slow"]
fn clouds_start_at_the_dew_point_and_shade_the_ground() {
    let air = grassland(15.0);
    let (clouds, expected) = (air.clouds(), air.weather.condensation() as f32);
    let (low, high) = clouds.extent().expect("no cloud");
    println!("clouds from {low:.0} to {high:.0} m, expected {expected:.0}, cover {:.2}", clouds.cover());
    assert!((low - expected).abs() < 200.0);
    assert!((0.05..0.6).contains(&clouds.cover()));
    // The ground follows the light with a delay, so compare the darkest places with the brightest.
    let mut order: Vec<usize> = (0..clouds.shade.len()).collect();
    order.sort_by(|&a, &b| clouds.shade[a].total_cmp(&clouds.shade[b]));
    let heat = |c: &[usize]| c.iter().map(|&c| air.flow.ground.heat[c]).sum::<f32>() / c.len() as f32;
    let (dark, bright) = (heat(&order[..100]), heat(&order[order.len() - 100..]));
    println!("the ground gives {dark:.0} W/m² in the shade and {bright:.0} in the sun");
    assert!(clouds.shade[order[0]] < 0.6 && dark < 0.8 * bright);

    // Nobody begins a flight inside a cloud: here, in the darkest place of the ground.
    let (lat, lon) = {
        let [x, y] = air.region.square().place(order[0]);
        soaring_core::geo::from_square(x, 1.0 - y)
    };
    let patch = Patch::new(&air, Geodetic { lat, lon, height: 0.0 });
    let from = |height: f64| patch.clear_height(Geodetic { lat, lon, height }, 300.0);
    println!(
        "a flight begins at {:.0} m instead of 1600, and at {:.0} instead of 700",
        from(1600.0),
        from(700.0)
    );
    assert!(from(700.0) == 700.0 && from(4500.0) == 4500.0);
    assert!((800.0..expected as f64 + 100.0).contains(&from(1600.0)));

    // Where the air is well mixed, only eddies too small for the cells move the base, by about 30 m: what the air gains by
    // rising is not taken for more of them.
    let mut air = air;
    let base = air.flow.grid.faces.partition_point(|&z| z < expected);
    let t = air.flow.now.t[base];
    let q = air.flow.vapour.holds(base, t);
    air.flow.now.t.fill(t);
    air.flow.now.q.fill(q);
    let picture = air.clouds().picture().expect("no cloud");
    let level = |k: usize| picture.cells[k * picture.n * picture.n].map(|x| x as f32 / 255.0);
    let water = |k: usize| level(k)[0] * (DRIEST + WETTEST) - DRIEST;
    let first = (0..picture.levels).find(|&k| water(k) > 0.0).unwrap();
    let gain = (water(first + 2) - water(first)) / (2.0 * picture.thickness);
    let moves = level(first)[1] * SPREAD / gain;
    println!("droplets gain {:.1} mg/m³ per metre, the base moves by {moves:.0} m", gain * 1e6);
    assert!((1.5e-6..2.5e-6).contains(&gain) && (15.0..35.0).contains(&moves));
}

#[test]
#[ignore = "slow"]
fn dry_days_are_blue_and_rough_near_the_ground() {
    let air = grassland(3.0);
    assert!(air.weather.condensation() > air.weather.mixed_to);
    assert_eq!(air.clouds().cover(), 0.0);

    // What a glider feels on its approach, small gusts included, against measurements in the lowest
    // air under thermals (Kaimal and others 1976): vertical gusts grow as the cube root of height.
    let middle = Geodetic::from_degrees(43.8, 3.8, 600.0);
    let wind = Wind::new(&Weather::clone(&air.weather).into(), middle, air.region.width());
    let patch = Arc::new(Patch::new(&air, middle));
    for height in [5.0, 10.0, 30.0, 100.0] {
        let mut squares = 0.0;
        for i in 0..1600 {
            let (north, east) = ((i / 40 - 20) as f64 * 1e-3, (i % 40 - 20) as f64 * 1.4e-3);
            let at = Geodetic::from_degrees(43.8 + north, 3.8 + east, height);
            let near = wind.near([patch.clone(), patch.clone()], air.flow.time, at, Some(0.0));
            squares += near.velocity(at.to_ecef()).dot(Frame::at(at).axes.y_axis).powi(2);
        }
        let felt = (squares / 1600.0).sqrt();
        let depth = air.weather.mixed_to;
        let measured = 1.34 * air.convective_velocity() as f64 * (height / depth).cbrt();
        println!("{height} m: vertical gusts of {felt:.2} m/s, measured {measured:.2}");
        assert!((0.6..1.5).contains(&(felt / measured)));
    }
}

#[test]
fn the_square_of_air_follows_the_glider_without_a_jump() {
    let start = Geodetic::from_degrees(43.8, 3.8, 600.0);
    let region = Region::new(nowhere(), start, 32, 100.0);
    let weather = Weather { wind_speed: 5.0, wind_from: 270.0, ..Default::default() };
    let wind = Wind::new(&weather.clone().into(), start, region.width());
    let mut air = Atmosphere::new(region, weather, 60.0, 12.0);
    while air.flow.time < 900.0 {
        air.step(start);
    }
    let feel = |air: &Atmosphere| {
        let patch = Arc::new(Patch::new(air, start));
        let near = wind.near([patch.clone(), patch], air.flow.time, start, None);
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
#[ignore = "slow"]
fn threads_show_the_wind_as_it_is() {
    let place = Geodetic::from_degrees(43.8, 3.8, 600.0);
    let region = Region::new(nowhere(), place, 128, 100.0);
    let weather = Weather { wind_speed: 6.0, wind_from: 270.0, ..Default::default() };
    let mut air = Atmosphere::new(region, weather.clone(), 90.0, 12.0);
    while air.flow.time < 900.0 {
        air.step(place);
    }
    let patch = Patch::wide(&air, place, 2);
    let mut threads = Threads::new(1000);
    threads.advance(&patch, place, 0.0);
    let start: Vec<[f32; 8]> = threads.heads().collect();
    for _ in 0..20 {
        threads.advance(&patch, place, 0.05);
    }
    // Those that did not start again elsewhere went where the wind blows, as much faster as they should.
    let moves = |a: &[f32; 8], b: &[f32; 8]| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let near_enough = |m: &[f32; 3]| m.iter().all(|m| m.abs() < 75.0);
    let kept: Vec<[f32; 3]> =
        start.iter().zip(threads.heads()).map(|(a, b)| moves(a, &b)).filter(near_enough).collect();
    assert!(kept.len() > 800, "{} threads left", kept.len());
    let mean = |a: usize| kept.iter().map(|m| m[a]).sum::<f32>() / kept.len() as f32 / FASTER;
    // The air itself where each thread was, looked up with what moves the glider, gusts left aside.
    let wind = Wind::new(&weather.clone().into(), place, air.region.width());
    let near = Arc::new(Patch::new(&air, place));
    let frame = threads.frame().unwrap();
    let mut air_mean = DVec3::ZERO;
    for h in &start {
        let at = Geodetic::from_ecef(frame.to_ecef(DVec3::new(h[0] as f64, h[1] as f64, h[2] as f64)));
        let felt = wind.near([near.clone(), near.clone()], air.flow.time, at, None).velocity(at.to_ecef());
        air_mean += frame.axes.transpose() * felt / start.len() as f64;
    }
    let moved = DVec3::from([0, 1, 2].map(|a| mean(a) as f64));
    println!("threads move at {moved:.1} m/s towards east, up and south, and the air at {air_mean:.1}");
    assert!(air_mean.x > 4.0 && (moved - air_mean).length() < 0.4);

    // Each point follows the one before, without a gap, even in threads that have just started.
    let (latest, _) = threads.latest();
    let points = threads.trails().unwrap().to_vec();
    for (head, points) in threads.heads().zip(points.as_chunks::<POINTS>().0) {
        assert!(points.iter().all(|p| p[1] > 0.0), "under the ground");
        let ordered = (0..POINTS).map(|back| points[(latest + POINTS - back) % POINTS]);
        let mut last = [head[0], head[1], head[2]];
        for p in ordered {
            let gap = (0..3).map(|a| (p[a] - last[a]).powi(2)).sum::<f32>().sqrt();
            assert!(gap < 25.0 * APART * FASTER, "a gap of {gap:.0} m");
            last = [p[0], p[1], p[2]];
        }
    }

    // When the glider has gone far, coordinates start elsewhere, but the threads stay where they are.
    let on_earth = |threads: &Threads| -> Vec<_> {
        let frame = threads.frame().unwrap();
        // The earth is round: whoever draws them must lower them as much.
        let lower = |h: &[f32; 8]| (h[0] * h[0] + h[2] * h[2]) as f64 / (2.0 * 6_371_000.0);
        let place = |h: [f32; 8]| DVec3::new(h[0] as f64, h[1] as f64 - lower(&h), h[2] as f64);
        threads.heads().map(|h| frame.to_ecef(place(h))).collect()
    };
    let before = on_earth(&threads);
    let far = Geodetic::from_degrees(43.8, 3.88, 600.0);
    threads.advance(&patch, far, 0.0);
    let glider = far.to_ecef();
    let mut stayed: Vec<f64> = before
        .iter()
        .zip(on_earth(&threads))
        .filter(|(a, _)| (**a - glider).length() < 2500.0)
        .map(|(a, b)| (*a - b).length())
        .collect();
    stayed.sort_by(f64::total_cmp);
    let half = stayed[stayed.len() / 2];
    println!("after moving the origin, half of the {} threads nearby are within {half:.1} m", stayed.len());
    assert!(stayed.len() > 10 && half < 2.5);
}

#[test]
fn the_air_runs_in_the_background() {
    let place = Geodetic::from_degrees(43.8, 3.8, 500.0);
    let detail = Detail { cells: 32, width: 120.0, thickness: 90.0, threads: 2, saved: None, local: false };
    let mut air = LiveAir::start(nowhere(), Weather::default(), detail, place);
    while !air.is_ready() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // The larger part that shows the wind comes at once when somebody looks, even if time stands still.
    assert!(air.wide(false).is_none());
    let asked = std::time::Instant::now();
    while air.wide(true).is_none() {
        assert!(asked.elapsed().as_secs() < 10, "no wind to show");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(air.wide(false).is_none());

    let near = air.advance(0.0, place, None).expect("ready");
    let mut flight = Flight::new(twin_iii(), place, 0.0, 100.0 / 3.6, &near);
    // The glider starts at its airspeed relative to the wind.
    assert!((flight.readings.true_airspeed * 3.6 - 100.0).abs() < 5.0);
    let first = air.conditions().0;
    for _ in 0..1200 {
        let place = Geodetic::from_ecef(flight.state.position);
        let near = air.advance(0.05, place, None).unwrap();
        flight.advance(0.05, &near);
        std::thread::sleep(std::time::Duration::from_micros(300));
    }
    assert!(flight.state.position.is_finite());
    assert!(air.conditions().0 > first, "the air stands still");
}
