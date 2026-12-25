//! Finds the drag, the stall and the controls that give each glider its published figures, and prints
//! `data/fitted.csv`.
//!
//!     cargo run --release -p soaring-core --example fit > /tmp/fitted.csv
//!
//! Names of gliders after `--` limit it to those. Run it again, and replace the file, after changing
//! `data/gliders.csv`, `data/handling.csv`, `gliders.rs` or `aero.rs`.

use rayon::prelude::*;
use soaring_core::aero::Airframe;
use soaring_core::gliders::{
    Fitted, Handling, PILOT, Performance, Published, Stalls, handling, performance, published, slowest,
    stick_for,
};
use soaring_core::handling::reversal;

/// Strength of the ailerons where nobody measured how it rolls: the middle of what the measured gliders need.
const USUAL: f64 = 0.39;

fn main() {
    let only: Vec<String> = std::env::args().skip(1).collect();
    let all: Vec<Published> =
        published().filter(|p| only.is_empty() || only.iter().any(|o| o == p.id)).collect();
    let lines: Vec<String> = all.par_iter().map(fit).collect();
    println!("# Found by the `fit` example from gliders.csv and handling.csv. Do not edit.");
    println!("id,drag,laminar_high,stall,pull,aileron");
    lines.iter().for_each(|l| println!("{l}"));
}

fn fit(p: &Published) -> String {
    let known = handling().find(|h| h.id == p.id);
    let mut f = Fitted { drag: 0.0065, laminar_high: 1.05, stall: 16.5, pull: 24.0, aileron: USUAL };
    let fly = |f: &Fitted| -> Performance { performance(&Airframe::new(p.design(f))) };
    if let Some(wanted) = p.stall {
        // Published stall speeds are often for one mass and flaps nobody states: stay within reason.
        let (mut low, mut high) = (13.0, 21.0);
        for _ in 0..12 {
            f.stall = (low + high) / 2.0;
            let found = slowest(&Airframe::new(p.design(&f)));
            if found > wanted { low = f.stall } else { high = f.stall }
        }
    }
    let stalls = known.and_then(|h| h.stalls).unwrap_or(Stalls::Either);
    f.pull = known.and_then(|h| h.elevator).map_or_else(|| pull(p, &f, stalls), |e| e.0);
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
    f.aileron = known.and_then(|h| aileron(p, &f, &h)).unwrap_or(USUAL);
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
    format!("{},{:.5},{:.4},{:.2},{:.1},{:.3}", p.id, f.drag, f.laminar_high, f.stall, f.pull, f.aileron)
}

/// Travel of the elevator that takes the wing as far past its greatest lift as its way to stall needs, or as far as
/// elevators go: the largest travel found is that of the Blanik, 32 degrees (FAA type certificate G24EU).
fn pull(p: &Published, f: &Fitted, stalls: Stalls) -> f64 {
    let most = if p.design(f).tailplane.effect == 1.0 { 20.0 } else { 32.0 };
    let frame = Airframe::new(p.design(&Fitted { pull: most, ..*f }));
    most * stick_for(&frame, stalls.reach()).clamp(0.3, 1.0)
}

/// Strength of the ailerons that gives the measured time to roll.
fn aileron(p: &Published, f: &Fitted, h: &Handling) -> Option<f64> {
    let wanted = h.roll?;
    let (mut low, mut high) = (0.25, 0.80);
    for _ in 0..9 {
        let aileron = (low + high) / 2.0;
        let g = p.design(&Fitted { aileron, ..*f });
        let people = h.mass.map_or(PILOT * g.seats as f64, |m| m - g.empty);
        let g = g.loaded(people, 0.0);
        let speed = h.speed.unwrap_or(1.4 * g.stall);
        let quick = reversal(&g, speed).is_some_and(|t| t < wanted);
        if quick { high = aileron } else { low = aileron }
    }
    Some((low + high) / 2.0)
}
