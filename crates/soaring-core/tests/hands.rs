//! Somebody with four arrow keys must be able to fly: turn, circle in rough air, and land.
//!
//! The person here is not clever. They see what happens a quarter of a second late, and all they can
//! do is press or release.

use glam::DVec3;
use soaring_core::air::{Air, StillAir};
use soaring_core::flight::Flight;
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::twin_iii;
use soaring_core::ground::{Plain, SHORT_GRASS};
use soaring_core::hands::{Hands, feet};

const DT: f64 = 1.0 / 60.0;
const FIELD: f64 = 180.0;

fn place(height: f64) -> Geodetic {
    Geodetic::from_degrees(43.8008, 3.7825, FIELD + height)
}

fn flying(height: f64, kmh: f64, air: &impl Air) -> Flight {
    let mut f = Flight::new(twin_iii(), place(height), 0.0, kmh / 3.6, air);
    f.ground = Some(Box::new(Plain { height: FIELD, surface: SHORT_GRASS }));
    f
}

/// Bank to the right, heading to the right of north and nose above the horizon, in degrees.
fn attitude(f: &Flight) -> [f64; 3] {
    let axes = Frame::at(Geodetic::from_ecef(f.state.position)).axes;
    let local = |v: DVec3| axes.transpose() * (f.state.attitude * v);
    let (right, nose) = (local(DVec3::X), local(DVec3::NEG_Z));
    let level = nose.cross(DVec3::Y).normalize();
    let bank = (-right.y).atan2(right.dot(level)).to_degrees();
    [bank, nose.x.atan2(-nose.z).to_degrees(), nose.y.asin().to_degrees()]
}

/// Air that goes up and down by some m/s every 60 to 150 m, unevenly across the wing.
fn rough(strength: f64) -> impl Air {
    move |p: DVec3| {
        let l = Frame::at(place(0.0)).to_local(p);
        let up = (l.z / 17.0).sin() + (l.z / 11.0 + l.x / 9.0).sin() + (l.x / 23.0).cos();
        Frame::at(place(0.0)).axes * DVec3::new(0.5 * (l.z / 13.0).sin(), up / 1.2, 0.5) * strength
    }
}

struct Person {
    hands: Hands,
    seen: Vec<[f64; 3]>,
}

impl Person {
    fn new(f: &Flight) -> Self {
        Self { hands: Hands::new(f), seen: vec![] }
    }

    /// What they saw a quarter of a second ago.
    fn sees(&mut self, f: &Flight) -> [f64; 3] {
        self.seen.push(attitude(f));
        self.seen[self.seen.len().saturating_sub(15)]
    }

    fn press(&mut self, keys: [f64; 2], f: &mut Flight, air: &impl Air) {
        let [right, back] = self.hands.stick(keys, f, DT);
        let pedals = feet(right, f);
        let c = &mut f.controls;
        (c.aileron, c.elevator) = (right, back);
        c.rudder += (pedals - c.rudder).clamp(-3.0 * DT, 3.0 * DT);
        f.advance(DT, air);
    }
}

/// A key towards a goal, or none when close enough.
fn key(missing: f64, enough: f64) -> f64 {
    if missing.abs() < enough { 0.0 } else { missing.signum() }
}

#[test]
fn moves_as_long_as_the_key_is_held() {
    // Degrees reached at release, and at most later.
    let after = |which: usize, seconds: f64| {
        let mut f = flying(800.0, 100.0, &StillAir);
        let mut p = Person::new(&f);
        let axis = [0, 2][which];
        let (start, mut most, mut released) = (attitude(&f)[axis], 0.0f64, 0.0);
        for i in 0..240 {
            let mut keys = [0.0; 2];
            keys[which] = if (i as f64) < seconds * 60.0 { 1.0 } else { 0.0 };
            p.press(keys, &mut f, &StillAir);
            most = most.max(attitude(&f)[axis] - start);
            if keys[which] != 0.0 {
                released = attitude(&f)[axis] - start;
            }
        }
        (released, most)
    };
    for (which, rate) in [(0, 22.0), (1, 6.0)] {
        for seconds in [0.15, 0.5, 1.0, 1.5] {
            let (released, most) = after(which, seconds);
            println!("{seconds} s: {released:.1} degrees at release, then {most:.1}");
            // In proportion, without a delay that makes people press too long.
            assert!((0.8..1.25).contains(&(most / (rate * seconds))));
            assert!(most - released < 0.3 * rate);
        }
    }
}

#[test]
fn stays_as_it_was_left() {
    let mut f = flying(800.0, 100.0, &StillAir);
    let mut p = Person::new(&f);
    // One second of the right arrow, then nothing for a minute.
    for i in 0..60 * 61 {
        p.press([if i < 60 { 1.0 } else { 0.0 }, 0.0], &mut f, &StillAir);
        if i == 180 {
            let bank = attitude(&f)[0];
            println!("bank {bank:.1} two seconds after releasing");
            assert!((12.0..32.0).contains(&bank));
        }
        if i > 180 {
            let [bank, _, nose] = attitude(&f);
            let kmh = f.readings.indicated_airspeed * 3.6;
            assert!((12.0..32.0).contains(&bank) && (-8.0..3.0).contains(&nose), "{bank:.1} {nose:.1}");
            assert!((85.0..110.0).contains(&kmh) && f.readings.sideslip.abs() < 4.0, "{kmh:.0} km/h");
        }
    }
    println!("a minute later: {:.1?}, {:.0} km/h", attitude(&f), f.readings.indicated_airspeed * 3.6);
}

#[test]
fn circles_in_rough_air() {
    let air = rough(1.5);
    let mut f = flying(800.0, 95.0, &air);
    let mut p = Person::new(&f);
    let nose = attitude(&f)[2];
    let (mut off, mut n, mut loads, mut pressed) = ([0.0f64; 3], 0.0, (9.0f64, 0.0f64), 0);
    for i in 0..60 * 90 {
        let seen = p.sees(&f);
        let keys = [key(40.0 - seen[0], 6.0), key(nose - seen[2], 3.0)];
        pressed += (keys != [0.0; 2]) as usize;
        p.press(keys, &mut f, &air);
        if i > 600 {
            let now = attitude(&f);
            n += 1.0;
            for (sum, v) in off.iter_mut().zip([now[0] - 40.0, now[2] - nose, f.readings.sideslip]) {
                *sum += v * v;
            }
            loads = (loads.0.min(f.readings.load_factor), loads.1.max(f.readings.load_factor));
        }
    }
    let [bank, pitch, slip] = off.map(|v| (v / n).sqrt());
    let kmh = f.readings.indicated_airspeed * 3.6;
    println!(
        "bank off by {bank:.1}, nose by {pitch:.1}, slip {slip:.1} degrees, {loads:.2?} g, {kmh:.0} km/h"
    );
    println!("a key is down {:.0}% of the time", pressed as f64 / 54.0);
    assert!(bank < 6.0 && pitch < 2.5 && slip < 4.0);
    assert!(loads.0 > 0.4 && loads.1 < 2.2 && (80.0..125.0).contains(&kmh));
}

#[test]
fn hands_without_orders_do_not_stall_it() {
    let mut f = flying(800.0, 95.0, &StillAir);
    let mut p = Person::new(&f);
    let mut slowest = f64::MAX;
    for i in 0..60 * 60 {
        // Pulls the nose well up, then lets go.
        p.press([0.0, if i < 150 { 1.0 } else { 0.0 }], &mut f, &StillAir);
        slowest = slowest.min(f.readings.indicated_airspeed * 3.6);
    }
    let kmh = f.readings.indicated_airspeed * 3.6;
    println!("slowest {slowest:.0} km/h, then {kmh:.0}, nose {:.1}", attitude(&f)[2]);
    assert!(slowest > 60.0 && (74.0..95.0).contains(&kmh) && attitude(&f)[0].abs() < 5.0);

    // Diving, they come back before the speed limit.
    let mut f = flying(3000.0, 100.0, &StillAir);
    let mut p = Person::new(&f);
    let mut fastest = 0.0f64;
    for i in 0..60 * 60 {
        p.press([0.0, if i < 150 { -1.0 } else { 0.0 }], &mut f, &StillAir);
        fastest = fastest.max(f.readings.indicated_airspeed * 3.6);
    }
    println!("fastest {fastest:.0} km/h");
    assert!((150.0..250.0).contains(&fastest));
}

/// Largest bank and angle of attack while someone presses `keys`, for so many seconds.
fn worst(mut f: Flight, seconds: f64, mut keys: impl FnMut(f64) -> f64) -> (f64, f64) {
    let mut p = Person::new(&f);
    let mut worst = (0.0f64, 0.0f64);
    for i in 0..(seconds * 60.0) as usize {
        p.press([keys(i as f64 * DT), 0.0], &mut f, &StillAir);
        worst = (worst.0.max(attitude(&f)[0].abs()), worst.1.max(f.readings.angle_of_attack));
    }
    worst
}

/// Into a turn and out again, down to speeds close to the stall (69 km/h): the lower wing must not
/// stall and start a spin.
#[test]
fn turning_slowly_does_not_spin_it() {
    for kmh in [76.0, 80.0, 85.0, 90.0, 95.0, 105.0] {
        for held in [1.0, 1.5, 2.0, 2.5, 3.0] {
            let roll = |t: f64| match t {
                t if t < held => 1.0,
                t if (held + 2.0..2.0 * held + 2.0).contains(&t) => -1.0,
                _ => 0.0,
            };
            let (bank, attack) = worst(flying(1000.0, kmh, &StillAir), 15.0, roll);
            println!("{kmh} km/h, {held} s: bank up to {bank:.0}, angle of attack up to {attack:.1}");
            assert!(bank < 70.0 && attack < 9.0);
        }
    }
}

#[test]
fn pressing_left_and_right_at_random_does_not_spin_it() {
    for seed in 1..=24u64 {
        let mut random = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut next = move || {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            random % 1000
        };
        let (mut key, mut until) = (0.0, 0.0);
        let mash = |t: f64| {
            if t >= until {
                key = [-1.0, 0.0, 1.0][(next() % 3) as usize];
                until = t + 0.1 + next() as f64 / 400.0;
            }
            key
        };
        let kmh = 77.0 + seed as f64 * 1.5;
        let (bank, attack) = worst(flying(1000.0, kmh, &StillAir), 60.0, mash);
        println!("{kmh} km/h: bank up to {bank:.0}, angle of attack up to {attack:.1}");
        assert!(bank < 75.0 && attack < 9.5);
    }
}

#[test]
fn holding_the_key_still_stalls_it() {
    let mut f = flying(800.0, 95.0, &StillAir);
    let mut p = Person::new(&f);
    let mut lowest = 0.0f64;
    for _ in 0..60 * 20 {
        p.press([0.0, 1.0], &mut f, &StillAir);
        lowest = lowest.min(f.readings.climb);
    }
    println!("sinks at up to {:.1} m/s", -lowest);
    assert!(lowest < -4.0);
}

#[test]
fn lands_with_four_keys() {
    let side = Frame::at(place(0.0)).axes.x_axis;
    let gusts = rough(0.4);
    let windy = |p: DVec3| gusts.velocity(p) + side * 3.0;
    for calm in [true, false] {
        let air = |p: DVec3| if calm { DVec3::ZERO } else { windy(p) };
        let mut f = flying(45.0, 95.0, &air);
        let mut p = Person::new(&f);
        let mut time = 0.0;
        while !f.landing.is_some_and(|l| l.stopped) && time < 120.0 {
            let (seen, r) = (p.sees(&f), f.readings);
            let rolling = f.landing.is_some();
            // Down the approach, then looks further ahead and lets it settle.
            let goal = if r.clearance > 6.0 {
                -3.5 + (r.indicated_airspeed * 3.6 - 95.0) * 0.1
            } else {
                (3.5 - r.clearance * 1.3).max(-3.0)
            };
            let sinking = if r.clearance < 6.0 && r.climb > 0.1 { -1.0 } else { key(goal - seen[2], 0.7) };
            let keys = [if rolling { 0.0 } else { key(-seen[0], 5.0) }, if rolling { 0.0 } else { sinking }];
            f.controls.airbrakes = if rolling { 1.0 } else { 0.5 };
            p.press(keys, &mut f, &air);
            time += DT;
        }
        let l = f.landing.expect("never landed");
        println!(
            "touches at {:.0} km/h, sinks at {:.1} m/s, {:.1} g, rolls {:.0} m, heading {:.0}, {:?}",
            l.airspeed * 3.6,
            l.sink,
            l.hardest,
            l.distance,
            attitude(&f)[1],
            f.damage()
        );
        assert!(l.stopped && f.damage().is_none() && l.sink < 1.77 && l.distance < 250.0);
    }
}
