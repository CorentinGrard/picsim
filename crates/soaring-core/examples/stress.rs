//! Tries weather made up at random, between the limits of the weather page and often right at them, to find what the
//! simulation cannot bear.
//!
//!     cargo run --release -p soaring-core --example stress -- [how many] [number of the first]
//!
//! The same number always gives the same weather. After the air is ready, the square moves 24 km in ten minutes, as fast
//! as a glider in a hurry. It prints one line for each weather, and what is suspicious in it: numbers that are none, wind or
//! lift that nature doesn't have, very short steps, or a country that failed and left the weather the same everywhere.
use soaring_core::atmosphere::climate;
use soaring_core::atmosphere::course::Course;
use soaring_core::atmosphere::live::{Detail, Weather, prepare};
use soaring_core::atmosphere::region::Region;
use soaring_core::{geo::Geodetic, tileset::Tileset};
use std::{path::Path, sync::Arc, time::Instant};

/// Random numbers from 0 to 1 (Steele and others 2014, SplitMix).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Between two limits, and one time in four exactly one of them.
    fn within(&mut self, least: f64, most: f64) -> f64 {
        let part = (self.next() * 1.33 - 0.165).clamp(0.0, 1.0);
        least + (most - least) * part
    }
}

fn weather(dice: &mut Dice, place: Geodetic) -> Weather {
    let day = (dice.within(1.0, 12.0).round() * 30.4) - 15.0;
    let some = |dice: &mut Dice, least: f64, most: f64| {
        if dice.next() < 0.5 { 0.0 } else { dice.within(least, most) }
    };
    let temperature = dice.within(0.0, 40.0);
    let unstable = some(dice, 0.0, 1.0);
    Weather {
        day,
        hour: dice.within(7.0, 19.0),
        wind_from: dice.within(0.0, 350.0),
        wind_speed: dice.within(0.0, 70.0) / 3.6,
        wind_aloft: dice.within(0.0, 140.0) / 3.6,
        temperature,
        dew_point: dice.within(-10.0, 25.0).min(temperature),
        mixed_to: dice.within(600.0, 4000.0),
        moist_at: some(dice, 1000.0, 7000.0),
        middle: some(dice, 0.0, 1.0),
        high: some(dice, 0.0, 1.0),
        pressure: dice.within(985.0, 1040.0),
        sea: if dice.next() < 0.5 { climate::sea(day, place.lat, place.lon) } else { dice.within(5.0, 30.0) },
        soil: if dice.next() < 0.5 {
            climate::soil(day, place.lat, place.lon)
        } else {
            dice.within(0.0, 1.0)
        },
        ..Weather::default()
    }
    .unstable(unstable)
}

fn main() {
    let number = |i: usize| std::env::args().nth(i).map(|a| a.parse::<u64>().expect("a number"));
    let (many, first) = (number(1).unwrap_or(20), number(2).unwrap_or(0));
    let tiles = Arc::new(Tileset::open(Path::new("data/terrain/lfnl")).expect("no terrain"));
    let place = Geodetic::from_degrees(43.8008, 3.7825, 1000.0);
    let mut worried = 0;
    for seed in first..first + many {
        let mut dice = Dice(seed);
        let start = weather(&mut dice, place);
        let changes = dice.next() < 0.3;
        // In three hours, as fast as it changes in the ready-made days.
        let later =
            changes.then(|| Weather { hour: start.hour + 3.0, day: start.day, ..weather(&mut dice, place) });
        let course: Course = match &later {
            Some(later) => Course::new(start.clone(), [later.clone()]).coming_to(place),
            None => start.clone().into(),
        };
        let w = &start;
        println!(
            "{seed}: day {:.0} at {:.1} h, wind {:.0}° {:.0} km/h, {:.0} aloft, {:.0} °C, dew point {:.0}, up to {:.0} m, moist at \
             {:.0}, clouds {:.1} {:.1}, {:.0} hPa, sea {:.0}, soil {:.1}{}",
            w.day,
            w.hour,
            w.wind_from,
            3.6 * w.wind_speed,
            3.6 * w.wind_aloft,
            w.temperature,
            w.dew_point,
            w.mixed_to,
            w.moist_at,
            w.middle,
            w.high,
            w.pressure,
            w.sea,
            w.soil,
            if changes { ", changes" } else { "" }
        );
        let detail = Detail { cells: 128, width: 50.0, thickness: 37.5, ..Detail::default() };
        let region = Region::new(tiles.clone(), place, detail.cells, detail.width);
        let clock = Instant::now();
        let mut air = prepare(region, course.clone(), &detail, place, |_| true).expect("nobody stopped it");
        let ready = clock.elapsed().as_secs_f64();
        air.goes_on(course);
        let (began, mut steps) = (air.flow.time, 0);
        // The most of each, the height where it was and that of the ground there, metres.
        let (mut lift, mut sink, mut wind, mut broken) = ([0.0f32; 3], [0.0f32; 3], [0.0f32; 3], false);
        let mut at = place;
        while air.flow.time < began + 600.0 && !broken {
            at.lon += 40.0 * air.step(at) as f64 / 6_371_000.0 / at.lat.cos();
            steps += 1;
            if steps % 20 == 1 {
                let now = &air.flow.now;
                broken =
                    [&now.u, &now.v, &now.w, &now.t, &now.q].iter().any(|f| f.iter().any(|x| !x.is_finite()));
                let grid = &air.flow.grid;
                // Cells inside the ground hold nothing that counts.
                let open = |c: &usize| c % grid.nz >= air.flow.open.first[c / grid.nz] as usize;
                for c in (0..now.w.len()).filter(open) {
                    let ground = air.flow.open.height[c / grid.nz];
                    let more = |most: &mut [f32; 3], value: f32| {
                        if value > most[0] {
                            *most = [value, grid.centres[c % grid.nz], ground];
                        }
                    };
                    more(&mut lift, now.w[c]);
                    more(&mut sink, -now.w[c]);
                    more(&mut wind, now.u[c].hypot(now.v[c]));
                }
            }
        }
        let step = (air.flow.time - began) / steps as f64;
        let mut odd = Vec::new();
        let mut look = |is: bool, what: &str| {
            if is {
                odd.push(what.to_string())
            }
        };
        look(broken, "NUMBERS THAT ARE NONE");
        look(air.sky().is_none(), "THE COUNTRY FAILED");
        // Wind goes up a cliff about as fast as it blows, and thermals and storms add theirs.
        let strongest =
            [Some(w), later.as_ref()].into_iter().flatten().map(|w| w.wind_speed.max(w.wind_aloft));
        let strongest = strongest.fold(0.0, f64::max) as f32;
        look(lift[0].max(sink[0]) > 1.2 * strongest + 12.0, "LIFT OR SINK");
        look(wind[0] > 1.6 * strongest + 20.0, "WIND");
        look(step < 0.7, "SHORT STEPS");
        look(ready > 90.0, "SLOW");
        worried += !odd.is_empty() as u32;
        println!(
            "    ready in {ready:.0} s; lift {:.1} at {:.0} m over {:.0}, sink {:.1} at {:.0} over {:.0}, wind {:.0} km/h at {:.0} over {:.0}, steps of {step:.1} s  {}",
            lift[0],
            lift[1],
            lift[2],
            sink[0],
            sink[1],
            sink[2],
            3.6 * wind[0],
            wind[1],
            wind[2],
            odd.join(", ")
        );
    }
    println!("{worried} of {many} to look at");
}
