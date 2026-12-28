//! How much the lift repeats along a straight flight. The simulated square is 10 km wide, and columns that a glider leaves
//! behind come back in front of it, so it could meet the same thermals again.
//!
//!     cargo run --release -p soaring-core --example repeats -- [headings, degrees]
//!
//! It flies at 28 m/s through the air for `FAR` km (60), `ABOVE` metres (900) above the lowest ground, in a wind of `WIND`
//! m/s (3), and compares the lift with that of so many km earlier: 1 is the same lift again, 0 has nothing to do with it.
//! `REAL_GROUND` flies from Saint-Martin-de-Londres instead of above flat grass.
use soaring_core::atmosphere::live::{Atmosphere, Detail, Weather, prepare};
use soaring_core::atmosphere::region::Region;
use soaring_core::{geo::Geodetic, tileset::Tileset};
use std::{path::Path, sync::Arc};

const SPEED: f64 = 28.0;
/// Between two looks at the lift, metres.
const EVERY: f64 = 40.0;

/// Average climb of the air over 200 m by 200 m around a place.
fn lift(air: &Atmosphere, place: Geodetic) -> f64 {
    let (flow, square) = (&air.flow, air.region.square());
    let nz = flow.grid.nz;
    let k = flow.grid.faces.partition_point(|z| (*z as f64) < place.height).min(nz - 1);
    let at = air.region.cells(place);
    let of =
        |a: usize, more: i64| (at[a] as i64 - square.corner[a] + more).clamp(0, square.n as i64 - 1) as usize;
    let cells = (0..25).map(|c| square.index([of(0, c % 5 - 2), of(1, c / 5 - 2)]));
    cells.map(|c| flow.now.w[c * nz + k] as f64).sum::<f64>() / 25.0
}

/// How alike two parts of the way are, `apart` looks from each other.
fn alike(lifts: &[f64], apart: usize) -> f64 {
    let (a, b) = (&lifts[apart..], &lifts[..lifts.len() - apart]);
    let mean = |of: &[f64]| of.iter().sum::<f64>() / of.len() as f64;
    let (ma, mb) = (mean(a), mean(b));
    let sum = |f: &dyn Fn(f64, f64) -> f64| a.iter().zip(b).map(|(x, y)| f(x - ma, y - mb)).sum::<f64>();
    sum(&|x, y| x * y) / (sum(&|x, _| x * x) * sum(&|_, y| y * y)).sqrt()
}

fn main() {
    let headings: Vec<f64> = std::env::args().skip(1).map(|a| a.parse().expect("a number")).collect();
    let headings = if headings.is_empty() { vec![0.0, 10.0, 90.0, 45.0] } else { headings };
    let of = |name: &str, usual: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    let tiles = Arc::new(Tileset::open(Path::new("data/terrain/lfnl")).expect("no terrain"));
    let real = std::env::var("REAL_GROUND").is_ok();
    // There is no terrain at all out there, so grass at the height of the sea.
    let home = Geodetic::from_degrees(43.79, if real { 3.80 } else { -20.0 }, 0.0);
    let weather = Weather { wind_speed: of("WIND", 3.0), wind_aloft: of("WIND", 3.0), ..Weather::default() };
    let detail = Detail { local: real, ..Detail::default() };
    let (far, above) = (1000.0 * of("FAR", 60.0), of("ABOVE", 900.0));
    for heading in headings {
        let region = Region::new(tiles.clone(), home, detail.cells, detail.width);
        let mut air = prepare(region, weather.clone(), &detail, home, |_| true).expect("nobody stopped it");
        let mut place = Geodetic {
            height: air.flow.open.height.iter().copied().fold(f32::MAX, f32::min) as f64 + above,
            ..home
        };
        let wind = weather.wind(place.height);
        let (east, north) = heading.to_radians().sin_cos();
        let (mut lifts, mut flown) = (Vec::new(), 0.0);
        while flown < far {
            let seconds = air.step(place) as f64;
            let until = flown + SPEED * seconds;
            while flown < until {
                let round = 6_371_000.0;
                let time = EVERY / SPEED;
                place.lat += (north * SPEED + wind[1]) * time / round;
                place.lon += (east * SPEED + wind[0]) * time / round / place.lat.cos();
                flown += EVERY;
                lifts.push(lift(&air, place));
            }
        }
        let width = air.region.width() * air.region.n as f64;
        let looks = |metres: f64| (metres / EVERY).round() as usize;
        let mut all: Vec<(f64, f64)> = (looks(4000.0)..looks(far / 2.0))
            .map(|apart| (alike(&lifts, apart), apart as f64 * EVERY / 1000.0))
            .collect();
        let best = |from: f64, to: f64| {
            let near = |m: &&(f64, f64)| (from..to).contains(&(1000.0 * m.1));
            all.iter().filter(near).map(|m| m.0).fold(f64::MIN, f64::max)
        };
        let (once, twice) = (best(0.93 * width, 1.07 * width), best(1.93 * width, 2.07 * width));
        let usual = (all.iter().map(|m| m.0 * m.0).sum::<f64>() / all.len() as f64).sqrt();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        let strongest = lifts.iter().copied().fold(f64::MIN, f64::max);
        println!(
            "heading {heading:3.0}°: lift after one square ({:.1} km) {once:+.2}, after two {twice:+.2}; usual {usual:.2}, most \
             {:+.2} after {:.1} km; strongest lift {strongest:.1} m/s",
            width / 1000.0,
            all[0].0,
            all[0].1
        );
    }
}
