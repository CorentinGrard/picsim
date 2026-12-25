//! Wind around woods and buildings, as `atmosphere::shelter` finds it on the real map.
//!
//! Usage: shelter <terrain folder> <latitude> <longitude> <wind from, degrees> [picture.ppm]
//! The picture shows, from above and with the north at the top, the wind 10 m above the ground compared with its
//! surroundings: blue where it is weaker, red where it is stronger, and green where gusts are strong.

use soaring_core::atmosphere::shelter::{Known, Shelter};
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::tileset::Tileset;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args.get(i).and_then(|a: &String| a.parse::<f64>().ok()).expect("see the usage");
    let tiles = Tileset::open(args[0].as_ref()).expect("terrain");
    let place = Geodetic::from_degrees(number(1), number(2), 0.0);
    let from = number(3).to_radians();
    let wind = [-from.sin(), -from.cos()];
    let mut known = Known::default();
    let mut shelter = None;
    for what in ["with the files to read", "again"] {
        let start = Instant::now();
        shelter = Some(Shelter::new(&tiles, &mut known, place, wind));
        println!("{:.0} ms {what}", start.elapsed().as_secs_f64() * 1e3);
    }
    let (shelter, frame) = (shelter.unwrap(), Frame::at(place));
    const HALF: i32 = 200;
    let mut picture = format!("P6 {0} {0} 255\n", 2 * HALF).into_bytes();
    for above in [2.0, 5.0, 10.0, 20.0, 40.0] {
        let mut all: Vec<[f32; 3]> = vec![];
        for south in -HALF..HALF {
            for east in -HALF..HALF {
                let v = shelter
                    .at(frame.to_ecef(glam::DVec3::new(east as f64 * 2.0, 0.0, south as f64 * 2.0)), above);
                all.push(v);
                if above == 10.0 {
                    let tone = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
                    let more = v[0] - 1.0;
                    picture.extend([tone(0.5 + more), tone(4.0 * v[2]), tone(0.5 - more)]);
                }
            }
        }
        let of = |i: usize, part: f64| {
            let mut v: Vec<f32> = all.iter().map(|v| v[i]).collect();
            v.sort_by(f32::total_cmp);
            v[(part * (v.len() - 1) as f64) as usize]
        };
        println!(
            "{above:3} m: wind {:.2} to {:.2} of its surroundings, rising {:+.3} to {:+.3}, gusts up to {:.3}",
            of(0, 0.02),
            of(0, 0.98),
            of(1, 0.02),
            of(1, 0.98),
            of(2, 0.98)
        );
    }
    if let Some(path) = args.get(4) {
        std::fs::write(path, picture).expect("a place to write");
    }
}
