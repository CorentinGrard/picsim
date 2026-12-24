//! Works out the mountain waves around a place, prints where they rise, and draws them.
//!
//!     cargo run --release -p soaring-core --example wave -- data/terrain/lfnl 43.80 3.78 [wind from] [km/h] [km/h aloft] [picture.ppm] [minutes]
//!
//! With `minutes`, also simulates the air there for that long, and compares it with the waves.
use soaring_core::atmosphere::live::Atmosphere;
use soaring_core::atmosphere::region::Region;
use soaring_core::atmosphere::wave::Waves;
use soaring_core::atmosphere::weather::Weather;
use soaring_core::geo::{self, EQUATOR, Geodetic};
use soaring_core::tileset::Tileset;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, other: f64| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(other);
    let tiles = Tileset::open(Path::new(&args[0])).expect("no terrain there");
    let place = Geodetic::from_degrees(number(1, 43.80), number(2, 3.78), 0.0);
    let weather = Weather {
        day: 75.0,
        wind_from: number(3, 330.0),
        wind_speed: number(4, 50.0) / 3.6,
        wind_aloft: number(5, 90.0) / 3.6,
        mixed_to: 1300.0,
        inversion: 4.0,
        stability: 0.004,
        temperature: 14.0,
        dew_point: 3.0,
        moist_at: 4000.0,
        ..Weather::default()
    };
    let start = Instant::now();
    let waves = Waves::new(&tiles, &weather, place);
    println!("worked out in {:.2} s", start.elapsed().as_secs_f64());
    let (x, y) = geo::square(place.lat, place.lon);
    let metre = 1.0 / (EQUATOR * place.lat.cos());
    let at = |east: f64, north: f64, height: f64| waves.at((x + east * metre, y - north * metre), height);
    println!(" height  strongest lift within 25 km, and where   sink   largest change of wind");
    for height in [600, 1000, 1500, 2000, 2500, 3000, 4000, 5000, 6000, 8000, 10_000] {
        let (mut best, mut worst, mut wind) = ((0.0f32, 0, 0), 0.0f32, 0.0f32);
        for a in -50..=50 {
            for b in -50..=50 {
                let v = at(a as f64 * 500.0, b as f64 * 500.0, height as f64);
                if v[2] > best.0 {
                    best = (v[2], a, b);
                }
                worst = worst.min(v[2]);
                wind = wind.max(v[0].hypot(v[1]));
            }
        }
        println!(
            "{height:6} m  {:+.1} m/s, {:+.1} km east {:+.1} km north  {worst:+.1}  {wind:.0} m/s",
            best.0,
            best.1 as f64 / 2.0,
            best.2 as f64 / 2.0
        );
    }
    if let Some(clouds) = &waves.clouds {
        let cloudy: Vec<_> = clouds.columns.iter().filter(|c| c[1] > 0.0).collect();
        println!(
            "wave clouds from {:.0} to {:.0} m over {:.1}% of the sky, {:.0} m thick and {:.2} g/m³ on average",
            clouds.low,
            clouds.high,
            100.0 * cloudy.len() as f64 / clouds.columns.len() as f64,
            2.0 * cloudy.iter().map(|c| c[1]).sum::<f32>() / cloudy.len() as f32,
            1e3 * cloudy.iter().map(|c| c[2]).sum::<f32>() / cloudy.len() as f32,
        );
    }
    if let Some(path) = args.get(6) {
        // From above at 3000 m, 120 km wide, north up; then a cut along the wind through the place, up to 9 km.
        const SIDE: usize = 600;
        let mut image = Vec::new();
        let colour = |v: [f32; 4]| {
            let up = (v[2] / 4.0).clamp(-1.0, 1.0);
            let pale = |c: f32| (255.0 * (1.0 - up.abs() * (1.0 - c))) as u8;
            if up > 0.0 { [pale(0.85), pale(0.15), pale(0.05)] } else { [pale(0.1), pale(0.3), pale(0.9)] }
        };
        for row in 0..SIDE {
            for column in 0..SIDE {
                let to = |a: usize| (a as f64 / SIDE as f64 - 0.5) * 120_000.0;
                image.extend(colour(at(to(column), -to(row), 3000.0)));
            }
        }
        let (sin, cos) = weather.wind_from.to_radians().sin_cos();
        for row in 0..SIDE / 2 {
            for column in 0..SIDE {
                let along = (column as f64 / SIDE as f64 - 0.5) * 120_000.0;
                let height = 9000.0 * (1.0 - row as f64 / (SIDE / 2) as f64);
                image.extend(colour(at(-sin * along, -cos * along, height)));
            }
        }
        let mut file = std::fs::File::create(path).unwrap();
        writeln!(file, "P6 {SIDE} {} 255", SIDE + SIDE / 2).unwrap();
        file.write_all(&image).unwrap();
    }
    if let Some(minutes) = args.get(7) {
        follow(tiles, weather, place, &waves, minutes.parse().unwrap());
    }
}

/// How well the simulated air follows the waves at each height.
fn follow(tiles: Tileset, weather: Weather, place: Geodetic, waves: &Waves, minutes: f64) {
    let region = Region::new(Arc::new(tiles), place, 160, 64.0);
    let mut air = Atmosphere::new(region, weather, 80.0, 13.0);
    let clock = Instant::now();
    while air.flow.time < minutes * 60.0 {
        air.step(place);
    }
    println!("{minutes} minutes simulated in {:.0} s", clock.elapsed().as_secs_f64());
    let (grid, around) = (&air.flow.grid, air.region.around() as f64);
    let nz = grid.nz;
    println!(" height   lift simulated: spread, most   in the waves: spread, most   alike");
    for k in (0..nz).step_by(3).filter(|k| grid.faces[*k] > 700.0) {
        let (mut own, mut other, mut both, mut most) = (0.0, 0.0, 0.0, [0.0f64; 2]);
        for c in (0..grid.n * grid.n).filter(|c| air.region.inside(*c) > 0.99) {
            let [a, b] = air.region.column(c);
            let at = ((a as f64 + 0.5) / around, 1.0 - (b as f64 + 0.5) / around);
            let expected = waves.at(at, grid.faces[k] as f64)[2] as f64;
            let found = air.flow.now.w[c * nz + k] as f64;
            own += found * found;
            other += expected * expected;
            both += found * expected;
            most = [most[0].max(found), most[1].max(expected)];
        }
        let count = (0..grid.n * grid.n).filter(|c| air.region.inside(*c) > 0.99).count() as f64;
        println!(
            "{:6.0} m   {:.2} {:+.1}   {:.2} {:+.1}   {:.2}",
            grid.faces[k],
            (own / count).sqrt(),
            most[0],
            (other / count).sqrt(),
            most[1],
            both / (own * other).sqrt()
        );
    }
}
