//! How fast the air is simulated: seconds of air for each second of computing, once the day has started.
//!
//! Usage: speed <terrain folder> <width of a cell, metres> <processor threads> [wave] [cells along a side]
//! Air that has never been prepared takes about a minute more. It is kept in `target/air`. For another place than LFNL, say
//! where with `LAT` and `LON`, how high its ground and the top of the thermals are with `GROUND` and `TOP`, metres, and the
//! `DAY` of the year.

use soaring_core::atmosphere::live::{Detail, Weather, prepare};
use soaring_core::atmosphere::region::Region;
use soaring_core::geo::Geodetic;
use soaring_core::tileset::Tileset;
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args.get(i).and_then(|a: &String| a.parse::<f64>().ok());
    let tiles = Arc::new(Tileset::open(args[0].as_ref()).expect("terrain"));
    let (width, threads) = (number(1).expect("a width"), number(2).expect("threads") as usize);
    let mut weather = Weather::default();
    if args.get(3).is_some_and(|a| a == "wave") {
        weather = Weather {
            day: 76.0,
            hour: 11.0,
            wind_from: 320.0,
            wind_speed: 12.5,
            wind_aloft: 32.0,
            mixed_to: 800.0,
            moist_at: 3500.0,
            temperature: 12.0,
            dew_point: 6.0,
            pressure: 1012.0,
            ..weather
        };
    }
    let cells = number(4).unwrap_or((10240.0 / width / 16.0).round() * 16.0) as usize;
    let detail = Detail {
        cells,
        width,
        thickness: 0.75 * width,
        threads,
        saved: Some("target/air".into()),
        local: true,
    };
    let of = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<f64>().ok());
    weather.station = of("GROUND").unwrap_or(weather.station);
    weather.mixed_to = of("TOP").unwrap_or(weather.mixed_to);
    weather.day = of("DAY").unwrap_or(weather.day);
    let high = weather.station + 820.0;
    let place = Geodetic::from_degrees(of("LAT").unwrap_or(43.8008), of("LON").unwrap_or(3.7825), high);
    let region = Region::new(tiles, place, cells, width);
    let pool = |n: usize| rayon::ThreadPoolBuilder::new().num_threads(n).build().unwrap();
    let begun = Instant::now();
    let mut air = pool(10).install(|| prepare(region, weather, &detail, place, |_| true)).unwrap();
    let (grid, ready) = (&air.flow.grid, begun.elapsed().as_secs_f64());
    println!("{cells} x {cells} x {} cells of {width} m, ready in {ready:.0} s", grid.nz);
    pool(threads).install(|| {
        for _ in 0..2 {
            air.step(place);
        }
        let (start, from) = (Instant::now(), air.flow.time);
        let mut steps = 0;
        while start.elapsed().as_secs_f64() < 8.0 {
            air.step(place);
            steps += 1;
        }
        let (real, simulated) = (start.elapsed().as_secs_f64(), air.flow.time - from);
        println!(
            "{threads} threads: {:.2} times real time, steps of {:.2} s in {:.0} ms",
            simulated / real,
            simulated / steps as f64,
            1e3 * real / steps as f64
        );
    });
}
