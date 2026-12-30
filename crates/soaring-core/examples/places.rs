//! The weather of several places at the same hours, as the air of the whole country makes it.
//!
//!     cargo run --release -p soaring-core --example places -- [hour] [hours more]
//!
//! `WARM`, `DEW`, `TOP`, `FROM`, `WIND`, `ALOFT`, `DAY`, `LOW`, `MIDDLE` and `HIGH` change the weather of the start. `REAL` names a file
//! with a real day at Saint-Martin-de-Londres instead, like that of the tests. For another land, `TERRAIN` is its folder, `HOME_AT`
//! a place in it, such as -23.867,17.982, and `STATION` how high the ground is there.
#[path = "shared/mod.rs"]
mod shared;

use soaring_core::atmosphere::climate;
use soaring_core::atmosphere::local::Around;
use soaring_core::atmosphere::weather::Weather;
use soaring_core::geo::Geodetic;
use soaring_core::tileset::Tileset;
use std::{path::Path, sync::Arc, time::Instant};

const PLACES: [(&str, f64, f64); 8] = [
    ("at sea", 43.20, 4.00),
    ("on the coast", 43.55, 4.05),
    ("Montpellier", 43.63, 3.85),
    ("Pic Saint-Loup", 43.79, 3.80),
    ("Ganges", 43.93, 3.71),
    ("Mont Aigoual", 44.12, 3.58),
    ("Causse Méjean", 44.25, 3.45),
    ("Mende", 44.52, 3.50),
];

fn main() {
    let args: Vec<f64> = std::env::args().skip(1).map(|a| a.parse().expect("a number")).collect();
    let of = |name: &str, usual: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    let terrain = std::env::var("TERRAIN").unwrap_or("data/terrain/lfnl".into());
    let tiles = Arc::new(Tileset::open(Path::new(&terrain)).expect("no terrain"));
    let elsewhere = std::env::var("HOME_AT").ok().map(|at| {
        let (lat, lon) = at.split_once(',').expect("latitude,longitude");
        (lat.parse::<f64>().expect("a latitude"), lon.parse::<f64>().expect("a longitude"))
    });
    let (lat, lon) = elsewhere.unwrap_or((43.79, 3.80));
    let home = Geodetic::from_degrees(lat, lon, 0.0);
    let places: Vec<(&str, f64, f64)> = match elsewhere {
        None => PLACES.to_vec(),
        Some(_) => [
            ("there", 0.0, 0.0),
            ("north", 0.3, 0.0),
            ("east", 0.0, 0.3),
            ("south", -0.3, 0.0),
            ("west", 0.0, -0.3),
        ]
        .map(|(name, north, east)| (name, lat + north, lon + east))
        .to_vec(),
    };
    let usual = Weather::default();
    let day = of("DAY", usual.day);
    let weather = Weather {
        day,
        hour: args.first().copied().unwrap_or(usual.hour),
        wind_from: of("FROM", usual.wind_from),
        wind_speed: of("WIND", usual.wind_speed),
        wind_aloft: of("ALOFT", of("WIND", usual.wind_aloft)),
        temperature: of("WARM", usual.temperature),
        dew_point: of("DEW", usual.dew_point),
        mixed_to: of("TOP", usual.mixed_to),
        station: of("STATION", usual.station),
        low: of("LOW", 0.0),
        middle: of("MIDDLE", 0.0),
        high: of("HIGH", 0.0),
        sea: climate::sea(day, home.lat, home.lon),
        soil: climate::soil(day, home.lat, home.lon),
        ..usual
    };
    let (first, more) = (weather.hour, args.get(1).copied().unwrap_or(0.0));
    println!("sea {:.1} °C, soil {:.2}", weather.sea, weather.soil);
    println!(
        "chosen: {:.1} °C, dew point {:.1}, clouds from {:.0} m, thermals to {:.0} m",
        weather.temperature,
        weather.dew_point,
        weather.condensation(),
        weather.mixed_to
    );
    let clock = Instant::now();
    let course = match std::env::var("REAL") {
        Ok(path) => shared::real(&path, &weather),
        Err(_) => weather.into(),
    };
    let mut around =
        Around::new(tiles, home, &course, first - 44.0 / 60.0, |_| true).expect("nobody stopped it");
    println!("ready in {:.0} s", clock.elapsed().as_secs_f64());
    around.goes_on(&course);
    let mut hour = first;
    while hour <= first + more + 0.01 {
        around.advance(hour, home);
        let (base, top) = around.extent(hour);
        let clouds = if base.is_finite() { format!("clouds from {base:.0} m") } else { "no clouds".into() };
        println!("{hour:.1} h: over the country, {clouds}, thermals to {top:.0} m");
        for &(name, lat, lon) in &places {
            let w = around.weather(Geodetic::from_degrees(lat, lon, 0.0), hour);
            let wind = |z: f64| {
                let [east, north] = w.wind(z);
                format!(
                    "{:3.0}° {:2.0} km/h",
                    (-east).atan2(-north).to_degrees().rem_euclid(360.0),
                    3.6 * east.hypot(north)
                )
            };
            println!(
                "  {name:15} {:4.1} °C, dew point {:4.1}, clouds from {:4.0} m, thermals to {:4.0} m; wind {} at 300 m, {} at 1000 m, {} at 2000 m, {} at 4000 m",
                w.temperature,
                w.dew_point,
                w.condensation(),
                w.mixed_to,
                wind(300.0),
                wind(1000.0),
                wind(2000.0),
                wind(4000.0)
            );
        }
        hour += 1.0;
    }
}
