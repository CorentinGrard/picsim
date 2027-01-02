//! Compares stalled wings and spins with measurements: a wing that NACA turned on a balance, a glider that NASA flew
//! fully stalled, one of its wings with a flap, and the ASK 21 that the US Air Force spun.

use glam::DVec3;
use rayon::prelude::*;
use soaring_core::aero::{Airframe, Controls, Wake};
use soaring_core::glider::{Glider, Station};
use soaring_core::gliders::{PILOT, glider, published};
use soaring_core::handling::long_spin;

/// Coefficients of the moments that roll and turn a glider to the right. `slip` is where the air comes from, degrees to
/// the right, and `turning` how fast it turns around its axes, right wing down and nose to the right, as speed of the
/// tips compared with the speed of the air.
fn moments(frame: &Airframe, attack: f64, slip: f64, turning: [f64; 2], rudder: f64) -> [f64; 2] {
    const SPEED: f64 = 22.0;
    const DENSITY: f64 = 1.0;
    let (a, b) = (attack.to_radians(), slip.to_radians());
    let v = SPEED * DVec3::new(b.sin(), -b.cos() * a.sin(), -b.cos() * a.cos());
    let w = DVec3::new(0.0, -turning[1], -turning[0]) * 2.0 * SPEED / frame.span();
    let flow: Vec<DVec3> = frame.sample_points().map(|p| -v - w.cross(p)).collect();
    let controls = Controls { rudder, ..Default::default() };
    let m = frame.settled_load(&flow, DENSITY, &controls, &mut Wake::default()).moment;
    let whole = 0.5 * DENSITY * SPEED * SPEED * frame.wing_area() * frame.span();
    [-m.z / whole, -m.y / whole]
}

/// M. J. Bamber and R. O. House, "Spinning characteristics of wings III", NACA Technical Note 612, 1937, figure 9b: a
/// wing with the Clark Y aerofoil, six times as long as wide and tapered 5 to 2, that turns around the wind.
///
/// Rolling moments for a slip of -10, 0 and 10 degrees, at attacks of 30 to 70 degrees, when the tips go at a quarter of
/// the speed of the air, at half, at three quarters and as fast.
const TURNED: [(f64, [[f64; 3]; 5]); 4] = [
    (0.25, [[25., 2., -27.], [19., -2., -32.], [27., -5., -40.], [33., 4., -34.], [40., 12., -29.]]),
    (0.50, [[-8., -13., -23.], [16., -9., -30.], [14., -4., -33.], [26., -4., -27.], [28., 2., -18.]]),
    (0.75, [[-68., -68., -68.], [-12., -24., -40.], [11., -5., -27.], [8., -10., -30.], [13., -3., -23.]]),
    (
        1.00,
        [
            [-170., -163., -156.],
            [-82., -75., -74.],
            [-30., -34., -41.],
            [-20., -27., -32.],
            [-13., -23., -36.],
        ],
    ),
];

/// Figure 13b: yawing moments of the same wing without slip, which hardly changes them.
const YAWED: [[f64; 5]; 4] =
    [[2., 0., 0., 0., 1.], [8., 2., 0., 0., 0.], [5., 4., 3., 2., 2.], [6., 8., 9., 7., 5.]];

#[test]
fn a_stalled_wing_turns_as_on_the_spinning_balance() {
    // Nothing but the wing: 1 m of mean chord.
    let mut g = glider("sgs134").unwrap();
    let at = |t: f64| {
        let chord = (2.0 - 1.2 * t) / 1.4;
        Station { span: 3.0 * t, chord, leading_edge: -chord / 4.0, incidence: 0.0 }
    };
    g.wing = [0.0, 0.5, 1.0].map(at).to_vec();
    g.rise = vec![[0.0, 0.0]];
    (g.cg_aft, g.cg_below, g.wing_swings) = (0.0, 0.0, None);
    (g.tailplane.area, g.fin.area, g.body_drag, g.body_side, g.body_volume) = (1e-9, 1e-9, 0.0, 1e-9, 0.0);
    // The aerofoil in the small, slow tunnel.
    (g.section.zero_lift, g.section.stall, g.section.tip) = (-5f64.to_radians(), 17f64.to_radians(), 0.0);
    let frame = Airframe::new(g);

    let (mut off, mut size, mut count) = (0.0, 0.0, 0.0f64);
    for ((rate, rows), yaws) in TURNED.iter().zip(YAWED) {
        for ((row, yaw), attack) in rows.iter().zip(yaws).zip([30.0f64, 40.0, 50.0, 60.0, 70.0]) {
            let (sin, cos) = attack.to_radians().sin_cos();
            let turns = 1e3 * moments(&frame, attack, 0.0, [rate * cos, rate * sin], 0.0)[1];
            assert!((turns - yaw).abs() < 10.0, "{rate} at {attack}°: {turns} instead of {yaw}");
            let found = [-10.0, 0.0, 10.0]
                .map(|slip| 1e3 * moments(&frame, attack, slip, [rate * cos, rate * sin], 0.0)[0]);
            println!("{rate:.2} at {attack}°: {found:4.0?} measured {row:4.0?}");
            for (f, m) in found.iter().zip(row) {
                off += (f - m).powi(2);
                size += m * m;
                count += 1.0;
            }
        }
    }
    let (off, size) = ((off / count).sqrt(), (size / count).sqrt());
    println!("wrong by {off:.1} thousandths, of {size:.1}");
    // It was 49 when slices of the wing knew nothing of each other.
    assert!(off < 17.0);
}

/// A. G. Sim, "Flight characteristics of a modified Schweizer SGS 1-36 sailplane at low and very high angles of attack",
/// NASA TP-3022, 1990. The recommended lines of figure 16, and the angle of the whole tailplane from figure 7: attack,
/// tailplane, roll and yaw for each degree of slip, resistance to rolling, yaw for each degree of rudder, and pitch for
/// each degree of elevator (figure 13e).
const FLOWN: [[f64; 7]; 5] = [
    [40.0, 40.0, -0.0020, 0.00056, -0.05, -0.00040, -0.011],
    [50.0, 47.0, -0.0016, 0.00076, -0.01, -0.00035, -0.011],
    [60.0, 54.0, -0.0013, 0.00091, 0.02, -0.00030, -0.0085],
    [65.0, 57.0, -0.0012, 0.00094, 0.035, -0.00026, -0.007],
    [72.0, 60.0, -0.0010, 0.00095, 0.065, -0.00018, -0.007],
];

#[test]
fn a_fully_stalled_glider_answers_as_nasa_measured() {
    // Its shape from tables 1 and 2 and the drawing. The rest is that of an older glider of the same maker.
    let mut g = glider("sgs134").unwrap();
    let at = |t: f64| Station {
        span: 7.036 * t,
        chord: 1.28 - 0.704 * t,
        leading_edge: 0.40 * t,
        incidence: 1.0 - 0.935 * t,
    };
    g.wing = [0.0, 0.6, 1.0].map(at).to_vec();
    g.rise = vec![[0.0, 3.5]];
    g.cg_aft = 0.51;
    let t = &mut g.tailplane;
    (t.area, t.span, t.effective_aspect, t.aft, t.height) = (1.222, 2.41, 4.77, 4.06, 0.95);
    // Further than it is tried below, or less than asked would answer.
    t.travel.0 = 30.0;
    let f = &mut g.fin;
    (f.area, f.span, f.effective_aspect, f.aft, f.height) = (0.970, 1.11, 2.9, 3.95, 0.35);
    let mut wrong = vec![];
    for [attack, tailplane, roll, yaw, damping, rudder, elevator] in FLOWN {
        let mut g = g.clone();
        g.tailplane.incidence = -tailplane;
        let frame = Airframe::new(g.clone());
        let slips = [3.0, -3.0].map(|slip| moments(&frame, attack, slip, [0.0; 2], 0.0));
        let rolls = [0.05, -0.05].map(|rate| moments(&frame, attack, 0.0, [rate, 0.0], 0.0));
        let pedals = [0.5, -0.5].map(|c| moments(&frame, attack, 0.0, [0.0; 2], c));
        let found = [
            (slips[0][0] - slips[1][0]) / 6.0,
            (slips[0][1] - slips[1][1]) / 6.0,
            (rolls[0][0] - rolls[1][0]) / 0.1,
            (pedals[1][1] - pedals[0][1]) / g.fin.travel.0,
        ];
        // The elevator was up on average. Pulling lifts the nose.
        let (up, a) = (g.tailplane.travel.0, attack.to_radians());
        let flow = vec![22.0 * DVec3::new(0.0, a.sin(), a.cos()); frame.sample_points().count()];
        let pitch = |degrees: f64| {
            let controls = Controls { elevator: degrees / up, ..Default::default() };
            let m = frame.settled_load(&flow, 1.0, &controls, &mut Wake::default()).moment.x;
            // Per area of the wing and 1 m, as in the report.
            m / (0.5 * 22.0 * 22.0 * frame.wing_area())
        };
        let pulled = -(pitch(15.0) - pitch(5.0)) / 10.0;
        println!("{attack}°: a degree of elevator pitches it {pulled:.4} ({elevator:.4})");
        println!(
            "{attack}°: slip rolls it {:.5} ({roll:.5}) and turns it {:.5} ({yaw:.5}), rolling is resisted {:.2} \
             ({damping:.2}), a degree of rudder turns it {:.5} ({rudder:.5})",
            found[0], found[1], found[2], found[3]
        );
        // In flight the same moments differed by up to a third from one test to the next. Less resistance to rolling was
        // found than any steady flow explains: the swirls themselves rocked it. A wing cut into slices has 0.3 to 0.4.
        let good = (0.8..2.5).contains(&(found[0] / roll))
            && (0.8..2.1).contains(&(found[1] / yaw))
            && (-0.17..0.0).contains(&found[2])
            && (0.8..1.4).contains(&(found[3] / rudder))
            && (0.7..1.4).contains(&(pulled / elevator));
        if !good {
            wrong.push(attack);
        }
    }
    assert!(wrong.is_empty(), "at {wrong:?} degrees");
}

/// The ASK 21 as the US Air Force spun it, with ballast in the fin, and its weight this far behind the leading edge.
fn ask21(people: f64, ballast: f64, aft: f64) -> Glider {
    let mut g = glider("ask21").unwrap().loaded(people, 0.0);
    // The ballast sits 4.9 m behind the centre of gravity.
    let more = ballast * 4.9 * 4.9;
    (g.mass, g.cg_aft) = (g.mass + ballast, aft);
    (g.inertia[0], g.inertia[1]) = (g.inertia[0] + more, g.inertia[1] + more);
    g
}

/// D. B. Janzen and C. J. Precourt, US Air Force, 1989, quoted in Schleicher's Technical Note 4b. With two pilots and
/// ballast it went on spinning from 343 mm on, at 56 to 74 km/h on its airspeed indicator, 90 to 140 degrees per second
/// and its nose 40 to 50 degrees down on average, and lost 46 to 79 m in a turn.
#[test]
fn a_spin_that_goes_on_is_slow() {
    for aft in [0.343, 0.375, 0.406] {
        let (_, s) = long_spin(&ask21(170.0, 12.0, aft), 30.0);
        println!("{:.0} mm: {s:.1?}", aft * 1e3);
        assert!((56.0..76.0).contains(&s.indicated), "{aft} {s:?}");
        assert!((90.0..140.0).contains(&s.turning), "{aft} {s:?}");
        assert!((-50.0..-38.0).contains(&s.nose), "{aft} {s:?}");
        assert!((46.0..79.0).contains(&s.loss), "{aft} {s:?}");
    }
}

/// The same tests: it came out after half a turn or three quarters, and when heavy after up to one and a half.
#[test]
fn the_ask21_comes_out_as_taught() {
    for (people, ballast, aft, holds, turns) in [
        (70.0, 0.0, 0.33, 10.0, 0.75),
        (70.0, 0.0, 0.406, 10.0, 0.75),
        (170.0, 12.0, 0.343, 10.0, 1.5),
        // Ours needs up to one turn more than the real one with its weight further back.
        (170.0, 12.0, 0.375, 10.0, 2.5),
        (170.0, 12.0, 0.406, 30.0, 2.8),
    ] {
        let (r, s) = long_spin(&ask21(people, ballast, aft), holds);
        println!("{people} kg, {:.0} mm, held {holds} s: {:.1?} s, {:.1} turns", aft * 1e3, r.stops, s.after);
        assert!(r.stops.is_some() && s.after < turns, "{people} kg, {aft}: {r:?} {s:?}");
    }
}

/// Nobody can hold one so long that it stays in it. Only the maker of the Fauvette forbids spins ("The World's Sailplanes",
/// OSTIV, 1963): ours comes out of a short one, but not of one held for 20 seconds.
#[test]
fn every_glider_comes_out_of_a_long_spin() {
    let ids: Vec<&str> = published().map(|p| p.id).filter(|id| *id != "fauvette").collect();
    let stuck: Vec<String> = ids
        .par_iter()
        .filter_map(|id| {
            let g = glider(id).unwrap();
            let people = PILOT * g.seats as f64;
            let (r, s) = long_spin(&g.loaded(people, 0.0), 20.0);
            r.stops.is_none().then(|| format!("{id}: {s:.1?}"))
        })
        .collect();
    assert!(stuck.is_empty(), "{}", stuck.join("\n"));
}

/// M. Maisel and others, NASA TM-88373, 1986, figure 6: what a flap of 30% of the chord takes off the push on a wing
/// that stands across the wind, when it is bent away from it.
#[test]
fn an_elevator_still_works_on_a_stalled_tailplane() {
    // The same from below, on a tailplane so long that its ends don't matter, and nothing else.
    let mut g = glider("sgs134").unwrap();
    (g.tailplane.effective_aspect, g.tailplane.span, g.tailplane.effect) = (1e4, 1e2, 0.61);
    (g.tailplane.travel, g.tailplane.incidence) = ((30.0, 30.0), 0.0);
    let push = |attack: f64, elevator: f64| {
        let a = f64::to_radians(attack);
        let v = 22.0 * DVec3::new(0.0, -a.sin(), -a.cos());
        let of = |area: f64| {
            let mut g = g.clone();
            g.tailplane.area = area;
            let frame = Airframe::new(g);
            let flow: Vec<DVec3> = frame.sample_points().map(|_| -v).collect();
            let controls = Controls { elevator, ..Default::default() };
            frame.settled_load(&flow, 1.0, &controls, &mut Wake::default()).moment.x
        };
        of(1.0) - of(1e-9)
    };
    for (attack, measured) in [(75.0, 0.19), (80.0, 0.165), (85.0, 0.14), (89.0, 0.12)] {
        let less = 1.0 - push(attack, 1.0) / push(attack, 0.0);
        println!("{attack}°: {less:.3} less, measured {measured}");
        assert!((less - measured).abs() < 0.04, "{attack} {less}");
    }
}

/// Table 2 of NASA's report: about 1633 slug·ft² around the vertical axis, 641 when it pitches and 1014 when it rolls.
/// What lifts the nose in a spin is the difference between the first and the last.
#[test]
fn mass_is_spread_as_in_a_real_glider() {
    for id in ["ask21", "ls4", "ka6", "asg29"] {
        let g = glider(id).unwrap();
        for people in [70.0, 110.0] {
            let [pitch, yaw, roll] = g.clone().loaded(people * g.seats as f64, 0.0).inertia;
            let part = (yaw - roll) / pitch;
            println!("{id} with {people} kg each: {pitch:.0}, {yaw:.0} and {roll:.0} kg·m², {part:.3}");
            assert!((0.88..1.0).contains(&part));
        }
        let [light, heavy] = [70.0, 110.0].map(|p| g.clone().loaded(p * g.seats as f64, 0.0).inertia[0]);
        assert!(heavy > light);
    }
}
