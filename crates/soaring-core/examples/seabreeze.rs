//! A sea breeze over a straight coast, to compare with those measured in the south of France (Drobinski and others 2006).
//!
//!     cargo run --release -p soaring-core --example seabreeze
use soaring_core::atmosphere::country::{CELLS, Country, Land, WIDTH};
use soaring_core::atmosphere::weather::Weather;
use soaring_core::geo::Geodetic;
use std::time::Instant;

fn main() {
    let n = CELLS;
    let place = Geodetic::from_degrees(43.4, 4.0, 0.0);
    let land = Land::coast(place, n);
    let of = |name: &str, usual: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    let day = Weather {
        day: 176.0,
        hour: 15.0,
        wind_from: 0.0,
        wind_speed: of("WIND", 0.5),
        wind_aloft: of("WIND", 0.5),
        temperature: 30.0,
        dew_point: 14.0,
        station: 0.0,
        mixed_to: 1800.0,
        sea: of("SEA", 21.0),
        soil: 0.42,
        ..Weather::default()
    };
    let began = Instant::now();
    let mut country = Country::new(land, day.into());
    println!("starts at {:.2} h, {} levels", country.hour(), country.flow().grid.nz);
    let (mut next, mut steps) = (country.hour().ceil(), 0);
    while country.hour() < of("UNTIL", 18.0) {
        country.step();
        steps += 1;
        if country.hour() < next {
            continue;
        }
        next += 1.0;
        let i = n / 2;
        let at = |j: usize| country.square().index([i, j]);
        let wind = |j: usize, z: f32| country.look(at(j), z)[1];
        let coast = n / 2;
        // The breeze: wind from the sea at the coast, up to where it turns.
        let strongest = (0..20).map(|k| wind(coast + 2, 40.0 + 50.0 * k as f32)).fold(f32::MIN, f32::max);
        let depth =
            (0..60).map(|k| 40.0 + 50.0 * k as f32).find(|z| wind(coast + 2, *z) < 0.0).unwrap_or(0.0);
        let back = (0..60).map(|k| wind(coast + 2, 40.0 + 50.0 * k as f32)).fold(f32::MAX, f32::min);
        let calm = -(day_wind() as f32);
        let reach = (coast..n).take_while(|j| wind(*j, 80.0) > calm + 1.0).count() as f64 * WIDTH / 1000.0;
        let off =
            (0..coast).rev().take_while(|j| wind(*j, 80.0) > calm + 1.0).count() as f64 * WIDTH / 1000.0;
        let warm = |j: usize| country.look(at(j), 40.0)[3] - 273.15;
        let inland = coast + 30;
        let lift = (coast..n - 16).map(|j| country.look(at(j), 600.0)[2]).fold(f32::MIN, f32::max);
        println!(
            "{:5.2} h: coast {strongest:4.1} m/s up to {depth:4.0} m, back {back:4.1}; reaches {reach:3.0} km inland, {off:3.0} km offshore; sea {:4.1}, coast {:4.1}, inland {:4.1} °C; heat {:3.0} W/m², mixed to {:4.0} m; lift at the front {lift:.2} m/s",
            country.hour(),
            warm(coast - 10),
            warm(coast + 2),
            warm(inland),
            country.flow().ground.heat[at(inland)],
            country.mixing().top[at(inland)],
        );
    }
    println!("{steps} steps in {:.1} s", began.elapsed().as_secs_f64());
}

fn day_wind() -> f64 {
    std::env::var("WIND").ok().and_then(|v| v.parse().ok()).unwrap_or(0.5)
}
