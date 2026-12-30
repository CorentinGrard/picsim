//! What takes the time while the air of a flight is prepared.
//!
//!     cargo run --release -p soaring-core --example prepare -- [file with a real day, like those of the tests]
//!
//! `HOUR` changes when the flight starts, UTC, and `THREADS` how many processor threads work: all but two if not said, as
//! in the game. `CELL` is the width of a cell, metres: 32 is usual in the game, with 320 of them each way. `LAND` is a folder
//! with other terrain, with `LAT` and `LON` for the place. For each twentieth of the progress that players see, it prints the
//! steps and the time they took.
#[path = "shared/mod.rs"]
mod shared;

use soaring_core::atmosphere::climate;
use soaring_core::atmosphere::course::Course;
use soaring_core::atmosphere::live::{Detail, Weather, prepare};
use soaring_core::atmosphere::region::Region;
use soaring_core::{geo::Geodetic, tileset::Tileset};
use std::{path::Path, sync::Arc, time::Instant};

fn main() {
    let of = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<f64>().ok());
    let land = std::env::var("LAND").unwrap_or("data/terrain/lfnl".into());
    let tiles = Arc::new(Tileset::open(Path::new(&land)).expect("no terrain"));
    let place = Geodetic::from_degrees(of("LAT").unwrap_or(43.8008), of("LON").unwrap_or(3.7825), 1000.0);
    let usual = Weather::default();
    let weather = Weather {
        hour: of("HOUR").unwrap_or(usual.hour),
        sea: climate::sea(usual.day, place.lat, place.lon),
        soil: climate::soil(usual.day, place.lat, place.lon),
        ..usual
    };
    let hour = weather.hour;
    let course: Course = match std::env::args().nth(1) {
        Some(path) => shared::real(&path, &weather),
        None => weather.into(),
    };
    let all = std::thread::available_parallelism().map_or(4, |n| n.get());
    let threads = of("THREADS").map_or(all.saturating_sub(2).max(1), |t| t as usize);
    let usual = Detail::default();
    let width = of("CELL").unwrap_or(32.0);
    let cells = ((usual.cells as f64 * usual.width / width / 16.0).round() as usize * 16).clamp(64, 320);
    let detail = Detail { cells, width, thickness: 0.75 * width, ..usual };
    let region = Region::new(tiles, place, detail.cells, detail.width);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
    let begun = Instant::now();
    let mut parts = vec![(0usize, 0.0f64); 21];
    let mut before = 0.0;
    let tell = |done: f32| {
        let now = begun.elapsed().as_secs_f64();
        let part = &mut parts[(done * 20.0) as usize];
        part.0 += 1;
        part.1 += now - before;
        before = now;
        true
    };
    pool.install(|| prepare(region, course, &detail, place, tell)).expect("nobody stopped it");
    println!(
        "{threads} threads, {cells} cells of {width} m each way, a flight from {hour} h UTC: {:.0} s",
        begun.elapsed().as_secs_f64()
    );
    for (i, (steps, seconds)) in parts.iter().enumerate().filter(|(_, part)| part.0 > 0) {
        let each = 1e3 * seconds / *steps as f64;
        println!("{:3}%: {seconds:5.1} s, {steps:4} steps of {each:4.0} ms", 5 * i);
    }
}
