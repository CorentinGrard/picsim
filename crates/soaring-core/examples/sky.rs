//! Simulates the air over real terrain and saves maps of the lift and of the clouds.
//!
//! `cargo run --release -p soaring-core --example sky -- <terrain folder> <output folder> [cells] [width] [wind from] [wind speed] [dew point] [minutes]`

use soaring_core::atmosphere::live::{Detail, Weather, prepare};
use soaring_core::atmosphere::region::Region;
use soaring_core::geo::Geodetic;
use soaring_core::tileset::Tileset;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, other: f64| args.get(i).map_or(other, |a| a.parse().unwrap());
    let tiles = Arc::new(Tileset::open(Path::new(&args[0])).expect("no terrain"));
    let out = Path::new(&args[1]);
    let place = Geodetic::from_degrees(43.79, 3.80, 1000.0);
    let detail = Detail { cells: number(2, 256.0) as usize, width: number(3, 40.0), ..Default::default() };
    let weather = Weather {
        wind_from: number(4, 340.0),
        wind_speed: number(5, 7.0),
        dew_point: number(6, 15.0),
        ..Default::default()
    };
    println!("clouds expected from {:.0} m, inversion at {:.0} m", weather.condensation(), weather.mixed_to);
    let region = Region::new(tiles, place, detail.cells, detail.width);
    let clock = Instant::now();
    let mut steps = 0;
    let mut air = prepare(region, weather, &detail, place, |_| {
        steps += 1;
        true
    })
    .unwrap();
    let (grid, open, now) = (&air.flow.grid, &air.flow.open, &air.flow.now);
    let (n, nz) = (grid.n, grid.nz);
    let mean = |v: &[f32]| v.iter().map(|x| *x as f64).sum::<f64>() / v.len() as f64;
    println!(
        "{n} x {n} x {nz} cells of {:.1} m, ready after {steps} steps and {:.0} s",
        grid.dx,
        clock.elapsed().as_secs_f64()
    );
    println!(
        "heat from the ground {:.0} W/m², w* {:.1} m/s, worst outflow {:.1e}",
        mean(&air.flow.ground.heat),
        air.convective_velocity(),
        air.flow.worst_outflow()
    );
    let corner = air.region.corner;
    // Maps are written as rows from north to south, in numbers.
    let column = |a: usize, b: usize| {
        let wrap = |c: i64| c.rem_euclid(n as i64) as usize;
        wrap(corner[1] + (n - 1 - b) as i64) * n + wrap(corner[0] + a as i64)
    };
    let save = |name: &str, f: &dyn Fn(usize) -> f32| {
        let bytes: Vec<u8> = (0..n * n).flat_map(|p| f(column(p % n, p / n)).to_le_bytes()).collect();
        std::fs::write(out.join(name), bytes).unwrap();
    };
    save("height.f32", &|c| open.height[c]);
    save("heat.f32", &|c| air.flow.ground.heat[c]);
    for above in [100.0, 300.0, 700.0] {
        let level = |c: usize| grid.faces.partition_point(|&z| z < open.height[c] + above).min(nz - 1);
        save(&format!("lift_{above}.f32"), &|c| now.w[c * nz + level(c)]);
        save(&format!("east_{above}.f32"), &|c| now.u[c * nz + level(c)]);
        save(&format!("north_{above}.f32"), &|c| now.v[c * nz + level(c)]);
    }
    let clock = Instant::now();
    let clouds = air.clouds();
    let shadows = clock.elapsed().as_secs_f64() * 1e3;
    let picture = clouds.picture();
    let all = clock.elapsed().as_secs_f64() * 1e3;
    println!("clouds and shadows in {shadows:.0} ms, picture in {:.0} ms", all - shadows);
    save("shade.f32", &|c| clouds.shade[c]);
    if let Some(picture) = picture {
        println!("picture of {} levels from {:.0} m", picture.levels, picture.base);
        save("empty.f32", &|c| picture.empty[c] as f32);
        save("lowest.f32", &|c| {
            (0..picture.levels).map(|k| picture.cells[k * n * n + c][0]).max().unwrap() as f32
        });
    }
    let (clock, before, mut steps) = (Instant::now(), air.flow.time, 0);
    let mut next = before;
    while air.flow.time < before + 60.0 * number(7, 5.0) {
        if air.flow.time >= next {
            next += 60.0;
            let (clouds, now) = (air.clouds(), &air.flow.now);
            let (low, high) = clouds.extent().unwrap_or_default();
            println!(
                "{:4.0} min: {:4.1}% covered, from {low:.0} to {high:.0} m, {:.1} g/m³ at most, lift {:.1} m/s, heat {:.0} W/m²",
                (air.flow.time - before) / 60.0,
                clouds.cover() * 100.0,
                clouds.water.iter().copied().fold(0.0, f32::max) * 1e3,
                now.w.iter().copied().fold(0.0, f32::max),
                mean(&air.flow.ground.heat),
            );
        }
        air.step(place);
        steps += 1;
    }
    let (spent, passed) = (clock.elapsed().as_secs_f64(), air.flow.time - before);
    println!(
        "steps of {:.2} s take {:.0} ms on all threads",
        passed / steps as f64,
        spent * 1e3 / steps as f64
    );
}
