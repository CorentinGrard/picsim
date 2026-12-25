//! The weather of several places at the same hours, as the air of the whole country makes it.
//!
//!     cargo run --release -p soaring-core --example places -- [hour] [hours more]
//!
//! `WARM`, `DEW`, `TOP`, `FROM`, `WIND`, `ALOFT` and `DAY` change the weather of the start. `REAL` names a file with a
//! real day at Saint-Martin-de-Londres instead, like that of the tests.
use soaring_core::atmosphere::climate;
use soaring_core::atmosphere::course::Course;
use soaring_core::atmosphere::local::Around;
use soaring_core::atmosphere::real_day::{Hour, RealDay, Said};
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

/// The course of a real day from a file: see `day` in tests/real_day.rs.
fn real(path: &str, ground: &Weather) -> Course {
    const PRESSURES: [f64; 15] =
        [1000., 975., 950., 925., 900., 850., 800., 700., 600., 500., 400., 300., 250., 200., 150.];
    let text = std::fs::read_to_string(path).expect("no such day");
    let hour = |line: &str| {
        let n: Vec<f64> = line.split(' ').map(|w| w.parse().expect("a number")).collect();
        let said = |(&pressure, l): (&f64, &[f64])| Said {
            pressure,
            height: l[0],
            temperature: l[1],
            humidity: l[2],
            wind_speed: l[3],
            wind_from: l[4],
        };
        let levels = PRESSURES.iter().zip(n[7..].chunks(5)).map(said).collect();
        let (middle, high) = (n[4] / 100.0, n[5] / 100.0);
        Hour { temperature: n[1], dew_point: n[2], pressure: n[3], middle, high, mixed: n[6], levels }
    };
    let day = RealDay(text.lines().filter(|l| !l.starts_with('#')).map(hour).collect());
    let at = |hour: f64| Weather {
        sea: ground.sea,
        soil: ground.soil,
        ..day.weather(ground.day, hour, 181.0).expect("too little is known")
    };
    Course::new(at(ground.hour), (0..day.0.len()).map(|h| at(h as f64)))
}

fn main() {
    let args: Vec<f64> = std::env::args().skip(1).map(|a| a.parse().expect("a number")).collect();
    let of = |name: &str, usual: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    let tiles = Arc::new(Tileset::open(Path::new("data/terrain/lfnl")).expect("no terrain"));
    let home = Geodetic::from_degrees(43.79, 3.80, 0.0);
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
        Ok(path) => real(&path, &weather),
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
        for (name, lat, lon) in PLACES {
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
