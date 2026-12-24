//! Hands and feet for people without a stick or pedals.
//!
//! A key is pressed or not, but a glider needs small, continuous movements. So keys only say where the
//! wings and the nose should go, and these hands move the stick to bring them there and keep them
//! there, as a trained pilot does without thinking. They have the same controls as anybody: the flight
//! model knows nothing about them.
//!
//! Gains were chosen by flying `tests/hands.rs`.

use crate::aero::{Controls, Wake};
use crate::air::SEA_LEVEL_DENSITY;
use crate::flight::{Flight, GRAVITY, trim_with};
use crate::geo::{Frame, Geodetic};
use glam::DVec3;

/// How fast held keys move the wings and the nose, degrees per second, and how far, degrees. The wings
/// cannot roll much faster.
const TURNING: [f64; 2] = [22.0, 6.0];
const STEEPEST: f64 = 60.0;
const NOSE: (f64, f64) = (-35.0, 25.0);
/// Hands never ask for more than this beyond where the glider is, degrees, or it would go on after
/// the key is released.
const LEASH: [f64; 2] = [6.0, 2.5];
/// Below this bank, a released key means wings level, degrees.
const LEVEL: f64 = 2.0;
/// Speeds that hands without orders avoid, compared with the slowest and the never-exceed speeds.
const SLOW: f64 = 1.18;
const FAST: f64 = 0.85;
/// Without an order to pull, hands keep the angle of attack of a straight glide at this many times the
/// slowest speed, or less. In a turn, the same angle comes at a higher speed. The margin is for the lower
/// wing: when it goes down, it meets the air at a steeper angle than the fuselage.
const EDGE: f64 = 1.12;
/// Close to the ground, slowing down is how one lands, metres.
const LANDING: f64 = 8.0;

/// Bank to the right, nose above the horizon, and nose to the right of the way it goes over the ground,
/// in degrees; then how fast each changes, in degrees per second.
fn attitude(flight: &Flight) -> [[f64; 3]; 2] {
    let s = &flight.state;
    let back = Frame::at(Geodetic::from_ecef(s.position)).axes.transpose();
    let of = |v: DVec3| back * (s.attitude * v);
    let (right, nose, turning) = (of(DVec3::X), of(DVec3::NEG_Z), of(s.rotation));
    let level = nose.cross(DVec3::Y).normalize_or(right);
    let bank = (-right.y).atan2(right.dot(level));
    let going = back * s.velocity;
    let off = (going.x * -nose.z + going.z * nose.x).atan2(going.x * nose.x + going.z * nose.z);
    let rates = [turning.dot(nose), turning.dot(level), -turning.y];
    [[bank, nose.y.clamp(-1.0, 1.0).asin(), -off], rates].map(|v| v.map(f64::to_degrees))
}

fn airspeed(flight: &Flight) -> f64 {
    flight.readings.indicated_airspeed * 3.6
}

/// Airspeed compared with the usual one for this glider: 100 km/h for the Twin III, on which gains were chosen.
fn pace(flight: &Flight) -> f64 {
    airspeed(flight).max(20.0) / (1.43 * flight.airframe.glider.stall)
}

fn on_ground(flight: &Flight) -> bool {
    flight.contacts.touching()
}

/// Hands on the stick, and what they are trying to hold.
#[derive(Clone, Debug)]
pub struct Hands {
    bank: f64,
    nose: f64,
    /// Nose lowered, or raised if negative, to stay away from the stall or from the speed limit.
    lower: f64,
    held: [bool; 2],
    /// Stick held back on average, learnt from what was needed so far.
    back: f64,
    /// The same, and airspeed in km/h, when the wheels touched.
    touched: Option<(f64, f64)>,
    edge: Edge,
    /// Flaps last time.
    flaps: f64,
}

/// Where the stall begins, with some flaps.
#[derive(Clone, Copy, Debug, Default)]
struct Edge {
    flaps: f64,
    /// Slowest straight glide, km/h. The published speed is for one position of the flaps, and the
    /// simulated wing may stall a little earlier.
    slowest: f64,
    /// Largest angle of attack to use, degrees, and the stick that holds it in a straight glide.
    attack: f64,
    back: f64,
}

impl Edge {
    fn of(flight: &Flight) -> Self {
        let (g, c) = (&flight.airframe.glider, &flight.controls);
        let held = Controls { flaps: c.flaps, wheel_up: c.wheel_up, ..Default::default() };
        // Lift grows with the square of speed, so the greatest lift at any speed tells the slowest.
        let frame = &flight.airframe;
        let mut wake = Wake::default();
        let speed = g.stall / 3.6;
        let greatest = (0..17)
            .map(|i| {
                let angle = (i as f64).to_radians();
                let flow = DVec3::new(0.0, angle.sin(), angle.cos()) * speed;
                frame
                    .settled_load(&vec![flow; frame.sample_count()], SEA_LEVEL_DENSITY, &held, &mut wake)
                    .force
                    .y
            })
            .fold(1.0, f64::max);
        let slowest = g.stall * (g.mass * GRAVITY / greatest).sqrt();
        let glide = trim_with(frame, EDGE * slowest / 3.6, SEA_LEVEL_DENSITY, held, &mut wake);
        let Some(glide) = glide else {
            return Self { flaps: c.flaps, slowest, attack: 90.0, back: 1.0 };
        };
        let up = |lever: f64, (up, down): (f64, f64)| lever * if lever > 0.0 { up } else { down };
        let angle = up(glide.trim, g.trim_travel) - up(c.trim, g.trim_travel);
        let travel = g.tailplane.travel;
        let back = angle / if angle > 0.0 { travel.0 } else { travel.1 };
        Self { flaps: c.flaps, slowest, attack: glide.angle_of_attack.to_degrees(), back }
    }
}

impl Hands {
    /// Takes the stick, and keeps the glider as it is.
    pub fn new(flight: &Flight) -> Self {
        let [[bank, nose, _], _] = attitude(flight);
        let bank = if bank.abs() < LEVEL { 0.0 } else { bank };
        Self {
            bank,
            nose,
            lower: 0.0,
            held: [false; 2],
            back: flight.controls.elevator,
            touched: None,
            edge: Edge::of(flight),
            flaps: flight.controls.flaps,
        }
    }

    /// Where to put the stick, to the right and back, from -1 to 1. `keys` are -1, 0 or 1 for each
    /// direction, and `dt` is the time since the last call, in seconds.
    pub fn stick(&mut self, keys: [f64; 2], flight: &Flight, dt: f64) -> [f64; 2] {
        let ([bank, nose, _], [rolling, pitching, _]) = attitude(flight).into();
        let speed = airspeed(flight);
        // Controls bite in proportion to speed.
        let bite = (1.0 / pace(flight)).min(1.5);

        let mut rolls = keys[0];
        if keys[0] != 0.0 {
            let wanted = self.bank + keys[0] * TURNING[0] * dt;
            // A steep turn needs speed first.
            let lift = (EDGE * self.edge.slowest / speed.max(1.0)).powi(2);
            let steepest =
                lift.min(1.0).acos().to_degrees().clamp(20.0, STEEPEST).max(bank.abs().min(STEEPEST));
            self.bank = wanted.clamp(bank - LEASH[0], bank + LEASH[0]).clamp(-steepest, steepest);
            if self.bank * keys[0] >= steepest {
                rolls = 0.0;
            }
        } else if self.held[0] && self.bank.abs() < LEVEL {
            self.bank = 0.0;
        }
        if keys[1] != 0.0 {
            if !self.held[1] {
                (self.nose, self.lower) = (self.nose - self.lower, 0.0);
            }
            let wanted = self.nose + keys[1] * TURNING[1] * dt;
            self.nose = wanted.clamp(nose - LEASH[1], nose + LEASH[1]).clamp(NOSE.0, NOSE.1);
        } else if flight.readings.clearance > LANDING {
            // Steep turns stall sooner. Gusts don't count, or it would circle too fast in rough air.
            let fast = FAST * flight.airframe.glider.never_exceed;
            let turning = 1.0 / self.bank.abs().max(bank.abs()).min(STEEPEST).to_radians().cos();
            let slow = SLOW * self.edge.slowest * turning.sqrt();
            // Quick to react, slow to forget.
            let forget = 1.0 + 0.5 * (self.lower.abs() - 8.0).max(0.0);
            let change = |missing: f64| (0.5 * missing).clamp(-forget, 4.0) * dt;
            self.lower = if self.lower < 0.0 || speed > fast {
                (self.lower - change(speed - fast)).min(0.0)
            } else {
                (self.lower + change(slow - speed)).max(0.0)
            };
        }
        self.held = keys.map(|k| k != 0.0);
        // Once the flaps have stopped moving.
        if flight.controls.flaps != self.edge.flaps && flight.controls.flaps == self.flaps {
            self.edge = Edge::of(flight);
        }
        self.flaps = flight.controls.flaps;

        if on_ground(flight) {
            // Wings level, and the stick comes back as the speed goes.
            self.bank = 0.0;
            let (back, touch) = *self.touched.get_or_insert((self.back, speed));
            self.back = (back + 0.012 * (touch - speed) + 0.2 * keys[1]).clamp(-0.2, 0.7);
            self.nose = nose;
            let right = 0.06 * (self.bank - bank) - 0.03 * rolling;
            return [right.clamp(-1.0, 1.0), self.back];
        }
        self.touched = None;

        // Moves with the key, then corrects what is left.
        let right = 0.04 * rolls * TURNING[0] + 0.16 * (self.bank - bank) - 0.04 * rolling;
        // Close to the stall, a lowered aileron stalls its wing, which then drops instead of rising.
        let spare = self.edge.attack - flight.readings.angle_of_attack;
        let most = (0.45 + 0.12 * spare).clamp(0.25, 0.9);
        let right = (right * bite).clamp(-most, most);
        let error = self.nose - self.lower - nose;
        self.back = (self.back + 0.10 * error * bite * dt).clamp(-0.5, 0.8);
        // A turn needs more lift, so more stick.
        let turn = 0.5 * (1.0 / bank.to_radians().cos().max(0.4) - 1.0);
        let move_nose = 0.05 * keys[1] * TURNING[1] + 0.12 * error - 0.05 * pitching;
        let mut back = self.back + turn + move_nose * bite;
        // Whoever holds the key may stall it. Otherwise the nose goes down before that.
        // A nose that falls by itself is a stall: pulling would keep it there.
        let lifting = (1.0 + spare / 3.0).clamp(0.0, 1.0);
        let furthest = self.edge.back + turn * lifting + spare * if spare > 0.0 { 0.12 } else { 0.25 }
            - 0.05 * pitching.max(0.0);
        if keys[1] <= 0.0 && flight.readings.clearance > LANDING && back > furthest {
            back = furthest;
            self.back = self.back.min(self.edge.back);
            self.lower = self.lower.max(self.nose - nose);
        }
        [right, back.clamp(-0.6, 1.0)]
    }
}

/// Where to put the pedals, from -1 to 1, right positive, when nobody has any.
///
/// In the air they keep the yaw string straight. Ailerons pull the nose the wrong way in proportion to
/// lift coefficient, so turning needs less pedal when flying faster. On the ground they keep the nose
/// where the glider goes.
pub fn feet(aileron: f64, flight: &Flight) -> f64 {
    let pedal = if on_ground(flight) {
        let ([_, _, off], [_, _, turning]) = attitude(flight).into();
        if flight.readings.ground_speed < 2.0 { 0.0 } else { -0.08 * off - 0.05 * turning }
    } else {
        let slower = 1.0 / pace(flight).max(0.6);
        0.55 * slower * slower * aileron + 0.05 * flight.readings.sideslip
    };
    pedal.clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::air::StillAir;
    use crate::glider::twin_iii;
    use glam::DQuat;

    #[test]
    fn attitude_has_the_right_signs() {
        let start = Geodetic::from_degrees(43.8, 3.8, 500.0);
        let mut f = Flight::new(twin_iii(), start, 1.0, 28.0, &StillAir);
        let [[bank, nose, off], _] = attitude(&f);
        assert!(bank.abs() < 1e-6 && nose.abs() < 10.0 && off.abs() < 1e-3, "{bank} {nose} {off}");
        let level = f.state.attitude;
        // About the glider's own axes: x right, y up, z aft.
        for (axis, which) in [(DVec3::NEG_Z, 0), (DVec3::X, 1), (DVec3::NEG_Y, 2)] {
            f.state.attitude = level * DQuat::from_axis_angle(axis, 0.1);
            f.state.rotation = axis * 0.2;
            let [angles, rates] = attitude(&f);
            let before = [bank, nose, off][which];
            assert!((angles[which] - before - 5.73).abs() < 0.3, "{which}: {angles:?}");
            assert!((rates[which] - 11.46).abs() < 0.4, "{which}: {rates:?}");
        }
    }
}
