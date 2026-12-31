//! Test flights that show how a glider handles, flown as Idaflieg has done since Hans Zacher: how fast it rolls,
//! how it stalls, whether it spins and how it comes out.
//!
//! `data/handling.csv` holds what real pilots measured in the same flights.

use crate::air::{Air, SEA_LEVEL_DENSITY, StillAir, density};
use crate::flight::{FELT, Flight};
use crate::geo::Geodetic;
use crate::glider::Glider;
use crate::gliders;
use crate::hands::{Hands, attitude, feet};
use glam::DVec3;

const DT: f64 = 1.0 / 60.0;
/// Full travel of the stick or of the pedals takes this long, seconds (Idaflieg's handbook).
const MOVES: f64 = 0.5;
/// How far the stick or the pedals go in a step.
const STEP: f64 = 2.0 / MOVES * DT;

/// Starts with this indicated airspeed.
fn start(glider: &Glider, kmh: f64, height: f64) -> Flight {
    let place = Geodetic::from_degrees(43.8, 3.78, height);
    let speed = kmh / 3.6 * (SEA_LEVEL_DENSITY / density(height)).sqrt();
    Flight::new(glider.clone(), place, 0.0, speed, &StillAir)
}

/// Seconds from a steady turn with 45 degrees of bank to 45 on the other side, with full aileron and the yaw string
/// kept straight as well as the pedals can. None if it takes more than half a minute.
pub fn reversal(glider: &Glider, kmh: f64) -> Option<f64> {
    const TURNS: f64 = 8.0;
    let mut f = start(glider, kmh, 0.0);
    let mut hands = Hands::new(&f);
    while f.time < TURNS + 30.0 {
        let [[bank, _, _], _] = attitude(&f);
        let turned = f.time > TURNS;
        if turned && bank > 45.0 {
            return Some(f.time - TURNS);
        }
        let key = if bank > -45.0 && !turned { -1.0 } else { 0.0 };
        let [right, back] = hands.stick([key, 0.0], &f, DT);
        let right = if turned { 1.0 } else { right };
        f.controls.aileron += (right - f.controls.aileron).clamp(-STEP, STEP);
        f.controls.rudder += (feet(right, &f) - f.controls.rudder).clamp(-STEP, STEP);
        f.controls.elevator = back;
        f.advance(DT, &StillAir);
    }
    None
}

/// What a stall is like when somebody slows down gently, keeps the wings level as well as they can, then holds the
/// stick fully back for eight seconds.
#[derive(Clone, Copy, Debug)]
pub struct Stall {
    /// Slowest indicated airspeed, km/h.
    pub slowest: f64,
    /// Speed at which it begins to shake, km/h.
    pub warned: f64,
    /// While the stick is held back: largest bank, lowest nose, degrees, and quickest descent, m/s.
    pub bank: f64,
    pub nose: f64,
    pub sink: f64,
}

/// A little more air rises under the right wing: no real glider and no real air are the same on both sides.
fn uneven(f: &Flight) -> impl Air + use<> {
    let (axis, up, middle) = (f.state.attitude * DVec3::X, f.state.attitude * DVec3::Y, f.state.position);
    move |p: DVec3| up * (0.02 * (p - middle).dot(axis)).clamp(-0.15, 0.15)
}

/// Slows down by about one km/h each second. Returns whether it has just stalled: the stick has reached its end, the
/// nose falls although it is pulled, or a wing does.
struct Slowing {
    from: f64,
    last: f64,
    gains: f64,
}

impl Slowing {
    fn new(f: &Flight) -> Self {
        let speed = f.readings.indicated_airspeed * 3.6;
        Self { from: speed, last: speed, gains: 0.0 }
    }

    fn step(&mut self, f: &mut Flight) -> bool {
        let speed = f.readings.indicated_airspeed * 3.6;
        self.gains += ((speed - self.last) / DT - self.gains) * DT / 0.5;
        self.last = speed;
        let late = speed - (self.from - f.time);
        let pull = (0.02 * late + 0.05 * (self.gains + 1.0)).clamp(-0.3, 0.3) * DT;
        f.controls.elevator = (f.controls.elevator + pull).clamp(-0.5, 1.0);
        let [_, [rolling, pitching, _]] = attitude(f);
        f.controls.elevator >= 1.0 || pitching < -4.0 || rolling.abs() > 8.0
    }
}

/// Keeps the wings level and the nose straight, as a pilot does.
fn level(f: &mut Flight) {
    let [[bank, _, _], [rolling, _, turning]] = attitude(f);
    let right = (-0.03 * bank - 0.02 * rolling).clamp(-0.5, 0.5);
    f.controls.aileron = right;
    f.controls.rudder = (feet(right, f) - 0.03 * bank - 0.03 * turning).clamp(-1.0, 1.0);
}

pub fn stall(glider: &Glider) -> Stall {
    const HOLDS: f64 = 8.0;
    let mut f = start(glider, 1.2 * glider.stall, 0.0);
    let mut slowing = Slowing::new(&f);
    let mut r = Stall { slowest: f64::MAX, warned: 0.0, bank: 0.0, nose: 90.0, sink: 0.0 };
    let mut stalled: Option<f64> = None;
    while f.time < 90.0 {
        let [[bank, nose, _], _] = attitude(&f);
        r.slowest = r.slowest.min(f.readings.indicated_airspeed * 3.6);
        if r.warned == 0.0 && f.readings.shaking > FELT {
            r.warned = f.readings.indicated_airspeed * 3.6;
        }
        if let Some(since) = stalled {
            f.controls.elevator = (f.controls.elevator + 0.5 * DT).min(1.0);
            (r.bank, r.nose) = (r.bank.max(bank.abs()), r.nose.min(nose));
            r.sink = r.sink.max(-f.readings.climb);
            if f.time - since > HOLDS {
                break;
            }
        } else if slowing.step(&mut f) {
            stalled = Some(f.time);
        }
        level(&mut f);
        let air = uneven(&f);
        f.advance(DT, &air);
    }
    r
}

/// What happens when somebody makes it spin as the US Air Force did with the ASK 21 (D. B. Janzen and
/// C. J. Precourt, 1989): nose 10 degrees up until it stalls, then full left pedal and the stick fully back. After ten
/// seconds they do as taught: opposite pedal, flaps to neutral if there are any, a short pause, then stick forward until
/// it no longer turns. The flaps are what pilots of such gliders report; not every manual asks for it.
#[derive(Clone, Copy, Debug)]
pub struct Spin {
    /// Turns during ten seconds, and fastest rotation then, degrees per second.
    pub turns: f64,
    pub fastest: f64,
    /// Largest angle of attack during the last five of them, degrees, and indicated airspeed at their end, km/h: slow
    /// in a spin, quick in the spiral dive that some gliders make of it.
    pub attack: f64,
    pub speed: f64,
    /// Seconds from the opposite pedal until it no longer turns. None if it goes on for fifteen more.
    pub stops: Option<f64>,
}

/// How a spin goes on, on average during the last ten seconds before the opposite pedal.
#[derive(Clone, Copy, Debug, Default)]
pub struct Steady {
    /// Angle of attack and nose above the horizon, degrees, indicated airspeed, km/h, and degrees per second.
    pub attack: f64,
    pub nose: f64,
    pub indicated: f64,
    pub turning: f64,
    /// Metres lost in a turn.
    pub loss: f64,
    /// Turns from the opposite pedal until it stops.
    pub after: f64,
}

pub fn spin(glider: &Glider) -> Spin {
    long_spin(glider, 10.0).0
}

/// The same, but held for this many seconds, at least ten.
pub fn long_spin(glider: &Glider, holds: f64) -> (Spin, Steady) {
    // Estimated: the reports don't tell theirs. Lower down, where the air is denser, gliders spin steeper and faster.
    const HEIGHT: f64 = 3000.0;
    let mut steady = Steady::default();
    let mut f = start(glider, 1.2 * glider.stall, HEIGHT);
    let mut r = Spin { turns: 0.0, fastest: 0.0, attack: 0.0, speed: 0.0, stops: None };
    // The published slowest speed may belong to other flaps or another mass.
    let slowest = gliders::slowest(&f.airframe).max(glider.stall);
    let mut stalled: Option<f64> = None;
    while f.time < 85.0 + holds {
        let turning = f.state.rotation.length().to_degrees();
        let towards = |to: f64, now: f64| now + (to - now).clamp(-STEP, STEP);
        // Around the vertical.
        let round = attitude(&f)[1][2].abs();
        let c = &mut f.controls;
        match stalled.map(|since| f.time - since) {
            None => {
                let [[_, nose, _], [_, pitching, _]] = attitude(&f);
                let pull = (0.05 * (10.0 - nose) - 0.05 * pitching).clamp(-0.5, 0.5) * DT;
                f.controls.elevator = (f.controls.elevator + pull).clamp(-0.5, 1.0);
                // Some cannot get as slow as that.
                if f.readings.indicated_airspeed * 3.6 < 1.05 * slowest || f.controls.elevator >= 1.0 {
                    stalled = Some(f.time);
                }
                level(&mut f);
            }
            Some(t) if t < holds => {
                c.elevator = towards(1.0, c.elevator);
                c.rudder = towards(-1.0, c.rudder);
                c.aileron = towards(0.0, c.aileron);
                r.turns += round * DT / 360.0;
                r.fastest = r.fastest.max(turning);
                if t > holds / 2.0 {
                    r.attack = r.attack.max(f.readings.angle_of_attack);
                    r.speed = f.readings.indicated_airspeed * 3.6;
                }
                if t > holds - 10.0 {
                    let part = DT / 10.0;
                    steady.attack += f.readings.angle_of_attack * part;
                    steady.nose += attitude(&f)[0][1] * part;
                    steady.indicated += f.readings.indicated_airspeed * 3.6 * part;
                    steady.turning += round * part;
                    steady.loss -= f.readings.climb * DT;
                }
            }
            Some(t) if t < holds + 15.0 => {
                steady.after += round * DT / 360.0;
                c.rudder = towards(1.0, c.rudder);
                c.flaps = c.flaps.min(0.0);
                if t > holds + 1.0 {
                    // Quickly past the middle, then on as long as it turns.
                    let further = (c.elevator - 0.35 * DT).max(-1.0);
                    c.elevator = if c.elevator > -0.3 { towards(-0.3, c.elevator) } else { further };
                }
                if round < 15.0 && f.readings.angle_of_attack < 8.0 {
                    r.stops = Some(t - holds);
                    break;
                }
                // Some fly on in a spiral dive instead of spinning. That takes the ailerons too: section 3.6 of the
                // DG-500's manual, for example.
                if steady.attack < 10.0 {
                    level(&mut f);
                }
            }
            Some(_) => break,
        }
        let air = uneven(&f);
        f.advance(DT, &air);
    }
    steady.loss /= steady.turning * 10.0 / 360.0;
    (r, steady)
}
