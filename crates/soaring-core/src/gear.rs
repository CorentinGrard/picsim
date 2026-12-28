//! Where the glider touches the ground: wheels, wing tips and hull.
//!
//! Each contact is a spring with a damper, square to the ground. Along the ground, a tyre is a
//! second spring that the rolling keeps unwinding: it gives the side force of a tyre that points a
//! little away from where it goes, and holds the glider still once it has stopped (the "single
//! contact point" model, H. B. Pacejka, "Tire and Vehicle Dynamics"). Bouncing, swinging into the
//! wind, wing drop and ground loops all follow from that.

use crate::aero::Load;
use crate::ground::Surface;
use glam::{DMat3, DVec3};

/// A wheel, in the glider's axes: metres above the datum and aft of it.
#[derive(Clone, Copy, Debug)]
pub struct Wheel {
    pub name: &'static str,
    /// Middle of the wheel.
    pub height: f64,
    pub aft: f64,
    pub radius: f64,
    /// Tyre and suspension together, N/m and N·s/m.
    pub stiffness: f64,
    pub damping: f64,
    /// Load that breaks it, N.
    pub strength: f64,
    /// Angle it turns to the right with the right pedal, degrees. Negative behind the glider.
    pub steering: f64,
    /// Largest braking force for each newton it carries, on a surface that can hold it.
    pub brake: f64,
}

/// A part that can only scrape.
#[derive(Clone, Copy, Debug)]
pub struct Skid {
    pub name: &'static str,
    /// Right, up and aft of the datum, metres.
    pub at: [f64; 3],
    pub strength: f64,
}

/// Side force of a tyre per radian of slip, for each newton it carries. Usual for small tyres.
const CORNERING: f64 = 6.0;
/// Distance a tyre rolls before its side force settles, metres. About its radius and a half.
const RELAXATION: f64 = 0.35;
/// Stiffness and damping of the hull and wing tips on the ground, N/m and N·s/m. Estimated.
const HULL: (f64, f64) = (25_000.0, 900.0);
/// Friction of the hull, compared with that of a tyre.
const SCRAPES: f64 = 0.9;
/// Part of its force that a crushed hull still has when it springs back, faster than so many m/s. Estimated: wrecks
/// hardly bounce.
const CRUSHED: (f64, f64) = (0.1, 0.3);

/// How one contact stands.
#[derive(Clone, Copy, Debug, Default)]
struct Touch {
    /// Stretch along the ground, metres: forwards and to the right.
    stretch: [f64; 2],
    /// Force square to the ground, N.
    load: f64,
    /// It was pressed harder than it can bear, now or before, or went too fast over something.
    crushed: bool,
}

impl Touch {
    /// Force of the ground on a part of the hull, if it touches it there.
    fn scrape(&mut self, at: DVec3, strength: f64, m: &Motion, dt: f64) -> Option<DVec3> {
        let (clearance, up) = m.above(at);
        if clearance >= 0.0 {
            *self = Self { crushed: self.crushed, ..Self::default() };
            return None;
        }
        let v = m.velocity_at(at);
        let leaving = v.dot(up);
        let mut load = (-HULL.0 * clearance - HULL.1 * leaving).max(0.0);
        self.crushed |= load > strength;
        if self.crushed && leaving > 0.0 {
            load *= CRUSHED.0 + (1.0 - CRUSHED.0) * (-leaving / CRUSHED.1).exp();
        }
        let surface = (m.surface)(at.x, at.z);
        // Sticks until the friction gives way, in any direction. Axes: east and south enough here.
        let most = load * (SCRAPES * surface.grip) / HULL.0;
        let stretch = DVec3::new(self.stretch[0] + v.x * dt, 0.0, self.stretch[1] + v.z * dt);
        let slides = stretch.length() > most;
        let stretch = stretch.clamp_length_max(most);
        self.stretch = [stretch.x, stretch.z];
        self.load = load;
        let along = v - up * leaving;
        let damped = if slides { DVec3::ZERO } else { along * (0.5 * HULL.1) };
        Some(up * load - stretch * HULL.0 - damped)
    }
}

/// What broke, and against what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Damage {
    pub part: &'static str,
    pub on: &'static str,
}

/// All the contacts of a glider.
#[derive(Clone, Debug, Default)]
pub struct Contacts {
    touches: Vec<Touch>,
    /// The first wheel is in, whatever the lever says.
    inside: bool,
    pub damage: Option<Damage>,
}

/// The glider's motion near the ground, in local axes: x east, y up, z south.
pub struct Motion<'a> {
    /// Turns body axes into local ones.
    pub attitude: DMat3,
    pub velocity: DVec3,
    /// Turn rate, local axes, rad/s.
    pub rotation: DVec3,
    /// Middle of gravity above sea level, metres.
    pub height: f64,
    /// Pedals, right positive, and wheel brake from 0 to 1.
    pub rudder: f64,
    pub brake: f64,
    /// Height of the ground and what it is, some metres east and south.
    pub ground: &'a dyn Fn(f64, f64) -> f64,
    pub surface: &'a dyn Fn(f64, f64) -> Surface,
}

impl Motion<'_> {
    /// Ground under a point given from the centre of gravity: how far above it the point is, and the
    /// direction square to it.
    fn above(&self, at: DVec3) -> (f64, DVec3) {
        const AROUND: f64 = 0.4;
        let ground = self.ground;
        let here = ground(at.x, at.z);
        let clearance = self.height + at.y - here;
        // Far enough not to matter: the slope would be wasted work.
        if clearance > 1.0 {
            return (clearance, DVec3::Y);
        }
        let east = ground(at.x + AROUND, at.z) - ground(at.x - AROUND, at.z);
        let south = ground(at.x, at.z + AROUND) - ground(at.x, at.z - AROUND);
        let up = DVec3::new(-east, 2.0 * AROUND, -south).normalize();
        (clearance * up.y, up)
    }

    fn velocity_at(&self, at: DVec3) -> DVec3 {
        self.velocity + self.rotation.cross(at)
    }
}

impl Contacts {
    /// Force square to the ground on each wheel, then on each skid, N.
    pub fn loads(&self) -> impl Iterator<Item = f64> {
        self.touches.iter().map(|t| t.load)
    }

    /// Carries this much, N, all on the first wheel, to show a flight again.
    pub fn rest_on(&mut self, load: f64) {
        self.touches = vec![Touch { load, ..Default::default() }];
        self.damage = None;
    }

    pub fn touching(&self) -> bool {
        self.touches.iter().any(|t| t.load > 0.0)
    }

    /// Forces and moments from the ground about the centre of gravity, in body axes. `datum` is the
    /// datum seen from the centre of gravity, and `folded` tells whether the first wheel is up.
    pub fn push(
        &mut self,
        wheels: &[Wheel],
        skids: &[Skid],
        folded: bool,
        datum: DVec3,
        m: &Motion,
        dt: f64,
    ) -> Load {
        self.touches.resize(wheels.len() + skids.len(), Touch::default());
        let mut load = Load::default();
        let mut add = |at: DVec3, force: DVec3| {
            let back = m.attitude.transpose();
            load.add(back * at, back * force);
        };
        // Once it is broken, the hull slides where the wheel was.
        for (i, wheel) in wheels.iter().enumerate() {
            let touch = &mut self.touches[i];
            let middle = m.attitude * (datum + DVec3::new(0.0, wheel.height, wheel.aft));
            let (clearance, up) = m.above(middle);
            let pressed = wheel.radius - clearance;
            if i == 0 {
                // Nobody can lift the glider with that lever: the wheel comes out once there is room for it.
                self.inside = folded || (self.inside && pressed > 0.0);
            }
            if touch.crushed {
                if let Some(force) = touch.scrape(middle, wheel.strength, m, dt) {
                    add(middle, force);
                }
                continue;
            }
            if pressed <= 0.0 || (self.inside && i == 0) {
                *touch = Touch { crushed: touch.crushed, ..Default::default() };
                continue;
            }
            let at = middle - up * clearance;
            let v = m.velocity_at(at);
            let load = (wheel.stiffness * pressed - wheel.damping * v.dot(up)).max(0.0);
            let surface = (m.surface)(at.x, at.z);
            let turned = DMat3::from_rotation_y(-(wheel.steering * m.rudder).to_radians());
            let nose = m.attitude * turned * DVec3::NEG_Z;
            let forwards = (nose - up * nose.dot(up)).normalize_or_zero();
            let right = forwards.cross(up);
            let (along, across) = (v.dot(forwards), v.dot(right));

            // Side: the tread sticks, stretches the tyre, and lets go as it rolls away.
            let stiffness = CORNERING * load / RELAXATION;
            let slip = across - along.abs() / RELAXATION * touch.stretch[1];
            touch.stretch[1] += slip * dt;
            let mut side = -stiffness * touch.stretch[1] - 0.15 * wheel.damping * across;
            // Along: rolling resistance and brake oppose the motion, and hold when it has stopped.
            let holds = load * (surface.rolling + (m.brake * wheel.brake).min(surface.grip));
            let spring = wheel.stiffness;
            let most = holds / spring;
            touch.stretch[0] = (touch.stretch[0] + along * dt).clamp(-most, most);
            let mut drag = -spring * touch.stretch[0];
            if touch.stretch[0].abs() < most {
                drag -= 0.3 * wheel.damping * along;
            }
            // A tyre has only so much grip, for both together.
            let (total, grip) = (side.hypot(drag), load * surface.grip.max(surface.rolling));
            if total > grip {
                let part = grip / total;
                (side, drag) = (side * part, drag * part);
                let largest = grip / stiffness.max(1.0);
                touch.stretch[1] = touch.stretch[1].clamp(-largest, largest);
            }
            touch.load = load;
            add(at, up * load + right * side + forwards * drag);
            touch.crushed = load > wheel.strength || v.length() > surface.safe_speed;
            if self.damage.is_none() && touch.crushed {
                self.damage = Some(Damage { part: wheel.name, on: surface.name });
            }
        }
        for (i, skid) in skids.iter().enumerate() {
            let at = m.attitude * (datum + DVec3::from(skid.at));
            let Some(force) = self.touches[wheels.len() + i].scrape(at, skid.strength, m, dt) else {
                continue;
            };
            add(at, force);
            let surface = (m.surface)(at.x, at.z);
            let hard = self.touches[wheels.len() + i].load > skid.strength;
            if self.damage.is_none() && (hard || m.velocity_at(at).length() > surface.safe_speed) {
                self.damage = Some(Damage { part: skid.name, on: surface.name });
            }
        }
        load
    }
}
