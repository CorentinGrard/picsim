//! Lands the Twin III and checks that the ground treats it as it should.

use glam::DVec3;
use soaring_core::air::{Air, StillAir};
use soaring_core::flight::{FIRM, Flight, GRAVITY};
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::twin_iii;
use soaring_core::gliders::glider;
use soaring_core::ground::{ASPHALT, Ground, Plain, Runway, SHORT_GRASS, Surface, Terrain};
use soaring_core::tileset::Tileset;
use std::path::PathBuf;
use std::sync::Arc;

const FIELD: f64 = 180.0;

fn place(height: f64) -> Geodetic {
    Geodetic::from_degrees(43.8008, 3.7825, FIELD + height)
}

fn grass() -> Box<dyn Ground> {
    Box::new(Plain { height: FIELD, surface: SHORT_GRASS })
}

/// Heading north, `height` metres above the field.
fn approaching(height: f64, kmh: f64, air: &impl Air) -> Flight {
    let mut f = Flight::new(twin_iii(), place(height), 0.0, kmh / 3.6, air);
    f.ground = Some(grass());
    f
}

fn standing(surface: Surface) -> Flight {
    let mut f = Flight::new(twin_iii(), place(100.0), 0.0, 28.0, &StillAir);
    let p = place(0.0);
    f.stand(p.lat, p.lon, 0.0, Box::new(Plain { height: FIELD, surface }));
    f
}

/// Bank to the right, heading to the right of north and nose above the horizon, in degrees.
fn attitude(f: &Flight) -> (f64, f64, f64) {
    let axes = Frame::at(Geodetic::from_ecef(f.state.position)).axes;
    let local = |v: DVec3| axes.transpose() * (f.state.attitude * v);
    let (right, nose) = (local(DVec3::X), local(DVec3::NEG_Z));
    let level = nose.cross(DVec3::Y).normalize();
    let bank = (-right.y).atan2(right.dot(level)).to_degrees();
    (bank, nose.x.atan2(-nose.z).to_degrees(), nose.y.asin().to_degrees())
}

/// Speed over the ground: east, up, north, m/s.
fn moving(f: &Flight) -> DVec3 {
    let v = Frame::at(Geodetic::from_ecef(f.state.position)).axes.transpose() * f.state.velocity;
    DVec3::new(v.x, v.y, -v.z)
}

/// A steady hand: holds the approach speed, rounds out near the ground, holds off, keeps the wings
/// level and the track straight, then brings the stick back as it slows down.
struct Pupil {
    pull: f64,
    last: (f64, f64),
    /// Position of the airbrake lever on the approach, and once rolling.
    brakes: (f64, f64),
}

impl Pupil {
    fn new(brakes: (f64, f64)) -> Self {
        Self { pull: 0.0, last: (0.0, 0.0), brakes }
    }

    fn fly(&mut self, f: &mut Flight, air: &impl Air, until: impl Fn(&Flight) -> bool) {
        const DT: f64 = 1.0 / 60.0;
        for _ in 0..60 * 120 {
            if until(f) {
                return;
            }
            let (bank, heading, pitch) = attitude(f);
            let (v, r) = (moving(f), f.readings);
            let rolling = f.contacts.touching();
            let (banking, pitching) = ((bank - self.last.0) / DT, (pitch - self.last.1) / DT);
            self.last = (bank, pitch);
            // Sinks as the approach does, then less and less.
            let sink = if r.clearance < 7.0 { (0.04 + 0.35 * r.clearance).min(2.6) } else { f64::MAX };
            let error = if sink == f64::MAX {
                let goal = -5.0 + (r.indicated_airspeed * 3.6 - 95.0) * 0.4;
                (goal.clamp(-14.0, 6.0) - pitch) * 0.02
            } else {
                (-sink - v.y) * 0.12
            };
            if !rolling {
                self.pull = (self.pull + error * DT * 1.5).clamp(-0.4, 1.0);
            }
            // Pulling at once would lift it off again: the stick comes back as the speed goes.
            let slower = f.landing.map_or(0.0, |l| (l.airspeed - r.indicated_airspeed) * 3.6);
            let c = &mut f.controls;
            c.elevator = if rolling {
                (self.pull + 0.012 * slower).clamp(-0.2, 0.7)
            } else {
                (self.pull + error - pitching * 0.012).clamp(-0.6, 1.0)
            };
            // Leans into the wind to stop drifting, and keeps the nose along the strip with the pedals.
            let lean = (-v.x * 2.5).clamp(-6.0, 6.0);
            c.aileron = ((lean - bank) * 0.06 - banking * 0.03).clamp(-1.0, 1.0);
            c.rudder = (-heading * 0.12).clamp(-1.0, 1.0);
            let lever = if rolling { self.brakes.1 } else { self.brakes.0 };
            c.airbrakes += (lever - c.airbrakes).clamp(-DT, DT);
            f.advance(DT, air);
        }
        panic!("still going: {:?} {:?}", f.readings, attitude(f));
    }
}

fn stopped(f: &Flight) -> bool {
    f.landing.is_some_and(|l| l.stopped)
}

#[test]
fn lands_and_rolls_to_a_stop() {
    let mut distances = Vec::new();
    for brakes in [(0.5, 0.5), (0.5, 1.0)] {
        let mut f = approaching(40.0, 95.0, &StillAir);
        Pupil::new(brakes).fly(&mut f, &StillAir, stopped);
        let l = f.landing.unwrap();
        println!(
            "touches at {:.0} km/h sinking {:.2} m/s, {:.1} g at most, rolls {:.0} m",
            l.airspeed * 3.6,
            l.sink,
            l.hardest,
            l.distance
        );
        assert!(f.damage().is_none(), "{:?}", f.damage());
        // The Twin II lifts off at about 70 km/h; pilots touch down a little faster than the stall.
        assert!((65.0..90.0).contains(&(l.airspeed * 3.6)) && l.sink < 1.2 && l.hardest < 2.5);
        distances.push(l.distance);
    }
    // Without the wheel brake, grass alone takes most of a short strip to stop it.
    assert!((200.0..550.0).contains(&distances[0]) && (60.0..200.0).contains(&distances[1]), "{distances:?}");
}

#[test]
fn stands_still_on_its_nose_wheel() {
    let mut f = standing(SHORT_GRASS);
    // Long enough for one wing to come down.
    f.advance(30.0, &StillAir);
    let (from, turned) = (f.state.position, attitude(&f));
    f.advance(30.0, &StillAir);
    let (bank, heading, pitch) = attitude(&f);
    let loads: Vec<f64> = f.contacts.loads().collect();
    let moved = (f.state.position - from).length();
    println!("bank {bank:.1}, pitch {pitch:.1}, moved {:.1} mm, loads {loads:.0?}", moved * 1e3);
    assert!(moved < 0.002 && (heading - turned.1).abs() < 0.01);
    assert!((f.contacts.loads().sum::<f64>() / (f.airframe.glider.mass * GRAVITY) - 1.0).abs() < 0.01);
    // Two people on board: the nose wheel carries a twentieth of the weight.
    assert!((0.03..0.08).contains(&(loads[1] / loads[0])) && (-3.0..-1.0).contains(&pitch));
    assert!((f.readings.load_factor - 1.0).abs() < 0.02);
}

#[test]
fn a_wing_drops_when_nobody_holds_it() {
    let mut f = standing(SHORT_GRASS);
    f.state.rotation.z = -0.05;
    f.advance(25.0, &StillAir);
    let bank = attitude(&f).0;
    println!("rests with a bank of {bank:.1} degrees");
    assert!((5.0..10.0).contains(&bank) && f.damage().is_none());
    assert!(f.state.rotation.length() < 1e-3);
}

#[test]
fn the_gear_takes_what_the_rules_ask_and_breaks_beyond() {
    // On the main wheel, with the wings still carrying the weight.
    let falling = |push: f64| {
        let mut f = approaching(1.0, 80.0, &StillAir);
        f.state.velocity -= Frame::at(place(0.0)).axes.y_axis * push;
        while !f.contacts.touching() {
            f.advance(1.0 / 240.0, &StillAir);
        }
        f
    };
    // The wings slow the fall down, so more of a push is needed than the sink of the touchdown.
    let drop = |sink: f64| {
        let (mut low, mut high) = (0.0, 2.0 * sink);
        for _ in 0..12 {
            let push = (low + high) / 2.0;
            if falling(push).landing.unwrap().sink < sink { low = push } else { high = push }
        }
        let mut f = falling(high);
        f.advance(1.0, &StillAir);
        (f.landing.unwrap(), f.damage(), f)
    };
    let (firm, damage, _) = drop(FIRM);
    println!("{:.2} m/s: {:.1} g, {damage:?}", firm.sink, firm.hardest);
    assert!(damage.is_none() && (2.0..4.5).contains(&firm.hardest));
    let (hard, damage, mut f) = drop(4.0);
    println!("{:.2} m/s: {:.1} g, {damage:?}", hard.sink, hard.hardest);
    assert_eq!(damage.map(|d| d.part), Some("main wheel"));
    // Then it slides on its belly and on what is left of the wheel, with the tail still on its own.
    f.advance(60.0, &StillAir);
    let (pitch, loads) = (attitude(&f).2, f.contacts.loads().collect::<Vec<_>>());
    println!(
        "rests with the nose {pitch:.1} degrees up, loads {loads:.0?}, {:.4} m/s",
        f.readings.ground_speed
    );
    // A sound wheel carries nearly all of the weight, and what is left of this one less than a third.
    assert!((-3.0..6.0).contains(&pitch) && loads[0] < 1900.0 && f.readings.ground_speed < 0.05);
}

#[test]
fn lands_across_the_wind() {
    // The most the manual of the Twin II allows: 20 km/h from the side.
    let axes = Frame::at(place(0.0)).axes;
    let wind = move |_: DVec3| axes.x_axis * (20.0 / 3.6);
    let mut f = approaching(40.0, 95.0, &wind);
    Pupil::new((0.5, 0.5)).fly(&mut f, &wind, |f| f.landing.is_some());
    println!("touches {:.1} degrees off its track, drifting {:.1} m/s", attitude(&f).1, moving(&f).x);
    Pupil::new((0.5, 1.0)).fly(&mut f, &wind, |f| stopped(f) || f.readings.ground_speed < 8.0);
    let (_, heading, _) = attitude(&f);
    println!("still {heading:.1} degrees off at walking pace");
    assert!(f.damage().is_none() && heading.abs() < 25.0);
}

#[test]
fn turns_into_the_wind_when_left_alone() {
    let axes = Frame::at(place(0.0)).axes;
    let mut f = standing(SHORT_GRASS);
    f.state.velocity = axes.z_axis * -15.0;
    // From the right.
    f.advance(2.0, &move |_: DVec3| axes.x_axis * -5.0);
    let heading = attitude(&f).1;
    println!("turned {heading:.1} degrees towards the wind");
    assert!((2.0..40.0).contains(&heading));
}

/// At the front or at the back, the wheel takes the nose to the side of the pedal.
#[test]
fn pedals_steer_the_glider() {
    let axes = Frame::at(place(0.0)).axes;
    for id in ["twin3", "ls4", "twin-astir", "discus"] {
        let mut f = Flight::new(glider(id).unwrap(), place(100.0), 0.0, 28.0, &StillAir);
        let p = place(0.0);
        f.stand(p.lat, p.lon, 0.0, Box::new(Plain { height: FIELD, surface: ASPHALT }));
        f.state.velocity = axes.z_axis * -5.0;
        f.controls.rudder = 1.0;
        f.advance(2.0, &StillAir);
        let heading = attitude(&f).1;
        println!("{id} turned {heading:.1} degrees in 2 s");
        assert!(heading > 4.0);
    }
}

#[test]
fn floats_in_ground_effect() {
    // Same glide, close to the ground or far from it: the sink is smaller below a wing's height.
    let sink = |height: f64| {
        let mut f = approaching(height, 90.0, &StillAir);
        f.advance(1.0, &StillAir);
        assert!(!f.contacts.touching());
        -f.readings.total_energy_climb
    };
    let (low, high) = (sink(2.0), sink(400.0));
    println!("loses {low:.2} m/s of height at 2 m, {high:.2} far above");
    assert!(low < 0.8 * high);
}

/// A hillside that rises towards the east by one metre for each metre.
struct Hillside;

impl Ground for Hillside {
    fn height(&self, place: Geodetic, east: f64, _: f64) -> f64 {
        let from = Frame::at(Geodetic::from_degrees(43.8008, 3.7825, FIELD));
        from.to_local(place.to_ecef()).x + east + FIELD
    }

    fn surface(&self, _: Geodetic, _: f64, _: f64) -> Surface {
        SHORT_GRASS
    }
}

#[test]
fn a_wing_tip_can_hit_first() {
    // Flying north along the hillside, low enough for the right wing to reach it.
    let mut f = approaching(7.0, 100.0, &StillAir);
    f.ground = Some(Box::new(Hillside));
    f.advance(1.0, &StillAir);
    let hit = f.damage().map(|d| d.part);
    println!("{hit:?} at {:.1} m", f.readings.clearance);
    assert_eq!(hit, Some("right wing"));
    // Further away, nothing happens.
    let mut f = approaching(25.0, 100.0, &StillAir);
    f.ground = Some(Box::new(Hillside));
    f.advance(1.0, &StillAir);
    assert!(f.damage().is_none() && f.landing.is_none());
}

#[test]
fn trees_and_water_wreck_it() {
    for class in [10, 80] {
        let mut f = approaching(1.0, 80.0, &StillAir);
        f.ground = Some(Box::new(Plain { height: FIELD, surface: Surface::of(class) }));
        f.advance(6.0, &StillAir);
        assert!(f.damage().is_some());
        assert!(f.state.position.is_finite());
    }
}

#[test]
fn a_runway_is_a_strip_between_its_ends() {
    let tiles = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
    let ends = [Geodetic::from_degrees(43.80, 3.78, 0.0), Geodetic::from_degrees(43.80, 3.79, 0.0)];
    let ground = Terrain::new(tiles, vec![Runway { ends, width: 40.0, surface: ASPHALT }]);
    let on = |lat: f64, lon: f64, east: f64, south: f64| {
        ground.surface(Geodetic::from_degrees(lat, lon, 0.0), east, south) == ASPHALT
    };
    assert!(on(43.80, 3.785, 0.0, 0.0) && on(43.80, 3.785, 300.0, 19.0));
    assert!(!on(43.80, 3.785, 0.0, 21.0) && !on(43.80, 3.785, 0.0, -21.0) && !on(43.80, 3.785, 410.0, 0.0));
}

#[test]
fn lowering_the_wheel_lifts_nobody() {
    // Only gliders whose wheel folds can land without it.
    let g = glider("ls4").unwrap();
    assert!(g.wheel_drag.is_some());
    let p = place(0.0);
    let mut f = Flight::new(g, p, 0.0, 30.0, &StillAir);
    f.stand(p.lat, p.lon, 0.0, grass());
    f.controls.wheel_up = true;
    f.advance(10.0, &StillAir);
    let lies = f.readings.height;
    f.controls.wheel_up = false;
    let mut highest = lies;
    for _ in 0..100 {
        f.advance(0.05, &StillAir);
        highest = highest.max(f.readings.height);
    }
    println!("lies {:.2} m above the field, then at most {:.2}", lies - FIELD, highest - FIELD);
    assert!(highest < lies + 0.03 && f.contacts.loads().next() == Some(0.0));
}
