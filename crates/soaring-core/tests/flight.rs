//! Flies the Twin III and checks that it behaves like one.

use glam::DVec3;
use soaring_core::aero::{Airframe, Wake};
use soaring_core::air::StillAir;
use soaring_core::flight::{Flight, trim};
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::twin_iii;

/// km/h and m/s, read from the flight manual's polar at 579 kg, as reprinted by R. H. Johnson.
const PUBLISHED: [(f64, f64); 12] = [
    (72.0, 0.77),
    (76.5, 0.656),
    (81.5, 0.638),
    (91.5, 0.696),
    (101.5, 0.772),
    (111.5, 0.910),
    (121.5, 1.077),
    (131.5, 1.273),
    (141.5, 1.522),
    (151.5, 1.885),
    (166.5, 2.438),
    (181.5, 3.095),
];

fn start(height: f64) -> Geodetic {
    Geodetic::from_degrees(43.8008, 3.7825, height)
}

/// Heading 0, at a height where the air has almost its sea-level density.
fn flying(kmh: f64) -> Flight {
    Flight::new(twin_iii(), start(0.0), 0.0, kmh / 3.6, &StillAir)
}

/// Bank to the right, heading change to the right and nose above the horizon, in degrees.
fn attitude(f: &Flight) -> (f64, f64, f64) {
    let axes = Frame::at(Geodetic::from_ecef(f.state.position)).axes;
    let local = |v: DVec3| axes.transpose() * (f.state.attitude * v);
    let (right, nose) = (local(DVec3::X), local(DVec3::NEG_Z));
    let level = nose.cross(DVec3::Y).normalize();
    let bank = (-right.y).atan2(right.dot(level)).to_degrees();
    (bank, nose.x.atan2(-nose.z).to_degrees(), nose.y.asin().to_degrees())
}

fn run(f: &mut Flight, seconds: f64) {
    f.advance(seconds, &StillAir);
}

#[test]
fn sinks_like_the_published_polar() {
    for (kmh, published) in PUBLISHED {
        let mut f = flying(kmh);
        run(&mut f, 2.0);
        let (time, height) = (f.time, f.readings.height);
        run(&mut f, 20.0);
        let sink = (height - f.readings.height) / (f.time - time);
        println!("{kmh} km/h: {sink:.3} m/s, published {published}");
        assert!((sink / published - 1.0).abs() < 0.05, "{kmh} km/h: {sink:.3} instead of {published}");
        assert!((f.readings.indicated_airspeed * 3.6 - kmh).abs() < 1.5);
    }
}

#[test]
fn best_glide_and_stall_match_the_manual() {
    let frame = Airframe::new(twin_iii());
    let glide =
        |kmh: f64| trim(&frame, kmh / 3.6, 1.225, 0.0, &mut Wake::default()).map(|t| 1.0 / t.descent.tan());
    let best = (75..130).filter_map(|v| glide(v as f64)).fold(0.0, f64::max);
    println!("best glide {best:.1}");
    assert!((best - 37.1).abs() < 1.0);
    let slowest = (600..800).map(|v| v as f64 / 10.0).find(|&v| glide(v).is_some()).unwrap();
    println!("slowest steady flight {slowest} km/h");
    assert!((slowest - 70.0).abs() < 2.0);
}

#[test]
fn airbrakes_allow_a_steep_approach() {
    let frame = Airframe::new(twin_iii());
    // JAR-22 asks for no better than 1:7 at 1.3 times the stall speed.
    let t = trim(&frame, 1.3 * 70.0 / 3.6, 1.225, 1.0, &mut Wake::default()).unwrap();
    let ratio = 1.0 / t.descent.tan();
    println!("airbrakes open: 1:{ratio:.1}");
    assert!((4.5..7.0).contains(&ratio));
}

#[test]
fn aileron_yaws_the_wrong_way_first() {
    let mut f = flying(90.0);
    f.controls.aileron = 1.0;
    run(&mut f, 0.8);
    let (bank, heading, _) = attitude(&f);
    println!("after 0.8 s: bank {bank:.1}, heading {heading:.2}, slip {:.1}", f.readings.sideslip);
    assert!(bank > 3.0);
    assert!(heading < -0.3);
}

#[test]
fn rolls_as_fast_as_a_trainer() {
    // JAR-22 asks for 45 degrees one way to 45 the other within span/3 seconds: 6 s here.
    let mut f = flying(1.4 * 70.0);
    f.controls.aileron = -1.0;
    f.controls.rudder = -0.5;
    while attitude(&f).0 > -45.0 && f.time < 20.0 {
        run(&mut f, 0.05);
    }
    let from = f.time;
    f.controls.aileron = 1.0;
    f.controls.rudder = 0.5;
    while attitude(&f).0 < 45.0 && f.time < 40.0 {
        run(&mut f, 0.05);
    }
    println!("45 to 45 degrees in {:.1} s", f.time - from);
    assert!((3.0..6.0).contains(&(f.time - from)));
}

#[test]
fn pedal_makes_it_slip_then_bank() {
    let mut f = flying(100.0);
    f.controls.rudder = 0.5;
    run(&mut f, 2.0);
    let (bank, heading, _) = attitude(&f);
    println!("slip {:.1}, bank {bank:.1}, heading {heading:.1}", f.readings.sideslip);
    assert!(heading > 2.0 && f.readings.sideslip < -2.0 && bank > 1.0);
}

#[test]
fn settles_after_a_disturbance() {
    let mut f = flying(100.0);
    f.controls.rudder = 0.5;
    run(&mut f, 1.0);
    f.controls.rudder = 0.0;
    run(&mut f, 15.0);
    println!("slip left {:.2}", f.readings.sideslip);
    assert!(f.readings.sideslip.abs() < 1.5);

    let mut f = flying(100.0);
    let steady = f.controls.elevator;
    f.controls.elevator = 0.15;
    run(&mut f, 1.0);
    f.controls.elevator = steady;
    let (mut early, mut late) = (0.0f64, 0.0f64);
    for i in 0..1200 {
        run(&mut f, 0.1);
        let off = (f.readings.indicated_airspeed * 3.6 - 100.0).abs();
        if i < 300 {
            early = early.max(off)
        } else if i >= 900 {
            late = late.max(off)
        }
    }
    println!("speed swing {early:.1} km/h, then {late:.1}");
    assert!(late < early);
}

#[test]
fn stick_changes_speed_the_right_way() {
    for (stick, faster) in [(-0.1, true), (0.1, false)] {
        let mut f = flying(100.0);
        f.controls.elevator = stick;
        run(&mut f, 4.0);
        assert_eq!(f.readings.indicated_airspeed * 3.6 > 100.0, faster);
    }
}

/// Holds a bank, a speed and no slip, as a pilot would.
fn hold(f: &mut Flight, bank: f64, kmh: f64, seconds: f64) {
    let end = f.time + seconds;
    let (mut last_bank, mut last_speed) = (attitude(f).0, f.readings.indicated_airspeed * 3.6);
    let mut pull = f.controls.elevator;
    while f.time < end {
        let (now, _, _) = attitude(f);
        let speed = f.readings.indicated_airspeed * 3.6;
        let (rolling, gaining) = ((now - last_bank) / 0.05, (speed - last_speed) / 0.05);
        (last_bank, last_speed) = (now, speed);
        f.controls.aileron = ((bank - now) * 0.04 - rolling * 0.03).clamp(-1.0, 1.0);
        f.controls.rudder = (f.readings.sideslip * 0.08 + f.controls.aileron * 0.4).clamp(-1.0, 1.0);
        pull = (pull + (speed - kmh) * 0.0003 + gaining * 0.002).clamp(-0.5, 0.9);
        f.controls.elevator = (pull + (speed - kmh) * 0.004 + gaining * 0.02).clamp(-0.5, 1.0);
        run(f, 0.05);
    }
}

#[test]
fn circles_as_expected() {
    let mut f = flying(100.0);
    hold(&mut f, 45.0, 100.0, 60.0);
    let (time, height, from) = (f.time, f.readings.height, attitude(&f).1);
    let (mut turned, mut last) = (0.0, from);
    while f.time < time + 30.0 {
        hold(&mut f, 45.0, 100.0, 0.5);
        let heading = attitude(&f).1;
        turned += (heading - last + 540.0).rem_euclid(360.0) - 180.0;
        last = heading;
    }
    let rate = turned / (f.time - time);
    let sink = (height - f.readings.height) / (f.time - time);
    println!(
        "{:.1} km/h, load {:.2} g, {rate:.1} deg/s, sink {sink:.2}, {:?}",
        f.readings.indicated_airspeed * 3.6,
        f.readings.load_factor,
        f.controls
    );
    // The bank it settled at follows from the simple test pilot; the rest must match it.
    let bank = attitude(&f).0.to_radians();
    let load = 1.0 / bank.cos();
    println!("bank {:.1}", bank.to_degrees());
    assert!((40.0..52.0).contains(&bank.to_degrees()));
    assert!((rate - (9.81 * bank.tan() / (100.0 / 3.6)).to_degrees()).abs() < 1.0);
    assert!((f.readings.load_factor - load).abs() < 0.05);
    // The polar still applies in a turn, at a speed divided by the square root of the load and
    // with a sink multiplied by the load to the power 1.5.
    let straight = 100.0 / 3.6 / load.sqrt();
    let level = trim(&f.airframe, straight, 1.225, 0.0, &mut Wake::default()).unwrap().sink;
    assert!((sink / (level * load.powf(1.5)) - 1.0).abs() < 0.08);
    assert!(f.controls.elevator < 0.6 && f.controls.aileron.abs() < 0.4 && f.controls.rudder.abs() < 0.5);
}

#[test]
fn lift_under_one_wing_raises_it() {
    let mut f = flying(90.0);
    let axes = Frame::at(start(0.0)).axes;
    let origin = f.state.position;
    // Heading north: 2 m/s of lift to the east, so under the right wing only.
    let thermal = move |p: DVec3| {
        let east = (p - origin).dot(axes.x_axis);
        axes.y_axis * if east > 0.0 { 2.0 } else { 0.0 }
    };
    f.advance(1.0, &thermal);
    let bank = attitude(&f).0;
    println!("bank {bank:.1}");
    assert!(bank < -3.0);
}

#[test]
fn rising_air_carries_it_up() {
    let mut f = flying(90.0);
    let up = Frame::at(start(0.0)).axes.y_axis;
    f.advance(20.0, &|_: DVec3| up * 3.0);
    let from = f.readings.height;
    f.advance(30.0, &|_: DVec3| up * 3.0);
    let climb = (f.readings.height - from) / 30.0;
    println!("climb {climb:.2} m/s");
    assert!((climb - (3.0 - 0.69)).abs() < 0.15);
}

#[test]
fn pulling_too_far_stalls_it() {
    let mut f = flying(85.0);
    f.controls.elevator = 0.7;
    let (mut slowest, mut lowest_nose) = (100.0f64, 0.0f64);
    for _ in 0..100 {
        run(&mut f, 0.1);
        slowest = slowest.min(f.readings.indicated_airspeed * 3.6);
        lowest_nose = lowest_nose.min(attitude(&f).2);
    }
    println!("slowest {slowest:.0} km/h, nose down to {lowest_nose:.0}, sink {:.1}", -f.readings.climb);
    assert!(slowest < 72.0 && lowest_nose < -5.0);
}

#[test]
fn display_rate_changes_nothing() {
    let fly = |rate: u32| {
        let mut f = flying(100.0);
        f.controls.aileron = 0.3;
        f.controls.elevator = 0.1;
        // Not a whole number of steps per frame, as in real life.
        for _ in 0..rate * 10 {
            f.advance(1.0 / rate as f64 + 1e-12, &StillAir);
        }
        f
    };
    let (slow, fast) = (fly(30), fly(144));
    assert!((slow.time - fast.time).abs() < 0.005);
    let gap = (slow.state.position - fast.state.position).length();
    assert!(gap < 0.3, "{gap} m apart after 10 s");
}

/// The gyro of the turn indicator is on board, not in the sky: it follows the heading in a gentle turn, and hardly notices
/// the glider rolling into it.
#[test]
fn turn_indicator_agrees_with_the_flight() {
    let mut f = flying(100.0);
    let mut most_when_level = 0.0f64;
    f.controls.aileron = 0.3;
    for _ in 0..5 {
        run(&mut f, 0.1);
        most_when_level = most_when_level.max(f.instruments.turn.abs());
    }
    for (bank, width) in [(15.0, 1.8), (-15.0, -1.8), (30.0, 3.9)] {
        hold(&mut f, bank, 100.0, 20.0);
        let (from, since) = (attitude(&f).1, f.time);
        let mut shown = 0.0;
        for _ in 0..20 {
            hold(&mut f, bank, 100.0, 0.1);
            shown += f.instruments.turn / 20.0;
        }
        let rate = ((attitude(&f).1 - from + 540.0).rem_euclid(360.0) - 180.0) / (f.time - since);
        println!("bank {:.0}: turns {rate:.1} degrees per second, {shown:.1} shown", attitude(&f).0);
        assert!((shown - rate).abs() < 0.06 * rate.abs(), "{shown} instead of {rate}");
        assert!((shown / 3.0 - width).abs() < 0.5, "{} needle widths", shown / 3.0);
    }
    println!("rolling into a turn, it shows at most {most_when_level:.1}");
    assert!(most_when_level < 1.5);
}

#[test]
fn instruments_agree_with_the_flight() {
    let f = Flight::new(twin_iii(), start(2000.0), 0.0, 100.0 / 3.6, &StillAir);
    let r = f.readings;
    assert!((r.true_airspeed * 3.6 - 100.0).abs() < 0.1);
    // Thinner air at 2000 m: the airspeed indicator reads about 9% less.
    assert!((r.indicated_airspeed / r.true_airspeed - 0.907).abs() < 0.005);
    assert!((r.load_factor - 1.0).abs() < 0.02);
    assert!((r.total_energy_climb - r.climb).abs() < 0.05);
}
