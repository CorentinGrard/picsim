//! Simulates the air over real terrain and saves maps of the lift.
//!
//! `cargo run --release -p soaring-core --example sky -- <terrain folder> <output folder> [cells] [width] [wind from] [wind speed]`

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
    let weather = Weather { wind_from: number(4, 340.0), wind_speed: number(5, 7.0), ..Default::default() };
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
    let before = air.flow.time;
    for _ in 0..10 {
        air.step(place);
    }
    let (spent, passed) = (clock.elapsed().as_secs_f64(), air.flow.time - before);
    println!("steps of {:.2} s take {:.0} ms on all threads", passed / 10.0, spent * 100.0);
}
