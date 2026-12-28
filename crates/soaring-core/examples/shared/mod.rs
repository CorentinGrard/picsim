//! What several examples need.

use soaring_core::atmosphere::course::Course;
use soaring_core::atmosphere::real_day::{Hour, RealDay, Said};
use soaring_core::atmosphere::weather::Weather;

/// The course of a real day from a file: see `day` in tests/real_day.rs.
pub fn real(path: &str, ground: &Weather) -> Course {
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
        Hour {
            temperature: n[1],
            dew_point: n[2],
            pressure: n[3],
            middle,
            high,
            low: None,
            rain: 0.0,
            mixed: n[6],
            given: None,
            levels,
        }
    };
    let day = RealDay(text.lines().filter(|l| !l.starts_with('#')).map(hour).collect());
    let at = |hour: f64| Weather {
        sea: ground.sea,
        soil: ground.soil,
        ..day.weather(ground.day, hour, 181.0).expect("too little is known")
    };
    Course::new(at(ground.hour), (0..day.0.len()).map(|h| at(h as f64)))
}
