//! Hands and feet for people without a stick or pedals.
//!
//! A key is pressed or not, but a glider needs small, continuous movements. So keys only say where the
//! wings and the nose should go, and these hands move the stick to bring them there and keep them
//! there, as a trained pilot does without thinking. They have the same controls as anybody: the flight
//! model knows nothing about them.
//!
//! Gains were chosen by flying `tests/hands.rs`.

use crate::flight::Flight;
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
/// Speeds, km/h, that hands without orders avoid: too close to the stall, too close to the limit.
const SLOW: f64 = 80.0;
const FAST: f64 = 220.0;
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
}

impl Hands {
    /// Takes the stick, and keeps the glider as it is.
    pub fn new(flight: &Flight) -> Self {
        let [[bank, nose, _], _] = attitude(flight);
        let bank = if bank.abs() < LEVEL { 0.0 } else { bank };
        Self { bank, nose, lower: 0.0, held: [false; 2], back: flight.controls.elevator, touched: None }
    }

    /// Where to put the stick, to the right and back, from -1 to 1. `keys` are -1, 0 or 1 for each
    /// direction, and `dt` is the time since the last call, in seconds.
    pub fn stick(&mut self, keys: [f64; 2], flight: &Flight, dt: f64) -> [f64; 2] {
        let ([bank, nose, _], [rolling, pitching, _]) = attitude(flight).into();
        let speed = airspeed(flight);
        // Controls bite in proportion to speed.
        let bite = (100.0 / speed.max(60.0)).min(1.5);

        if keys[0] != 0.0 {
            let wanted = self.bank + keys[0] * TURNING[0] * dt;
            self.bank = wanted.clamp(bank - LEASH[0], bank + LEASH[0]).clamp(-STEEPEST, STEEPEST);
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
            // Steep turns stall sooner.
            let slow = SLOW * flight.readings.load_factor.max(1.0).sqrt();
            // Quick to react, slow to forget.
            let change = |missing: f64| (0.5 * missing).clamp(-1.0, 4.0) * dt;
            self.lower = if self.lower < 0.0 || speed > FAST {
                (self.lower - change(speed - FAST)).min(0.0)
            } else {
                (self.lower + change(slow - speed)).max(0.0)
            };
        }
        self.held = keys.map(|k| k != 0.0);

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
        let right = 0.04 * keys[0] * TURNING[0] + 0.16 * (self.bank - bank) - 0.04 * rolling;
        let right = right * bite;
        let error = self.nose - self.lower - nose;
        self.back = (self.back + 0.10 * error * bite * dt).clamp(-0.5, 0.8);
        // A turn needs more lift, so more stick.
        let turn = 0.5 * (1.0 / bank.to_radians().cos().max(0.4) - 1.0);
        let move_nose = 0.05 * keys[1] * TURNING[1] + 0.12 * error - 0.05 * pitching;
        let back = self.back + turn + move_nose * bite;
        [right.clamp(-0.9, 0.9), back.clamp(-0.6, 1.0)]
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
        let slower = 100.0 / airspeed(flight).max(60.0);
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
