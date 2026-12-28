//! Compares the air of the wide simulation with what a weather service says of the same day at 25 places, 50 km apart.
//! The simulation only hears of nine of them, 100 km apart. The others show how right it is in between.
//!
//!     cargo run --release -p soaring-core --example elsewhere -- <file> <day of the year>
//!
//! `tools/skies.py around <date> <file>` fetches such a file. With `SAME=1`, the simulation only hears of the middle.
use soaring_core::atmosphere::climate;
use soaring_core::atmosphere::country::Country;
use soaring_core::atmosphere::course::Course;
use soaring_core::atmosphere::real_day::{Hour, RealDay, Said};
use soaring_core::atmosphere::weather::Weather;
use soaring_core::geo::{self, Geodetic};
use soaring_core::tileset::Tileset;
use std::{path::Path, sync::Arc};

const PRESSURES: [f64; 15] =
    [1000., 975., 950., 925., 900., 850., 800., 700., 600., 500., 400., 300., 250., 200., 150.];
const SIDE: usize = 5;
/// Those that the comparison is made for, hPa.
const COMPARED: [f64; 5] = [900.0, 850.0, 700.0, 500.0, 300.0];

struct Place {
    at: Geodetic,
    day: RealDay,
}

fn read(path: &str) -> Vec<Place> {
    let text = std::fs::read_to_string(path).expect("no such file");
    let mut places: Vec<Place> = Vec::new();
    for line in text.lines() {
        let numbers =
            |line: &str| -> Vec<f64> { line.split(' ').map(|w| w.parse().expect("a number")).collect() };
        if let Some(place) = line.strip_prefix("# ") {
            let n = numbers(place);
            places.push(Place { at: Geodetic::from_degrees(n[0], n[1], n[2]), day: RealDay(Vec::new()) });
            continue;
        }
        let n = numbers(line);
        let levels = PRESSURES.iter().zip(n[9..].chunks(5)).map(|(&pressure, l)| Said {
            pressure,
            height: l[0],
            temperature: l[1],
            humidity: l[2],
            wind_speed: l[3],
            wind_from: l[4],
        });
        places.last_mut().expect("a place comes first").day.0.push(Hour {
            temperature: n[1],
            dew_point: n[2],
            pressure: n[3],
            middle: n[4] / 100.0,
            high: n[5] / 100.0,
            mixed: n[6],
            given: None,
            levels: levels.collect(),
        });
    }
    places
}

fn main() {
    let path = std::env::args().nth(1).expect("which file?");
    let day: f64 = std::env::args().nth(2).and_then(|d| d.parse().ok()).expect("which day of the year?");
    let places = read(&path);
    let middle = SIDE * SIDE / 2;
    let home = places[middle].at;
    let ground = Weather {
        day,
        sea: climate::sea(day, home.lat, home.lon),
        soil: climate::soil(day, home.lat, home.lon),
        ..Weather::default()
    };
    let start = 9.0;
    let course = |place: &Place| {
        let at = |hour: f64| Weather {
            sea: ground.sea,
            soil: ground.soil,
            ..place.day.weather(day, hour, place.at.height.max(0.0)).expect("too little is known")
        };
        Course::new(at(start), (0..24).map(|h| at(h as f64)))
    };
    let mut known = course(&places[middle]);
    if std::env::var("SAME").is_err() {
        let told: Vec<&Place> = (0..SIDE * SIDE)
            .filter(|p| (p % SIDE).is_multiple_of(2) && (p / SIDE).is_multiple_of(2))
            .map(|p| &places[p])
            .collect();
        let lats = [0, 3, 6].map(|p| told[p].at.lat).to_vec();
        let lons = [0, 1, 2].map(|p| told[p].at.lon).to_vec();
        known = known.among(lats, lons, told.iter().map(|p| course(p)).collect());
    }
    let tiles = Arc::new(Tileset::open(Path::new("data/terrain/lfnl")).expect("no terrain"));
    let began = std::time::Instant::now();
    let (mut country, _) = Country::at(tiles, home, &known, start, |_| true).expect("the simulation failed");
    println!("ready after {:.0} s", began.elapsed().as_secs_f64());
    country.goes_on(&known);
    for hour in [9.0, 12.0, 15.0, 18.0] {
        while country.hour() < hour {
            country.step();
            assert!(!country.is_lost(), "the simulation failed");
        }
        // Sums of the squares of what is wrong: at the places that were told, and at the others.
        let mut wrong = [[[0.0f64; 4]; COMPARED.len()]; 2];
        for (p, place) in places.iter().enumerate() {
            if p == middle {
                continue;
            }
            let told = (p % SIDE).is_multiple_of(2) && (p / SIDE).is_multiple_of(2);
            let square = *country.square();
            let (x, y) = geo::square(place.at.lat, place.at.lon);
            let [i, j] = [x, 1.0 - y].map(|a| (a * square.around as f64).floor() as i64);
            let near = square.index([(i - square.corner[0]) as usize, (j - square.corner[1]) as usize]);
            for (level, pressure) in COMPARED.iter().enumerate() {
                let said =
                    place.day.0[hour as usize].levels.iter().find(|l| l.pressure == *pressure).unwrap();
                let [u, v, _, t, q] = country.look(near, said.height as f32).map(|v| v as f64);
                let kelvin = t * (pressure / 1000.0).powf(0.2857);
                let holds = 611.2 * (17.62 * (kelvin - 273.15) / (kelvin - 30.03)).exp();
                let humidity = 100.0 * q * pressure * 100.0 / (0.622 + 0.378 * q) / holds;
                let (sin, cos) = said.wind_from.to_radians().sin_cos();
                let off = [
                    kelvin - 273.15 - said.temperature,
                    humidity.min(100.0) - said.humidity,
                    u + said.wind_speed * sin,
                    v + said.wind_speed * cos,
                ];
                for (sum, off) in wrong[told as usize][level].iter_mut().zip(off) {
                    *sum += off * off / if told { 8.0 } else { 16.0 };
                }
            }
        }
        for (level, pressure) in COMPARED.iter().enumerate() {
            let [others, told] = wrong.map(|w| w[level]);
            let say = |w: [f64; 4]| {
                format!("{:4.1} K {:3.0}% {:4.1} m/s", w[0].sqrt(), w[1].sqrt(), (w[2] + w[3]).sqrt())
            };
            println!(
                "{hour:2.0} h {pressure:4.0} hPa: wrong by {} where told, {} in between",
                say(told),
                say(others)
            );
        }
    }
}
