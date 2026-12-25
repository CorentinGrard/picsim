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
use crate::launch::{Launch, Phase, Puller};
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
/// Behind a winch or an aeroplane, hands go on by themselves this long after the last key, seconds.
const RESUMES: f64 = 2.0;
/// How far above the path of the tug they stay, metres: over the whirls that its wing leaves there.
const OVER: f64 = 2.0;
/// Nose in the climb behind a winch, and the most, degrees; how fast it rises, degrees per second.
const CLIMBS: (f64, f64) = (43.0, 52.0);
const ROTATES: f64 = 8.0;
/// Nose in a glide at a usual speed, degrees.
const GLIDES: f64 = -2.0;
/// A nose this high is there on purpose, degrees.
const RAISED: f64 = 8.0;
/// Close to the ground, slowing down is how one lands, metres.
const LANDING: f64 = 8.0;

/// Bank to the right, nose above the horizon, and nose to the right of the way it goes over the ground,
/// in degrees; then how fast each changes, in degrees per second.
pub(crate) fn attitude(flight: &Flight) -> [[f64; 3]; 2] {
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
    /// Since the last key, seconds.
    idle: f64,
    /// A cable held the glider last time.
    launched: bool,
    /// The nose is down to get speed again after that.
    recovers: bool,
    /// Angle of attack, averaged, degrees.
    attack: f64,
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
            idle: RESUMES,
            launched: false,
            recovers: false,
            attack: flight.readings.angle_of_attack,
        }
    }

    /// Bank and nose to hold behind a tug or a winch.
    fn follow(&mut self, launch: &Launch, flight: &Flight, dt: f64) {
        let s = &flight.state;
        let place = Geodetic::from_ecef(s.position);
        let up = Frame::at(place).axes.y_axis;
        let speed = flight.readings.true_airspeed.max(15.0);
        self.lower = 0.0;
        match &launch.puller {
            Puller::Tug(tug) => {
                let ahead = (s.velocity - up * s.velocity.dot(up)).normalize_or(s.attitude * DVec3::NEG_Z);
                let right = ahead.cross(up);
                // Long wings roll slowly: they start earlier, and correct less at once.
                let quick = (18.0 / flight.airframe.span()).min(1.0);
                let sooner = s.position + s.velocity * (0.5 / quick);
                // Low, until the tug flies too. Then along its path, in the same turns.
                let (off, drifts, bank, climb) = match tug.past(s.position).filter(|_| tug.flies()) {
                    Some((past, _)) => {
                        let (off, drifts) = (s.position - past.place, s.velocity - past.velocity);
                        let high = (OVER - off.dot(up)).clamp(-5.0, 5.0);
                        let bank = tug.past(sooner).map_or(past.bank, |(p, _)| p.bank);
                        (off.dot(right), drifts.dot(right), bank, past.velocity.dot(up) + 0.35 * high)
                    }
                    None => {
                        let off = s.position - tug.position;
                        let course = tug.velocity.normalize_or(ahead).cross(up);
                        (
                            off.dot(course),
                            s.velocity.dot(course),
                            0.0,
                            0.5 * (1.5 - flight.readings.clearance),
                        )
                    }
                };
                let back = (-0.22 * quick * quick * off - 0.85 * quick * drifts) / GRAVITY;
                self.bank = (bank + back.clamp(-0.35, 0.35)).to_degrees();
                let path = ((climb - flight.wind().y) / speed).clamp(-0.2, 0.25).asin().to_degrees();
                let wanted = (path + self.attack).clamp(NOSE.0, NOSE.1);
                self.nose += (wanted - self.nose).clamp(-12.0 * dt, 12.0 * dt);
            }
            Puller::Winch(winch) => {
                self.bank = 0.0;
                // The nose holds the speed: up when it is too fast. Lower near the ground, and over the winch.
                let line = s.position - winch.place;
                let angle = line.dot(up).atan2((line - up * line.dot(up)).length()).to_degrees();
                let most = CLIMBS.1.min(15.0 + 1.2 * flight.readings.clearance.max(0.0))
                    * ((80.0 - angle) / 32.0).clamp(0.05, 1.0);
                // Little and gently, or the pilot and the driver would chase each other.
                let wanted = (CLIMBS.0 + 0.4 * (speed - winch.suits)).clamp(-5.0, most);
                self.nose += ((wanted - self.nose) / 1.2).clamp(-2.0 * ROTATES, ROTATES) * dt;
            }
        }
    }

    /// Where to put the stick, to the right and back, from -1 to 1. `keys` are -1, 0 or 1 for each
    /// direction, and `dt` is the time since the last call, in seconds.
    pub fn stick(&mut self, keys: [f64; 2], flight: &Flight, dt: f64) -> [f64; 2] {
        let ([bank, nose, _], [rolling, pitching, _]) = attitude(flight).into();
        let speed = airspeed(flight);
        // Controls bite in proportion to speed.
        let bite = (1.0 / pace(flight)).min(1.5);
        self.attack += (flight.readings.angle_of_attack - self.attack) * (dt / 0.8).min(1.0);
        self.idle = if keys == [0.0; 2] { self.idle + dt } else { 0.0 };
        let launch = flight.launch.as_ref().filter(|l| l.holds());
        if launch.is_none() && std::mem::take(&mut self.launched) && self.nose > 5.0 {
            // Nothing pulls any more: the nose goes down at once, or the speed would.
            (self.nose, self.recovers) = (-10.0, true);
        }
        self.recovers &= launch.is_none() && keys == [0.0; 2];
        if self.recovers && nose < GLIDES + 4.0 && speed > 1.2 * self.edge.slowest {
            // Fast enough again.
            (self.nose, self.recovers) = (GLIDES, false);
        }
        if let Some(launch) = launch {
            self.launched = true;
            if on_ground(flight) {
                // Wings level and the stick near the middle, until it flies.
                (self.bank, self.nose, self.back) = (0.0, nose, 0.0);
                let fast = (speed / self.edge.slowest).min(1.0);
                // A little nose up, then more, or some gliders would stay on their wheel.
                let up = 3.0 + 25.0 * (speed / self.edge.slowest - 1.05).clamp(0.0, 0.3);
                // A tail that rolls on the ground keeps the glider straight, until the rudder is able to.
                let tail = flight.airframe.glider.stance() > 0.03 && fast < 0.75;
                let back = match launch.phase {
                    Phase::Goes if tail => 0.5,
                    Phase::Goes => 0.05 * (up - nose) * fast,
                    _ => 0.0,
                };
                let right = -0.06 * bank - 0.03 * rolling;
                return [right.clamp(-1.0, 1.0), (back - 0.04 * pitching).clamp(-0.4, 0.5)];
            }
            if self.idle > RESUMES {
                self.follow(launch, flight, dt);
            }
        }
        let highest = if launch.is_some() { CLIMBS.1 } else { NOSE.1 };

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
            self.nose = wanted.clamp(nose - LEASH[1], nose + LEASH[1]).clamp(NOSE.0, highest);
        } else if flight.readings.clearance > LANDING && launch.is_none() {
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
        // Whoever keeps raising a nose that is high may stall it. Otherwise it goes down before that: a hand that
        // pulls at once after a stall, or in a steep turn, would only stall it again.
        // A nose that falls by itself is a stall: pulling would keep it there.
        let lifting = (1.0 + spare / 3.0).clamp(0.0, 1.0);
        let furthest = self.edge.back + turn * lifting + spare * if spare > 0.0 { 0.12 } else { 0.25 }
            - 0.05 * pitching.max(0.0);
        if (keys[1] <= 0.0 || nose < RAISED) && flight.readings.clearance > LANDING && back > furthest {
            back = furthest;
            self.back = self.back.min(self.edge.back);
            self.lower = self.lower.max(self.nose - nose);
        }
        // Without its cable, a glider that climbs steeply needs a firm push.
        let push = if self.recovers { 0.8 } else { 0.6 };
        [right, back.clamp(-push, 1.0)]
    }
}

/// How far the nose points to the right of the far end of the cable, degrees.
fn pulled_aside(launch: &Launch, flight: &Flight) -> Option<f64> {
    if !launch.holds() {
        return None;
    }
    let s = &flight.state;
    let to = s.attitude.inverse() * (*launch.cable.places().last()? - s.position);
    Some(-to.x.atan2(-to.z).to_degrees())
}

/// Where to put the pedals, from -1 to 1, right positive, when nobody has any.
///
/// In the air they keep the yaw string straight. Ailerons pull the nose the wrong way in proportion to
/// lift coefficient, so turning needs less pedal when flying faster. On the ground they keep the nose
/// where the glider goes.
pub fn feet(aileron: f64, flight: &Flight) -> f64 {
    let pedal = if on_ground(flight) {
        let ([_, _, off], [_, _, turning]) = attitude(flight).into();
        // Behind a cable, to where it pulls.
        let off = flight.launch.as_ref().and_then(|l| pulled_aside(l, flight)).unwrap_or(off);
        // The rudder bites with the square of speed.
        let bite = (0.4 / pace(flight).powi(2)).min(1.0);
        if flight.readings.ground_speed < 2.0 { 0.0 } else { bite * (-0.08 * off - 0.08 * turning) }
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
