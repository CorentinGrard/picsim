//! What a flight computer hears from the glider: the sentences that a satellite receiver and an electronic variometer send.
//!
//! A computer in a real glider knows nothing but these, and works out the rest: the wind from the drift in circles, the glide
//! from its own polar. So nothing else is told here, not even what the simulator knows better.
//!
//! Sources:
//! - \[N\] NMEA 0183, sentences RMC and GGA, as written by satellite receivers
//! - \[L\] Sentence LXWP0 of the variometers of LX Navigation. Condor 3 sends it too, with the true airspeed in place of the
//!   indicated one, and flight computers know that as "Condor 3"
//! - \[S\] Global Positioning System Standard Positioning Service Performance Standard, 5th edition, 2020: with a good receiver
//!   in the open, 95% of positions are within a few metres
//!
//! Other values are estimated.

use crate::air::{SEA_LEVEL_DENSITY, density_of};
use crate::flight::Flight;
use crate::geo::{Frame, Geodetic};
use crate::glider::Glider;
use crate::igc::Date;
use crate::instruments::altitude;
use glam::{DMat3, DVec3};
use std::f64::consts::TAU;
use std::fmt::Write;

/// Seconds between two positions, and between two sentences of the variometer.
const FIX_EVERY: f64 = 1.0;
const AIR_EVERY: f64 = 0.2;
/// Typical error of a satellite receiver to each side, and in height, metres \[S\]. It wanders over minutes, because it comes
/// from the satellites and from the air high above.
const ASIDE: f64 = 1.5;
const UPWARDS: f64 = 3.0;
/// Periods of what it is made of, seconds. No two of them agree for long.
const WANDERS: [f64; 4] = [97.0, 211.0, 383.0, 739.0];
const KNOT: f64 = 1852.0 / 3600.0;
const DAY: f64 = 24.0 * 3600.0;

/// Writes the sentences while time passes.
pub struct Feed {
    /// When the flight began: its date and hour, UTC.
    date: Date,
    hour: f64,
    /// Pressure at sea level that the computer goes by, hPa.
    sea_level: f64,
    /// Seconds of flight at which the next ones are due.
    fix: f64,
    air: f64,
}

impl Feed {
    pub fn new(date: Date, hour: f64, sea_level: f64) -> Self {
        Self { date, hour, sea_level, fix: f64::MIN, air: f64::MIN }
    }

    /// Says everything again next time, although no time has passed: a computer that hears nothing for some seconds thinks that
    /// its receiver is broken, for example during a pause.
    pub fn repeat(&mut self) {
        (self.fix, self.air) = (f64::MIN, f64::MIN);
    }

    /// What has been said since the last call. If time went back, it goes on from there.
    pub fn listen(&mut self, flight: &Flight) -> String {
        let mut said = String::new();
        let now = flight.time;
        let due = |next: &mut f64, every: f64| {
            let is = now >= *next || now < *next - 2.0 * every;
            if is {
                // In step with the clock, but never late by more than one.
                *next = ((now / every).floor() + 1.0) * every;
            }
            is
        };
        if due(&mut self.fix, FIX_EVERY) {
            self.position(flight, &mut said);
        }
        if due(&mut self.air, AIR_EVERY) {
            self.variometer(flight, &mut said);
        }
        said
    }

    fn position(&self, flight: &Flight, said: &mut String) {
        let truth = Geodetic::from_ecef(flight.state.position);
        let axes = Frame::at(truth).axes;
        let seconds = self.hour * 3600.0 + flight.time;
        let place = Geodetic::from_ecef(flight.state.position + axes * error(seconds));
        let speed = axes.transpose() * flight.state.velocity;
        let track = speed.x.atan2(-speed.z).to_degrees().rem_euclid(360.0);

        // Hundredths, rounded down: a clock never shows a second that has not begun.
        let hundredths = (seconds.rem_euclid(DAY) * 100.0) as i64;
        let (h, min, s) = (hundredths / 360_000, hundredths / 6000 % 60, hundredths % 6000);
        let clock = format!("{h:02}{min:02}{:02}.{:02}", s / 100, s % 100);
        let mut date = self.date;
        for _ in 0..(seconds / DAY).max(0.0) as i64 {
            date = next_day(date);
        }
        let [year, month, day] = date;
        let lat = angle(place.lat, 2, ['N', 'S']);
        let lon = angle(place.lon, 3, ['E', 'W']);
        let knots = speed.x.hypot(speed.z) / KNOT;
        sentence(
            said,
            format_args!(
                "GPRMC,{clock},A,{lat},{lon},{knots:.1},{track:.1},{day:02}{month:02}{:02},,,A",
                year.rem_euclid(100)
            ),
        );
        sentence(said, format_args!("GPGGA,{clock},{lat},{lon},1,10,0.9,{:.1},M,0.0,M,,", place.height));
    }

    fn variometer(&self, flight: &Flight, said: &mut String) {
        let i = &flight.instruments;
        let pressure = i.static_pressure();
        let density = density_of((pressure, i.temperature + 273.15));
        let true_airspeed = i.airspeed * (SEA_LEVEL_DENSITY / density).sqrt();
        // It ends with the heading and the wind, which this variometer does not know.
        sentence(
            said,
            format_args!(
                "LXWP0,Y,{:.1},{:.1},{:.2},,,,,,,,",
                true_airspeed * 3.6,
                altitude(pressure, self.sea_level),
                i.vario
            ),
        );
    }
}

/// What a flight computer must know of a glider and its load, in the words of XCSoar's files that end in ".xcp". `polar` is
/// what it does with that load: pairs of speed, km/h, and sink, m/s. `people` are in kg.
pub fn glider_file(glider: &Glider, people: f64, area: f64, polar: &[[f64; 2]]) -> Option<String> {
    let [a, b, c] = parabola(polar)?;
    let (from, to) = (polar.first()?[0], polar.last()?[0]);
    let points = [0.0, 0.5, 1.0].map(|part| {
        let speed: f64 = from + (to - from) * part;
        format!("{speed:.2},{:.4}", -(a * speed * speed + b * speed + c))
    });
    // It counts water as part of the empty glider, since it stays until the landing.
    let mut words = String::new();
    let _ = write!(
        words,
        "Registration=\"\"\nCompetitionID=\"\"\nType=\"{name}\"\nPolarName=\"{name}\"\n\
         PolarInformation=\"{}\"\nPolarReferenceMass=\"{mass:.1}\"\nPlaneEmptyMass=\"{:.1}\"\nMaxBallast=\"0\"\n\
         MaxTakeoffMass=\"{:.1}\"\nMaxSpeed=\"{:.2}\"\nWingArea=\"{area:.2}\"\n",
        points.join(","),
        glider.mass - people,
        glider.most,
        glider.never_exceed / 3.6,
        name = glider.name,
        mass = glider.mass,
    );
    Some(words)
}

/// The parabola that comes closest to a polar, relative to its sink: \[a, b, c\] of a·v² + b·v + c.
fn parabola(polar: &[[f64; 2]]) -> Option<[f64; 3]> {
    if polar.len() < 3 {
        return None;
    }
    // In units near 1, so that no digits get lost.
    let (mut left, mut right) = (DMat3::ZERO, DVec3::ZERO);
    for [speed, sink] in polar {
        let v = speed / 100.0;
        let powers = DVec3::new(v * v, v, 1.0) / *sink;
        left += DMat3::from_cols(powers * powers.x, powers * powers.y, powers * powers.z);
        right += powers;
    }
    let [a, b, c] = (left.inverse() * right).to_array();
    let found = [a / 1e4, b / 100.0, c];
    found.iter().all(|n| n.is_finite()).then_some(found)
}

/// The part of a polar in which a glider flies from one lift to the next, from a little slower than its best glide on. Below,
/// it bends down more than any parabola.
pub fn useful(polar: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let best = polar.iter().copied().max_by(|a, b| (a[0] / a[1]).total_cmp(&(b[0] / b[1])));
    let Some([best, _]) = best else { return Vec::new() };
    polar.iter().copied().filter(|[speed, _]| (0.88 * best..=2.0 * best).contains(speed)).collect()
}

/// How far a satellite receiver is wrong at a time, metres: east, up and south.
fn error(seconds: f64) -> DVec3 {
    let wander = |start: f64| {
        let waves = WANDERS
            .iter()
            .enumerate()
            .map(|(i, period)| (seconds / period * TAU + start * (i + 1) as f64).sin());
        // The mean square of a wave is one half.
        waves.sum::<f64>() / (WANDERS.len() as f64 / 2.0).sqrt()
    };
    DVec3::new(ASIDE * wander(1.0), UPWARDS * wander(2.3), ASIDE * wander(4.1))
}

/// Degrees and minutes with their side, as in "4531.2345,N".
fn angle(radians: f64, digits: usize, sides: [char; 2]) -> String {
    // Ten thousandths of a minute, about 0.2 m.
    let all = (radians.to_degrees().abs() * 600_000.0).round() as i64;
    let (degrees, minutes) = (all / 600_000, all % 600_000);
    format!(
        "{degrees:0digits$}{:02}.{:04},{}",
        minutes / 10_000,
        minutes % 10_000,
        sides[(radians < 0.0) as usize]
    )
}

/// Adds a sentence with its first and last marks and its sum \[N\].
fn sentence(said: &mut String, words: std::fmt::Arguments) {
    let from = said.len() + 1;
    said.push('$');
    let _ = said.write_fmt(words);
    let sum = said.as_bytes()[from..].iter().fold(0, |sum, byte| sum ^ byte);
    let _ = write!(said, "*{sum:02X}\r\n");
}

fn next_day([year, month, day]: Date) -> Date {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 => 28 + leap as i64,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    match (month, day) {
        (12, 31..) => [year + 1, 1, 1],
        _ if day >= days => [year, month + 1, 1],
        _ => [year, month, day + 1],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aero::Airframe;
    use crate::air::{Air, StillAir};
    use crate::glider::twin_iii;
    use crate::gliders;

    /// Listens to a flight as a computer does: numbers of each sentence, whose sums must be right.
    fn heard(feed: &mut Feed, flight: &Flight) -> Vec<Vec<String>> {
        let said = feed.listen(flight);
        let read = said.split_terminator("\r\n").map(|line| {
            let (words, sum) = line.strip_prefix('$').unwrap().split_once('*').unwrap();
            assert_eq!(words.bytes().fold(0, |a, b| a ^ b), u8::from_str_radix(sum, 16).unwrap(), "{line}");
            words.split(',').map(str::to_string).collect()
        });
        read.collect()
    }

    fn number(word: &str) -> f64 {
        word.parse().unwrap_or_else(|_| panic!("{word:?} is not a number"))
    }

    /// "4531.2345" and "N" in degrees.
    fn degrees(word: &str, side: &str) -> f64 {
        let all = number(word);
        let whole = (all / 100.0).floor();
        (whole + (all - whole * 100.0) / 60.0) * if side == "S" || side == "W" { -1.0 } else { 1.0 }
    }

    fn glide(lat: f64, lon: f64, height: f64, heading: f64) -> Flight {
        Flight::new(
            twin_iii(),
            Geodetic::from_degrees(lat, lon, height),
            heading.to_radians(),
            28.0,
            &StillAir,
        )
    }

    #[test]
    fn a_computer_learns_where_the_glider_is_and_how_it_flies() {
        for (lat, lon, heading) in [(43.5, 3.8, 70.0), (-33.9, -70.6, 200.0)] {
            let mut flight = glide(lat, lon, 1500.0, heading);
            let mut feed = Feed::new([2026, 6, 15], 12.5, 1013.25);
            let (mut fixes, mut airs) = (0, 0);
            for _ in 0..60 * 20 {
                flight.advance(1.0 / 60.0, &StillAir);
                for words in heard(&mut feed, &flight) {
                    let truth = Geodetic::from_ecef(flight.state.position);
                    match words[0].as_str() {
                        "GPRMC" => {
                            fixes += 1;
                            assert_eq!((words[2].as_str(), words[9].as_str()), ("A", "150626"));
                            let place = Geodetic::from_degrees(
                                degrees(&words[3], &words[4]),
                                degrees(&words[5], &words[6]),
                                truth.height,
                            );
                            let off = place.to_ecef().distance(truth.to_ecef());
                            assert!(off < 6.0, "{off:.1} m away");
                            let speed = number(&words[7]) * KNOT;
                            assert!((speed - flight.readings.ground_speed).abs() < 0.1, "{speed}");
                            let turned = (number(&words[8]) - heading + 540.0).rem_euclid(360.0) - 180.0;
                            assert!(turned.abs() < 5.0, "{turned}");
                        }
                        "GPGGA" => assert!((number(&words[9]) - truth.height).abs() < 11.0),
                        "LXWP0" => {
                            airs += 1;
                            let r = &flight.readings;
                            assert!((number(&words[2]) / 3.6 - r.true_airspeed).abs() < 1.0, "{}", words[2]);
                            assert!((number(&words[3]) - truth.height).abs() < 5.0, "{}", words[3]);
                            assert!((number(&words[4]) - flight.instruments.vario).abs() < 0.01);
                            // Neither heading nor wind: it has to find them.
                            assert!(words.len() == 13 && words[5..].iter().all(String::is_empty));
                        }
                        other => panic!("{other}"),
                    }
                }
            }
            assert!((20..=21).contains(&fixes) && (100..=101).contains(&airs), "{fixes} and {airs}");
        }
    }

    /// A variometer in its flask of air only knows pressure: on another day it shows another height, unless it is told.
    #[test]
    fn height_goes_by_the_pressure_of_the_day() {
        let flight = glide(43.5, 3.8, 1500.0, 0.0);
        let height = |sea_level: f64| {
            let said = heard(&mut Feed::new([2026, 6, 15], 12.0, sea_level), &flight);
            number(&said.iter().find(|w| w[0] == "LXWP0").unwrap()[3])
        };
        let (pressure, _) = StillAir.state(1500.0);
        assert!((height(1013.25) - 1500.0).abs() < 3.0);
        assert!((height(1003.25) - altitude(pressure, 1003.25)).abs() < 0.1);
        assert!((height(1013.25) - height(1003.25) - 81.0).abs() < 4.0);
    }

    #[test]
    fn midnight_begins_another_day() {
        let mut flight = glide(43.5, 3.8, 1500.0, 0.0);
        flight.time = 7200.0;
        let when = |date: Date, hour: f64| {
            let said = heard(&mut Feed::new(date, hour, 1013.25), &flight);
            (said[0][1].clone(), said[0][9].clone())
        };
        let same = |a: (String, String), b: (&str, &str)| assert_eq!((a.0.as_str(), a.1.as_str()), b);
        same(when([2026, 12, 31], 23.0), ("010000.00", "010127"));
        same(when([2028, 2, 28], 22.5), ("003000.00", "290228"));
        same(when([2027, 2, 28], 22.5), ("003000.00", "010327"));
        same(when([2026, 6, 15], 9.25), ("111500.00", "150626"));
    }

    /// Its three points must give back the glide of the glider, light or full of water, or the computer promises too much.
    #[test]
    fn the_computer_glides_as_well_as_the_glider() {
        for (id, water) in [("twin3", 0.0), ("asg29", 0.0), ("asg29", 150.0), ("ka6", 0.0)] {
            let glider = gliders::glider(id).unwrap_or_else(|| panic!("no {id}")).loaded(85.0, water);
            let mass = glider.mass;
            let frame = Airframe::new(glider);
            let slowest = gliders::slowest(&frame);
            let speeds: Vec<f64> = (0..18)
                .map(|i| slowest + (0.95 * frame.glider.never_exceed - slowest) * i as f64 / 17.0)
                .collect();
            let glides = gliders::glides_at(&frame, &speeds);
            let polar: Vec<[f64; 2]> =
                speeds.iter().zip(glides).filter_map(|(v, g)| Some([*v, g?.sink])).collect();
            let polar = useful(&polar);
            let file = glider_file(&frame.glider, 85.0, 17.0, &polar).unwrap();
            let value = |key: &str| {
                let line = file.lines().find_map(|line| line.strip_prefix(key)).unwrap();
                line.trim_start_matches('=').trim_matches('"').to_string()
            };
            assert!((number(&value("PolarReferenceMass")) - mass).abs() < 0.1);
            assert!((number(&value("PlaneEmptyMass")) + 85.0 - mass).abs() < 0.1);
            let p: Vec<f64> = value("PolarInformation").split(',').map(number).collect();
            // Through three points, as the computer does it.
            let sink = |v: f64| {
                let part = |i: usize, j: usize, k: usize| {
                    p[i + 1] * (v - p[j]) * (v - p[k]) / ((p[i] - p[j]) * (p[i] - p[k]))
                };
                -(part(0, 2, 4) + part(2, 0, 4) + part(4, 0, 2))
            };
            let worst = polar.iter().map(|[v, s]| (sink(*v) / s - 1.0).abs()).fold(0.0, f64::max);
            let glide = |sink: &dyn Fn(usize) -> f64| {
                (0..polar.len()).map(|i| polar[i][0] / 3.6 / sink(i)).fold(0.0, f64::max)
            };
            let (its, ours) = (glide(&|i| sink(polar[i][0])), glide(&|i| polar[i][1]));
            println!(
                "{id} with {water} l: {its:.1} against {ours:.1}, sink off by {:.0}% at most",
                worst * 100.0
            );
            assert!((its / ours - 1.0).abs() < 0.04 && worst < 0.12, "{file}");
        }
    }

    /// The player may start again, or look at an earlier part of a flight.
    #[test]
    fn time_may_go_back() {
        let mut flight = glide(43.5, 3.8, 1500.0, 0.0);
        let mut feed = Feed::new([2026, 6, 15], 12.0, 1013.25);
        flight.time = 500.0;
        assert_eq!(heard(&mut feed, &flight).len(), 3);
        assert_eq!(heard(&mut feed, &flight).len(), 0);
        feed.repeat();
        assert_eq!(heard(&mut feed, &flight).len(), 3);
        flight.time = 100.0;
        assert_eq!(heard(&mut feed, &flight).len(), 3);
        flight.time = 100.1;
        assert_eq!(heard(&mut feed, &flight).len(), 0);
    }

    #[test]
    fn a_receiver_is_wrong_by_a_few_metres_and_slowly() {
        let errors: Vec<DVec3> = (0..40_000).map(|s| error(s as f64)).collect();
        let mean =
            |f: &dyn Fn(&DVec3) -> f64| (errors.iter().map(f).sum::<f64>() / errors.len() as f64).sqrt();
        let (aside, up) = (mean(&|e| e.x * e.x + e.z * e.z), mean(&|e| e.y * e.y));
        println!("{aside:.1} m aside, {up:.1} m in height");
        assert!((aside / ASIDE / 2f64.sqrt() - 1.0).abs() < 0.1 && (up / UPWARDS - 1.0).abs() < 0.1);
        let fastest = errors.windows(2).map(|w| w[1].distance(w[0])).fold(0.0, f64::max);
        assert!(fastest < 0.5, "{fastest:.2} m in a second");
    }
}
