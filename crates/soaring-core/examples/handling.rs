//! Flies the manoeuvres of a test pilot with every glider, and prints how each handles.
//!
//!     cargo run --release -p soaring-core --example handling
//!
//! Names of gliders after `--` limit it to those.

use rayon::prelude::*;
use soaring_core::gliders::{PILOT, all, glider};
use soaring_core::handling::{reversal, spin, stall};

fn main() {
    let only: Vec<String> = std::env::args().skip(1).collect();
    let ids: Vec<_> = all().filter(|(id, _)| only.is_empty() || only.iter().any(|o| o == id)).collect();
    let lines: Vec<String> = ids
        .par_iter()
        .map(|(id, _)| {
            let g = glider(id).unwrap();
            let g = g.clone().loaded(PILOT * g.seats as f64, 0.0);
            let span = 2.0 * g.wing.last().unwrap().span;
            let speed = 1.4 * g.stall;
            let (r, s, t) = (reversal(&g, speed).unwrap_or(f64::NAN), stall(&g), spin(&g));
            format!(
                "{id:13} {span:4.1} m  rolls in {r:3.1} s at {speed:3.0}  stalls at {:3.0} ({:3.0}): bank {:3.0} nose {:3.0} sink {:4.1}  spins {:3.1} turns, {:3.0} deg/s, attack {:3.0}, stops {}",
                s.slowest, g.stall, s.bank, s.nose, s.sink, t.turns, t.fastest, t.attack,
                t.stops.map_or("never".into(), |s| format!("{s:.1} s")),
            )
        })
        .collect();
    lines.iter().for_each(|l| println!("{l}"));
}
