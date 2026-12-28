//! Storms over the country on a day: how strong they are, how much rain falls and where, written as maps.
//!
//!     cargo run --release -p soaring-core --example storm -- <folder of the maps> [hours]
//!
//! `HOUR`, `WARM`, `DEW`, `TOP`, `FROM`, `WIND`, `ALOFT`, `DAY`, `LOW`, `MIDDLE`, `HIGH`, `STORMS` and `RAIN` change the
//! weather of the start: storms from 0 to 1, and the steady rain of a front in mm/h. `REAL` names a file with a real day
//! instead, like that of the tests.
use soaring_core::atmosphere::climate;
use soaring_core::atmosphere::country::{CELLS, Country};
use soaring_core::atmosphere::weather::Weather;
use soaring_core::{geo::Geodetic, tileset::Tileset};
use std::io::Write;
use std::{path::Path, sync::Arc, time::Instant};

#[path = "shared/mod.rs"]
mod shared;

fn main() {
    let folder = std::env::args().nth(1).expect("a folder for the maps");
    let hours: f64 = std::env::args().nth(2).map_or(3.0, |h| h.parse().expect("a number"));
    let of = |name: &str, usual: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    let tiles = Arc::new(Tileset::open(Path::new("data/terrain/lfnl")).expect("no terrain"));
    let place = Geodetic::from_degrees(43.8, 3.78, 600.0);
    let day = of("DAY", 200.0);
    let weather = Weather {
        day,
        hour: of("HOUR", 13.0),
        wind_from: of("FROM", 220.0),
        wind_speed: of("WIND", 4.0),
        wind_aloft: of("ALOFT", 14.0),
        temperature: of("WARM", 30.0),
        dew_point: of("DEW", 18.0),
        mixed_to: of("TOP", 1800.0),
        sea: of("SEA", climate::sea(day, place.lat, place.lon)),
        soil: climate::soil(day, place.lat, place.lon),
        low: of("LOW", 0.0),
        middle: of("MIDDLE", 0.0),
        high: of("HIGH", 0.0),
        rain: of("RAIN", 0.0),
        ..Weather::default().unstable(of("STORMS", 1.0))
    };
    let hour = weather.hour;
    let course = match std::env::var("REAL") {
        Ok(path) => shared::real(&path, &weather),
        Err(_) => weather.into(),
    };
    let began = Instant::now();
    let (mut country, _) = Country::at(tiles, place, &course, hour, |_| true).expect("the simulation failed");
    println!("ready in {:.0} s", began.elapsed().as_secs_f64());
    country.goes_on(&course);
    let mut file = std::fs::File::create(format!("{folder}/storm.f32")).expect("no such folder");
    let nz = country.flow().grid.nz;
    let mut told = hour;
    let mut steps = 0;
    let mut lightning = 0.0;
    while told < hour + hours + 0.01 {
        while country.hour() < told {
            let dt = country.step();
            steps += 1;
            lightning += dt as f64 * 4.0 * country.rain().flashes.iter().map(|f| *f as f64).sum::<f64>();
            assert!(!country.is_lost(), "the simulation failed at {:.2} h", country.hour());
        }
        let (flow, rain) = (country.flow(), country.rain());
        let columns = CELLS * CELLS;
        let mut drops = vec![0.0; nz];
        let mut tops = vec![0.0f32; columns];
        let mut water = vec![0.0f32; columns];
        for c in 0..columns {
            let part = c * nz..(c + 1) * nz;
            flow.vapour.cloud(&flow.now.t[part.clone()], &flow.now.q[part], &mut drops);
            for (k, drops) in drops.iter().enumerate() {
                if *drops > 1e-5 {
                    tops[c] = flow.grid.faces[k + 1];
                }
                water[c] += drops / flow.grid.thin[k];
            }
        }
        let most = |of: &[f32]| of.iter().copied().fold(0.0, f32::max);
        let wide = |of: &dyn Fn(usize) -> bool| {
            100.0 * (0..columns).filter(|c| of(*c)).count() as f64 / columns as f64
        };
        println!(
            "{told:5.2} h, {steps:3} steps, {:3.0} s: up {:4.1} m/s, clouds to {:5.0} m over {:4.1}% of the country, tall ones {:4.1}%, rain {:5.1} mm/h over {:4.1}%, hail {:4.1}, fallen {:5.1} mm at most and {:5.2} on average, {lightning:4.0} flashes; of the {:4.2} mm/h of a front {:4.2} reach the ground",
            began.elapsed().as_secs_f64(),
            most(&flow.now.w),
            most(&tops),
            wide(&|c| tops[c] > 0.0),
            wide(&|c| tops[c] > 7000.0),
            3600.0 * rain.reaches.iter().map(|r| r[0]).fold(0.0, f32::max),
            wide(&|c| rain.reaches[c][0] * 3600.0 > 0.5),
            3600.0 * rain.reaches.iter().map(|r| r[1]).fold(0.0, f32::max),
            most(&rain.fallen),
            rain.fallen.iter().sum::<f32>() / columns as f32,
            3600.0 * rain.comes.iter().fold(0.0, |sum, r| sum + r) / columns as f32,
            3600.0 * rain.reaches.iter().map(|r| r[0]).sum::<f32>() / columns as f32,
        );
        (steps, lightning) = (0, 0.0);
        let mut write = |f: &dyn Fn(usize) -> f32| {
            for j in 0..CELLS {
                for i in 0..CELLS {
                    file.write_all(&f(country.square().index([i, j])).to_le_bytes()).unwrap();
                }
            }
        };
        let height = &flow.open.height;
        write(&|c| height[c]);
        write(&|c| country.covers()[c].water);
        write(&|c| rain.fallen[c]);
        write(&|c| 3600.0 * rain.reaches[c][0]);
        write(&|c| tops[c]);
        write(&|c| water[c]);
        for i in 0..4 {
            write(&|c| country.look(c, height[c] + 80.0)[i]);
        }
        told += 0.5;
    }
}
