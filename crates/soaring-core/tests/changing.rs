//! The weather changes during a flight, and the simulated air follows it.

use soaring_core::air::Air;
use soaring_core::atmosphere::course::Course;
use soaring_core::atmosphere::live::{Atmosphere, Detail, LiveAir, Weather};
use soaring_core::atmosphere::real_day::{Level, Profile};
use soaring_core::atmosphere::region::Region;
use soaring_core::geo::Geodetic;
use soaring_core::tileset::Tileset;
use std::path::PathBuf;
use std::sync::Arc;

fn nowhere() -> Arc<Tileset> {
    Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap())
}

fn place() -> Geodetic {
    Geodetic::from_degrees(43.8, 3.8, 600.0)
}

/// Air over flat grass at sea level that starts with the course, after some minutes to settle.
fn over_grass(course: &Course, settle: f64) -> Atmosphere {
    let start = course.start();
    let region = Region::new(nowhere(), place(), 64, 100.0);
    let mut air = Atmosphere::new(region, start.clone(), 60.0, start.hour - settle / 3600.0);
    while air.flow.time < settle {
        air.step(place());
    }
    air.goes_on(course.clone());
    air
}

/// Means over the level at a height: wind towards the east and the north, m/s, temperature, K, and water, g/kg.
fn mean(air: &Atmosphere, height: f64) -> [f64; 4] {
    let (grid, now) = (&air.flow.grid, &air.flow.now);
    let k = grid.centres.partition_point(|z| (*z as f64) < height);
    let columns = grid.n * grid.n;
    let of = |v: &[f32]| (0..columns).map(|c| v[c * grid.nz + k] as f64).sum::<f64>() / columns as f64;
    [of(&now.u), of(&now.v), of(&now.t), 1000.0 * of(&now.q)]
}

/// Strongest lift anywhere below a height, m/s.
fn lift(air: &Atmosphere, below: f32) -> f32 {
    let nz = air.flow.grid.nz;
    let k = air.flow.grid.centres.partition_point(|z| *z < below);
    air.flow.now.w.chunks(nz).flat_map(|column| &column[..k]).fold(0.0, |a, b| a.max(*b))
}

fn calm(hour: f64) -> Weather {
    Weather { hour, wind_from: 270.0, wind_speed: 4.0, wind_aloft: 6.0, station: 0.0, ..Weather::default() }
}

#[test]
#[ignore = "slow"]
fn the_wind_of_the_simulated_air_follows() {
    let start = calm(12.0);
    let later = Weather { hour: 13.0, wind_from: 330.0, wind_speed: 14.0, wind_aloft: 20.0, ..start.clone() };
    let mut air = over_grass(&Course::new(start, [later]), 900.0);
    let from = air.flow.time;
    let mut before = mean(&air, 600.0);
    while air.flow.time < from + 3000.0 {
        air.step(place());
        let now = mean(&air, 600.0);
        assert!((0..2).all(|i| (now[i] - before[i]).abs() < 0.2), "a jump of the wind");
        before = now;
    }
    for height in [300.0, 1000.0, 2600.0] {
        let ([east, north, ..], wanted) = (mean(&air, height), air.weather.wind(height));
        let off = (east - wanted[0]).hypot(north - wanted[1]);
        let speed = wanted[0].hypot(wanted[1]);
        println!("{height} m: {:.1} m/s, wanted {speed:.1}, off by {off:.1}", east.hypot(north));
        // Friction holds the low air back.
        assert!(speed > 10.0 && off < if height < 1500.0 { 3.5 } else { 1.0 });
    }
}

#[test]
#[ignore = "slow"]
fn clouds_far_above_weaken_the_thermals() {
    let start = calm(12.0);
    let grey = Weather { hour: 12.25, middle: 1.0, high: 1.0, ..start.clone() };
    let [sunny, covered] = [Course::from(start.clone()), Course::new(start, [grey])].map(|course| {
        let mut air = over_grass(&course, 1500.0);
        let from = air.flow.time;
        while air.flow.time < from + 2700.0 {
            air.step(place());
        }
        (air.convective_velocity(), lift(&air, 1200.0))
    });
    println!(
        "thermals of {:.2} m/s and up to {:.1}, then {:.2} and {:.1}",
        sunny.0, sunny.1, covered.0, covered.1
    );
    assert!(covered.0 < 0.65 * sunny.0 && covered.1 < 0.8 * sunny.1);
}

/// Patches of higher cloud pass over: the ground below cools, and warms the air again once they are gone.
#[test]
#[ignore = "slow"]
fn shade_comes_and_goes() {
    // Too dry for cumulus, whose shade would come on top.
    let start = Weather { middle: 0.4, dew_point: 0.0, ..calm(12.0) };
    let mut air = over_grass(&Course::from(start), 600.0);
    let columns = air.flow.ground.heat.len();
    let mut seen = vec![(f32::MAX, 0.0f32); columns];
    let (from, square) = (air.flow.time, air.region.square());
    let (mut dark, mut bright) = ((0.0, 0), (0.0, 0));
    while air.flow.time < from + 2400.0 {
        air.step(place());
        let (layers, sun) = (air.layers(), air.sun());
        for c in (0..columns).step_by(7) {
            let heat = air.flow.ground.heat[c];
            seen[c] = (seen[c].0.min(heat), seen[c].1.max(heat));
            let sum = match layers.sunlight(square.on_map(c), 0.0, sun, 100.0)[0] {
                0.0..0.75 => &mut dark,
                0.98..=1.0 => &mut bright,
                _ => continue,
            };
            *sum = (sum.0 + heat as f64, sum.1 + 1);
        }
    }
    let [dark, bright] = [dark, bright].map(|(sum, count)| sum / count as f64);
    let both = seen.iter().step_by(7).filter(|(least, most)| *least < 0.75 * most).count();
    let part = both as f64 / columns.div_ceil(7) as f64;
    println!(
        "{dark:.0} W/m² in the shade, {bright:.0} in the sun; {:.0}% of the places had both",
        100.0 * part
    );
    assert!(dark < 0.8 * bright && part > 0.25);
}

/// Air whose temperature grows with height as it does above thermals, warmer by some degrees, and its wind.
fn column(hour: f64, warmer: f64, humidity: f64) -> Weather {
    let level = |height: f64| Level {
        height,
        wind: [5.0, 0.0],
        potential: 2.0 + warmer + (height - 1000.0).max(0.0) * 0.005,
        humidity,
    };
    let profile = Profile([0.0, 500.0, 1000.0, 1500.0, 2000.0, 3000.0, 5000.0, 9000.0].map(level).to_vec());
    let ground = 2.0 + warmer + 300.0;
    let calm = calm(hour);
    let temperature = ground * (calm.pressure / 1000.0).powf(0.2857) - 273.15;
    Weather { temperature, dew_point: 0.0, mixed_to: 1300.0, profile: Some(profile), ..calm }
}

/// Without sun, so that nothing else warms it: a real day's air mass gives way to a colder and moister one.
#[test]
#[ignore = "slow"]
fn the_air_mass_of_a_real_day_comes() {
    let (start, later) = (column(2.0, 0.0, 0.3), column(3.0, -4.0, 0.5));
    let mut air = over_grass(&Course::new(start, [later]), 300.0);
    let (from, [low, high]) = (air.flow.time, [500.0, 2600.0].map(|z| mean(&air, z)));
    while air.flow.time < from + 3600.0 {
        air.step(place());
    }
    let [low, high] = [(500.0, low), (2600.0, high)].map(|(z, before)| {
        let now = mean(&air, z);
        println!("{z} m: {:+.2} K, {:+.2} g/kg", now[2] - before[2], now[3] - before[3]);
        (now[2] - before[2], now[3] - before[3])
    });
    // High up, there is nothing but that air.
    assert!((high.0 + 4.0).abs() < 0.4 && high.1 > 0.3);
    // Lower down, the simulated ground has its say, and the air comes slowly.
    assert!((-0.8..-0.15).contains(&low.0), "{:.2} K", low.0);
}

#[test]
fn weather_that_stays_changes_nothing() {
    let [a, b] = [Course::from(calm(12.0)), Course::new(calm(12.0), [calm(13.0)])].map(|course| {
        let mut air = over_grass(&course, 60.0);
        for _ in 0..60 {
            air.step(place());
        }
        air
    });
    let most = a.flow.now.w.iter().zip(&b.flow.now.w).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(most < 1e-3, "{most} m/s apart");
}

/// The glider must feel no step when the wind far above, the pressure or the drift of the gusts change.
#[test]
fn a_glider_feels_no_jump() {
    let detail = Detail { cells: 32, width: 120.0, thickness: 90.0, threads: 2, saved: None, local: false };
    let start = Weather { wind_speed: 5.0, wind_aloft: 10.0, ..calm(12.0) };
    // A wind that grows faster than in any front.
    let later = Weather { hour: 12.1, wind_speed: 15.0, wind_aloft: 40.0, pressure: 1010.0, ..start.clone() };
    let high = Geodetic::from_degrees(43.8, 3.8, 4800.0);
    let mut air = LiveAir::start(nowhere(), Course::new(start, [later]), detail, high);
    while !air.is_ready() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let mut last: Option<(f64, f64, [f64; 2])> = None;
    let (mut hour, mut first) = (12.0, None);
    while hour < 12.12 {
        let Some(near) = air.advance(0.1, high, None) else { continue };
        let (wind, pressure) = (near.velocity(high.to_ecef()).length(), near.state(4800.0).0);
        let gone = air.gone();
        if let Some((before, was, drifted)) = last {
            assert!((wind - before).abs() < 0.3, "the wind jumps from {before:.2} to {wind:.2} m/s");
            assert!((pressure - was).abs() < 0.5, "the pressure jumps by {:.2} Pa", pressure - was);
            assert!((gone[0] - drifted[0]).abs() < 2.0, "the gusts jump by {:.1} m", gone[0] - drifted[0]);
        }
        last = Some((wind, pressure, gone));
        first.get_or_insert((wind, pressure));
        let now = air.conditions().0;
        if now == hour {
            std::thread::sleep(std::time::Duration::from_micros(100));
        }
        hour = now;
    }
    let ((before, was), (after, is, _)) = (first.unwrap(), last.unwrap());
    println!("from {before:.0} to {after:.0} m/s, and {:.1} hPa", (is - was) / 100.0);
    assert!(after - before > 24.0 && is - was < -250.0);
}
