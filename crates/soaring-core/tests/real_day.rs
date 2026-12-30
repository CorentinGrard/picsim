//! The air of a real day must be that which the weather service described.

use soaring_core::atmosphere::climate;
use soaring_core::atmosphere::course::Course;
use soaring_core::atmosphere::live::Atmosphere;
use soaring_core::atmosphere::local::Around;
use soaring_core::atmosphere::real_day::{Hour, RealDay, Said};
use soaring_core::atmosphere::region::Region;
use soaring_core::atmosphere::weather::Weather;
use soaring_core::geo::{self, Geodetic};
use soaring_core::tileset::Tileset;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const PRESSURES: [f64; 15] =
    [1000., 975., 950., 925., 900., 850., 800., 700., 600., 500., 400., 300., 250., 200., 150.];
/// Height of the airfield of Saint-Martin-de-Londres, metres, and the day of the year.
const STATION: f64 = 181.0;
const DAY: f64 = 165.0;

fn day() -> RealDay {
    read(include_str!("data/day-2025-06-14.txt"))
}

fn read(text: &str) -> RealDay {
    let lines = text.lines().filter(|l| !l.starts_with('#'));
    RealDay(
        lines
            .map(|line| {
                let n: Vec<f64> = line.split(' ').map(|w| w.parse().unwrap()).collect();
                let levels = PRESSURES.iter().zip(n[7..].chunks(5)).map(|(&pressure, l)| Said {
                    pressure,
                    height: l[0],
                    temperature: l[1],
                    humidity: l[2],
                    wind_speed: l[3],
                    wind_from: l[4],
                });
                Hour {
                    temperature: n[1],
                    dew_point: n[2],
                    pressure: n[3],
                    middle: n[4] / 100.0,
                    high: n[5] / 100.0,
                    mixed: n[6],
                    low: None,
                    rain: 0.0,
                    given: None,
                    levels: levels.collect(),
                }
            })
            .collect(),
    )
}

fn weather(hour: f64) -> Weather {
    day().weather(DAY, hour, STATION).unwrap()
}

#[test]
fn the_sounding_is_that_of_the_day() {
    let real = day();
    for hour in [8.0, 12.0, 16.0] {
        let weather = weather(hour);
        let sounding = weather.sounding();
        for said in &real.0[hour as usize].levels {
            if said.height < STATION + 300.0 {
                continue;
            }
            // Pressure is not taken from the service but follows from the weight of the air, so it tells whether
            // temperatures are right all the way up.
            let (pressure, kelvin) = sounding.at(said.height);
            let off = pressure / 100.0 - said.pressure;
            assert!(off.abs() < 2.5, "{hour} h, {} hPa at {} m: off by {off:.1}", said.pressure, said.height);
            let off = kelvin - 273.15 - said.temperature;
            assert!(off.abs() < 1.6, "{hour} h, {} hPa: {off:.1} degrees too warm", said.pressure);
            let [east, north] = weather.wind(said.height);
            let (sin, cos) = said.wind_from.to_radians().sin_cos();
            let off = (east + said.wind_speed * sin).hypot(north + said.wind_speed * cos);
            assert!(off < 0.01, "{hour} h, {} hPa: wind off by {off:.1} m/s", said.pressure);
        }
    }
}

#[test]
fn a_dry_hot_day_is_blue_and_thermals_get_higher() {
    let (morning, noon) = (weather(7.0), weather(12.0));
    println!("{morning:?}\n{noon:?}");
    for w in [&morning, &noon] {
        assert!(w.condensation() > w.mixed_to - 300.0, "clouds from {:.0} m", w.condensation());
    }
    assert!(noon.mixed_to > morning.mixed_to);
    // The service itself says 1180 m of mixed air at noon.
    assert!((1200.0..2000.0).contains(&noon.mixed_to), "{:.0}", noon.mixed_to);
    // Wind from the south, moderate.
    assert!((140.0..220.0).contains(&noon.wind_from) && (4.0..12.0).contains(&noon.wind_speed));
    // Clouds of middle height covered 6 % of the sky.
    assert!((0.0..0.1).contains(&noon.dims()));
}

/// On 14 June, warm air held all clouds down. On 22 June, Open-Meteo.com counted storms over the Cévennes, and 0.8 mm of rain
/// on average within 128 km. `examples/storm.rs` makes as much out of the same air.
#[test]
fn storms_threaten_on_the_day_that_had_them() {
    let stormy = read(include_str!("data/day-2025-06-22.txt"));
    for hour in [12.0, 14.0, 16.0] {
        let calm = weather(hour).growth();
        let growth = stormy.weather(173.0, hour, 181.0).unwrap().growth();
        println!("{hour} h: {calm:.0?}, {growth:.0?}");
        assert_eq!(calm.threat(), 0);
        assert_eq!(growth.threat(), 2);
        assert!((10_000.0..14_000.0).contains(&growth.top));
    }
}

#[test]
fn hours_follow_each_other_smoothly() {
    for i in 0..230 {
        let (a, b) = (weather(i as f64 / 10.0), weather(i as f64 / 10.0 + 0.1));
        for z in [300.0, 1000.0, 2000.0, 5000.0, 10_000.0] {
            let (from, to) = (a.wind(z), b.wind(z));
            let change = (from[0] - to[0]).hypot(from[1] - to[1]);
            assert!(change < 1.5, "{} h at {z} m: {change:.1} m/s in six minutes", i as f64 / 10.0);
            assert!((a.potential(z) - b.potential(z)).abs() < 1.0);
            assert!(a.potential(z + 50.0) >= a.potential(z), "air heavier than the air below");
        }
    }
}

#[test]
fn a_day_with_holes_is_refused() {
    let mut poor = day();
    for hour in &mut poor.0 {
        hour.levels.truncate(3);
    }
    assert!(poor.weather(DAY, 12.0, STATION).is_none());
    assert!(RealDay(Vec::new()).weather(DAY, 12.0, STATION).is_none());
}

/// Forty minutes of simulated air over flat grass at sea level.
fn over_grass(day: &RealDay, hour: f64) -> Atmosphere {
    let place = Geodetic::from_degrees(43.8, 3.8, 600.0);
    let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
    let weather = day.weather(DAY, hour, 0.0).unwrap();
    let mut air = Atmosphere::new(Region::new(nowhere, place, 64, 100.0), weather, 60.0, hour);
    while air.flow.time < 2400.0 {
        air.step(place);
    }
    air
}

/// Means over whole levels: height, wind towards the east and the north, and the strongest lift.
fn levels(air: &Atmosphere) -> Vec<[f64; 4]> {
    let (grid, now) = (&air.flow.grid, &air.flow.now);
    let columns = grid.n * grid.n;
    let mean =
        |v: &[f32], k: usize| (0..columns).map(|c| v[c * grid.nz + k] as f64).sum::<f64>() / columns as f64;
    let most = |k: usize| (0..columns).map(|c| now.w[c * grid.nz + k]).fold(0.0, f32::max) as f64;
    (0..grid.nz).map(|k| [grid.centres[k] as f64, mean(&now.u, k), mean(&now.v, k), most(k)]).collect()
}

#[test]
#[ignore = "slow"]
fn the_simulated_air_keeps_the_wind_of_the_day_and_soars() {
    let air = over_grass(&day(), 12.0);
    let mut strongest: f64 = 0.0;
    for [height, east, north, lift] in levels(&air) {
        let [wanted_east, wanted_north] = air.weather.wind(height);
        let off = (east - wanted_east).hypot(north - wanted_north);
        println!("{height:5.0} m: wind {:4.1} m/s, off by {off:.1}, lift up to {lift:.1}", east.hypot(north));
        // The ground slows the lowest air, and thermals mix the rest of it.
        assert!(off < if height < air.weather.mixed_to { 4.0 } else { 1.5 });
        strongest = strongest.max(lift);
    }
    assert!((2.0..9.0).contains(&strongest), "lift up to {strongest:.1} m/s");
    assert!(air.clouds().cover() < 0.05, "{:.0}% clouds on a blue day", 100.0 * air.clouds().cover());
}

#[test]
#[ignore = "slow"]
fn a_moister_day_makes_cumulus_and_a_grey_sky_weakens_them() {
    /// Pressure of the water that air at this temperature can hold, hPa (Magnus).
    fn holds(celsius: f64) -> f64 {
        6.112 * (17.62 * celsius / (243.12 + celsius)).exp()
    }
    let mut moist = day();
    for hour in &mut moist.0 {
        hour.dew_point += 10.0;
        for level in hour.levels.iter_mut().filter(|l| l.height < 1400.0) {
            // Thermals have shared that water with all the air they mix.
            let water = holds(hour.dew_point - 1.0) * level.pressure / 1000.0;
            level.humidity = (100.0 * water / holds(level.temperature)).min(96.0);
        }
    }
    let mut grey = moist.clone();
    for level in grey.0.iter_mut().flat_map(|hour| &mut hour.levels) {
        if (3500.0..8000.0).contains(&level.height) {
            level.humidity = 100.0;
        }
    }
    let (moist, grey) = (over_grass(&moist, 12.0), over_grass(&grey, 12.0));
    let dims = [&moist, &grey].map(|air| air.weather.dims());
    println!("clouds above keep {dims:.2?} of the light");
    assert!(dims[0] < 0.1 && dims[1] > 0.6);
    let extent = moist.clouds().extent().expect("no cumulus");
    println!("cumulus from {:.0} to {:.0} m, cover {:.2}", extent.0, extent.1, moist.clouds().cover());
    println!(
        "expected from {:.0} m, thermals to {:.0} m",
        moist.weather.condensation(),
        moist.weather.mixed_to
    );
    assert!((0.01..0.6).contains(&moist.clouds().cover()));
    let (sunny, dull) = (moist.convective_velocity(), grey.convective_velocity());
    println!("thermals of {sunny:.1} m/s in the sun, {dull:.1} under the grey sky");
    assert!(dull < 0.85 * sunny);
}

/// Only the weather at the airfield is known. The sun, the relief and the sea must do the rest.
#[test]
#[ignore = "slow, and needs the real terrain"]
fn the_weather_of_one_place_tells_that_of_others() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/terrain/lfnl");
    let Ok(tiles) = Tileset::open(&folder) else {
        println!("not tried: there is no terrain");
        return;
    };
    let tiles = Arc::new(tiles);
    let (home, start) = (Geodetic::from_degrees(43.8, 3.78, 0.0), 13.0);
    // The same service had the sea at 22.6 °C near the coast. The soil was as usual.
    let soil = climate::soil(DAY, home.lat, home.lon);
    let weather = |hour: f64| Weather { sea: 22.6, soil, ..weather(hour) };
    let course = Course::new(weather(start), (0..day().0.len()).map(|h| weather(h as f64)));
    let mut around = Around::new(tiles.clone(), home, &course, start, |_| true).expect("nobody stopped it");
    // Nothing is lost on the disk.
    let mut kept = Vec::new();
    around.save(&mut kept).unwrap();
    let again = Around::load(tiles, home, &course, &kept).expect("it can be read");
    for lat in [43.2, 43.5, 43.8, 44.2, 44.5] {
        let [a, b] = [&around, &again].map(|of| of.weather(Geodetic::from_degrees(lat, 3.8, 0.0), start));
        for z in [300.0, 1000.0, 3000.0] {
            let off = (a.wind(z)[0] - b.wind(z)[0]).hypot(a.wind(z)[1] - b.wind(z)[1]);
            assert!(off < 0.3, "{off:.2} m/s at {z} m");
        }
        assert!((a.temperature - b.temperature).abs() < 0.2, "{} and {} °C", a.temperature, b.temperature);
    }
    around.goes_on(&course);
    let (mut warmer, mut worst, mut count) = (0.0, 0.0f64, 0.0);
    for line in include_str!("data/places-2025-06-14.csv").lines().filter(|l| !l.starts_with('#')) {
        let parts: Vec<_> = line.split(',').collect();
        let [hour, lat, lon, height, temperature, dew_point] =
            std::array::from_fn(|i| parts[i].parse::<f64>().expect("a number"));
        around.advance(hour, home);
        let here = around.weather(Geodetic::from_degrees(lat, lon, 0.0), hour);
        // Mixed air cools by 9.8 K each kilometre.
        let said = temperature + 0.0098 * (height - here.station);
        let off = here.temperature - said;
        println!(
            "{hour} h, {:15} {:4.1} °C instead of {said:4.1}, dew point {:4.1} instead of {dew_point:4.1}",
            parts[6], here.temperature, here.dew_point
        );
        (warmer, worst, count) = (warmer + off, worst.max(off.abs()), count + 1.0);
    }
    println!("{:.1} K too warm on average, {worst:.1} K off at worst", warmer / count);
    assert!((warmer / count).abs() < 1.0 && worst < 4.5);
}

/// Fog lay on the coast and in the valley of the Rhône that morning, not on the hills. Only the air above the airfield is
/// told, which had none.
#[test]
#[ignore = "slow, and needs the real terrain"]
fn fog_lies_where_it_lay() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/terrain/lfnl");
    let Ok(tiles) = Tileset::open(&folder) else {
        println!("not tried: there is no terrain");
        return;
    };
    const DAY: f64 = 289.0;
    let real = read(include_str!("data/day-2026-10-16.txt"));
    let (home, start) = (Geodetic::from_degrees(43.8, 3.78, 0.0), 6.0);
    let (sea, soil) = (climate::sea(DAY, home.lat, home.lon), climate::soil(DAY, home.lat, home.lon));
    let weather = |hour: f64| Weather { sea, soil, ..real.weather(DAY, hour, STATION).unwrap() };
    let course = Course::new(weather(start), (0..real.0.len()).map(|h| weather(h as f64)));
    let mut around = Around::new(Arc::new(tiles), home, &course, start, |_| true).expect("nobody stopped it");
    around.goes_on(&course);
    // One sees less than 1 km in fog: 98 % of the light is stopped on the way.
    const FOG: f32 = 3.9 / 1000.0;
    // The part of the sky that fog fills over 10 km.
    let foggy = |around: &Around, hour: f64, lat: f64, lon: f64| {
        let fog = around.fog(hour);
        let there = |i: i32| {
            let at = Geodetic::from_degrees(
                lat + 0.018 * (i / 5 - 2) as f64,
                lon + 0.025 * (i % 5 - 2) as f64,
                0.0,
            );
            fog.as_ref().is_some_and(|f| f.at(geo::square(at.lat, at.lon), hour).stops > FOG)
        };
        (0..25).filter(|i| there(*i)).count() as f64 / 25.0
    };
    let places: Vec<[f64; 3]> = include_str!("data/fog-2026-10-16.csv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|line| {
            let mut parts = line.split(',').map(|n| n.parse().expect("a number"));
            std::array::from_fn(|_| parts.next().expect("three numbers"))
        })
        .collect();
    around.advance(8.0, home);
    let grey = places.iter().filter(|p| p[2] >= 50.0).count();
    let right = places.iter().filter(|p| (foggy(&around, 8.0, p[0], p[1]) >= 0.5) == (p[2] >= 50.0)).count();
    println!("{right} of {} places are right. {grey} had fog or low cloud.", places.len());
    assert!(right >= 27 && (15..=21).contains(&grey));
    // The sun thins it.
    let all =
        |around: &Around, hour: f64| -> f64 { places.iter().map(|p| foggy(around, hour, p[0], p[1])).sum() };
    let before = all(&around, 8.0);
    around.advance(11.0, home);
    let after = all(&around, 11.0);
    println!("fog over {before:.1} places at 8 h, and {after:.1} at 11 h");
    assert!(after < 0.65 * before);
}
