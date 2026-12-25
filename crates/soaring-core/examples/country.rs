//! The air over the whole country at an hour of a day: writes maps of it.
//!
//!     cargo run --release -p soaring-core --example country -- <folder of the maps>
use soaring_core::atmosphere::climate;
use soaring_core::atmosphere::country::{CELLS, Country};
use soaring_core::atmosphere::weather::Weather;
use soaring_core::{geo::Geodetic, tileset::Tileset};
use std::io::Write;
use std::{path::Path, sync::Arc, time::Instant};

fn main() {
    let folder = std::env::args().nth(1).expect("a folder for the maps");
    let of = |name: &str, usual: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    let tiles = Arc::new(Tileset::open(Path::new("data/terrain/lfnl")).unwrap());
    let place = Geodetic::from_degrees(43.8, 3.78, 600.0);
    let day = of("DAY", 176.0);
    let weather = Weather {
        day,
        hour: of("HOUR", 14.0),
        wind_from: of("FROM", 340.0),
        wind_speed: of("WIND", 1.5),
        wind_aloft: of("ALOFT", 4.0),
        temperature: of("WARM", 28.0),
        dew_point: of("DEW", 14.0),
        mixed_to: of("TOP", 1900.0),
        sea: climate::sea(day, place.lat, place.lon),
        soil: climate::soil(day, place.lat, place.lon),
        ..Weather::default()
    };
    println!("sea {:.1} °C, soil {:.2}", weather.sea, weather.soil);
    let began = Instant::now();
    let hour = weather.hour;
    let mut steps = 0;
    let count = |_| {
        steps += 1;
        true
    };
    let (mut country, _) = Country::at(tiles, place, &weather.into(), hour, count).unwrap();
    println!("ready after {steps} steps in {:.1} s", began.elapsed().as_secs_f64());
    let mut file = std::fs::File::create(format!("{folder}/country.f32")).unwrap();
    for hour in [hour, hour + of("MORE", 0.0)] {
        while country.hour() < hour {
            country.step();
        }
        let n = CELLS;
        let mut write = |f: &dyn Fn(usize) -> f32| {
            for j in 0..n {
                for i in 0..n {
                    file.write_all(&f(country.square().index([i, j])).to_le_bytes()).unwrap();
                }
            }
        };
        let height = &country.flow().open.height;
        write(&|c| height[c]);
        write(&|c| country.covers()[c].water);
        for z in [80.0, 500.0, 1500.0] {
            for i in 0..5 {
                write(&|c| country.look(c, height[c] + z)[i]);
            }
        }
        write(&|c| country.mixing().top[c]);
        write(&|c| country.flow().ground.heat[c]);
    }
}
