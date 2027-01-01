//! Finds the drag, the stall and the controls that give each glider its published figures, and prints
//! `data/fitted.csv`.
//!
//!     cargo run --release -p soaring-core --example fit > /tmp/fitted.csv
//!
//! Names of gliders after `--` limit it to those. Run it again, and replace the file, after changing
//! `data/gliders.csv`, `data/polars.csv`, `data/handling.csv`, `gliders.rs` or `aero.rs`.
//!
//! The drag of a type whose polar was measured is fitted to that, at all speeds. The others only have the best glide and
//! the lowest sink of their makers. With `blind` after `--`, the measured ones are fitted like those too, and it says
//! how far they are then from what was measured: about as far as the types that nobody measured.

use glam::{DMat3, DVec3};
use rayon::prelude::*;
use soaring_core::aero::Airframe;
use soaring_core::glider::{Build, Glider, twin_iii};
use soaring_core::gliders::{
    AILERONS, Fitted, Handling, PILOT, Performance, Published, Stalls, handling, performance, published,
    slowest, stick_for,
};
use soaring_core::handling::{reversal, stall};
use soaring_core::polars::{Polar, judges, off};
use std::array::from_fn;

/// Laminar range of the wing, in lift coefficients: the middle of those of the measured gliders of that kind.
fn laminar(build: Build, flaps: bool) -> [f64; 2] {
    match (build, flaps) {
        (Build::Wood | Build::Metal, _) => [0.32, 0.67],
        (Build::Glass, false) => [0.25, 0.75],
        (Build::Glass, true) => [0.36, 0.55],
        (Build::Late, false) => [0.47, 0.80],
        (Build::Late, true) => [0.46, 0.67],
    }
}

fn main() {
    let mut only: Vec<String> = std::env::args().skip(1).collect();
    if only == ["twin3"] {
        return twin();
    }
    let blind = only.iter().any(|o| o == "blind");
    only.retain(|o| o != "blind");
    let all: Vec<Published> = published()
        .filter(|p| only.is_empty() || only.iter().any(|o| o == p.id))
        .filter(|p| !blind || !judges(p.id).is_empty())
        .collect();
    let lines: Vec<String> = all.par_iter().map(|p| fit(p, blind)).collect();
    println!("# Found by the `fit` example from gliders.csv, polars.csv and handling.csv. Do not edit.");
    println!("id,drag,laminar_low,laminar_high,stall,pull,setting,aileron");
    lines.iter().for_each(|l| println!("{l}"));
}

/// The Twin III has no line in the table: this says what to write in `glider.rs`.
fn twin() {
    let make = |f: &Fitted| {
        let mut g = twin_iii();
        g.section.drag = f.drag;
        (g.section.laminar_low, g.section.laminar_high) = (f.laminar_low, f.laminar_high);
        g.body_drag = 0.5 * f.drag * Airframe::new(g.clone()).wing_area();
        g
    };
    let usual = laminar(Build::Late, false);
    let start = Fitted {
        drag: 0.0065,
        laminar_low: usual[0],
        laminar_high: usual[1],
        stall: 0.0,
        pull: 0.0,
        setting: 0.0,
        aileron: 0.0,
    };
    let polars = judges("twin3");
    let f = drag(start, usual, &[usual], |f| {
        let g = make(f);
        polars.iter().flat_map(|p| beside(p, &g)).collect()
    });
    let g = make(&f);
    println!(
        "drag {:.5}, laminar {:.3} to {:.3}, hull {:.4}: {:.3?}, {:.1?}",
        f.drag,
        f.laminar_low,
        f.laminar_high,
        g.body_drag,
        off(&g),
        performance(&Airframe::new(g.clone()))
    );
}

/// What fits best near the usual laminar range, from one or several `starts`.
fn drag(
    start: Fitted,
    usual: [f64; 2],
    starts: &[[f64; 2]],
    wrong: impl Fn(&Fitted) -> Vec<f64> + Sync,
) -> Fitted {
    let near = |f: &Fitted| {
        let mut wrong = wrong(f);
        // Where the figures say little, this far from the usual is as bad as 1% of sink.
        wrong.push(0.01 * (f.laminar_low - usual[0]) / 0.15);
        wrong.push(0.01 * (f.laminar_high - usual[1]) / 0.20);
        wrong
    };
    let tried: Vec<(f64, Fitted)> = starts
        .par_iter()
        .map(|&[laminar_low, laminar_high]| {
            let f = find(Fitted { laminar_low, laminar_high, ..start }, near);
            (near(&f).iter().map(|w| w * w).sum(), f)
        })
        .collect();
    tried.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1
}

/// Drag and laminar range that make everything in `wrong` as small as it gets together (Levenberg and Marquardt).
fn find(mut f: Fitted, wrong: impl Fn(&Fitted) -> Vec<f64>) -> Fitted {
    const STEPS: DVec3 = DVec3::new(0.03, 0.04, 0.04);
    let moved = |f: &Fitted, by: DVec3| Fitted {
        drag: f.drag * by.x.exp(),
        laminar_low: f.laminar_low + by.y,
        laminar_high: f.laminar_high + by.z,
        ..*f
    };
    let times = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let (mut now, mut damping) = (wrong(&f), 1e-3);
    for _ in 0..14 {
        let slopes: [Vec<f64>; 3] = from_fn(|i| {
            let there = wrong(&moved(&f, DVec3::AXES[i] * STEPS));
            there.iter().zip(&now).map(|(there, now)| (there - now) / STEPS[i]).collect()
        });
        let square = DMat3::from_cols_array_2d(&from_fn(|i| {
            from_fn(|j| times(&slopes[i], &slopes[j]) * if i == j { 1.0 + damping } else { 1.0 })
        }));
        let by = square.inverse() * -DVec3::from_array(from_fn(|i| times(&slopes[i], &now)));
        let next = moved(&f, by.clamp(DVec3::splat(-0.25), DVec3::splat(0.25)));
        let then = wrong(&next);
        if times(&then, &then) < times(&now, &now) {
            (f, now, damping) = (next, then, damping * 0.1);
            if (by / STEPS).length() < 0.03 {
                break;
            }
        } else {
            damping = (damping * 10.0).max(1e-3);
        }
    }
    f
}

/// How far each sink is from the measured one. Each part of each polar counts as much, however many points it has.
fn beside(polar: &Polar, ours: &Glider) -> Vec<f64> {
    let parts: Vec<Option<usize>> = polar.points.iter().map(|point| polar.part(*point)).collect();
    let share = |part: usize| (parts.iter().filter(|p| **p == Some(part)).count() as f64).sqrt();
    let flown = polar.flown(ours);
    polar
        .points
        .iter()
        .zip(flown)
        .zip(&parts)
        .filter_map(|((point, ours), part)| {
            Some(ours.map_or(1.0, |ours| ours / point[1] - 1.0) / share((*part)?))
        })
        .collect()
}

fn fit(p: &Published, blind: bool) -> String {
    let known = handling().find(|h| h.id == p.id);
    let usual @ [low, high] = laminar(p.build, p.flaps);
    let mut f = Fitted {
        drag: 0.0065,
        laminar_low: low,
        laminar_high: high,
        stall: 16.5,
        pull: 24.0,
        setting: 0.0,
        aileron: AILERONS,
    };
    // Turned up less than the root of the wing by the middle of what is usual, where nothing better is known.
    let root = p.design(&f).look.incidence;
    f.setting = root - known.and_then(|h| h.tailplane).unwrap_or(2.5);
    let fly = |f: &Fitted| -> Performance { performance(&Airframe::new(p.design(f))) };
    let polars = if blind { vec![] } else { judges(p.id) };
    // Whoever measured its sink at some speed had a little left to the stall.
    let measured =
        polars.iter().map(|polar| polar.points[0][0] / 1.08 * (p.polar_mass() / polar.mass(p.area)).sqrt());
    let wanted = measured.chain(p.stall).fold(f64::INFINITY, f64::min);
    if p.stall.is_some() || slowest(&Airframe::new(p.design(&f))) > wanted {
        // Published stall speeds are often for one mass and flaps nobody states: stay within reason.
        let (mut low, mut high) = (13.0, 21.0);
        for _ in 0..12 {
            f.stall = (low + high) / 2.0;
            let found = slowest(&Airframe::new(p.design(&f)));
            if found > wanted { low = f.stall } else { high = f.stall }
        }
    }
    let stalls = known.and_then(|h| h.stalls);
    match known.and_then(|h| h.elevator) {
        Some((up, _)) => {
            f.pull = up;
            if let (Some(stalls), None) = (stalls, known.and_then(|h| h.tailplane)) {
                f.setting = setting(p, &f, stalls);
            }
        }
        None => f.pull = pull(p, &f, stalls.unwrap_or(Stalls::Either)),
    }
    // Flaps go in steps, which can hold it up on its way.
    let starts = [usual, [0.2, 0.5], [0.2, 0.9], [0.55, 0.5], [0.55, 0.9]];
    let starts = if p.flaps { &starts[..] } else { &starts[..1] };
    f = drag(f, usual, starts, |f| {
        if polars.is_empty() {
            let found = fly(f);
            let sink = p.sink.map(|sink| found.sink / sink - 1.0);
            return [3.0 * (found.glide / p.glide - 1.0)].into_iter().chain(sink).collect();
        }
        let ours = p.design(f);
        polars.iter().flat_map(|polar| beside(polar, &ours)).collect()
    });
    f.aileron = known.and_then(|h| aileron(p, &f, &h)).unwrap_or(AILERONS);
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
    if let Some(off) = off(&p.design(&f)) {
        let off = off.map(|off| off.map_or("-".into(), |off| format!("{:+.1}%", 100.0 * off)));
        eprintln!("{:12} off {:?} {:?}", p.id, off, p.build);
    }
    format!(
        "{},{:.5},{:.3},{:.3},{:.2},{:.1},{:.2},{:.3}",
        p.id, f.drag, f.laminar_low, f.laminar_high, f.stall, f.pull, f.setting, f.aileron
    )
}

/// Travel of the elevator that takes the wing as far past its greatest lift as its way to stall needs, or as far as
/// elevators go: the largest travel found is that of the Blanik, 32 degrees (FAA type certificate G24EU).
fn pull(p: &Published, f: &Fitted, stalls: Stalls) -> f64 {
    let most = if p.design(f).tailplane.effect == 1.0 { 20.0 } else { 32.0 };
    let frame = Airframe::new(p.design(&Fitted { pull: most, ..*f }));
    let mut pull = most * stick_for(&frame, stalls.reach()).clamp(0.3, 1.0);
    // In flight it swings a little past that angle, the more so the further back its weight is. If its pilots say that it only
    // sinks, it must do so, as tests/handling.rs asks.
    while matches!(stalls, Stalls::Sinks) && pull > 0.3 * most {
        let s = stall(&p.design(&Fitted { pull, ..*f }).loaded(PILOT * p.seats as f64, 0.0));
        if s.nose > -2.3 - frame.glider.look.incidence && s.sink < 4.7 {
            break;
        }
        pull *= 0.98;
    }
    pull
}

/// Angle of the tailplane with which an elevator of known travel takes the wing just as far. Usual ones are 0 to 4 degrees
/// less than that of the root of the wing.
fn setting(p: &Published, f: &Fitted, stalls: Stalls) -> f64 {
    let root = p.design(f).look.incidence;
    let (mut low, mut high) = (root - 4.0, root);
    for _ in 0..12 {
        let setting = (low + high) / 2.0;
        let frame = Airframe::new(p.design(&Fitted { setting, ..*f }));
        if stick_for(&frame, stalls.reach()) < 1.0 { low = setting } else { high = setting }
    }
    (low + high) / 2.0
}

/// Strength of the ailerons that gives the measured time to roll, as it is printed. Where that time jumps, as with the
/// Jantar 2B, a strength close by can be much nearer than the one that was found.
fn aileron(p: &Published, f: &Fitted, h: &Handling) -> Option<f64> {
    let wanted = h.roll?;
    let off = |aileron: f64| {
        let g = p.design(&Fitted { aileron, ..*f });
        let people = h.mass.map_or(PILOT * g.seats as f64, |m| m - g.empty);
        let g = g.loaded(people, 0.0);
        reversal(&g, h.speed.unwrap_or(1.4 * g.stall)).map_or(f64::INFINITY, |t| t / wanted - 1.0)
    };
    let (mut low, mut high) = (0.35, 1.35);
    for _ in 0..9 {
        let aileron = (low + high) / 2.0;
        if off(aileron) < 0.0 { high = aileron } else { low = aileron }
    }
    let found = (500.0 * (low + high)).round() / 1000.0;
    if off(found).abs() < 0.03 {
        return Some(found);
    }
    let near = (-4..=4).map(|i| found + i as f64 / 1000.0);
    near.min_by(|a, b| off(*a).abs().total_cmp(&off(*b).abs()))
}
