//! Flies every glider and compares it with its published figures.

use glam::DVec3;
use rayon::prelude::*;
use soaring_core::aero::Airframe;
use soaring_core::air::StillAir;
use soaring_core::flight::Flight;
use soaring_core::geo::Geodetic;
use soaring_core::gliders::{PILOT, all, glide_at, glider, performance, published, slowest};
use soaring_core::ground::{Plain, SHORT_GRASS};
use soaring_core::hands::{Hands, feet};
use soaring_core::polars::judges;

/// Their published glide and sink cannot both be true at one mass: the sources quote different masses, or a
/// hopeful maker. The model lies in between.
const CONTRADICT: [&str; 5] = ["club-libelle", "spatz", "edelweiss", "puchacz", "asg32"];

#[test]
fn every_glider_performs_as_published() {
    let wrong: Vec<String> = published()
        .collect::<Vec<_>>()
        .par_iter()
        .filter_map(|p| {
            let frame = Airframe::new(glider(p.id).unwrap_or_else(|| panic!("{} is not fitted", p.id)));
            let found = performance(&frame);
            let off = [
                found.glide / p.glide - 1.0,
                p.sink.map_or(0.0, |s| found.sink / s - 1.0),
                found.slowest / frame.glider.stall - 1.0,
                p.glide_speed.map_or(0.0, |s| found.glide_speed / s - 1.0),
            ];
            // The polar of a type counts for more than what its maker says: `polars.rs` compares it with that.
            let off = if judges(p.id).is_empty() { off } else { [0.0, 0.0, off[2], 0.0] };
            let allowed = if CONTRADICT.contains(&p.id) { [0.03, 0.12] } else { [0.03, 0.08] };
            let bad = off[0].abs() > allowed[0]
                || off[1].abs() > allowed[1]
                || off[2].abs() > 0.09
                || off[3].abs() > 0.22;
            bad.then(|| format!("{}: {found:?}, off by {off:.2?}", p.id))
        })
        .collect();
    println!("{} gliders", all().count());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_glider_is_well_made() {
    for (id, name) in all() {
        let g = glider(id).unwrap();
        let area = Airframe::new(g.clone()).wing_area();
        if let Some(p) = published().find(|p| p.id == id) {
            assert!((area / p.area - 1.0).abs() < 1e-6, "{name}: {area}");
        }
        // That of the Phoebus may fly as fast in rough air as in calm air.
        assert!(g.empty + PILOT <= g.most && g.never_exceed >= g.manoeuvring, "{name}");
        assert!(g.manoeuvring > 1.5 * g.stall, "{name}: {} {}", g.manoeuvring, g.stall);
        // Something must touch the ground on each side of the centre of gravity.
        let skid = |name| g.skids.iter().any(|s| s.name == name);
        assert!(skid("tail skid") || g.wheels.iter().any(|w| w.aft > g.cg_aft), "{name}");
        assert!(skid("nose skid") || g.wheels.iter().any(|w| w.aft < g.cg_aft), "{name}");
    }
}

/// Left alone or after a gust, none may diverge.
#[test]
fn every_glider_flies_by_itself() {
    all().collect::<Vec<_>>().par_iter().for_each(|(id, name)| {
        let g = glider(id).unwrap();
        let speed = 1.5 * slowest(&Airframe::new(g.clone()));
        let place = Geodetic::from_degrees(43.8, 3.78, 1500.0);
        assert!(glide_at(&Airframe::new(g.clone()), speed).is_some(), "{name} cannot hold {speed:.0} km/h");
        let mut f = Flight::new(g, place, 0.0, speed / 3.6, &StillAir);
        f.controls.elevator = 0.1;
        f.advance(0.5, &StillAir);
        f.controls.elevator = 0.0;
        let up = soaring_core::geo::Frame::at(place).axes.y_axis;
        f.advance(1.0, &|_: DVec3| up * 3.0);
        let (mut least, mut most) = (f64::MAX, 0.0f64);
        for _ in 0..200 {
            f.advance(0.1, &StillAir);
            least = least.min(f.readings.load_factor);
            most = most.max(f.readings.load_factor);
        }
        let now = f.readings.indicated_airspeed * 3.6;
        assert!((0.6 * speed..1.6 * speed).contains(&now), "{name}: {now:.0} km/h from {speed:.0}");
        // Light old gliders are thrown about more.
        assert!(least > -0.3 && most < 2.0, "{name}: from {least:.1} to {most:.1} g");
    });
}

/// Heavier, each glides as well, but faster.
#[test]
fn water_makes_it_faster() {
    let dry = glider("ls8").unwrap().loaded(PILOT, 0.0);
    let wet = glider("ls8").unwrap().loaded(PILOT, 150.0);
    let (a, b) = (Airframe::new(dry), Airframe::new(wet));
    let sink = |f: &Airframe, kmh: f64| glide_at(f, kmh).unwrap().sink;
    println!("at 160 km/h: {:.2} dry, {:.2} with water", sink(&a, 160.0), sink(&b, 160.0));
    assert!(sink(&b, 160.0) < 0.9 * sink(&a, 160.0));
    assert!(sink(&b, 95.0) > sink(&a, 95.0));
}

/// Flaps up, it goes faster for the same sink; flaps down, it flies slower.
#[test]
fn flaps_suit_each_speed() {
    let frame = Airframe::new(glider("asw20").unwrap());
    let g = &frame.glider;
    let choose = |kmh: f64| g.best_flaps(kmh / 3.6, 1.0);
    println!("{:?}", [80.0, 100.0, 130.0, 180.0].map(choose));
    assert!(choose(75.0) > 0.0 && choose(200.0) < 0.0);
    // Circling needs more lift, so more flap.
    assert!(g.best_flaps(130.0 / 3.6, 1.8) > g.best_flaps(130.0 / 3.6, 1.0));
    let speed = 170.0 / 3.6;
    let at = |flaps: f64| {
        let held = soaring_core::aero::Controls { flaps, wheel_up: true, ..Default::default() };
        soaring_core::flight::trim_with(&frame, speed, 1.225, held, &mut Default::default()).unwrap().sink
    };
    println!("170 km/h: {:.2} with flaps up, {:.2} with none", at(-6.0), at(0.0));
    assert!(at(-6.0) < at(0.0));
}

/// Somebody holds the right arrow for a second and a half, circles for twenty seconds, then levels the wings.
#[test]
fn every_glider_can_be_flown_with_arrow_keys() {
    const DT: f64 = 1.0 / 60.0;
    let wrong: Vec<String> = all()
        .collect::<Vec<_>>()
        .par_iter()
        .filter_map(|(id, _)| {
            let glider = glider(id).unwrap();
            let usual = 1.43 * glider.stall;
            let place = Geodetic::from_degrees(43.8, 3.78, 1000.0);
            let mut f = Flight::new(glider, place, 0.0, usual / 3.6, &StillAir);
            let mut hands = Hands::new(&f);
            let bank = |f: &Flight| {
                let axes = soaring_core::geo::Frame::at(Geodetic::from_ecef(f.state.position)).axes;
                let right = axes.transpose() * (f.state.attitude * DVec3::X);
                (-right.y).clamp(-1.0, 1.0).asin().to_degrees()
            };
            let mut circling = [f64::MAX, f64::MIN];
            let mut slip: f64 = 0.0;
            for i in 0..60 * 32 {
                let t = i as f64 * DT;
                let key = if t < 1.5 {
                    1.0
                } else if t > 21.5 && bank(&f) > 1.5 && t < 27.0 {
                    -1.0
                } else {
                    0.0
                };
                let [right, back] = hands.stick([key, 0.0], &f, DT);
                (f.controls.aileron, f.controls.elevator) = (right, back);
                f.controls.rudder += (feet(right, &f) - f.controls.rudder).clamp(-3.0 * DT, 3.0 * DT);
                f.advance(DT, &StillAir);
                if (6.0..21.5).contains(&t) {
                    circling = [circling[0].min(bank(&f)), circling[1].max(bank(&f))];
                    slip = slip.max(f.readings.sideslip.abs());
                }
            }
            let (level, speed) = (bank(&f), f.readings.indicated_airspeed * 3.6);
            let good = circling[0] > 15.0
                && circling[1] - circling[0] < 4.0
                // Most by far on the Grunau Baby, which has the deepest ailerons and flies slowly.
                && slip < 7.0
                // Whoever levels the wings lets go of the key a little late.
                && level.abs() < 6.0
                && (0.8..1.35).contains(&(speed / usual));
            let report = format!("{id}: circled at {circling:.0?}°, slipped {slip:.1}°, then {level:.1}° at {speed:.0} km/h, usual {usual:.0}");
            (!good).then_some(report)
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Two seconds of right arrow close to the stall, then two of left: no wing may drop.
#[test]
fn turning_slowly_spins_no_glider() {
    const DT: f64 = 1.0 / 60.0;
    let wrong: Vec<String> = all()
        .collect::<Vec<_>>()
        .par_iter()
        .filter_map(|(id, _)| {
            let stall = glider(id).unwrap().stall;
            // True and indicated airspeed are the same there.
            let place = Geodetic::from_degrees(43.8, 3.78, 0.0);
            for times in [1.15, 1.3, 1.5] {
                let mut f = Flight::new(glider(id).unwrap(), place, 0.0, times * stall / 3.6, &StillAir);
                let mut hands = Hands::new(&f);
                let mut steepest = 0.0f64;
                for i in 0..60 * 12 {
                    let key = [1.0, 0.0, -1.0, 0.0, 0.0, 0.0][i / 120];
                    let [right, back] = hands.stick([key, 0.0], &f, DT);
                    (f.controls.aileron, f.controls.elevator) = (right, back);
                    f.controls.rudder += (feet(right, &f) - f.controls.rudder).clamp(-3.0 * DT, 3.0 * DT);
                    f.advance(DT, &StillAir);
                    let axes = soaring_core::geo::Frame::at(Geodetic::from_ecef(f.state.position)).axes;
                    let of = |v: DVec3| axes.transpose() * (f.state.attitude * v);
                    let (right, up) = (of(DVec3::X), of(DVec3::Y));
                    steepest = steepest.max((-right.y).atan2(up.y).to_degrees().abs());
                }
                if steepest > 65.0 {
                    return Some(format!("{id} at {times} times its slowest speed: bank {steepest:.0}°"));
                }
            }
            None
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Wheels, skids and hull come from the shape of each: let down gently, it must roll and stop unharmed.
#[test]
fn every_glider_settles_on_grass() {
    const DT: f64 = 1.0 / 60.0;
    let wrong: Vec<String> = all()
        .collect::<Vec<_>>()
        .par_iter()
        .filter_map(|(id, _)| {
            let g = glider(id).unwrap();
            let (speed, place) = (1.2 * g.stall / 3.6, Geodetic::from_degrees(43.8, 3.78, 181.6));
            let mut f = Flight::new(g, place, 0.0, speed, &StillAir);
            f.ground = Some(Box::new(Plain { height: 180.0, surface: SHORT_GRASS }));
            // Nobody rounds out here: with all of them, some would come down faster than a wheel must bear.
            f.controls.airbrakes = 0.5;
            let mut hands = Hands::new(&f);
            for _ in 0..60 * 40 {
                let [right, back] = hands.stick([0.0, 0.0], &f, DT);
                (f.controls.aileron, f.controls.elevator) = (right, back);
                f.controls.rudder = feet(right, &f);
                if f.landing.is_some() {
                    f.controls.airbrakes = 1.0;
                }
                f.advance(DT, &StillAir);
            }
            let landing = f.landing.unwrap();
            let good = landing.stopped && landing.hardest < 4.5 && f.damage().is_none();
            (!good).then(|| format!("{id}: {landing:?} {:?}", f.damage()))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Slowest speeds in the flight manuals, km/h: of the ASW 27 with each setting of its flaps at 300 kg (section 5.2.2), and
/// of the ASK 21 at two masses. Those with the flaps up are further off: the manual gives 3a and 3b the same one.
#[test]
fn stalls_at_the_speeds_of_the_manuals() {
    let asw27 = glider("asw27").unwrap();
    let light = asw27.clone().loaded(300.0 - asw27.empty, 0.0);
    let settings = &asw27.look.moving.settings;
    let of_manual = [(83.0, 7.0), (78.0, 3.0), (70.0, 5.0), (70.0, 1.5), (67.0, 1.5), (65.0, 1.5)];
    assert_eq!(settings.len(), of_manual.len());
    for (flaps, (wanted, within)) in settings.iter().zip(of_manual) {
        let mut one = light.clone();
        one.look.moving.settings = vec![*flaps];
        let found = slowest(&Airframe::new(one));
        assert!((found - wanted).abs() < within, "ASW 27, flaps at {flaps}: {found:.1} instead of {wanted}");
    }
    let ask21 = glider("ask21").unwrap();
    for (mass, wanted) in [(470.0, 65.0), (600.0, 74.0)] {
        let found = slowest(&Airframe::new(ask21.clone().loaded(mass - ask21.empty, 0.0)));
        assert!((found - wanted).abs() < 1.5, "ASK 21, {mass} kg: {found:.1} instead of {wanted}");
    }
}
