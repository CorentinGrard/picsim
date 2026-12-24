//! Finds the drag and the stall that give each glider its published figures, and prints `data/fitted.csv`.
//!
//!     cargo run --release -p soaring-core --example fit > /tmp/fitted.csv
//!
//! Names of gliders after `--` limit it to those. Run it again, and replace the file, after changing `data/gliders.csv`, `gliders.rs` or `aero.rs`.

use rayon::prelude::*;
use soaring_core::aero::Airframe;
use soaring_core::gliders::{Fitted, Performance, Published, performance, published, slowest};

fn main() {
    let only: Vec<String> = std::env::args().skip(1).collect();
    let all: Vec<Published> =
        published().filter(|p| only.is_empty() || only.iter().any(|o| o == p.id)).collect();
    let lines: Vec<String> = all.par_iter().map(fit).collect();
    println!("# Found by the `fit` example from gliders.csv. Do not edit.");
    println!("id,drag,laminar_high,stall");
    lines.iter().for_each(|l| println!("{l}"));
}

fn fit(p: &Published) -> String {
    let mut f = Fitted { drag: 0.0065, laminar_high: 1.05, stall: 16.5 };
    let fly = |f: &Fitted| -> Performance { performance(&Airframe::new(p.design(f))) };
    if let Some(wanted) = p.stall {
        // Published stall speeds are often for one mass and flaps nobody states: stay within reason.
        let (mut low, mut high) = (13.0, 20.0);
        for _ in 0..12 {
            f.stall = (low + high) / 2.0;
            let found = slowest(&Airframe::new(p.design(&f)));
            if found > wanted { low = f.stall } else { high = f.stall }
        }
    }
    for round in 0..9 {
        // More drag, less glide.
        let (mut low, mut high) = (0.0025f64, 0.030f64);
        for _ in 0..9 {
            f.drag = (low * high).sqrt();
            if fly(&f).glide > p.glide { low = f.drag } else { high = f.drag }
        }
        let Some(wanted) = p.sink else { break };
        let found = fly(&f).sink;
        // Turbulent flow at a lower lift means more sink when flying slowly.
        let next =
            (f.laminar_high - 3.0 / (1.0 + 0.3 * round as f64) * (wanted / found - 1.0)).clamp(0.55, 1.4);
        if (next - f.laminar_high).abs() < 0.015 {
            break;
        }
        f.laminar_high = next;
    }
    let r = fly(&f);
    let text = |wanted: Option<f64>| wanted.map_or("-".into(), |w| w.to_string());
    eprintln!(
        "{:12} glide {:5.1} at {:3.0} ({} at {})  sink {:.2} at {:3.0} ({} at {})  slowest {:3.0} ({})  {f:?}",
        p.id,
        r.glide,
        r.glide_speed,
        p.glide,
        text(p.glide_speed),
        r.sink,
        r.sink_speed,
        text(p.sink),
        text(p.sink_speed),
        r.slowest,
        text(p.stall)
    );
    format!("{},{:.5},{:.4},{:.2}", p.id, f.drag, f.laminar_high, f.stall)
}
