//! Opens the airbrakes of every glider and lowers its flaps, and compares that with what was measured on real ones.

use glam::DVec3;
use rayon::prelude::*;
use soaring_core::aero::{Airframe, Controls, Wake};
use soaring_core::flight::{GRAVITY, trim_with};
use soaring_core::gliders::{all, glider};

const OPEN: Controls = Controls {
    airbrakes: 1.0,
    aileron: 0.0,
    elevator: 0.0,
    rudder: 0.0,
    trim: 0.0,
    flaps: 0.0,
    wheel_up: true,
};
const CLOSED: Controls = Controls { airbrakes: 0.0, ..OPEN };

/// Drag at this speed near sea level when the wings carry that much, both in newtons.
fn drag(frame: &Airframe, kmh: f64, lift: f64, held: &Controls) -> f64 {
    let (mut low, mut high) = (-0.35f64, 0.20f64);
    let mut drag = 0.0;
    for _ in 0..24 {
        let angle = (low + high) / 2.0;
        let flow = DVec3::new(0.0, angle.sin(), angle.cos()) * kmh / 3.6;
        let load = frame.settled_load(&vec![flow; frame.sample_count()], 1.225, held, &mut Wake::default());
        drag = load.force.dot(flow) / flow.length();
        let across = load.force.y * angle.cos() - load.force.z * angle.sin();
        if across < lift { low = angle } else { high = angle }
    }
    drag
}

/// Speed, km/h, at which open airbrakes hold a dive this steep, in degrees. Drag grows with the square of the speed.
fn dives(id: &str, mass: f64, steep: f64, near: f64) -> f64 {
    let mut g = glider(id).unwrap();
    g.mass = mass;
    let (sine, cosine) = steep.to_radians().sin_cos();
    let weight = mass * GRAVITY;
    near * (weight * sine / drag(&Airframe::new(g), near, weight * cosine, &OPEN)).sqrt()
}

/// Mass, kg, how steep, degrees, and speed, km/h. The vertical ones are from "The World's Sailplanes" (OSTIV, 1963) and,
/// for the Calif and the SGS 1-34, all-aero.com and the flight manual. The others are from flight manuals, which say that the
/// dive is as steep at the greatest speed.
#[test]
fn dives_are_as_fast_as_real_ones() {
    let known = [
        ("ka8", 310.0, 90.0, 207.0),
        ("l13", 500.0, 90.0, 258.0),
        ("bijave", 550.0, 90.0, 190.0),
        ("sgs232", 608.0, 90.0, 225.0),
        ("sgs134", 381.0, 90.0, 228.0),
        ("foka", 385.0, 90.0, 255.0),
        ("fauvette", 275.0, 90.0, 200.0),
        ("calif", 644.0, 90.0, 188.0),
        ("discus", 330.0, 45.0, 250.0),
        ("discus", 525.0, 30.0, 250.0),
        ("discus2", 380.0, 45.0, 250.0),
        ("discus2", 525.0, 30.0, 250.0),
        ("duo", 700.0, 30.0, 250.0),
        ("junior", 380.0, 45.0, 220.0),
        ("twin-astir", 650.0, 45.0, 250.0),
    ];
    let mut off = vec![];
    for (id, mass, steep, kmh) in known {
        let found = dives(id, mass, steep, kmh);
        println!("{id:12} {mass} kg, {steep:.0}°: {found:.0} km/h, real {kmh:.0}");
        // The areas in the book are rounded, and nobody says how its makers dived.
        let allowed = if steep == 90.0 { 0.27 } else { 0.07 };
        assert!((found / kmh - 1.0).abs() < allowed, "{id}: {found:.0} km/h");
        off.push(found / kmh - 1.0);
    }
    let mean = off.iter().sum::<f64>() / off.len() as f64;
    println!("on average {:+.1}%", 100.0 * mean);
    assert!(mean.abs() < 0.08);
}

/// H. Zacher, "Ergebnisse neuerer Messungen mit Segelflugzeugen", OSTIV Publications: drag that the airbrakes add at a
/// lift coefficient of 0.3, as an area, m², and part of the greatest lift that they take away. He doubts some of the latter.
#[test]
fn airbrakes_do_as_much_as_zacher_measured() {
    let known = [
        ("bergfalke", 0.92, 0.06),
        ("ka7", 0.55, 0.15),
        ("bocian", 1.06, 0.31),
        ("ka8", 1.01, 0.14),
        ("ka6", 0.89, 0.13),
    ];
    let mut sums = [0.0; 4];
    for (id, area, lost) in known {
        let frame = Airframe::new(glider(id).unwrap());
        let weight = frame.glider.mass * GRAVITY;
        let pressure = weight / (0.3 * frame.wing_area());
        let kmh = (2.0 * pressure / 1.225).sqrt() * 3.6;
        let more = (drag(&frame, kmh, weight, &OPEN) - drag(&frame, kmh, weight, &CLOSED)) / pressure;
        let less = less_lift(&frame);
        println!(
            "{id:12} {more:.2} m², measured {area:.2}; {:.0}% less lift, measured {:.0}%",
            100.0 * less,
            100.0 * lost
        );
        assert!((0.65..1.5).contains(&(more / area)), "{id}: {more:.2} m²");
        assert!((0.05..0.31).contains(&less), "{id}: {less:.2}");
        [more, area, less, lost].iter().zip(&mut sums).for_each(|(x, sum)| *sum += x);
    }
    assert!(
        (sums[0] / sums[1] - 1.0).abs() < 0.12 && (0.55..1.2).contains(&(sums[2] / sums[3])),
        "{sums:.2?}"
    );
}

fn most_lift(frame: &Airframe, held: &Controls) -> f64 {
    let at = |i: i32| {
        let angle = (2.0 + 0.35 * i as f64).to_radians();
        let flow = DVec3::new(0.0, angle.sin(), angle.cos()) * 20.0;
        frame.settled_load(&vec![flow; frame.sample_count()], 1.225, held, &mut Wake::default()).force.y
    };
    (0..60).map(at).fold(0.0, f64::max)
}

/// Part of the greatest lift that open airbrakes take away.
fn less_lift(frame: &Airframe) -> f64 {
    1.0 - most_lift(frame, &OPEN) / most_lift(frame, &CLOSED)
}

/// How much faster the slowest flight is with the airbrakes open, from the flight manuals.
#[test]
fn slowest_flight_gets_faster_as_in_the_manuals() {
    for (id, real) in [("dg1000", 0.072), ("duo", 0.085), ("l23", 0.09), ("sgs233", 0.061)] {
        let found = 1.0 / (1.0 - less_lift(&Airframe::new(glider(id).unwrap()))).sqrt() - 1.0;
        println!("{id:12} {:.1}% faster, manual {:.1}%", 100.0 * found, 100.0 * real);
        assert!((found - real).abs() < 0.04, "{id}: {found:.3}");
    }
}

/// From the flight manuals: mass, kg, flaps, degrees, then speed, km/h, and how fast the glider sinks at it with open
/// airbrakes, m/s. Those of the Bocian are the mean of two curves, which differ by up to 10%.
#[test]
fn sinks_with_open_airbrakes_as_in_the_manuals() {
    let known = [
        ("bocian", 540.0, 0.0, 70.0, 2.29),
        ("bocian", 540.0, 0.0, 80.0, 2.75),
        ("bocian", 540.0, 0.0, 90.0, 3.5),
        ("pirat", 340.0, 0.0, 70.0, 2.94),
        ("pirat", 340.0, 0.0, 80.0, 3.56),
        ("pirat", 340.0, 0.0, 90.0, 4.52),
        ("pirat", 340.0, 0.0, 99.5, 5.98),
        ("jantar2", 649.0, 8.0, 100.0, 3.0),
    ];
    for (id, mass, flaps, kmh, sink) in known {
        let mut g = glider(id).unwrap();
        g.mass = mass;
        let held = Controls { flaps, ..OPEN };
        let found = trim_with(&Airframe::new(g), kmh / 3.6, 1.225, held, &mut Wake::default())
            .map_or(f64::INFINITY, |t| kmh / 3.6 * t.descent.sin());
        println!("{id:12} {kmh} km/h: {found:.2} m/s, manual {sink:.2}");
        assert!((found / sink - 1.0).abs() < 0.15, "{id} at {kmh} km/h: {found:.2} m/s");
    }
}

/// Older than the rules below, or smaller brakes than these want, by what is published of them. The drag that Zacher measured
/// on the Bocian lets it reach 207 km/h in that dive, and its manual allows 185. The SGS 2-33 follows American rules of 1962.
const LONG_AGO: [&str; 10] =
    ["ka7", "bergfalke", "spatz", "meise", "weihe", "grunau", "rhonbussard", "t21", "bocian", "sgs233"];

/// What rules ask (CS 22.73 and 22.75): open airbrakes hold the greatest speed in a dive of 30 degrees at the greatest
/// mass, and the approach at 1.3 times the slowest speed can be steeper than 1:7. Makers of large wings add a parachute
/// at the tail, or flaps.
#[test]
fn every_glider_comes_down_as_rules_ask() {
    let wrong: Vec<String> = all()
        .collect::<Vec<_>>()
        .par_iter()
        .filter(|(id, _)| !LONG_AGO.contains(id))
        .filter_map(|(id, _)| {
            let g = glider(id).unwrap();
            let (never, landing) = (g.never_exceed, g.flaps.last().copied().unwrap_or(0.0));
            let speed = 1.3 * g.stall / 3.6;
            let dive = dives(id, g.most, 30.0, never) / never;
            let held = Controls { flaps: landing, wheel_up: false, ..OPEN };
            let down = trim_with(&Airframe::new(g), speed, 1.225, held, &mut Wake::default());
            let ratio = down.map_or(f64::INFINITY, |t| 1.0 / t.descent.tan());
            (dive > 1.03 || !(2.0..9.0).contains(&ratio)).then(|| {
                format!("{id}: dives at {dive:.2} of its greatest speed, approaches at 1:{ratio:.1}")
            })
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Flaps set to land make the glider slower and steeper than those to climb, and the ailerons then hang as the maker
/// chose: on the ASW 20 they rise.
#[test]
fn landing_flaps_slow_down() {
    for id in ["asw20", "pik20", "nimbus2", "604"] {
        let frame = Airframe::new(glider(id).unwrap());
        let m = &frame.glider.look.moving;
        let (climb, (land, _)) = (*m.settings.last().unwrap(), m.landing.unwrap());
        let with = |flaps: f64| Controls { flaps, ..CLOSED };
        let lift = [climb, land].map(|flaps| most_lift(&frame, &with(flaps)));
        let weight = frame.glider.mass * GRAVITY;
        let kmh = 1.4 * frame.glider.stall;
        let ratio = [climb, land].map(|flaps| weight / drag(&frame, kmh, weight, &with(flaps)));
        println!(
            "{id}: {:+.0}% lift, 1:{:.0} instead of 1:{:.0}",
            100.0 * (lift[1] / lift[0] - 1.0),
            ratio[1],
            ratio[0]
        );
        assert!(lift[1] > lift[0] && ratio[1] < 0.95 * ratio[0], "{id}: {lift:.0?} {ratio:.1?}");
    }
    let asw20 = glider("asw20").unwrap();
    let droop = |flaps: f64| asw20.look.moving.droop(flaps);
    assert!(droop(-6.0) == -6.0 && droop(8.0) == 8.0 && droop(55.0) == -8.0 && droop(31.5).abs() < 0.1);
}
