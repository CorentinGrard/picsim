//! The yaw string: a piece of wool stuck to the canopy by one end, which the air pulls along.
//!
//! It is a chain of points. The air pushes on each piece as on a thin cylinder, far more across it than along it,
//! and the glass keeps it outside. So it streams in flight, trembles a little, and sinks onto the glass when there
//! is hardly any wind.

use glam::{DMat3, DVec2, DVec3};

/// Points of the chain, the first of them held by the tape.
pub const POINTS: usize = 13;

/// Usual lengths are 10 to 15 cm.
const LENGTH: f64 = 0.13;
const LINK: f64 = LENGTH / (POINTS - 1) as f64;
/// Of knitting wool, metres and kg for each metre.
pub const RADIUS: f64 = 0.0015;
const MASS: f64 = 0.0005;
/// Drag coefficients of a cylinder across the wind (Hoerner 1965, at such small sizes), and of a hairy one along it,
/// which is estimated.
const ACROSS: f64 = 1.1;
const ALONG: f64 = 0.04;
/// Air that goes round a canopy turns more than the glider slips. Estimated: strings are known to exaggerate.
const EXAGGERATION: f64 = 1.5;
/// Thickness of the slowed, turbulent air on the glass, metres: 0.37 x / Re^0.2, 1.5 m behind the nose. In it the wind
/// follows the seventh root of the height.
const LAYER: f64 = 0.029;
/// Its swirls near the glass, compared with the wind outside: across, off the glass, along (Klebanoff 1955).
const SWIRLS: DVec3 = DVec3::new(0.06, 0.04, 0.10);
/// Links that one swirl, about as long as the layer is thick, moves together.
const TOGETHER: usize = 3;
/// Between wool and glass. Estimated.
const FRICTION: f64 = 0.4;
/// How fast wool straightens again after a bend, and how fast its fibres calm each other, 1/s. Estimated.
const STIFFNESS: f64 = 20.0;
const RUBBING: f64 = 60.0;
/// Shorter steps, because it is so light.
const PARTS: usize = 4;

/// Positions are in the axes of the tape: right, off the glass, towards the rear along the glass.
#[derive(Clone, Debug)]
pub struct Yarn {
    /// The tape, from the centre of gravity, and its axes, in those of the glider.
    place: DVec3,
    axes: DMat3,
    /// How much the glass curves away, across and along, 1/m.
    bulge: DVec2,
    points: [DVec3; POINTS],
    speeds: [DVec3; POINTS],
    dice: u64,
}

impl Yarn {
    pub fn new(place: DVec3, axes: DMat3, bulge: DVec2) -> Self {
        let mut yarn = Self {
            place,
            axes,
            bulge,
            points: std::array::from_fn(|i| DVec3::new(0.0, 0.0, i as f64 * LINK)),
            speeds: [DVec3::ZERO; POINTS],
            dice: 1,
        };
        for i in 0..POINTS {
            yarn.points[i].y = yarn.glass(yarn.points[i]);
        }
        yarn
    }

    /// In the axes of the tape.
    pub fn points(&self) -> &[DVec3; POINTS] {
        &self.points
    }

    /// Lowest that a point can go there.
    fn glass(&self, p: DVec3) -> f64 {
        RADIUS - 0.5 * (self.bulge.x * p.x * p.x + self.bulge.y * p.z * p.z)
    }

    /// About normally distributed, with a spread of 1.
    fn chance(&mut self) -> f64 {
        let mut sum = 0.0;
        for _ in 0..3 {
            self.dice ^= self.dice << 13;
            self.dice ^= self.dice >> 7;
            self.dice ^= self.dice << 17;
            sum += (self.dice >> 32) as f64 / (1u64 << 32) as f64 - 0.5;
        }
        2.0 * sum
    }

    /// `flow` is the air's velocity relative to the centre of gravity, `rotation` the turn rate, and `felt` what the
    /// pilot feels, m/s², all in the glider's axes.
    pub fn step(&mut self, flow: DVec3, rotation: DVec3, felt: DVec3, density: f64, dt: f64) {
        let mut wind = self.axes.transpose() * (flow - rotation.cross(self.place));
        // It follows the glass.
        wind.y = 0.0;
        wind.x *= EXAGGERATION;
        let fast = wind.length();
        let weight = self.axes.transpose() * -felt;
        // Swirls pass faster than steps follow each other, so each step has its own, and part of them averages out.
        let swirl = LAYER / fast.max(0.1);
        let shake = SWIRLS * fast * (2.0 * swirl / (2.0 * swirl + dt)).sqrt();
        let mut swirls = [DVec3::ZERO; (POINTS - 1) / TOGETHER + 2];
        for s in &mut swirls {
            *s = shake * DVec3::new(self.chance(), self.chance(), self.chance());
        }
        for _ in 0..PARTS {
            self.move_on(wind, &swirls, weight, density, dt / PARTS as f64);
        }
    }

    fn move_on(&mut self, wind: DVec3, swirls: &[DVec3], weight: DVec3, density: f64, dt: f64) {
        let forward = wind.normalize_or(DVec3::Z);
        let side = DVec3::Y.cross(forward);
        let before = self.points;
        for i in 1..POINTS {
            let above = (self.points[i].y - self.glass(self.points[i])).max(0.0) + RADIUS;
            let slowed = (above / LAYER).min(1.0).powf(1.0 / 7.0);
            let (k, part) = (i / TOGETHER, (i % TOGETHER) as f64 / TOGETHER as f64);
            let s = swirls[k].lerp(swirls[k + 1], part);
            let air = wind * slowed + side * s.x + DVec3::Y * s.y + forward * s.z;
            let next = self.points[(i + 1).min(POINTS - 1)];
            let along = (next - self.points[i - 1]).normalize_or(DVec3::Z);
            let push = air - self.speeds[i];
            let (length, square) = (along * push.dot(along), push - along * push.dot(along));
            // The part of the way to the speed of the air covered in this step, however short that is.
            let half = density * RADIUS / MASS * dt;
            let reached = |k: f64, of: DVec3| of * (1.0 - (-half * k * of.length()).exp());
            self.speeds[i] += reached(ACROSS, square) + reached(ALONG * std::f64::consts::PI, length);
            self.speeds[i] += weight * dt;
            self.points[i] += self.speeds[i] * dt;
        }
        let straight = 1.0 - (-STIFFNESS * dt).exp();
        for _ in 0..8 {
            for i in 1..POINTS {
                let link = self.points[i] - self.points[i - 1];
                let off = link * (1.0 - LINK / link.length().max(1e-9));
                // The first point is stuck.
                let share = if i == 1 { 0.0 } else { 0.5 };
                self.points[i - 1] += off * share;
                self.points[i] -= off * (1.0 - share);
            }
        }
        for i in 0..POINTS - 1 {
            // Towards the middle of its neighbours. Under the tape it is straight.
            let last = if i == 0 { self.points[0] - DVec3::Z * LINK } else { self.points[i - 1] };
            let bend = ((last + self.points[i + 1]) / 2.0 - self.points[i]) * straight;
            if i > 0 {
                self.points[i] += bend;
                self.points[i - 1] -= if i > 1 { bend / 2.0 } else { DVec3::ZERO };
            }
            self.points[i + 1] -= bend / 2.0;
        }
        for i in 1..POINTS {
            let lowest = self.glass(self.points[i]);
            let deep = lowest - self.points[i].y;
            if deep > 0.0 {
                self.points[i].y = lowest;
                // Pressed by its weight and by the wind, it slides less easily.
                let moved = (self.points[i] - before[i]) * DVec3::new(1.0, 0.0, 1.0);
                let held = (FRICTION * deep / moved.length().max(1e-9)).min(1.0);
                self.points[i] -= moved * held;
            }
            self.speeds[i] = (self.points[i] - before[i]) / dt;
        }
        // Fibres that rub against each other calm neighbours that move differently.
        let rubbed = 1.0 - (-RUBBING * dt).exp();
        for i in 1..POINTS - 1 {
            let same = (self.speeds[i] - self.speeds[i + 1]) / 2.0 * rubbed;
            self.speeds[i] -= same;
            self.speeds[i + 1] += same;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight::{GRAVITY, STEP};

    fn yarn() -> Yarn {
        Yarn::new(DVec3::new(0.0, 0.6, -1.6), DMat3::IDENTITY, DVec2::new(2.5, 0.6))
    }

    /// Mean angle of the string to the axis of the glider, degrees to the right, and how much it changes, over
    /// some seconds.
    fn angle(yarn: &mut Yarn, flow: DVec3, rotation: DVec3) -> (f64, f64) {
        let (mut sum, mut squares, mut count) = (0.0, 0.0, 0.0);
        for i in 0..960 {
            yarn.step(flow, rotation, DVec3::Y * GRAVITY, 1.2, STEP);
            for (i, p) in yarn.points.iter().enumerate() {
                assert!(p.is_finite() && p.y >= yarn.glass(*p) - 2e-3, "point {i} is in the glass");
                if i > 0 {
                    let link = p.distance(yarn.points[i - 1]);
                    assert!((link / LINK - 1.0).abs() < 0.12, "link {i} is {link} m long");
                }
            }
            if i >= 240 {
                let end = yarn.points[POINTS - 1];
                let a = end.x.atan2(end.z).to_degrees();
                (sum, squares, count) = (sum + a, squares + a * a, count + 1.0);
            }
        }
        let mean = sum / count;
        (mean, (squares / count - mean * mean).max(0.0).sqrt())
    }

    #[test]
    fn it_shows_where_the_air_comes_from() {
        for slip in [-20.0f64, -5.0, 0.0, 5.0, 20.0] {
            // As in `Readings`: positive when the air comes from the right, and so goes to the left.
            let (sin, cos) = slip.to_radians().sin_cos();
            let (mean, shake) = angle(&mut yarn(), DVec3::new(-sin, 0.03, cos) * 27.0, DVec3::ZERO);
            let expected = -(EXAGGERATION * sin / cos).atan().to_degrees();
            println!("slip {slip}: {mean:.1}, expected {expected:.1}, trembles by {shake:.2} degrees");
            assert!((mean - expected).abs() < 1.5);
            assert!((0.3..4.0).contains(&shake));
        }
    }

    /// It is ahead of the centre of gravity, which a turn to the right moves to the right.
    #[test]
    fn a_turn_moves_it_too() {
        let (mean, _) = angle(&mut yarn(), DVec3::Z * 27.0, DVec3::new(0.0, -0.4, 0.0));
        let expected = -(EXAGGERATION * 0.4 * 1.6 / 27.0f64).atan().to_degrees();
        println!("{mean:.2}, expected {expected:.2}");
        assert!((mean - expected).abs() < 0.8);
    }

    #[test]
    fn without_wind_it_rests_on_the_glass() {
        let mut yarn = yarn();
        angle(&mut yarn, DVec3::new(-3.0, 0.0, 27.0), DVec3::ZERO);
        let (_, shake) = angle(&mut yarn, DVec3::ZERO, DVec3::ZERO);
        let off = yarn.points.iter().map(|p| p.y - yarn.glass(*p)).fold(0.0, f64::max);
        println!("moves by {shake:.3} degrees, {:.1} mm off the glass", 1000.0 * off);
        assert!(shake < 0.2 && off < 0.002);
    }

    /// Upside down without wind, it hangs away from the glass.
    #[test]
    fn it_hangs_when_the_glider_is_upside_down() {
        let mut yarn = yarn();
        for _ in 0..960 {
            yarn.step(DVec3::ZERO, DVec3::ZERO, DVec3::NEG_Y * GRAVITY, 1.2, STEP);
        }
        println!("{:.3}", yarn.points[POINTS - 1]);
        assert!(yarn.points[POINTS - 1].y > 0.9 * (LENGTH - 2.0 * LINK));
    }
}
