//! Leaves the ground behind a winch and behind an aeroplane, and compares with a published simulation and with the
//! flight manual of the tow plane.

use glam::DVec3;
use soaring_core::air::{Air, StillAir};
use soaring_core::flight::{Flight, GRAVITY, STEP};
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::{Glider, twin_iii};
use soaring_core::gliders::glider;
use soaring_core::ground::{Ground, Plain, SHORT_GRASS};
use soaring_core::hands::{Hands, feet};
use soaring_core::launch::{Launch, Phase, Puller, Why};
use soaring_core::tug::Tug;

const DT: f64 = 1.0 / 60.0;

fn start() -> Geodetic {
    Geodetic::from_degrees(43.8, 3.78, 0.0)
}

fn field() -> Box<dyn Ground> {
    Box::new(Plain { height: 0.0, surface: SHORT_GRASS })
}

fn standing(glider: Glider) -> Flight {
    let place = Geodetic { height: 500.0, ..start() };
    let mut f = Flight::new(glider, place, 0.0, 30.0, &StillAir);
    f.controls = Default::default();
    f.stand(start().lat, start().lon, 0.0, field());
    f
}

fn behind_winch(glider: Glider, away: f64) -> Flight {
    let mut f = standing(glider);
    f.launch = Some(Launch::winch(&f.airframe.glider, start(), 0.0, away, &f.state, field().as_ref()));
    f
}

fn behind_tug(glider: Glider, top: f64) -> Flight {
    let mut f = standing(glider);
    f.launch = Some(Launch::tow(&f.airframe.glider, start(), 0.0, top, &f.state, field().as_ref()));
    f
}

/// Hands that keyboard users have, without any key, for as long as `goes` says.
fn fly(f: &mut Flight, air: &impl Air, seconds: f64, mut goes: impl FnMut(&mut Flight) -> bool) {
    let mut hands = Hands::new(f);
    f.launch.as_mut().unwrap().ready();
    for _ in 0..(seconds / DT) as usize {
        let [right, back] = hands.stick([0.0; 2], f, DT);
        (f.controls.aileron, f.controls.elevator) = (right, back);
        f.controls.rudder = feet(right, f);
        f.advance(DT, air);
        if !goes(f) {
            return;
        }
    }
    panic!("still going after {seconds} s: {:?}", f.readings);
}

fn height(f: &Flight) -> f64 {
    f.readings.clearance
}

/// Santel's reference launch: 1000 m of synthetic cable, no wind, an ASK 21 of 510 kg, the pull from 4000 to 8000 N,
/// no weak link, and a pilot who holds 30 m/s. His glider starts at 18.8 m/s already and climbs to 439 m in 33 s.
#[test]
fn a_winch_launch_is_as_high_as_published() {
    let mut g = glider("ask21").unwrap();
    g = g.loaded(150.0, 0.0);
    println!("mass {:.0} kg", g.mass);
    let mut f = behind_winch(g, 1000.0);
    let Puller::Winch(winch) = &mut f.launch.as_mut().unwrap().puller else { panic!() };
    (winch.first, winch.most, winch.suits) = (4000.0, 8000.0, 30.0);
    f.launch.as_mut().unwrap().link = 10_000.0;
    let mut tightest = 0.0f64;
    let (mut left, mut fastest) = (f64::NAN, 0.0f64);
    let mut next = 0.0;
    fly(&mut f, &StillAir, 90.0, |f| {
        if f.readings.true_airspeed < 18.8 {
            left = f.time;
        }
        let l = f.launch.as_ref().unwrap();
        tightest = tightest.max(l.pull());
        if l.holds() {
            fastest = fastest.max(f.readings.indicated_airspeed);
        }
        if f.time > next {
            next += 2.0;
            println!(
                "{:5.1} s {:?} {:4.0} m, {:3.0} km/h, climbs {:4.1} m/s, pull {:5.0} N, {:.1} g",
                f.time,
                l.phase,
                height(f),
                f.readings.indicated_airspeed * 3.6,
                f.readings.climb,
                l.pull(),
                f.readings.load_factor
            );
        }
        l.holds()
    });
    println!(
        "{:.0} m, {:.0} s after 18.8 m/s, {:?}",
        height(&f),
        f.time - left,
        f.launch.as_ref().unwrap().phase
    );
    assert_eq!(f.launch.as_ref().unwrap().phase, Phase::Free(Why::Hook));
    assert!((height(&f) - 439.0).abs() < 0.12 * 439.0);
    assert!((f.time - left - 33.0).abs() < 6.0);
}

/// The club's winch, for gliders of all weights: neither too slow, nor above the speeds for launching, and never close
/// to the weak link. Afterwards the hands lower the nose in time.
#[test]
fn the_winch_suits_every_glider() {
    for id in ["twin3", "ask21", "ask13", "ka8", "ls4", "asw20", "eta"] {
        let g = glider(id).unwrap();
        let (stall, link) = (g.stall, g.weak_link(true));
        let weight = g.mass * GRAVITY;
        let mut f = behind_winch(g, 900.0);
        let mut speeds = [[f64::MAX, 0.0f64]; 2];
        let (mut top, mut left) = (0.0, None);
        fly(&mut f, &StillAir, 90.0, |f| {
            let free = !f.launch.as_ref().unwrap().holds();
            let speed = f.readings.indicated_airspeed * 3.6;
            if height(f) > 40.0 {
                let of = &mut speeds[free as usize];
                *of = [of[0].min(speed), of[1].max(speed)];
            }
            if !free {
                top = height(f);
            }
            !free || f.time - *left.get_or_insert(f.time) < 10.0
        });
        let l = f.launch.as_ref().unwrap();
        println!(
            "{id:6} {top:3.0} m at {:.0?} km/h, then {:.0?} (stall {stall:.0}), pull {:.2} of the weight, {:.2} of the weak link, {:?}",
            speeds[0],
            speeds[1],
            l.hardest / weight,
            l.hardest / link,
            l.phase
        );
        assert_eq!(l.phase, Phase::Free(Why::Hook));
        assert!((250.0..470.0).contains(&top) && l.hardest < 0.9 * link && f.damage().is_none());
        assert!(speeds[0][0] > 1.2 * stall && speeds[0][1] < 2.0 * stall && speeds[1][0] > 0.95 * stall);
    }
}

/// The nose is far up when the cable breaks. Hands without orders lower it before the glider stalls.
#[test]
fn a_cable_break_leaves_time_to_lower_the_nose() {
    for at in [30.0, 80.0, 150.0, 250.0] {
        let mut f = behind_winch(twin_iii(), 900.0);
        f.launch.as_mut().unwrap().breaks_at = Some(at);
        let mut free = None;
        let (mut slowest, mut lowest) = (f64::MAX, f64::MAX);
        fly(&mut f, &StillAir, 90.0, |f| {
            if f.launch.as_ref().unwrap().phase == Phase::Free(Why::Cable) {
                let since = f.time - *free.get_or_insert(f.time);
                slowest = slowest.min(f.readings.indicated_airspeed * 3.6);
                if since > 2.0 {
                    lowest = lowest.min(height(f));
                }
                return since < 7.0 && height(f) > 8.0;
            }
            true
        });
        println!("broke at {at} m: never below {slowest:.0} km/h, then {lowest:.0} m high");
        assert!(slowest > 60.0 && f.damage().is_none());
    }
}

#[test]
fn a_pilot_who_pulls_too_hard_breaks_the_weak_link() {
    let mut f = behind_winch(twin_iii(), 900.0);
    let Puller::Winch(winch) = &mut f.launch.as_mut().unwrap().puller else { panic!() };
    (winch.most, winch.suits) = (14_000.0, 60.0);
    fly(&mut f, &StillAir, 90.0, |f| f.launch.as_ref().unwrap().holds());
    assert_eq!(f.launch.as_ref().unwrap().phase, Phase::Free(Why::WeakLink));
}

/// Flight manual of the DR 400/180, section 7: at 760 kg, without a glider, 7.2 m/s at 115 km/h. On grass, 225 m of run
/// with a glider of 300 kg and 330 m with one of 600 kg, to reach 1.1 times the stall. The climb with a glider follows
/// from the glide of the glider.
#[test]
fn the_tug_performs_as_its_manual_says() {
    let ground = Plain { height: 0.0, surface: SHORT_GRASS };
    let up = Frame::at(start()).axes.y_axis;
    let mut tug = Tug::new(start(), 0.0, 3000.0, &ground);
    tug.goes = true;
    let mut climbed = None;
    let mut time = 0.0;
    while time < 90.0 {
        tug.step(DVec3::ZERO, &StillAir, &ground, STEP);
        time += STEP;
        if time > 60.0 && climbed.is_none() {
            climbed = Some(Geodetic::from_ecef(tug.position).height);
        }
    }
    let climb = (Geodetic::from_ecef(tug.position).height - climbed.unwrap()) / 30.0;
    let speed = tug.velocity.length() * 3.6;
    println!("alone: {climb:.1} m/s at {speed:.0} km/h, 7.2 at 115 published");
    // Higher up, there is less air than at sea level.
    assert!((5.9..7.5).contains(&climb));

    for (id, people, run) in [("ka8", 100.0, 225.0), ("twin3", 175.0, 330.0)] {
        let g = glider(id).unwrap().loaded(people, 0.0);
        let mass = g.mass;
        let mut f = behind_tug(g, 600.0);
        let from = f.launch.as_ref().unwrap().tug().unwrap().position;
        let (mut rolled, mut off, mut climbs) = (f64::NAN, f64::NAN, (0.0, 0.0));
        fly(&mut f, &StillAir, 240.0, |f| {
            let tug = f.launch.as_ref().unwrap().tug().unwrap();
            let gone = tug.position - from;
            let gone = (gone - up * gone.dot(up)).length();
            if tug.velocity.length() < 1.1 * 87.0 / 3.6 {
                rolled = gone;
            }
            if !tug.flies() {
                off = gone;
            }
            if (200.0..500.0).contains(&height(f)) {
                climbs = (climbs.0 + f.readings.climb, climbs.1 + 1.0);
            }
            height(f) < 500.0
        });
        println!(
            "with {id} of {mass:.0} kg: ran {rolled:.0} m ({run} published), left the ground after {off:.0} m, climbs {:.1} m/s",
            climbs.0 / climbs.1
        );
        assert!((rolled - run).abs() < 0.2 * run);
        assert!((2.8..5.0).contains(&(climbs.0 / climbs.1)));
    }
}

/// Hands without keys stay behind the tug, over its whirls, through its turns and in some wind, until it rocks its wings.
#[test]
fn hands_follow_the_tug() {
    let blows = Frame::at(start()).axes * DVec3::new(5.0, 0.0, 3.0);
    for (id, wind) in
        [("twin3", DVec3::ZERO), ("twin3", blows), ("ls4", blows), ("ka8", DVec3::ZERO), ("eta", DVec3::ZERO)]
    {
        let air = move |place: DVec3| {
            // Less of it near the ground.
            wind * (Geodetic::from_ecef(place).height / 30.0).clamp(0.3, 1.0)
        };
        let mut f = behind_tug(glider(id).unwrap(), 500.0);
        let (mut high, mut wide, mut pulls, mut n) = ([f64::MAX, f64::MIN], 0.0f64, (0.0, 0.0f64), 0.0);
        let mut steepest = 0.0f64;
        fly(&mut f, &air, 260.0, |f| {
            let l = f.launch.as_ref().unwrap();
            assert!(
                l.holds(),
                "{id}: {:?} at {:.0} m, hardest {:.0} of {:.0} N",
                l.phase,
                height(f),
                l.hardest,
                l.link
            );
            let tug = l.tug().unwrap();
            if height(f) > 40.0
                && let Some((past, _)) = tug.past(f.state.position)
            {
                let up = Frame::at(Geodetic::from_ecef(f.state.position)).axes.y_axis;
                let off = f.state.position - past.place;
                high = [high[0].min(off.dot(up)), high[1].max(off.dot(up))];
                wide = wide.max((off - up * off.dot(up)).length());
                pulls = (pulls.0 + l.pull(), pulls.1.max(l.pull()));
                steepest = steepest.max(tug.bank().abs().to_degrees());
                n += 1.0;
            }
            !tug.rocks()
        });
        println!(
            "{id:8} {:.0} s to {:.0} m: {:.1} to {:.1} m over the path, {wide:.1} m aside, pull {:.0} N, at most {:.0}, turns at {steepest:.0} degrees",
            f.time,
            height(&f),
            high[0],
            high[1],
            pulls.0 / n,
            pulls.1
        );
        assert!(high[0] > -4.0 && high[1] < 9.0 && wide < 14.0 && f.damage().is_none());
        // Everybody goes home.
        f.launch.as_mut().unwrap().release();
        let from = height(&f);
        let mut hands = Hands::new(&f);
        while f.launch.is_some() {
            let [right, back] = hands.stick([0.0; 2], &f, DT);
            (f.controls.aileron, f.controls.elevator) = (right, back);
            f.advance(DT, &air);
        }
        assert!(height(&f) < from && f.damage().is_none());
    }
}

/// A glider that climbs far above the tug lifts its tail: the tow pilot lets go.
#[test]
fn the_tug_lets_go_of_a_glider_that_is_too_high() {
    let mut f = behind_tug(twin_iii(), 1000.0);
    let mut hands = Hands::new(&f);
    f.launch.as_mut().unwrap().ready();
    while f.launch.as_ref().unwrap().holds() {
        let pulls = if height(&f) > 100.0 { 1.0 } else { 0.0 };
        let [right, back] = hands.stick([0.0, pulls], &f, DT);
        (f.controls.aileron, f.controls.elevator) = (right, back);
        f.controls.rudder = feet(right, &f);
        f.advance(DT, &StillAir);
        assert!(f.time < 200.0 && f.damage().is_none());
    }
    let why = f.launch.as_ref().unwrap().phase;
    println!("{why:?} at {:.0} m", height(&f));
    assert!(matches!(why, Phase::Free(Why::Tug | Why::WeakLink)));
}

/// On a short field the launch is low, but nothing breaks.
#[test]
fn a_short_cable_still_works() {
    let mut last = 0.0;
    for away in [450.0, 600.0, 800.0, 1000.0] {
        let mut f = behind_winch(twin_iii(), away);
        fly(&mut f, &StillAir, 90.0, |f| f.launch.as_ref().unwrap().holds());
        let l = f.launch.as_ref().unwrap();
        println!("cable of {away:.0} m: {:.0} m high, {:?}", height(&f), l.phase);
        assert!(l.phase == Phase::Free(Why::Hook) && height(&f) > last + 40.0);
        last = height(&f);
    }
}

/// Wind from the north that grows with height as over open grass, m/s at 10 m.
struct HeadWind(f64);

impl Air for HeadWind {
    fn velocity(&self, position: DVec3) -> DVec3 {
        let above = Geodetic::from_ecef(position).height.max(0.1);
        Frame::at(start()).axes * DVec3::Z * self.0 * (above / 10.0).powf(1.0 / 7.0)
    }
}

/// A kite climbs higher in more wind, and so does a glider on its cable.
#[test]
fn a_head_wind_makes_the_launch_higher() {
    let mut last = 0.0;
    for wind in [0.0, 5.0, 10.0, 14.0] {
        let mut f = behind_winch(twin_iii(), 540.0);
        let mut hardest = 0.0f64;
        fly(&mut f, &HeadWind(wind), 90.0, |f| {
            let l = f.launch.as_ref().unwrap();
            hardest = hardest.max(l.pull() / l.link);
            l.holds()
        });
        let l = f.launch.as_ref().unwrap();
        println!(
            "head wind of {:.0} km/h: {:.0} m high after {:.0} s, {hardest:.2} of the weak link, {:?}",
            wind * 3.6,
            height(&f),
            f.time,
            l.phase
        );
        assert!(f.damage().is_none() && l.phase == Phase::Free(Why::Hook) && height(&f) > last + 15.0);
        last = height(&f);
    }
}
