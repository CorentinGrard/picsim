//! Writes how high the clouds begin above each place of the detailed simulation, for `tools/skies.py` to compare with
//! real skies.
//!
//!     cargo run --release -p soaring-core --example bases -- <file to write>
//!
//! `HOUR`, `WARM`, `DEW`, `TOP`, `FROM`, `WIND`, `ALOFT` (m/s), `DAY`, `LOW`, `MIDDLE` and `HIGH` change the weather. `LATER` waits so many
//! minutes before looking, and `CELLS` makes the same square of fewer cells, to be faster. It also prints the air level by
//! level: potential temperature and water less those of the weather, humidity, the part of the level inside clouds, and how
//! fast the strongest twentieth of the air rises, on average.
//!
//! The file starts with a line of JSON. Then come the heights above the sea of the lower side of the clouds, metres, as
//! 32-bit numbers in rows from the south-west, or NaN where there is no cloud. Those of their upper side follow.
use soaring_core::atmosphere::climate;
use soaring_core::atmosphere::clouds::EXTINCTION;
use soaring_core::atmosphere::live::{Detail, Weather, prepare};
use soaring_core::atmosphere::region::Region;
use soaring_core::{geo::Geodetic, tileset::Tileset};
use std::{path::Path, sync::Arc};

fn main() {
    let path = std::env::args().nth(1).expect("which file to write?");
    let of = |name: &str, usual: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    let tiles = Arc::new(Tileset::open(Path::new("data/terrain/lfnl")).expect("no terrain"));
    let place = Geodetic::from_degrees(43.79, 3.80, 1000.0);
    let usual = Weather::default();
    let day = of("DAY", usual.day);
    let weather = Weather {
        day,
        hour: of("HOUR", usual.hour),
        wind_from: of("FROM", usual.wind_from),
        wind_speed: of("WIND", usual.wind_speed),
        wind_aloft: of("ALOFT", of("WIND", usual.wind_aloft)),
        temperature: of("WARM", usual.temperature),
        dew_point: of("DEW", usual.dew_point),
        mixed_to: of("TOP", usual.mixed_to),
        low: of("LOW", 0.0),
        middle: of("MIDDLE", 0.0),
        high: of("HIGH", 0.0),
        sea: climate::sea(day, place.lat, place.lon),
        soil: climate::soil(day, place.lat, place.lon),
        ..usual
    };
    let (condensation, wind, from) = (weather.condensation(), weather.wind_speed, weather.wind_from);
    let usual = Detail::default();
    let cells = of("CELLS", usual.cells as f64);
    let width = usual.width * usual.cells as f64 / cells;
    let detail = Detail { cells: cells as usize, width, ..usual };
    let region = Region::new(tiles, place, detail.cells, detail.width);
    let mut air = prepare(region, weather, &detail, place, |_| true).expect("nobody stopped it");
    let until = air.flow.time + 60.0 * of("LATER", 0.0);
    while air.flow.time < until {
        air.step(place);
    }
    let clouds = air.clouds();
    let (flow, nz) = (&air.flow, air.flow.grid.nz);
    for k in (0..nz).step_by(3) {
        let (now, around, many) = (&flow.now, &flow.background, (cells * cells) as f32);
        let mean =
            |of: &dyn Fn(usize) -> f32| (0..now.t.len() / nz).map(|c| of(c * nz + k)).sum::<f32>() / many;
        let [warm, water] = [&now.t, &now.q].map(|field| mean(&|i| field[i]));
        let mut rises: Vec<f32> = (0..now.w.len() / nz).map(|c| now.w[c * nz + k]).collect();
        rises.sort_by(|a, b| b.total_cmp(a));
        let best = &rises[..rises.len() / 20];
        println!(
            "{:5.0} m: {:+.2} K, {:+.2} g/kg, {:3.0}% moist, {:4.1}% cloud, {:.1} m/s up",
            flow.grid.centres[k],
            warm - around.t[k],
            1000.0 * (water - around.q[k]),
            100.0 * mean(&|i| flow.vapour.full(k, now.t[i], now.q[i]).min(1.0) as f32),
            100.0 * mean(&|i| (flow.vapour.full(k, now.t[i], now.q[i]) > 1.0) as u8 as f32),
            best.iter().sum::<f32>() / best.len() as f32,
        );
    }

    let columns = clouds.n * clouds.n;
    let water = |level: usize, column: usize| clouds.water[level * columns + column];
    // Lower and upper side.
    let sides = |column: usize| {
        let all: f32 = (0..clouds.levels).map(|k| water(k, column).max(0.0)).sum();
        // Too thin to be seen from below.
        if all * clouds.thickness * EXTINCTION <= 1.0 {
            return [f32::NAN; 2];
        }
        let first = (0..clouds.levels).find(|&k| water(k, column) > 0.0).unwrap_or(0);
        let last = (first..clouds.levels).take_while(|&k| water(k, column) > 0.0).last().unwrap_or(first);
        let middle = |level: usize| clouds.base + (level as f32 + 0.5) * clouds.thickness;
        // Between the last level with droplets and the next one without.
        let edge = |here: usize, next: usize| {
            let (here, next) = (water(here, column), water(next, column));
            clouds.thickness * (here / (here - next)).clamp(0.0, 1.0)
        };
        let base = middle(first) - if first > 0 { edge(first, first - 1) } else { 0.0 };
        let top = middle(last) + if last + 1 < clouds.levels { edge(last, last + 1) } else { 0.0 };
        [base, top]
    };
    let mut bytes = format!(
        "{{\"cells\": {}, \"width\": {}, \"wind\": {wind}, \"from\": {from}, \"condensation\": {condensation}}}\n",
        clouds.n, clouds.width
    )
    .into_bytes();
    let sides: Vec<[f32; 2]> = (0..columns).map(sides).collect();
    for side in 0..2 {
        bytes.extend(sides.iter().flat_map(|of| of[side].to_le_bytes()));
    }
    std::fs::write(&path, bytes).expect("cannot write");
    println!("{:.0}% of the sky covered, condensation at {condensation:.0} m", 100.0 * clouds.cover());
}
