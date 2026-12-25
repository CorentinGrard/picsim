//! Students of different talent take each lesson, with the keys that players have.

use glam::DVec3;
use soaring_core::air::{Air, StillAir};
use soaring_core::fields::country;
use soaring_core::flight::Flight;
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::Glider;
use soaring_core::gliders::{glider, slowest};
use soaring_core::ground::{Ground, Plain, SHORT_GRASS, Surface};
use soaring_core::hands::{Hands, feet};
use soaring_core::launch::Launch;
use soaring_core::lessons::{Coach, LESSONS, Runway, State};

const DT: f64 = 1.0 / 60.0;

fn field() -> Box<Plain> {
    Box::new(Plain { height: 100.0, surface: SHORT_GRASS })
}

/// 900 m long, towards the north.
fn runway() -> Runway {
    let end = |north: f64| Geodetic::from_degrees(43.8 + north / 111_110.0, 3.78, 0.0);
    Runway { ends: [end(0.0), end(900.0)], width: 40.0 }
}

/// Metres north of the start of the runway, and above it.
fn flying(g: Glider, north: f64, height: f64) -> Flight {
    let speed = 1.43 * g.stall / 3.6;
    let place = Geodetic::from_degrees(43.8 + north / 111_110.0, 3.78, 100.0 + height);
    let mut f = Flight::new(g, place, 0.0, speed, &StillAir);
    f.ground = Some(field());
    f.controls.wheel_up = false;
    f
}

fn standing(g: Glider) -> Flight {
    let mut f = flying(g, 8.0, 300.0);
    let start = Geodetic::from_degrees(43.8, 3.78, 0.0);
    f.stand(start.lat + 8.0 / 6.37e6, start.lon, 0.0, field());
    f.controls = Default::default();
    f
}

fn bank_and_nose(f: &Flight) -> [f64; 2] {
    let place = Geodetic::from_ecef(f.state.position);
    let axes = Frame::at(place).axes.transpose() * glam::DMat3::from_quat(f.state.attitude);
    [(-axes.x_axis.y).atan2(axes.y_axis.y).to_degrees(), (-axes.z_axis.y).asin().to_degrees()]
}

/// Which arrow key moves something from here to there.
fn key(now: f64, wanted: f64, near: f64) -> f64 {
    if now < wanted - near {
        1.0
    } else if now > wanted + near {
        -1.0
    } else {
        0.0
    }
}

/// `student` looks at the glider and at what the coach says, and presses keys: to the right, and nose up.
fn take(
    id: &str,
    mut f: Flight,
    air: &impl Air,
    minutes: f64,
    mut student: impl FnMut(&mut Flight, &Coach) -> [f64; 2],
) -> Coach {
    let mut coach = Coach::new(id, &f, Some(runway())).unwrap();
    let mut hands = Hands::new(&f);
    let mut said = Vec::new();
    for _ in 0..(minutes * 60.0 / DT) as usize {
        let keys = student(&mut f, &coach);
        let [right, back] = hands.stick(keys, &f, DT);
        (f.controls.aileron, f.controls.elevator) = (right, back);
        f.controls.rudder = feet(right, &f);
        f.advance(DT, air);
        coach.follow(&f, DT);
        if let Some(words) = coach.says().first().filter(|w| Some(&w.words) != said.last()) {
            said.push(words.words);
        }
        if coach.state != State::Flying {
            break;
        }
    }
    println!(
        "{id}: {:?} after {:.0} s at {:.0} m, {:?}",
        coach.state,
        f.time,
        f.readings.clearance,
        f.damage()
    );
    said.iter().for_each(|w| println!("   \"{w}\""));
    for m in &coach.marks {
        println!(
            "   {} {}: {} {:.1?}  {}",
            if m.good { "+" } else { "-" },
            m.what,
            m.found.words,
            m.found.numbers,
            m.advice
        );
    }
    // Words and numbers must fit together.
    for said in coach.says().iter().chain(coach.marks.iter().map(|m| &m.found)) {
        let places = said.words.replace("%%", "").matches('%').count();
        assert_eq!(places, said.numbers.len(), "{}", said.words);
        assert!(said.numbers.iter().all(|n| n.is_finite()), "{said:?}");
    }
    coach
}

/// Keeps a speed, km/h, with the nose, as pilots do: looks at the needle and at where it goes.
struct Nose {
    last: f64,
    trend: f64,
}

impl Nose {
    fn new() -> Self {
        Self { last: f64::NAN, trend: 0.0 }
    }

    fn keep(&mut self, f: &Flight, wanted: f64) -> f64 {
        let speed = f.readings.indicated_airspeed * 3.6;
        if self.last.is_nan() {
            self.last = speed;
        }
        self.trend += ((speed - self.last) / DT - self.trend) * DT / 0.5;
        self.last = speed;
        // Where the speed will be in some seconds, against where it should be. Too fast: nose up.
        key(wanted, speed + 5.0 * self.trend, 2.5)
    }
}

fn wanted(coach: &Coach, i: usize) -> f64 {
    coach.says()[0].numbers.get(i).copied().unwrap_or(90.0)
}

fn good(coach: &Coach) -> usize {
    coach.marks.iter().filter(|m| m.good).count()
}

#[test]
fn a_steady_pilot_holds_the_speeds_and_a_wild_one_is_told() {
    for id in ["twin3", "ka8", "ls4"] {
        let mut nose = Nose::new();
        let coach = take("speed", flying(glider(id).unwrap(), 0.0, 900.0), &StillAir, 6.0, |f, c| {
            [key(bank_and_nose(f)[0], 0.0, 1.0), nose.keep(f, wanted(c, 0))]
        });
        assert_eq!(coach.state, State::Passed);
        assert!(good(&coach) >= 4, "{id}");
    }
    let coach = take("speed", flying(glider("twin3").unwrap(), 0.0, 900.0), &StillAir, 2.0, |f, _| {
        [0.0, if (f.time / 6.0) as i32 % 2 == 0 { 1.0 } else { -1.0 }]
    });
    assert_ne!(coach.state, State::Passed);
}

#[test]
fn turns_are_judged_by_their_bank() {
    for (off, fine) in [(0.0, true), (8.0, false)] {
        let mut nose = Nose::new();
        let coach = take("turns", flying(glider("twin3").unwrap(), 0.0, 900.0), &StillAir, 6.0, |f, c| {
            let said = c.says()[0].clone();
            let turning = said.words.contains("circle");
            let bank = if !turning {
                0.0
            } else if said.words.contains("left") {
                -said.numbers[0] - off
            } else {
                said.numbers[0] + off
            };
            let speed = if turning { said.numbers[1] } else { said.numbers[0] };
            [key(bank_and_nose(f)[0], bank, 1.5), nose.keep(f, speed)]
        });
        assert_eq!(coach.state, State::Passed);
        let banks: Vec<bool> =
            coach.marks.iter().filter(|m| m.what == "Bank in the turn").map(|m| m.good).collect();
        assert_eq!(banks, [fine; 3]);
    }
}

#[test]
fn a_stall_is_seen_and_so_is_a_good_recovery() {
    for id in ["twin3", "ls4", "ka8"] {
        let mut nose = Nose::new();
        let f = flying(glider(id).unwrap(), 0.0, 900.0);
        let slow = slowest(&f.airframe);
        let coach = take("stall", f, &StillAir, 6.0, |f, c| {
            let [bank, angle] = bank_and_nose(f);
            let level = key(bank, 0.0, 2.0);
            match c.says()[0].words {
                w if w.starts_with("Fly") => [level, nose.keep(f, wanted(c, 0))],
                // Without letting go of the key, or the hands would lower the nose in time.
                w if w.starts_with("Wings") => [level, 1.0],
                _ if f.readings.indicated_airspeed * 3.6 < 1.3 * slow => [0.0, key(angle, -10.0, 1.0)],
                _ => [level, key(angle, -2.0, 1.0)],
            }
        });
        assert_eq!(coach.state, State::Passed, "{id}");
        let lost: Vec<f64> =
            coach.marks.iter().filter(|m| m.what == "Height lost").map(|m| m.found.numbers[0]).collect();
        assert!(lost.len() == 2 && lost.iter().all(|l| (10.0..80.0).contains(l)), "{id}: {lost:?}");
    }
    // Too low: the coach stops it.
    let coach =
        take("stall", flying(glider("twin3").unwrap(), 0.0, 200.0), &StillAir, 3.0, |_, _| [0.0, 1.0]);
    assert!(matches!(coach.state, State::Failed(_)));
}

#[test]
fn circles_in_a_thermal_are_counted() {
    // Lift of 2.5 m/s, 250 m wide, 300 m to the right of the way.
    let core = Frame::at(Geodetic::from_degrees(43.803, 3.7812, 1000.0));
    let thermal = |position: DVec3| {
        let l = core.to_local(position);
        core.axes.y_axis * 3.0 * (-(l.x * l.x + l.z * l.z) / 160.0f64.powi(2)).exp()
    };
    let mut nose = Nose::new();
    let coach = take("thermal", flying(glider("ls4").unwrap(), 0.0, 600.0), &thermal, 10.0, |f, _| {
        let l = core.to_local(f.state.position);
        // From beside it on.
        let circles = l.z < 0.0 || bank_and_nose(f)[0] > 10.0;
        [key(bank_and_nose(f)[0], if circles { 32.0 } else { 0.0 }, 1.5), nose.keep(f, 88.0)]
    });
    assert_eq!(coach.state, State::Passed);
    assert_eq!(good(&coach), coach.marks.len());
}

#[test]
fn both_launches_can_be_learnt() {
    for id in ["twin3", "ls4", "ka8"] {
        let mut f = standing(glider(id).unwrap());
        let start = Geodetic { height: 100.0, ..Geodetic::from_ecef(f.state.position) };
        f.launch = Some(Launch::winch(&f.airframe.glider, start, 0.0, 850.0, &f.state, field().as_ref()));
        f.launch.as_mut().unwrap().ready();
        let mut nose = Nose::new();
        let coach = take("winch", f, &StillAir, 4.0, |f, c| {
            if c.says()[0].words.starts_with("Fly") {
                [key(bank_and_nose(f)[0], 0.0, 1.0), nose.keep(f, wanted(c, 0))]
            } else {
                [0.0; 2]
            }
        });
        assert_eq!((coach.state, good(&coach)), (State::Passed, coach.marks.len()), "{id}");

        let mut f = standing(glider(id).unwrap());
        f.launch = Some(Launch::tow(&f.airframe.glider, start, 0.0, 500.0, &f.state, field().as_ref()));
        f.launch.as_mut().unwrap().ready();
        let mut nose = Nose::new();
        let coach = take("tow", f, &StillAir, 8.0, |f, c| {
            if let Some(launch) = &mut f.launch
                && launch.tug().is_some_and(|t| t.rocks())
            {
                launch.release();
            }
            if c.says()[0].words.starts_with("Fly") {
                [key(bank_and_nose(f)[0], 0.0, 1.0), nose.keep(f, wanted(c, 0))]
            } else {
                [0.0; 2]
            }
        });
        assert_eq!((coach.state, good(&coach)), (State::Passed, coach.marks.len()), "{id}");
    }
    // Somebody who pulls the handle at once has learnt nothing.
    let mut f = standing(glider("twin3").unwrap());
    let start = Geodetic { height: 100.0, ..Geodetic::from_ecef(f.state.position) };
    f.launch = Some(Launch::winch(&f.airframe.glider, start, 0.0, 850.0, &f.state, field().as_ref()));
    f.launch.as_mut().unwrap().ready();
    let coach = take("winch", f, &StillAir, 2.0, |f, _| {
        if f.readings.clearance > 20.0
            && let Some(l) = &mut f.launch
        {
            l.release()
        }
        [0.0; 2]
    });
    assert!(matches!(coach.state, State::Failed(_)));
}

/// Comes down on a path of 1 in 10 to a point on the runway, then rounds out.
fn lands(f: &mut Flight, nose: &mut Nose, aim: f64, speed: f64) -> [f64; 2] {
    let from = Frame::at(runway().ends[0]);
    let past = -from.to_local(f.state.position).z;
    let height = f.readings.clearance;
    let [bank, angle] = bank_and_nose(f);
    let level = key(bank, 0.0, 1.0);
    if height > 9.0 {
        let path = (aim - past) / 10.0 + 6.0;
        f.controls.airbrakes = ((height - path) / 15.0 + 0.4).clamp(0.0, 1.0);
        // Lower down, a steady nose matters more than the last km/h.
        [level, if height > 25.0 { nose.keep(f, speed) } else { key(angle, -5.0, 1.0) }]
    } else if f.landing.is_none() {
        f.controls.airbrakes = 0.4;
        // Sinks less and less.
        let sinks = -f.readings.climb;
        [level, if sinks > 0.25 + height / 4.0 && angle < 7.0 { 1.0 } else { 0.0 }]
    } else {
        f.controls.airbrakes = 1.0;
        [level, 0.0]
    }
}

#[test]
fn landings_are_judged_by_their_place_and_their_sink() {
    for id in ["twin3", "ls4", "ka8"] {
        let g = glider(id).unwrap();
        let speed = 1.4 * g.stall * (g.most / g.mass).sqrt();
        let mut nose = Nose::new();
        let coach = take("circuit", flying(g.clone(), -900.0, 100.0), &StillAir, 5.0, |f, _| {
            lands(f, &mut nose, 60.0, speed)
        });
        assert_eq!((coach.state, good(&coach)), (State::Passed, coach.marks.len()), "{id}");
        // Far down the runway.
        let mut nose = Nose::new();
        let coach = take("circuit", flying(g, -400.0, 100.0), &StillAir, 5.0, |f, _| {
            lands(f, &mut nose, 560.0, speed)
        });
        let place = coach.marks.iter().find(|m| m.what == "Place of the touchdown").unwrap();
        assert!(!place.good && place.advice.starts_with("Too far"), "{id}");
    }
}

#[test]
fn a_broken_cable_is_survived_and_judged() {
    for (id, breaks_at) in [("twin3", 40.0), ("twin3", 90.0), ("ls4", 60.0)] {
        let mut f = standing(glider(id).unwrap());
        let start = Geodetic { height: 100.0, ..Geodetic::from_ecef(f.state.position) };
        let mut launch = Launch::winch(&f.airframe.glider, start, 0.0, 850.0, &f.state, field().as_ref());
        launch.breaks_at = Some(breaks_at);
        launch.ready();
        f.launch = Some(launch);
        let mut nose = Nose::new();
        let speed = 1.45 * f.airframe.glider.stall;
        let coach = take("break", f, &StillAir, 4.0, |f, c| {
            if c.says()[0].words.starts_with("Land") { lands(f, &mut nose, 700.0, speed) } else { [0.0; 2] }
        });
        assert_eq!(coach.state, State::Passed, "{id} {breaks_at}");
        assert!(coach.marks[0].good && coach.marks[1].good);
    }
}

#[test]
fn a_field_is_not_a_runway() {
    let g = glider("ls4").unwrap();
    let speed = 1.4 * g.stall * (g.most / g.mass).sqrt();
    let mut nose = Nose::new();
    // Wind of 4 m/s from the south, from behind.
    let wind = |position: DVec3| Frame::at(Geodetic::from_ecef(position)).axes * DVec3::new(0.0, 0.0, -4.0);
    let coach = take("field", flying(g, -900.0, 100.0), &wind, 5.0, |f, _| lands(f, &mut nose, 100.0, speed));
    assert_eq!(coach.state, State::Passed);
    assert!(coach.marks.iter().all(|m| m.what != "Middle of the runway"));
    assert!(coach.marks.iter().any(|m| m.what == "Against the wind" && !m.good));
    // Every lesson has its own name.
    let mut ids: Vec<_> = LESSONS.iter().map(|l| l.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), LESSONS.len());
}

/// Woods, with a square of grass 2 km wide around each of these places, metres east and north of home.
struct Clearings(Vec<[f64; 2]>);

const HOME: [f64; 2] = [43.8, 3.78];

impl Ground for Clearings {
    fn height(&self, _: Geodetic, _: f64, _: f64) -> f64 {
        100.0
    }

    fn surface(&self, place: Geodetic, east: f64, south: f64) -> Surface {
        let l = Frame::at(Geodetic::from_degrees(HOME[0], HOME[1], 0.0)).to_local(place.to_ecef());
        let inside = |c: &[f64; 2]| (l.x + east - c[0]).abs().max((-l.z - south - c[1]).abs()) < 1_000.0;
        if self.0.iter().any(inside) { SHORT_GRASS } else { Surface::of(10) }
    }
}

#[test]
fn open_country_is_found_away_from_airfields() {
    let home = Geodetic::from_degrees(HOME[0], HOME[1], 0.0);
    let ground = Clearings(vec![[0.0, 0.0], [8_000.0, 0.0], [0.0, -8_000.0]]);
    let find = |airfields: &[Geodetic], knows: bool| country(&ground, |_| knows, home, airfields, 0.7);
    let far = |place: Geodetic, c: [f64; 2]| {
        let l = Frame::at(home).to_local(place.to_ecef());
        (l.x - c[0]).hypot(-l.z - c[1])
    };
    let airfield = |c: [f64; 2]| Geodetic::from_ecef(Frame::at(home).to_ecef(DVec3::new(c[0], 0.0, -c[1])));
    // The one in the east has an airfield.
    let found = find(&[home, airfield([8_000.0, 0.0])], true).unwrap();
    assert!(far(found, [0.0, -8_000.0]) < 1_000.0);
    assert!(find(&[airfield([8_000.0, 0.0]), airfield([0.0, -8_000.0])], true).is_none());
    assert!(find(&[], false).is_none());
}
