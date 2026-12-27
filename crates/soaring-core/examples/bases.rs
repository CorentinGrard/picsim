//! Writes how high the clouds begin above each place of the detailed simulation, for `tools/skies.py` to compare with
//! real skies.
//!
//!     cargo run --release -p soaring-core --example bases -- <file to write>
//!
//! `HOUR`, `WARM`, `DEW`, `TOP`, `FROM`, `WIND`, `ALOFT`, `DAY` and `VEIL` change the weather.
//!
//! The file starts with a line of JSON. Then come the heights above the sea, metres, as 32-bit numbers in rows from the
//! south-west, or NaN where there is no cloud.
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
        veil: of("VEIL", 0.0),
        sea: climate::sea(day, place.lat, place.lon),
        soil: climate::soil(day, place.lat, place.lon),
        ..usual
    };
    let (condensation, wind, from) = (weather.condensation(), weather.wind_speed, weather.wind_from);
    let detail = Detail::default();
    let region = Region::new(tiles, place, detail.cells, detail.width);
    let clouds = prepare(region, weather, &detail, place, |_| true).expect("nobody stopped it").clouds();

    let columns = clouds.n * clouds.n;
    let water = |level: usize, column: usize| clouds.water[level * columns + column];
    let base = |column: usize| {
        let all: f32 = (0..clouds.levels).map(|k| water(k, column).max(0.0)).sum();
        // Too thin to be seen from below.
        if all * clouds.thickness * EXTINCTION <= 1.0 {
            return f32::NAN;
        }
        let first = (0..clouds.levels).find(|&k| water(k, column) > 0.0).unwrap_or(0);
        let middle = clouds.base + (first as f32 + 0.5) * clouds.thickness;
        if first == 0 {
            return middle;
        }
        // Between the last level without droplets and the first one with some.
        let (below, here) = (water(first - 1, column), water(first, column));
        middle - clouds.thickness * (here / (here - below)).clamp(0.0, 1.0)
    };
    let mut bytes = format!(
        "{{\"cells\": {}, \"width\": {}, \"wind\": {wind}, \"from\": {from}, \"condensation\": {condensation}}}\n",
        clouds.n, clouds.width
    )
    .into_bytes();
    bytes.extend((0..columns).flat_map(|column| base(column).to_le_bytes()));
    std::fs::write(&path, bytes).expect("cannot write");
    println!("{:.0}% of the sky covered, condensation at {condensation:.0} m", 100.0 * clouds.cover());
}
