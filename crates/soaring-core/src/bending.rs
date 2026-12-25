//! Wings that bend.
//!
//! Each wing is a beam that carries its own weight and the lift. Of all the ways it can swing, two matter to a
//! pilot: both tips up together, and one up while the other goes down. Their shapes follow from how weight and
//! stiffness are spread along the wing (Ritz's method). How stiff the whole is follows from the frequency of the
//! first one, which makers measure on the ground.
//!
//! A gust so lifts the tips first and the pilot a moment later, and the hull swings against the wings. The air
//! calms the swinging, because a wing that goes up meets the air at a smaller angle. Wings also twist, which is
//! left out: it takes ten times higher frequencies, or speeds near the limit.

use crate::glider::Glider;
use glam::{DMat4, DVec4};
use std::f64::consts::TAU;

/// Part of critical damping that comes from the structure alone: 0.24% measured by van Zyl, "Flutter clearance
/// techniques and tools for gliders" (CSIR, Pretoria).
const DAMPING: f64 = 0.0024;
/// Weight of the wing along its span follows this power of its chord, which gives the Twin III its inertia in roll,
/// and stiffness follows the chord and the square of the distance to the tip, for a spar as strained everywhere,
/// except for what is left at the tip. Chosen to give the frequencies measured on the JS1 (see the test).
const WEIGHT_POWER: f64 = 2.0;
const STIFF_POWER: f64 = 1.5;
const STIFF_TIP: f64 = 0.02;
/// Radius of the hull and of the people in it as they turn in roll, metres. Estimated.
const HULL_RADIUS: f64 = 0.3;

/// One way to swing: both tips together, or one against the other.
#[derive(Clone, Copy, Debug)]
pub struct Mode {
    /// Height at a part `u` of the half span, 1 at the tip: u², u³, u⁴ and u⁵ with these factors.
    pub shape: DVec4,
    /// Swinging does not move the centre of gravity, nor turn the glider: the hull goes this far the other way when
    /// both tips rise by 1, or rolls this much, in 1/m, when one does and the other sinks.
    pub hull: f64,
    /// Weight that swings with a tip, kg, and how fast, rad/s.
    pub mass: f64,
    pub rate: f64,
}

impl Mode {
    pub fn height(&self, u: f64) -> f64 {
        let u2 = u * u;
        self.shape.dot(DVec4::new(1.0, u, u2, u2 * u)) * u2
    }

    /// Of the height, for each half span.
    pub fn slope(&self, u: f64) -> f64 {
        let u2 = u * u;
        self.shape.dot(DVec4::new(2.0, 3.0 * u, 4.0 * u2, 5.0 * u2 * u)) * u
    }
}

/// Both ways to swing. None for wings held by a strut, which hardly move.
#[derive(Clone, Copy, Debug)]
pub struct Beam {
    pub together: Mode,
    pub against: Mode,
}

/// How far the tips are from where they would be without any load, metres, how fast they go, and how that changes:
/// together, then one against the other (the right one up).
#[derive(Clone, Copy, Debug, Default)]
pub struct Swing {
    pub at: [f64; 2],
    pub speed: [f64; 2],
    pub pull: [f64; 2],
    /// What the air does along each way, N.
    pub push: [f64; 2],
}

const POINTS: usize = 80;

/// The first `N` ways to swing, from the slowest, with stiffness 1 at the root.
fn modes<const N: usize>(g: &Glider, against: bool) -> [Mode; N] {
    let half = g.wing.last().unwrap().span;
    let chord = |out: f64| {
        let i = g.wing.partition_point(|s| s.span <= out).clamp(1, g.wing.len() - 1);
        let (a, b) = (&g.wing[i - 1], &g.wing[i]);
        a.chord + (b.chord - a.chord) * (out - a.span) / (b.span - a.span)
    };
    let points = || (0..POINTS).map(|i| (i as f64 + 0.5) / POINTS as f64);
    let step = 1.0 / POINTS as f64;
    let whole: f64 = points().map(|u| chord(u * half).powf(WEIGHT_POWER)).sum::<f64>() * step;
    // Tanks reach from the hull to about half of each wing, as in `Glider::loaded`.
    let water = |u: f64| if (0.04..0.52).contains(&u) { g.water / 0.48 } else { 0.0 };
    // Of both wings together, for each half span.
    let weight = |u: f64| g.wing_mass * chord(u * half).powf(WEIGHT_POWER) / whole + water(u);
    let stiff = |u: f64| {
        (chord(u * half) / g.wing[0].chord).powf(STIFF_POWER)
            * (STIFF_TIP + (1.0 - STIFF_TIP) * (1.0 - u).powi(2))
    };
    let heights = |u: f64| DVec4::new(1.0, u, u * u, u * u * u) * u * u;
    let bends = |u: f64| DVec4::new(2.0, 6.0 * u, 12.0 * u * u, 20.0 * u * u * u) / (half * half);
    let outer = |a: DVec4| DMat4::from_cols(a * a.x, a * a.y, a * a.z, a * a.w);
    let (mut mass, mut stiffness, mut lever) = (DMat4::ZERO, DMat4::ZERO, DVec4::ZERO);
    let mut hull = if against { (g.mass - g.wing_mass - g.water) * HULL_RADIUS.powi(2) } else { g.mass };
    for u in points() {
        let (h, w) = (heights(u), weight(u) * step);
        mass += outer(h) * w;
        stiffness += outer(bends(u)) * (2.0 * stiff(u) * step * half);
        lever += h * w * if against { u * half } else { 1.0 };
        if against {
            hull += w * (u * half).powi(2);
        }
    }
    // The whole glider moves or turns the other way.
    let mass = mass - outer(lever) * (1.0 / hull);
    let turn = stiffness.inverse() * mass;
    let mut found: Vec<Mode> = vec![];
    for _ in 0..N {
        let mut x = DVec4::new(1.0, -0.3, 0.2, -0.1);
        let mut soft = 0.0;
        for _ in 0..200 {
            for m in &found {
                x -= m.shape * (m.shape.dot(mass * x) / m.shape.dot(mass * m.shape));
            }
            let next = turn * x;
            soft = next.length() / x.length();
            x = next.normalize();
        }
        let shape = x / x.element_sum();
        let mode = Mode {
            shape,
            hull: lever.dot(shape) / hull,
            mass: shape.dot(mass * shape),
            rate: (1.0 / soft).sqrt(),
        };
        found.push(mode);
    }
    std::array::from_fn(|i| found[i])
}

impl Beam {
    pub fn new(g: &Glider) -> Option<Self> {
        // Measured without water, which must not change how stiff the wing is.
        let dry = Glider { mass: g.mass - g.water, water: 0.0, ..g.clone() };
        let [first] = modes::<1>(&dry, false);
        let scale = TAU * g.wing_swings? / first.rate;
        let of = |against| {
            let [mode] = modes::<1>(g, against);
            Mode { rate: mode.rate * scale, ..mode }
        };
        Some(Self { together: of(false), against: of(true) })
    }

    /// How far the wing is moved up at `x` metres to the right, seen from the centre of gravity, how much it slopes
    /// there, and how fast it goes up.
    pub fn moved(&self, half: f64, x: f64, swing: &Swing) -> [f64; 3] {
        let (u, side) = (x.abs() / half, x.signum());
        let (t, a) = (&self.together, &self.against);
        let height = [t.height(u) - t.hull, side * a.height(u) - a.hull * x];
        let slope = [side * t.slope(u) / half, a.slope(u) / half - a.hull];
        let both = |by: [f64; 2], of: [f64; 2]| by[0] * of[0] + by[1] * of[1];
        [both(height, swing.at), both(slope, swing.at), both(height, swing.speed)]
    }

    /// What is left of the push once the whole glider, on which act this `lift` and this moment in `roll`, has moved.
    fn pulls(&self, swing: &Swing, lift: f64, roll: f64) -> [f64; 2] {
        let (t, a) = (&self.together, &self.against);
        [(swing.push[0] - t.hull * lift) / t.mass, (swing.push[1] - a.hull * roll) / a.mass]
    }

    pub fn step(&self, swing: &mut Swing, lift: f64, roll: f64, dt: f64) {
        let pulls = self.pulls(swing, lift, roll);
        for (i, mode) in [&self.together, &self.against].into_iter().enumerate() {
            let w = mode.rate;
            swing.pull[i] = pulls[i] - 2.0 * DAMPING * w * swing.speed[i] - w * w * swing.at[i];
            swing.speed[i] += swing.pull[i] * dt;
            swing.at[i] += swing.speed[i] * dt;
        }
    }

    /// Goes a part of the way to where the tips stay under a steady load.
    pub fn settle(&self, swing: &mut Swing, lift: f64, roll: f64, part: f64) {
        let pulls = self.pulls(swing, lift, roll);
        for (i, mode) in [&self.together, &self.against].into_iter().enumerate() {
            swing.at[i] += (pulls[i] / mode.rate.powi(2) - swing.at[i]) * part;
            (swing.speed[i], swing.pull[i]) = (0.0, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gliders::glider;

    /// Ground vibration test of the JS1, a glider of 18 m: P. S. Rossouw, "The flutter analysis of the JS1 glider",
    /// North-West University, Potchefstroom, 2007, table 3, second test without water, then with it.
    #[test]
    fn other_frequencies_come_out_as_measured() {
        // Hung empty from springs, with the equipment of the test.
        let js1 = glider("js1").unwrap();
        let g = Glider { mass: js1.empty + 20.0, ..js1 };
        let find = |g: &Glider| {
            let ([a, b], [c, d]) = (modes::<2>(g, false), modes::<2>(g, true));
            [a, b, c, d].map(|m| m.rate)
        };
        let dry = find(&g);
        let wet = find(&Glider { mass: g.mass + 180.0, water: 180.0, ..g.clone() });
        let scale = 2.403 / dry[0];
        let measured = [[2.403, 7.336, 5.201, 12.082], [2.045, 5.952, 3.97, 9.409]];
        for (found, measured) in [dry, wet].iter().zip(measured) {
            let found = found.map(|f| f * scale);
            println!("{found:.2?} Hz, measured {measured:?}");
            for (i, (f, m)) in found.iter().zip(measured).enumerate() {
                // Four terms are few for the second ones, which the flight leaves out.
                let within = if i % 2 == 0 { 0.13 } else { 0.25 };
                assert!((f / m - 1.0).abs() < within);
            }
        }
    }

    /// Tips of gliders in flight and standing, metres, from where they would be without any load.
    #[test]
    fn wings_bend_as_far_as_they_do_in_life() {
        use crate::aero::{Airframe, Wake};
        use crate::flight::trim;
        for (id, from, to) in
            [("twin3", 0.15, 0.6), ("ls4", 0.08, 0.4), ("ash25", 0.5, 1.4), ("ka8", 0.0, 0.2)]
        {
            let frame = Airframe::new(glider(id).unwrap());
            let mut wake = Wake::default();
            let kmh = 1.4 * frame.glider.stall;
            trim(&frame, kmh / 3.6, 1.225, 0.0, &mut wake).expect("glides");
            let tip = wake.swing.at[0];
            // Standing, the ground carries it by the hull.
            let mut standing = Swing::default();
            if let Some(b) = frame.beam() {
                b.settle(&mut standing, frame.glider.mass * crate::flight::GRAVITY, 0.0, 1.0);
            }
            let hz = frame.beam().map_or([0.0; 2], |b| [b.together.rate / TAU, b.against.rate / TAU]);
            println!("{id}: {hz:.1?} Hz, tips at {tip:.2} m in flight, {:.2} m standing", standing.at[0]);
            assert!((from..=to).contains(&tip) && standing.at[0] <= 0.0);
        }
    }

    /// The hull and the wings swing against each other, and the centre of gravity stays where it is.
    #[test]
    fn swinging_moves_nothing_as_a_whole() {
        let g = glider("ash25").unwrap();
        let b = Beam::new(&g).unwrap();
        let mut swing = Swing { at: [0.5, 0.0], ..Default::default() };
        let (mut last, mut crossings, dt) = (0.5, 0, 1.0 / 240.0);
        for _ in 0..2400 {
            b.step(&mut swing, 0.0, 0.0, dt);
            crossings += (swing.at[0] * last < 0.0) as usize;
            last = swing.at[0];
        }
        let hz = crossings as f64 / 20.0;
        println!("{hz:.2} Hz");
        assert!((hz - g.wing_swings.unwrap()).abs() < 0.1);
        let half = g.wing.last().unwrap().span;
        let [tip, slope, _] = b.moved(half, half, &Swing { at: [1.0, 0.0], ..Default::default() });
        assert!((tip - (1.0 - b.together.hull)).abs() < 1e-9 && slope > 0.0);
    }
}
