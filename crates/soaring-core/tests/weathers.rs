//! Any weather that somebody can choose in the menu makes air that can be flown in, however little sense it makes.
//!
//! Two are tried each time, because each takes about a minute. To try more: `WEATHERS=60 cargo test --release -p soaring-core --test weathers -- --ignored --nocapture`
//! `WEATHERS=20-40` leaves the first 20 out, so that several programs can share the work.

use soaring_core::air::Air;
use soaring_core::atmosphere::course::Course;
use soaring_core::atmosphere::live::{Detail, LiveAir, Weather};
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::tileset::Tileset;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// Numbers from 0 to 1 that seem to be chance (Marsaglia 2003, xorshift).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Where somebody leaves a slider that goes from `least` to `most`: half of the time at one of its ends.
    fn slider(&mut self, least: f64, most: f64) -> f64 {
        least + (most - least) * (2.0 * self.next() - 0.5).clamp(0.0, 1.0)
    }
}

/// The limits are those of the sliders in game/weather_panel.gd.
fn weather(dice: &mut Dice) -> Weather {
    Weather {
        day: dice.slider(15.0, 350.0),
        hour: dice.slider(7.0, 19.0),
        wind_from: dice.slider(0.0, 350.0),
        wind_speed: dice.slider(0.0, 70.0) / 3.6,
        wind_aloft: dice.slider(0.0, 140.0) / 3.6,
        mixed_to: dice.slider(600.0, 6000.0),
        temperature: dice.slider(0.0, 40.0),
        dew_point: dice.slider(-10.0, 25.0),
        moist_at: dice.slider(0.0, 7000.0),
        pressure: dice.slider(985.0, 1040.0),
        middle: dice.slider(0.0, 1.0),
        high: dice.slider(0.0, 1.0),
        low: dice.slider(0.0, 1.0),
        rain: dice.slider(0.0, 5.0),
        sea: dice.slider(5.0, 30.0),
        soil: dice.slider(0.0, 1.0),
        ..Weather::default()
    }
    .unstable(dice.slider(0.0, 1.0))
}

/// Seconds without any progress that count as standing still.
const PATIENCE: u64 = 120;

/// Flies through it for some minutes, up and down between the ground and 6000 m. Returns the strongest wind, lift and
/// sink, m/s.
fn fly(course: Course, tiles: &Arc<Tileset>, ground: f64) -> Result<[f64; 3], String> {
    let place = |t: f64| {
        let height = ground + 50.0 + 2950.0 * (1.0 - (t / 40.0).cos());
        Geodetic::from_degrees(43.8 + 0.0002 * t, 3.78 + 0.0002 * (t / 3.0).sin(), height)
    };
    let detail = Detail { cells: 64, width: 100.0, thickness: 75.0, ..Detail::default() };
    let mut air = LiveAir::start(tiles.clone(), course, detail, place(0.0));
    // However slow the computer is, it gets on.
    let (mut done, mut moved) = (0.0, Instant::now());
    while !air.is_ready() {
        if air.progress() > done {
            (done, moved) = (air.progress(), Instant::now());
        } else if moved.elapsed().as_secs() > PATIENCE {
            return Err(format!("the preparation stands still at {done:.2}"));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let mut most = [0.0f64; 3];
    let (mut t, mut waited) = (0.0, Instant::now());
    while t < 300.0 {
        let before = air.conditions().0;
        let at = place(t);
        let Some(near) = air.advance(0.5, at, Some(ground)) else {
            return Err("the air went away".into());
        };
        let wind = Frame::at(at).axes.transpose() * near.velocity(at.to_ecef());
        let (pressure, temperature) = near.state(at.height);
        let water = near.water(at.to_ecef());
        let sound = wind.is_finite()
            && (30_000.0..110_000.0).contains(&pressure)
            && (200.0..330.0).contains(&temperature)
            && format!("{water:?}").to_lowercase().find("nan").is_none();
        if !sound {
            return Err(format!(
                "at {t} s and {:.0} m: {wind} m/s, {pressure} Pa, {temperature} K, {water:?}",
                at.height
            ));
        }
        most = [wind.x.hypot(wind.z).max(most[0]), wind.y.max(most[1]), (-wind.y).max(most[2])];
        if air.conditions().0 > before {
            (t, waited) = (t + 0.5, Instant::now());
        } else if waited.elapsed().as_secs() > PATIENCE {
            return Err(format!("the air stands still after {t} s"));
        } else {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    Ok(most)
}

#[test]
#[ignore = "slow"]
fn strange_weathers_can_be_flown_in() {
    let wanted = std::env::var("WEATHERS").unwrap_or("2".into());
    let (from, to) = wanted.split_once('-').unwrap_or(("0", &wanted));
    let which = from.parse::<u64>().unwrap()..to.parse().unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/terrain/lfnl");
    let real = Tileset::open(&folder).ok();
    let ground = if real.is_some() { 180.0 } else { 0.0 };
    let nowhere = || Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap();
    let tiles = Arc::new(real.unwrap_or_else(nowhere));
    let mut wrong = 0;
    for i in which {
        let mut dice = Dice((i + 1u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let first = Weather { station: ground, ..weather(&mut dice) };
        // Half of them change, to anything, within some hours.
        let then =
            Weather { station: ground, hour: first.hour + 1.0 + 3.0 * dice.next(), ..weather(&mut dice) };
        let later = (dice.next() < 0.5).then_some(then);
        let course = Course::new(first.clone(), later.clone());
        let began = Instant::now();
        let flown = std::panic::catch_unwind(AssertUnwindSafe(|| fly(course, &tiles, ground)));
        let took = began.elapsed().as_secs_f64();
        let good = match &flown {
            // The strongest wind measured in storms at these heights is about 70 m/s, and the strongest lift 50 m/s.
            Ok(Ok([wind, lift, sink])) => *wind < 90.0 && *lift < 50.0 && *sink < 40.0,
            _ => false,
        };
        println!("{i}: {took:.0} s, wind, lift and sink {flown:.1?}");
        if !good {
            wrong += 1;
            println!("   {first:?}\n   {later:?}");
        }
    }
    assert_eq!(wrong, 0, "of weathers {wanted}");
}
