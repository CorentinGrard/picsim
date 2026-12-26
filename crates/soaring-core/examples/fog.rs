//! Fog and low cloud over the country on a day: where they are, how thick, and when they go.
//!
//!     cargo run --release -p soaring-core --example fog -- [hours]
//!
//! `HOUR`, `WARM`, `DEW`, `TOP`, `FROM`, `WIND`, `ALOFT` and `DAY` change the weather of the start. `REAL` names a file
//! with a real day instead, like that of the tests.
use soaring_core::atmosphere::climate;
use soaring_core::atmosphere::country::{CELLS, Country};
use soaring_core::atmosphere::weather::Weather;
use soaring_core::{geo::Geodetic, tileset::Tileset};
use std::{path::Path, sync::Arc, time::Instant};

#[path = "shared/mod.rs"]
mod shared;

fn main() {
    let hours: f64 = std::env::args().nth(1).map_or(4.0, |h| h.parse().expect("a number"));
    let of = |name: &str, usual: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    let tiles = Arc::new(Tileset::open(Path::new("data/terrain/lfnl")).expect("no terrain"));
    let place = Geodetic::from_degrees(43.8, 3.78, 600.0);
    let day = of("DAY", 290.0);
    let weather = Weather {
        day,
        hour: of("HOUR", 8.0),
        wind_from: of("FROM", 160.0),
        wind_speed: of("WIND", 1.5),
        wind_aloft: of("ALOFT", 5.0),
        temperature: of("WARM", 11.0),
        dew_point: of("DEW", 10.8),
        mixed_to: of("TOP", 500.0),
        sea: of("SEA", climate::sea(day, place.lat, place.lon)),
        soil: climate::soil(day, place.lat, place.lon),
        ..Weather::default()
    };
    let hour = weather.hour;
    let course = match std::env::var("REAL") {
        Ok(path) => shared::real(&path, &weather),
        Err(_) => weather.into(),
    };
    let began = Instant::now();
    let (mut country, _) = Country::at(tiles, place, &course, hour, |_| true).expect("the simulation failed");
    country.goes_on(&course);
    let nz = country.flow().grid.nz;
    let mut told = hour;
    while told < hour + hours + 0.01 {
        while country.hour() < told {
            country.step();
            assert!(!country.is_lost(), "the simulation failed at {:.2} h", country.hour());
        }
        let flow = country.flow();
        let mut drops = vec![0.0; nz];
        let (mut fog, mut low, mut high) = (0, 0, 0);
        let mut water = [0.0f64; 2];
        let mut map = String::new();
        for j in (0..CELLS).rev().step_by(4) {
            for i in (0..CELLS).step_by(2) {
                let c = country.square().index([i, j]);
                let part = c * nz..(c + 1) * nz;
                flow.vapour.cloud(&flow.now.t[part.clone()], &flow.now.q[part], &mut drops);
                let first = flow.open.first[c] as usize;
                let base = (first..nz).find(|k| drops[*k] > 1e-5);
                let sea = country.covers()[c].water > 0.5;
                map.push(match base {
                    Some(k) if k <= first + 1 => {
                        fog += 1;
                        water[0] += (drops[k] * flow.grid.rho[k] * 1000.0) as f64;
                        'F'
                    }
                    Some(k) if flow.grid.faces[k] - flow.open.height[c] < 1000.0 => {
                        low += 1;
                        water[1] += (drops[k] * flow.grid.rho[k] * 1000.0) as f64;
                        's'
                    }
                    Some(_) => {
                        high += 1;
                        'c'
                    }
                    None if sea => '~',
                    None => '.',
                });
            }
            map.push('\n');
        }
        let c = country.square().index([CELLS / 2, CELLS / 2]);
        let first = flow.open.first[c] as usize;
        println!(
            "{told:5.2} h, {:3.0} s: fog {fog} ({:.2} g/m³), low cloud {low} ({:.2} g/m³), higher {high}, of 2048. At the airfield:",
            began.elapsed().as_secs_f64(),
            water[0] / fog.max(1) as f64,
            water[1] / low.max(1) as f64,
        );
        for k in (first..first + 10).step_by(1) {
            let i = c * nz + k;
            flow.vapour.cloud(
                &flow.now.t[c * nz..(c + 1) * nz],
                &flow.now.q[c * nz..(c + 1) * nz],
                &mut drops,
            );
            print!(
                " {:.0} m {:.1}/{:.2}/{:.2}",
                flow.grid.centres[k],
                flow.vapour.kelvin(k) - 273.15 + flow.now.t[i] * 0.98,
                1000.0 * flow.now.q[i],
                1000.0 * drops[k]
            );
        }
        println!(
            "\n heat {:.0} W/m², thermals {:.2} m/s to {:.0} m",
            flow.ground.heat[c],
            country.mixing().thermals[c],
            country.mixing().top[c]
        );
        if std::env::var("MAP").is_ok() {
            println!("{map}");
        }
        // Low clouds by how strong thermals are below, and how thick they are.
        let mut bins = [[0usize; 4]; 6];
        for c in 0..CELLS * CELLS {
            let part = c * nz..(c + 1) * nz;
            flow.vapour.cloud(&flow.now.t[part.clone()], &flow.now.q[part], &mut drops);
            let first = flow.open.first[c] as usize;
            let Some(k) = (first..nz).find(|k| drops[*k] > 1e-5) else { continue };
            if flow.grid.faces[k] > 2500.0 {
                continue;
            }
            let end = (k..nz).find(|k| drops[*k] <= 1e-5).unwrap_or(nz);
            let thick = flow.grid.faces[end] - flow.grid.faces[k];
            let w = country.mixing().thermals[c];
            bins[((w / 0.4) as usize).min(5)][((thick / 250.0) as usize).min(3)] += 1;
        }
        // Around the airfield, at the places where a weather service was asked, from the north-west.
        if std::env::var("PLACES").is_ok() {
            let cells = |lat: f64, lon: f64| {
                let (x, y) = soaring_core::geo::square(f64::to_radians(lat), f64::to_radians(lon));
                let square = country.square();
                let at = [x, 1.0 - y].map(|a| a * square.around as f64);
                [0, 1].map(|i| (at[i] - square.corner[i] as f64) as usize)
            };
            for north in [1.0, 0.6, 0.2, -0.2, -0.6, -1.0] {
                let mut line = String::new();
                for east in [-1.4, -0.84, -0.28, 0.28, 0.84, 1.4] {
                    let [i, j] = cells(43.8 + north, 3.78 + east);
                    let mut many = 0;
                    for (x, y) in (0..25).map(|a| (a % 5, a / 5)) {
                        let c = country.square().index([i + x - 2, j + y - 2]);
                        let part = c * nz..(c + 1) * nz;
                        flow.vapour.cloud(&flow.now.t[part.clone()], &flow.now.q[part], &mut drops);
                        many += (0..nz).any(|k| drops[k] > 1e-5 && flow.grid.faces[k] < 3000.0) as usize;
                    }
                    line += &format!("{:4}", many * 4);
                }
                println!("places {told:4.1} h {line}");
            }
        }
        println!(
            "columns with low cloud, by thermals (0.4 m/s each row) and thickness (250 m each): {bins:?}"
        );
        told += 1.0;
    }
}
