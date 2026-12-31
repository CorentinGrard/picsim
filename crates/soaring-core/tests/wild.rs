//! Flies every glider as nobody should: stick, pedals, airbrakes, flaps and trim thrown about at random, for minutes. In
//! still air, whatever the pilot does, a glider only ever loses energy.

use rayon::prelude::*;

use soaring_core::air::StillAir;
use soaring_core::flight::{Flight, GRAVITY};
use soaring_core::geo::Geodetic;
use soaring_core::gliders::{all, glider};
use soaring_core::ground::{Ground, Plain, SHORT_GRASS};
use soaring_core::launch::Launch;

/// Numbers from 0 to 1 that seem to be chance (Marsaglia 2003, xorshift).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    /// From -1 to 1, half of the time one of the two ends.
    fn thrown(&mut self) -> f64 {
        (4.0 * self.next() - 2.0).clamp(-1.0, 1.0)
    }
}

/// Energy for each newton of weight, metres: height, speed and rotation.
fn energy(f: &Flight) -> f64 {
    let s = &f.state;
    let g = &f.airframe.glider;
    let turning: f64 = (0..3).map(|i| g.inertia[i] * s.rotation[i].powi(2)).sum::<f64>() / g.mass;
    f.readings.height + (s.velocity.length_squared() + turning) / (2.0 * GRAVITY)
}

/// Moves all controls now and then, each at its own times.
struct Throwing {
    dice: Dice,
    until: [f64; 5],
}

impl Throwing {
    fn new(seed: u64) -> Self {
        Self { dice: Dice((seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)), until: [0.0; 5] }
    }

    fn move_controls(&mut self, f: &mut Flight) {
        let dice = &mut self.dice;
        for (i, end) in self.until.iter_mut().enumerate() {
            if f.time < *end {
                continue;
            }
            *end = f.time + 0.05 + 4.0 * dice.next().powi(2);
            let c = &mut f.controls;
            match i {
                0 => c.elevator = dice.thrown(),
                1 => c.aileron = dice.thrown(),
                2 => c.rudder = dice.thrown(),
                3 => c.airbrakes = dice.thrown().max(0.0),
                _ => {
                    c.trim = dice.thrown();
                    c.wheel_up = dice.next() < 0.5;
                    let flaps = &f.airframe.glider.flaps;
                    if !flaps.is_empty() {
                        c.flaps = flaps[(dice.next() * flaps.len() as f64) as usize];
                    }
                }
            }
        }
    }
}

/// The most energy won within a second, metres, the fastest and how fast it turned at most, m/s and rad/s.
fn thrown_about(id: &str, seed: u64) -> [f64; 3] {
    let mut hands = Throwing::new(seed);
    let g = glider(id).unwrap();
    let speed = g.stall / 3.6 * (1.3 + hands.dice.next());
    let place = Geodetic::from_degrees(43.8, 3.78, 6000.0);
    let mut f = Flight::new(g, place, 360.0 * hands.dice.next(), speed, &StillAir);
    let mut past = vec![energy(&f)];
    let mut worst = [f64::MIN, 0.0, 0.0];
    while f.time < 180.0 && f.readings.height > 300.0 {
        hands.move_controls(&mut f);
        f.advance(0.1, &StillAir);
        let now = energy(&f);
        assert!(
            now.is_finite() && f.state.rotation.is_finite(),
            "{id}, seed {seed}: lost at {:.1} s",
            f.time
        );
        worst[0] = worst[0].max(now - past[past.len().saturating_sub(10)]);
        past.push(now);
        worst[1] = worst[1].max(f.readings.true_airspeed);
        worst[2] = worst[2].max(f.state.rotation.length());
    }
    worst
}

/// The same just above the ground. The most energy that it has more after leaving the ground than before touching it,
/// metres, how deep it went into it, metres, how high it bounced after a crash, and how fast it is at the end, m/s.
fn thrown_down(id: &str, seed: u64) -> [f64; 4] {
    let mut hands = Throwing::new(seed);
    let g = glider(id).unwrap();
    let speed = g.stall / 3.6 * (1.2 + 2.0 * hands.dice.next());
    let place = Geodetic::from_degrees(43.8, 3.78, 180.0 + 5.0 + 60.0 * hands.dice.next());
    let mut f = Flight::new(g, place, 360.0 * hands.dice.next(), speed, &StillAir);
    f.ground = Some(Box::new(Plain { height: 180.0, surface: SHORT_GRASS }));
    let mut free = energy(&f);
    let mut worst = [f64::MIN, 0.0, 0.0, 0.0];
    while f.time < 90.0 {
        hands.move_controls(&mut f);
        f.step(&StillAir);
        let now = energy(&f);
        assert!(
            now.is_finite() && f.state.rotation.is_finite(),
            "{id}, seed {seed}: lost at {:.1} s",
            f.time
        );
        // Springs hold some of it meanwhile.
        if !f.contacts.touching() {
            worst[0] = worst[0].max(now - free);
            free = now;
            if f.damage().is_some() {
                worst[2] = worst[2].max(f.readings.clearance);
            }
        }
        worst[1] = worst[1].max(180.0 - f.readings.height);
    }
    worst[3] = f.state.velocity.length();
    worst
}

#[test]
#[ignore = "slow"]
fn no_pilot_can_win_energy_from_still_air() {
    let all: Vec<_> = all().collect();
    let mut found: Vec<_> = all
        .par_iter()
        .flat_map(|(id, _)| (0..3).into_par_iter().map(move |seed| (thrown_about(id, seed), *id, seed)))
        .collect();
    found.sort_by(|a, b| b.0[0].total_cmp(&a.0[0]));
    for (worst, id, seed) in found.iter().take(15) {
        println!(
            "{id}, seed {seed}: {:+.2} m in a second, up to {:.0} m/s and {:.1} rad/s",
            worst[0], worst[1], worst[2]
        );
    }
    let fastest = found.iter().map(|f| f.0[1]).fold(0.0, f64::max);
    let wildest = found.iter().map(|f| f.0[2]).fold(0.0, f64::max);
    println!("all: up to {fastest:.0} m/s and {wildest:.1} rad/s");
    assert!(found[0].0[0] < 0.02);
}

#[test]
#[ignore = "slow"]
fn the_ground_flings_nobody_up() {
    let all: Vec<_> = all().collect();
    let mut found: Vec<_> = all
        .par_iter()
        .flat_map(|(id, _)| (0..3).into_par_iter().map(move |seed| (thrown_down(id, seed), *id, seed)))
        .collect();
    // Between the wing tips of the largest there are 31 m, so a wreck that turns over on one of them is high. One that only
    // scrapes the ground at 180 km/h still climbs with its own speed.
    let limits = [
        ("m won from the ground", 0.1),
        ("m deep in the ground", 2.5),
        ("m up after a crash", 20.0),
        ("m/s at the end", 0.1),
    ];
    let mut all_right = true;
    for (i, (what, most)) in limits.into_iter().enumerate() {
        found.sort_by(|a, b| b.0[i].total_cmp(&a.0[i]));
        for (worst, id, seed) in found.iter().take(3) {
            println!("{id}, seed {seed}: {:+.2} {what}, at most {most}", worst[i]);
        }
        all_right &= found[0].0[i] < most;
    }
    assert!(all_right);
}

/// Behind a winch or a tug. The fastest while the cable holds, m/s, the most energy that it brings, metres, how tightly the
/// cable is pulled, by the glider's weight, and the most energy won in the air after it has let go.
fn thrown_into_the_air(id: &str, winch: bool, seed: u64) -> [f64; 4] {
    let mut hands = Throwing::new(seed);
    let field = || -> Box<dyn Ground> { Box::new(Plain { height: 0.0, surface: SHORT_GRASS }) };
    let start = Geodetic::from_degrees(43.8, 3.78, 0.0);
    let mut f = Flight::new(glider(id).unwrap(), Geodetic { height: 500.0, ..start }, 0.0, 30.0, &StillAir);
    f.controls = Default::default();
    f.stand(start.lat, start.lon, 0.0, field());
    let g = &f.airframe.glider;
    let weight = g.mass * GRAVITY;
    let mut launch = if winch {
        Launch::winch(g, start, 0.0, 1000.0, &f.state, field().as_ref())
    } else {
        Launch::tow(g, start, 0.0, 500.0, &f.state, field().as_ref())
    };
    launch.ready();
    f.launch = Some(launch);
    // The first seconds are flown well, or nobody would leave the ground.
    let calm = 4.0 + 25.0 * hands.dice.next();
    let mut free = f64::NAN;
    let mut worst = [0.0, 0.0, 0.0, f64::MIN];
    while f.time < 100.0 {
        if f.time > calm {
            hands.move_controls(&mut f);
        }
        f.step(&StillAir);
        let now = energy(&f);
        assert!(
            now.is_finite() && f.state.rotation.is_finite(),
            "{id}, seed {seed}: lost at {:.1} s",
            f.time
        );
        worst[1] = worst[1].max(now);
        let held = f.launch.as_ref().is_some_and(|l| l.holds());
        if held {
            worst[0] = worst[0].max(f.readings.true_airspeed);
            worst[2] = worst[2].max(f.launch.as_ref().unwrap().pull() / weight);
        }
        if held || f.contacts.touching() {
            free = f64::NAN;
        } else {
            if free.is_finite() {
                worst[3] = worst[3].max(now - free);
            }
            free = now;
        }
    }
    worst
}

#[test]
#[ignore = "slow"]
fn no_cable_flings_anybody() {
    let all: Vec<_> = all().collect();
    let limits = [
        ("m/s on the cable", 75.0),
        ("m of energy", 400.0),
        ("times its weight on the cable", 3.5),
        ("m won once free", 0.05),
    ];
    let mut all_right = true;
    for winch in [true, false] {
        let mut found: Vec<_> =
            all.par_iter().map(|(id, _)| (thrown_into_the_air(id, winch, id.len() as u64), *id)).collect();
        for (i, (what, most)) in limits.into_iter().enumerate() {
            found.sort_by(|a, b| b.0[i].total_cmp(&a.0[i]));
            println!("{}, winch {winch}: {:+.2} {what}, at most {most}", found[0].1, found[0].0[i]);
            all_right &= found[0].0[i] < most;
        }
    }
    assert!(all_right);
}
