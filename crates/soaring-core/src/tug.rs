//! The aeroplane that tows a glider, and its pilot.
//!
//! It moves as a point with weight, lift, drag, thrust and the pull of the rope. Its pilot keeps the towing speed at
//! full power, climbs straight ahead, then flies wide circles over the lowest ground beside the runway. The air behind
//! it carries the two whirls of its wing, which shake a glider that flies too low.
//!
//! It is the Robin DR 400/180, from its flight manual \[R\] (edition of 1972, sections 1 and 7: sizes, stall, climb
//! alone and with a glider, take-off runs on grass). `tests/launch.rs` compares it with these.

use crate::air::Air;
use crate::flight::GRAVITY;
use crate::geo::{Frame, Geodetic};
use crate::ground::Ground;
use glam::{DMat3, DQuat, DVec3};

/// With its pilot and 110 l of fuel, kg \[R\].
const MASS: f64 = 760.0;
const AREA: f64 = 14.2;
pub const SPAN: f64 = 8.72;
/// Slowest towing speed at this mass \[R\], and stall with the first notch of flaps, m/s.
const TOWS: f64 = 115.0 / 3.6;
const STALL: f64 = 87.0 / 3.6;
/// Drag without lift, and with it, for each squared lift coefficient: from the aspect ratio of 5.35.
const DRAG: (f64, f64) = (0.050, 0.079);
/// Thrust at full power, N, when standing, and lost for each (m/s)². They give the climb of 7.2 m/s alone
/// and the take-off runs \[R\].
const THRUST: (f64, f64) = (2850.0, 0.227);
/// Rolling on grass, for each newton on the wheels.
const ROLLS: f64 = 0.10;
/// Height of the middle above the wheels, and of the hook behind and below it, metres. Estimated on drawings.
const STANDS: f64 = 1.1;
const HOOK: [f64; 2] = [-0.2, 3.6];
/// Steepest turn with a glider in tow, and alone, degrees, and how fast it banks, degrees per second: gently for the
/// glider behind it, quickly to rock its wings.
const TURNS: (f64, f64) = (20.0, 40.0);
const BANKS: (f64, f64) = (6.0, 30.0);
/// Height above the runway where it starts to turn, metres.
const STRAIGHT_TO: f64 = 120.0;

/// Where it goes after the straight climb.
#[derive(Clone, Copy, Debug)]
struct Plan {
    /// Start and direction of the runway.
    from: DVec3,
    ahead: DVec3,
    /// Middle and radius of its circles, and 1 when it turns to the right.
    middle: DVec3,
    radius: f64,
    side: f64,
    /// Height of the runway above the sea.
    field: f64,
}

#[derive(Clone, Debug)]
pub struct Tug {
    /// Earth-centred.
    pub position: DVec3,
    pub velocity: DVec3,
    pub attitude: DQuat,
    /// Whether it still has the glider, and what it does.
    pub tows: bool,
    pub goes: bool,
    /// Creeps forwards until the rope is tight.
    pub creeps: bool,
    /// Height above sea level where it rocks its wings to be left, metres.
    pub top: f64,
    bank: f64,
    /// Nose above the way it goes through the air, radians.
    attack: f64,
    climb: f64,
    plan: Plan,
    /// Flies the circles.
    turning: bool,
    /// Since it began to rock its wings, and since it was left, seconds.
    rocks: f64,
    alone: f64,
    /// Height above the ground.
    clearance: f64,
    look: f64,
    /// Where it was, every tenth of a second, the latest last.
    trail: Vec<Past>,
    since: f64,
    lift: f64,
}

/// The tug a few seconds ago.
#[derive(Clone, Copy, Debug)]
pub struct Past {
    pub place: DVec3,
    /// Direction through the air, velocity over the ground, and bank to the right, radians.
    pub forwards: DVec3,
    pub velocity: DVec3,
    pub bank: f64,
    /// N.
    lift: f64,
}

/// The air behind the tug where the glider flies: two whirls that sink together.
#[derive(Clone, Copy, Debug)]
pub struct Whirls {
    /// A place on the axis between them, their direction, and the way from the left one to the right one.
    middle: DVec3,
    along: DVec3,
    across: DVec3,
    /// Speed at 1 m from each, m²/s.
    turn: f64,
}

/// Distance between the whirls, and size of their core, by the span: an elliptic wing.
const WHIRLS: (f64, f64) = (0.785, crate::aero::CORE);

impl Whirls {
    /// How the air moves at a place, m/s.
    pub fn at(&self, place: DVec3) -> DVec3 {
        let core = (WHIRLS.1 * SPAN).powi(2);
        [-1.0, 1.0]
            .into_iter()
            .map(|side| {
                let line = self.middle + self.across * (side * WHIRLS.0 * SPAN / 2.0);
                let off = place - line;
                let off = off - self.along * off.dot(self.along);
                // The left one turns clockwise seen from behind, the right one the other way: down between them.
                self.along.cross(off) * (-side * self.turn / (off.length_squared() + core))
            })
            .sum()
    }
}

impl Tug {
    /// Stands in front of the glider: `place` on the ground, heading in radians. It will tow up to `top` metres above
    /// the runway.
    pub fn new(place: Geodetic, heading: f64, top: f64, ground: &dyn Ground) -> Self {
        let frame = Frame::at(place);
        let ahead = frame.axes * DVec3::new(heading.sin(), 0.0, -heading.cos());
        let up = frame.axes.y_axis;
        let position = frame.origin + up * STANDS;
        let (middle, radius, side) = circles(place, heading, ground);
        Self {
            position,
            velocity: DVec3::ZERO,
            attitude: facing(ahead, up, 0.0, 0.0),
            tows: true,
            goes: false,
            creeps: false,
            top: place.height + top,
            bank: 0.0,
            attack: 0.0,
            climb: 0.0,
            plan: Plan { from: position, ahead, middle, radius, side, field: place.height },
            turning: false,
            rocks: 0.0,
            alone: 0.0,
            clearance: 0.0,
            look: 0.0,
            trail: Vec::new(),
            since: 0.0,
            lift: 0.0,
        }
    }

    /// Where the rope holds.
    pub fn hook(&self) -> DVec3 {
        self.position + self.attitude * DVec3::new(0.0, HOOK[0], HOOK[1])
    }

    pub fn flies(&self) -> bool {
        self.clearance > 1.0
    }

    pub fn bank(&self) -> f64 {
        self.bank
    }

    /// Asks the glider to leave.
    pub fn rocks(&self) -> bool {
        self.rocks > 0.0
    }

    /// Seconds since the glider left.
    pub fn alone(&self) -> f64 {
        self.alone
    }

    pub fn step(&mut self, pull: DVec3, air: &impl Air, ground: &dyn Ground, dt: f64) {
        let place = Geodetic::from_ecef(self.position);
        let up = Frame::at(place).axes.y_axis;
        // The ground far below matters little.
        self.look -= dt;
        if self.look <= 0.0 {
            self.clearance = place.height - ground.height(place, 0.0, 0.0) - STANDS;
            self.look = if self.clearance > 30.0 { 0.2 } else { 0.0 };
        }
        let wind = if self.clearance > 1.0 { air.velocity(self.position) } else { DVec3::ZERO };
        let density = crate::air::density_of(air.state(place.height));
        let through = self.velocity - wind;
        let speed = through.length();
        let forwards = if speed > 5.0 { through / speed } else { self.attitude * DVec3::NEG_Z };
        // Speeds that the pilot reads.
        let shown = speed * (density / crate::air::SEA_LEVEL_DENSITY).sqrt();
        let press = 0.5 * density * speed * speed * AREA;
        let on_ground = self.clearance <= 0.02;
        let high = place.height >= self.top;

        // What the pilot wants.
        let bank = if self.clearance < 15.0 { 0.0 } else { self.wanted_bank(up) };
        let quick = if self.tows && self.rocks == 0.0 { BANKS.0 } else { BANKS.1 };
        let turn = quick.to_radians() * dt;
        self.bank += (bank - self.bank).clamp(-turn, turn);
        let full =
            (THRUST.0 - THRUST.1 * shown * shown) * (density / crate::air::SEA_LEVEL_DENSITY).min(1.05);
        let coefficient = if press > 1.0 { self.lift / press } else { 0.0 };
        let drag = press * (DRAG.0 + DRAG.1 * coefficient * coefficient);
        let weight = MASS * GRAVITY;
        let held = drag - pull.dot(forwards);
        let wanted_speed = if self.tows { TOWS } else { 1.35 * TOWS };
        let gain = (wanted_speed - shown) / 3.0;
        let path = forwards.dot(up).asin();
        let climbs = if self.tows && !high {
            // Gently away from the ground: the glider has to follow.
            ((full - held) / MASS - gain.clamp(-0.4, 1.0)) / GRAVITY
        } else if self.tows {
            0.0
        } else {
            // Down again, but never into the ground.
            if self.clearance > 150.0 { -0.10 } else { 0.0 }
        };
        // It waits to be fast enough before it climbs away.
        let climbs = if self.clearance < 8.0 && shown < 0.96 * TOWS { climbs.min(0.01) } else { climbs };
        self.climb += (climbs.clamp(-0.12, 0.26) - self.climb) * (dt / 1.5).min(1.0);
        let full = if !self.goes {
            // Creeps until the rope is tight.
            if self.creeps && speed < 1.2 { 0.45 * THRUST.0 } else { 0.0 }
        } else if self.tows && !high {
            full
        } else {
            (held + MASS * (gain + GRAVITY * path.sin())).clamp(0.0, full)
        };

        // How it moves.
        let most = 1.45 / 1.225 * density * 0.5 * speed * speed * AREA;
        let lift = if on_ground && shown < 1.2 * STALL {
            0.5 * press
        } else {
            let change = (speed * (self.climb - path) / 0.8).clamp(-3.0, 3.0);
            (MASS * (change + GRAVITY * path.cos()) - pull.dot(up)) / self.bank.cos().max(0.5)
        };
        self.lift = lift.clamp(0.0, most);
        let level = forwards.cross(up).normalize_or_zero();
        let above = level.cross(forwards);
        let lifted = (above * self.bank.cos() + level * self.bank.sin()) * self.lift;
        let mut force = forwards * (full - drag) + lifted - up * weight + pull;
        if on_ground {
            let carries = (-force.dot(up)).max(0.0);
            force += up * carries;
            let rolls = self.velocity - up * self.velocity.dot(up);
            let holds = ROLLS * carries;
            let stops = MASS * rolls.length() / dt;
            force -= rolls.normalize_or_zero() * holds.min(stops);
            // The wheels keep it straight, and the pilot on the middle of the runway.
            let off = (self.position - self.plan.from).dot(self.plan.ahead.cross(up));
            let side = self.velocity.dot(self.plan.ahead.cross(up));
            force -= self.plan.ahead.cross(up) * MASS * (2.0 * side + 0.5 * off);
        }
        self.velocity += force / MASS * dt;
        if on_ground {
            self.velocity -= up * self.velocity.dot(up).min(0.0);
            self.position -= up * self.clearance.min(0.0);
        }
        self.position += self.velocity * dt;
        let nose = if speed > 15.0 { forwards } else { self.plan.ahead };
        let attack = if on_ground { 0.0 } else { coefficient / 4.5 - 0.09 };
        self.attack += (attack - self.attack) * (dt / 0.7).min(1.0);
        self.attitude = facing(nose, up, self.bank, self.attack);

        self.since += dt;
        if self.since >= 0.1 {
            self.since = 0.0;
            self.trail.push(Past {
                place: self.position,
                forwards,
                velocity: self.velocity,
                bank: self.bank,
                lift: self.lift,
            });
            if self.trail.len() > 80 {
                self.trail.remove(0);
            }
        }
        self.rocks = if self.tows && high { self.rocks + dt } else { 0.0 };
        if !self.tows {
            self.alone += dt;
        }
    }

    /// Radians, to the right.
    fn wanted_bank(&mut self, up: DVec3) -> f64 {
        let place = Geodetic::from_ecef(self.position);
        let p = &self.plan;
        let going = (self.velocity - up * self.velocity.dot(up)).normalize_or(p.ahead);
        let right = |v: DVec3| v.cross(up);
        let angle = |to: DVec3| to.dot(right(going)).atan2(to.dot(going));
        let speed = self.velocity.length();
        if !self.tows {
            // Away to the left, then home.
            let most = TURNS.1.to_radians();
            if self.alone < 8.0 {
                return -most;
            }
            let home = p.from - self.position;
            return (1.2 * angle((home - up * home.dot(up)).normalize_or(going))).clamp(-most, most);
        }
        // Twice, then a pause.
        if self.rocks > 0.0 && self.rocks % 14.0 < 4.0 {
            return if self.rocks % 2.0 < 1.0 { 0.35 } else { -0.35 };
        }
        self.turning |= place.height > p.field + STRAIGHT_TO;
        let (wanted, more) = if self.turning {
            let out = self.position - p.middle;
            let out = out - up * out.dot(up);
            let far = out.length();
            let out = out / far.max(1.0);
            // Around the middle, leaning in when too far out.
            let around = right(-out) * -p.side;
            let lean = (2.0 * (far - p.radius) / p.radius).atan();
            let closes = (speed * speed / (GRAVITY * p.radius)).atan() * p.side;
            (around * lean.cos() - out * lean.sin(), if lean.abs() < 0.6 { closes } else { 0.0 })
        } else {
            let off = (self.position - p.from).dot(right(p.ahead));
            let lean = -(off / 150.0).atan();
            (p.ahead * lean.cos() + right(p.ahead) * lean.sin(), 0.0)
        };
        let most = TURNS.0.to_radians();
        ((speed / GRAVITY * angle(wanted) / 4.0).atan() + more).clamp(-most, most)
    }

    /// The tug when it was abreast of `place`, and how long ago, seconds.
    pub fn past(&self, place: DVec3) -> Option<(Past, f64)> {
        let last = self.trail.len().checked_sub(1)?;
        // Older places are further behind.
        let i =
            (0..=last).rev().find(|i| (place - self.trail[*i].place).dot(self.trail[*i].velocity) > 0.0)?;
        let p = self.trail[i];
        let ahead = (place - p.place).dot(p.velocity) / p.velocity.length_squared().max(1.0);
        let after = ahead.clamp(0.0, 0.2);
        Some((
            Past { place: p.place + p.velocity * after, ..p },
            (last - i) as f64 * 0.1 + self.since - after,
        ))
    }

    /// The air that it left behind where `place` is now.
    pub fn whirls(&self, place: DVec3, density: f64) -> Option<Whirls> {
        let (Past { place: from, forwards, lift, .. }, ago) = self.past(place)?;
        let speed = self.velocity.length().max(15.0);
        let apart = WHIRLS.0 * SPAN;
        let turn = lift / (density * speed * apart) / std::f64::consts::TAU;
        let up = Frame::at(Geodetic::from_ecef(from)).axes.y_axis;
        let along = forwards;
        let across = along.cross(up).normalize_or_zero();
        // Each pushes the other down.
        let middle = from + along * (place - from).dot(along) - up * (turn / apart * ago);
        Some(Whirls { middle, along, across, turn })
    }
}

/// Nose along `forwards`, then raised and banked, radians.
fn facing(forwards: DVec3, up: DVec3, bank: f64, raised: f64) -> DQuat {
    let right = forwards.cross(up).normalize_or(DVec3::X);
    let axes = DMat3::from_cols(right, right.cross(forwards), -forwards);
    (DQuat::from_mat3(&axes) * DQuat::from_rotation_z(-bank) * DQuat::from_rotation_x(raised)).normalize()
}

/// Circles beside the runway over the lowest ground: their middle, their radius, and the side they turn to.
fn circles(place: Geodetic, heading: f64, ground: &dyn Ground) -> (DVec3, f64, f64) {
    let frame = Frame::at(place);
    let (sin, cos) = heading.sin_cos();
    // Metres ahead of the start and to the right, as metres east and south.
    let at = |ahead: f64, right: f64| (ahead * sin + right * cos, -ahead * cos + right * sin);
    let mut best = (f64::MAX, (DVec3::ZERO, 0.0, 1.0));
    for radius in [650.0, 850.0] {
        for ahead in [1100.0, 700.0] {
            for side in [-1.0, 1.0] {
                let middle = at(ahead, side * radius);
                let highest = (0..16)
                    .map(|i| {
                        let (sin, cos) = (std::f64::consts::TAU * i as f64 / 16.0).sin_cos();
                        ground.height(place, middle.0 + radius * sin, middle.1 + radius * cos)
                    })
                    .fold(f64::MIN, f64::max);
                // To the left unless the other side is clearly lower.
                let cost = highest + if side > 0.0 { 10.0 } else { 0.0 };
                if cost < best.0 {
                    best = (cost, (frame.to_ecef(DVec3::new(middle.0, 0.0, middle.1)), radius, side));
                }
            }
        }
    }
    best.1
}
