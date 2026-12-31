//! Air forces on the whole glider.
//!
//! The wing is cut into slices, each with its own airflow. A slice that lifts
//! sheds a swirl that changes the flow over all the others and over the
//! tailplane (Prandtl's lifting line). Induced drag, adverse yaw, roll damping
//! and the effect of lift under one wing all follow from that.
//!
//! Near the ground, air cannot go through it. The flow is then the same as if a second glider flew
//! upside down below the surface, as in a mirror: it takes away part of the downwash, so the glider
//! floats.

use crate::bending::{Beam, Swing};
use crate::glider::{Glider, Section, Station, Tail};
use crate::looks::Side;
use crate::skin::Skin;
use glam::{DVec2, DVec3};
use std::f64::consts::PI;

const SLICES: usize = 24;
/// Share of the way each slice moves towards its new lift at every step. Lift takes a few
/// hundredths of a second to build up on a real wing too.
const LIFT_RESPONSE: f64 = 0.15;

/// Positions of the controls, from -1 to 1, or 0 to 1 for the airbrakes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// Stick to the right is positive.
    pub aileron: f64,
    /// Stick back is positive.
    pub elevator: f64,
    /// Right pedal is positive.
    pub rudder: f64,
    pub airbrakes: f64,
    /// Nose up is positive.
    pub trim: f64,
    /// Degrees down.
    pub flaps: f64,
    /// Whether the main wheel is folded away, on gliders that can.
    pub wheel_up: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Load {
    pub force: DVec3,
    pub moment: DVec3,
}

impl Load {
    pub fn add(&mut self, at: DVec3, force: DVec3) {
        self.force += force;
        self.moment += at.cross(force);
    }
}

/// The ground as a mirror, in body axes: direction square to it, and height above it of the centre
/// of gravity, metres.
#[derive(Clone, Copy, Debug)]
pub struct Mirror {
    pub up: DVec3,
    pub height: f64,
}

/// Above this many spans, the ground changes induced drag by less than 2%.
const MIRROR_REACH: f64 = 1.5;
/// Size of the core of a wing's whirls, by its span.
pub(crate) const CORE: f64 = 0.05;

#[derive(Clone, Debug)]
struct Slice {
    /// Quarter chord, from the centre of gravity, and its two ends.
    at: DVec3,
    ends: [DVec3; 2],
    chord: f64,
    width: f64,
    /// Along the chord towards the rear, and square to it, upwards.
    rearward: DVec3,
    upward: DVec3,
    /// Which wing: 1 on the right, -1 on the left.
    side: f64,
    /// What the aileron and the flap do here, as far as they cover it.
    aileron: Hinged,
    flap: Hinged,
    /// Height of the open airbrakes compared with the chord, as far as they cover it.
    airbrake: f64,
    /// Part of the way to the tip.
    out: f64,
    /// Upward flow at the tailplane for a unit of circulation here.
    wash_at_tail: f64,
    /// Share of the way it moves towards its new lift at every step.
    response: f64,
}

pub struct Airframe {
    pub glider: Glider,
    slices: Vec<Slice>,
    /// Upward flow at slice `i` for a unit of circulation at slice `j`, row by row.
    influence: Vec<f64>,
    beam: Option<Beam>,
    hull: [Piece; PIECES],
}

/// Air that has let go above a slice of the wing, or below it when flying on the back.
#[derive(Clone, Copy, Default)]
struct Dead {
    /// Middle of the chord, and where the suction pulls.
    at: DVec3,
    upward: DVec3,
    /// How much of the wing it covers, m², and its suction, pascals.
    area: f64,
    suction: f64,
}

/// Part of the hull: how far behind the centre of gravity it is, and its area seen from the side and from below.
#[derive(Clone, Copy, Debug)]
struct Piece {
    aft: f64,
    beside: f64,
    below: f64,
}

const PIECES: usize = 8;
/// Drag coefficient of the hull for air that flows across it. Estimated: a long round cylinder has 1.2, and a body as short
/// as a hull about three quarters of that. With 1.0, gliders come out of spins alike.
const ACROSS: f64 = 0.9;

/// What the air remembers from one step to the next, and where the wings that it bends are.
#[derive(Clone, Debug)]
pub struct Wake {
    pub swing: Swing,
    circulation: Vec<f64>,
    /// Upward flow at the tailplane. It arrives later than it leaves the wing.
    at_tail: f64,
    /// Drag coefficient of the middle of the wing, whose slow air reaches the tail as late.
    slowed: f64,
    /// How hard flow that lets go shakes the glider, newtons (root mean square).
    pub shaking: f64,
    /// Water and ice on the wing.
    pub skin: Skin,
}

impl Default for Wake {
    fn default() -> Self {
        Self {
            swing: Swing::default(),
            circulation: vec![0.0; SLICES],
            at_tail: 0.0,
            slowed: 0.0,
            shaking: 0.0,
            skin: Skin::default(),
        }
    }
}

/// The middle of the wing, whose wake may meet the tail: this part of the way to the tips.
const BEFORE_TAIL: f64 = 0.2;

impl Airframe {
    pub fn new(glider: Glider) -> Self {
        let tip = glider.wing.last().unwrap().span;
        // Narrow slices near the tips, where lift changes fastest.
        let edge = |i: usize| -tip * (PI * i as f64 / SLICES as f64).cos();
        let middle = |i: usize| -tip * (PI * (i as f64 + 0.5) / SLICES as f64).cos();
        let height = |x: f64| glider.cg_below + glider.height_at(x.abs());
        let tail =
            DVec3::new(0.0, glider.tailplane.height + glider.cg_below, glider.tailplane.aft - glider.cg_aft);

        let slices: Vec<Slice> = (0..SLICES)
            .map(|i| {
                let (left, right, x) = (edge(i), edge(i + 1), middle(i));
                let s = station(&glider.wing, x.abs());
                let incidence = s.incidence.to_radians();
                let rise = glider.rise_at(x.abs()).to_radians();
                let at = DVec3::new(x, height(x), s.leading_edge + s.chord / 4.0 - glider.cg_aft);
                // Nose-up incidence tilts the chord's rear end down.
                let rearward = DVec3::new(0.0, -incidence.sin(), incidence.cos());
                let square = DVec3::new(-x.signum() * rise.sin(), rise.cos(), 0.0);
                let upward = (square - rearward * square.dot(rearward)).normalize();
                let covered = |(from, to): (f64, f64)| {
                    let (a, b) = (left.abs().min(right.abs()) / tip, left.abs().max(right.abs()) / tip);
                    ((b.min(to) - a.max(from)) / (b - a)).clamp(0.0, 1.0)
                };
                let moving = &glider.look.moving;
                let hinged = Hinged::at(moving.depth(x.abs() / tip));
                let flap = if moving.flap_depth.is_some() { covered((0.0, moving.ailerons.0)) } else { 0.0 };
                let wash_at_tail =
                    horseshoe(DVec3::new(left, at.y, at.z), DVec3::new(right, at.y, at.z), tail, 0.0).y;
                // A short, wide slice changes its own flow so much that larger steps would overshoot.
                let own = 0.5 * s.chord * glider.section.lift_slope / (PI * (right - left));
                Slice {
                    at,
                    ends: [left, right].map(|x| DVec3::new(x, height(x), at.z)),
                    chord: s.chord,
                    width: right - left,
                    rearward,
                    upward,
                    side: x.signum(),
                    aileron: hinged.over(covered(moving.ailerons)),
                    flap: hinged.over(flap),
                    airbrake: covered(moving.brakes.span) * moving.brakes.height / s.chord,
                    out: x.abs() / tip,
                    wash_at_tail,
                    response: LIFT_RESPONSE.min(1.0 / (1.0 + own)),
                }
            })
            .collect();
        let influence = (0..SLICES * SLICES)
            .map(|k| {
                let (x, j) = (middle(k / SLICES), k % SLICES);
                -(1.0 / (x - edge(j)) - 1.0 / (x - edge(j + 1))) / (4.0 * PI)
            })
            .collect();
        let beam = Beam::new(&glider);
        let hull = pieces(&glider);
        Self { glider, slices, influence, beam, hull }
    }

    /// Points where the air should be sampled: every wing slice, then the tail, then the fuselage.
    pub fn sample_points(&self) -> impl Iterator<Item = DVec3> {
        let tail = self.point(&self.glider.tailplane);
        self.slices.iter().map(|s| s.at).chain([tail, DVec3::ZERO])
    }

    pub fn sample_count(&self) -> usize {
        SLICES + 2
    }

    pub fn wing_area(&self) -> f64 {
        self.glider.wing.windows(2).map(|w| (w[0].chord + w[1].chord) * (w[1].span - w[0].span)).sum()
    }

    fn point(&self, tail: &Tail) -> DVec3 {
        DVec3::new(0.0, tail.height + self.glider.cg_below, tail.aft - self.glider.cg_aft)
    }

    /// Between the wing tips, metres.
    pub fn span(&self) -> f64 {
        2.0 * self.glider.wing.last().unwrap().span
    }

    /// Flow that the ground adds at each of the `sample_points`, for the lift remembered in `wake`.
    /// Returns false, and leaves `flow` alone, when the ground is too far to matter.
    pub fn mirror(&self, ground: Mirror, wake: &Wake, flow: &mut [DVec3]) -> bool {
        if ground.height > MIRROR_REACH * self.span() {
            return false;
        }
        // Rather than build the glider below the ground, look at the real one from below the ground.
        let across = |v: DVec3| v - ground.up * (2.0 * v.dot(ground.up));
        let points: Vec<DVec3> = self.sample_points().collect();
        let core = CORE * self.span();
        for (flow, point) in flow.iter_mut().zip(points) {
            let height = ground.height + point.dot(ground.up);
            let below = point - ground.up * (2.0 * height.max(0.3));
            let sum = self
                .slices
                .iter()
                .zip(&wake.circulation)
                .fold(DVec3::ZERO, |sum, (s, c)| sum + horseshoe(s.ends[0], s.ends[1], below, core) * *c);
            *flow += across(sum);
        }
        true
    }

    /// How the wings bend, unless a strut holds them.
    pub fn beam(&self) -> Option<&Beam> {
        self.beam.as_ref()
    }

    /// Lets the wings swing under `load`, everything that acts on the glider but its weight.
    pub fn swing(&self, load: &Load, wake: &mut Wake, dt: f64) {
        if let Some(beam) = &self.beam {
            beam.step(&mut wake.swing, load.force.y, load.moment.z, dt);
        }
    }

    /// How far the hull is above where it would be without bending, how fast it goes up, and how that changes: the
    /// wings and the hull swing against each other.
    pub fn hull(&self, wake: &Wake) -> [f64; 3] {
        let s = &wake.swing;
        self.beam
            .as_ref()
            .map_or([0.0; 3], |b| [s.at[0], s.speed[0], s.pull[0]].map(|x| -b.together.hull * x))
    }

    /// Forces and moments about the centre of gravity, in body axes.
    ///
    /// `flow` is the air's velocity relative to each of the `sample_points`.
    pub fn load(&self, flow: &[DVec3], density: f64, c: &Controls, wake: &mut Wake, dt: f64) -> Load {
        let g = &self.glider;
        let mut load = Load::default();
        let (up, down) = g.aileron_travel;
        // Stick right: right aileron up by its larger travel, left one down by its smaller one.
        let aileron = |side: f64| {
            let lowered = -side * c.aileron;
            (if lowered > 0.0 { lowered * down } else { lowered * up }).to_radians() * g.aileron_strength
        };
        let (flaps, droop) = (c.flaps.to_radians(), g.look.moving.droop(c.flaps).to_radians());

        let old = wake.circulation.clone();
        let half = self.span() / 2.0;
        let mut pushed = [0.0; 2];
        let mut middle = DVec2::ZERO;
        let mut unsteady = 0.0;
        let mut dead = [Dead::default(); SLICES];
        for (i, s) in self.slices.iter().enumerate() {
            let row = &self.influence[i * SLICES..(i + 1) * SLICES];
            let induced: f64 = row.iter().zip(&old).map(|(a, b)| a * b).sum();
            let [rise, slope, rising] =
                self.beam.as_ref().map_or([0.0; 3], |b| b.moved(half, s.at.x, &wake.swing));
            let at = s.at + DVec3::Y * rise;
            // Nearly flat, so that turning it by a small angle only tips it sideways.
            let upward = s.upward - DVec3::X * (slope * s.upward.y);
            let flow = flow[i] - DVec3::Y * rising;
            let v = DVec2::new(flow.dot(s.rearward), flow.dot(upward) + induced);
            let speed = v.length().max(0.1);
            let brake = s.airbrake * c.airbrakes;
            let friction = friction(density, speed, s.chord);
            let [mut lift, mut drag, moment, separated] = g.section.coefficients(
                v.y.atan2(v.x),
                s.out,
                s.aileron.turned(aileron(s.side)),
                s.flap.bent(flaps) + s.aileron.bent(droop),
                friction,
                &wake.skin,
            );
            // Until all of the flow has let go: then they stand in dead air.
            let felt = 1.0 - separated.powi(4);
            match g.look.moving.brakes.side {
                Side::Top => lift -= BRAKES_LOSE.0 * brake * felt,
                Side::Both => lift *= 1.0 - (BRAKES_LOSE.1 * brake).min(1.0) * felt,
                Side::Edge => {}
            }
            drag += BRAKES_DRAG * brake;

            if s.out < BEFORE_TAIL {
                middle += DVec2::new(drag, 1.0) * s.width;
            }

            // The less of the flow has let go, the thinner is the dead air too.
            let square = (lift * v.x + drag * v.y) / speed;
            dead[i] = Dead {
                at: at + s.rearward * (0.25 * s.chord),
                upward,
                area: separated * separated * s.chord * s.width,
                suction: SUCTION * 0.5 * density * speed * speed * square,
            };

            let wanted = 0.5 * speed * s.chord * lift;
            wake.circulation[i] += (wanted - old[i]) * s.response;

            let along = (s.rearward * v.x + upward * v.y) / speed;
            let across = (upward * v.x - s.rearward * v.y) / speed;
            let pressure = 0.5 * density * speed * speed * s.chord * s.width;
            let lift = density * speed * wake.circulation[i] * s.width;
            let force = across * lift + along * (pressure * drag);
            load.add(at, force);
            unsteady += UNSTEADY * pressure * separated;
            if let Some(b) = &self.beam {
                let u = s.at.x.abs() / half;
                pushed[0] += force.y * b.together.height(u);
                pushed[1] += force.y * b.against.height(u) * s.at.x.signum();
            }
            load.moment.x += pressure * s.chord * moment;
        }

        self.even_out(&dead, flow, density, &mut load, &mut pushed);
        wake.swing.push = pushed;

        let hull = DVec3::Y * self.hull(wake)[1];
        let t = flow[SLICES] - hull;
        let wash: f64 = self.slices.iter().zip(&wake.circulation).map(|(s, c)| s.wash_at_tail * c).sum();
        let delay = g.tailplane.aft / t.length().max(5.0);
        wake.at_tail += (wash - wake.at_tail) * (dt / delay).min(1.0);
        wake.slowed += (middle.x / middle.y - wake.slowed) * (dt / delay).min(1.0);

        let elevator = travel(c.elevator, g.tailplane.travel) + travel(c.trim, g.trim_travel);
        let elevator = elevator.clamp(-g.tailplane.travel.0, g.tailplane.travel.1);
        // Elevator up (stick back) pushes the tail down.
        let shade = self.shade(flow[SLICES + 1], wake, self.point(&g.tailplane));
        let slower = 1.0 - shade;
        let beaten = SWIRLS * shade * PI * density * t.length_squared() * g.tailplane.area;
        wake.shaking = beaten.hypot(unsteady);
        let (lift, drag) =
            tail_force(&g.tailplane, DVec2::new(t.z, t.y + wake.at_tail), t.x, elevator, density * slower);
        load.add(self.point(&g.tailplane), DVec3::new(0.0, lift, drag));
        // Right pedal pushes the tail to the left.
        let slower = 1.0 - self.shade(flow[SLICES + 1], wake, self.point(&g.fin));
        let (side, drag) =
            tail_force(&g.fin, DVec2::new(t.z, t.x), t.y, travel(c.rudder, g.fin.travel), density * slower);
        load.add(self.point(&g.fin), DVec3::new(side, 0.0, drag));

        let b = flow[SLICES + 1] - hull;
        let half = 0.5 * density;
        let wheel = if c.wheel_up { 0.0 } else { g.wheel_drag.unwrap_or(0.0) };
        let rubbed = g.body_drag * friction(density, b.length(), g.wing[0].chord);
        load.force += b * (half * b.length() * (rubbed + wheel));
        // Air that flows across it. Wide in front and slender behind, it hardly turns when it slips, and resists being
        // turned.
        let behind = self.point(&g.tailplane).z;
        for p in &self.hull {
            let past = b + (t - b) * (p.aft / behind);
            let push = half * ACROSS * past.x.hypot(past.y);
            load.add(DVec3::Z * p.aft, DVec3::new(push * p.beside * past.x, push * p.below * past.y, 0.0));
        }
        // A slender body turns away from the flow (Munk).
        load.moment.x += density * g.body_volume * 0.9 * b.z * b.y;
        load.moment.y -= density * g.body_volume * 0.9 * b.z * b.x;
        load
    }

    /// The dead air on a stalled wing is one body that lies along it, and not slices that know nothing of each other.
    /// Its suction evens out. When the wing turns, it is flung towards the tips, so there is more suction near the
    /// middle. When the glider slips, the wind drags it to the lee side.
    ///
    /// Without this, a stalled wing resists rolling three times as much as measured, and does not feel a slip: see
    /// `tests/spinning.rs`.
    fn even_out(
        &self,
        dead: &[Dead; SLICES],
        flow: &[DVec3],
        density: f64,
        load: &mut Load,
        pushed: &mut [f64; 2],
    ) {
        let sum = |f: &dyn Fn(&Dead) -> f64| dead.iter().map(|d| d.area * f(d)).sum::<f64>();
        let whole = sum(&|_| 1.0);
        // Square metres: too little to matter.
        if whole < 0.02 {
            return;
        }
        let mean = sum(&|d| d.suction) / whole;
        let middle = sum(&|d| d.at.x) / whole;
        let spread = sum(&|d| d.at.x * d.at.x) / whole;
        let half = self.span() / 2.0;
        let pressure = 0.5 * density;
        // How fast the wing turns around anything but its own length, from the flow at both ends.
        let ends = (flow[SLICES - 1] - flow[0]) / (self.slices[SLICES - 1].at.x - self.slices[0].at.x);
        let turning = ends.y.hypot(ends.z);
        let hull = flow[SLICES + 1];
        let dragged = DRAGGED * pressure * hull.x * hull.length() / half;
        for d in dead {
            let x = d.at.x;
            // Air that turns as a whole has no pressure left over at its ends, which are at 3 `spread` from the middle
            // if there is as much of it everywhere.
            let flung = pressure * turning * turning * (3.0 * spread - x * x);
            let suction = mean + mean.signum() * (flung - dragged * (x - middle));
            let more = d.area * (suction - d.suction);
            load.add(d.at, d.upward * more);
            if let Some(b) = &self.beam {
                let u = x.abs() / half;
                pushed[0] += more * b.together.height(u);
                pushed[1] += more * b.against.height(u) * x.signum();
            }
        }
    }

    /// Part of the air's push that a place of the tail loses in the slow air behind the wing, from NACA's
    /// measurements (Silverstein and Katzoff, Report 648, 1939). There is little of it until the wing stalls. Then a
    /// high tail stands in it, and a low one below.
    fn shade(&self, flow: DVec3, wake: &Wake, place: DVec3) -> f64 {
        let root = &self.glider.wing[0];
        let rear = root.leading_edge + root.chord - self.glider.cg_aft;
        // The wing turns the flow down on its way.
        let way = DVec2::new(flow.z, flow.y + 0.5 * wake.at_tail).normalize_or(DVec2::X);
        let to = DVec2::new(place.z - rear, place.y - self.glider.cg_below) / root.chord;
        let (behind, beside) = (to.dot(way), to.perp_dot(way));
        if behind <= 0.0 {
            return 0.0;
        }
        let slowed = wake.slowed.max(0.0);
        let half = 0.68 * (slowed * (behind + 0.15)).sqrt();
        let most = 2.42 * slowed.sqrt() / (behind + 0.3);
        if beside.abs() >= half { 0.0 } else { (most * (0.5 * PI * beside / half).cos().powi(2)).min(0.9) }
    }

    /// Lets the wake settle for a steady flow.
    pub fn settled_load(&self, flow: &[DVec3], density: f64, c: &Controls, wake: &mut Wake) -> Load {
        let mut load = Load::default();
        for _ in 0..250 {
            let before = load.force;
            load = self.load(flow, density, c, wake, 1.0);
            let tips = wake.swing.at;
            if let Some(beam) = &self.beam {
                beam.settle(&mut wake.swing, load.force.y, load.moment.z, LIFT_RESPONSE);
            }
            let still = (0..2).all(|i| (wake.swing.at[i] - tips[i]).abs() < 1e-8);
            // Each step covers 5 to 15% of the way.
            if still && (load.force - before).length() < 1e-8 * load.force.length() {
                break;
            }
        }
        load
    }
}

/// Control angle in degrees, negative for nose up or right.
fn travel(position: f64, (positive, negative): (f64, f64)) -> f64 {
    -if position > 0.0 { position * positive } else { position * negative }
}

/// Cuts the hull into pieces of the same length.
fn pieces(glider: &Glider) -> [Piece; PIECES] {
    let look = &glider.look;
    let (from, to) = (look.nose(), look.outline.last().unwrap()[0]);
    let step = (to - from) / PIECES as f64;
    let mut pieces = [0; PIECES].map(|_| Piece { aft: 0.0, beside: 0.0, below: 0.0 });
    for (i, p) in pieces.iter_mut().enumerate() {
        let aft = from + (i as f64 + 0.5) * step;
        let [top, bottom, wide] = look.ring(aft);
        *p = Piece { aft: aft - glider.cg_aft, beside: (top - bottom) * step, below: 2.0 * wide * step };
    }
    // Its side is known better than from a few pieces.
    let part = glider.body_side / pieces.iter().map(|p| p.beside).sum::<f64>();
    pieces.map(|p| Piece { beside: p.beside * part, below: p.below * part, ..p })
}

/// Coefficient of the force square to a surface whose flow has separated, `aspect` times as long as wide, for the
/// sine of its angle to the flow (C. Lindenburg, "Investigation into rotor blade aerodynamics", ECN-C--03-025, 2003,
/// sections 2.2.4 and 2.3.1). A long surface has more than a short one, and all the less so as the force is weak.
fn plate(sine: f64, aspect: f64) -> f64 {
    let endless = 1.98 / (0.56 + 0.44 * sine.abs());
    let seems = aspect * 2.0 / (endless * sine.abs()).max(1e-3);
    sine * (endless - 1.98 * 0.41 * (1.0 - (-17.0 / seems).exp()))
}

/// Viscosity of air at 15 °C, kg/(m s). At -10 °C it has 6% less.
const VISCOSITY: f64 = 1.79e-5;
/// Reynolds number that drag coefficients are given for: about that of a glider's wing at its best glide.
pub const USUAL_FLOW: f64 = 1.5e6;

/// Friction of air that has flowed this far along a surface, metres, compared with that at `USUAL_FLOW`. That of
/// turbulent flow falls with the fifth root of the Reynolds number (Prandtl), so a fast glider has less drag for the
/// push of its air than a slow one. The measured polars show it too: without it, a drag curve fitted to each of them
/// is usually 3.0% off, and with it 1.7%.
fn friction(density: f64, speed: f64, length: f64) -> f64 {
    (density * speed * length / (VISCOSITY * USUAL_FLOW)).max(0.05).powf(-0.2)
}

/// Lift coefficient at which the thin, symmetrical aerofoils of tails let go, and how gradual that is, radians. Estimated:
/// 1.2 to 1.3 agree about as well with how real gliders leave a spin. With 1.0, two types never leave a long one.
const TAIL_STALLS: (f64, f64) = (1.25, 0.035);

/// Force across and along the axis. `flow` is (rearward, across), and `lengthwise` the flow from root to tip, or
/// the other way.
///
/// In a spin the air comes from below, and flows along the fin more than from front to rear. As the fin is short, it
/// still feels the whole speed, but the rudder only does as much as the rearward part lets it. NASA measured so in
/// flight, up to 72 degrees of attack: see `tests/spinning.rs`.
fn tail_force(tail: &Tail, flow: DVec2, lengthwise: f64, control: f64, density: f64) -> (f64, f64) {
    let past = flow.x.hypot(lengthwise).max(0.1);
    let speed = past.hypot(flow.y);
    let (sine, cosine, rearward) = (flow.y / speed, past / speed, flow.x / past);
    let angle = sine.asin() + tail.incidence.to_radians() * rearward;
    let slope = 2.0 * PI * tail.effective_aspect / (tail.effective_aspect + 2.2);
    // At large angles the air no longer follows a plain flap: 25 degrees do about 70% of what small angles
    // promise, as usual in wind tunnels.
    let turned = if tail.effect == 1.0 { control } else { control / (1.0 + (control / 40.0).powi(2)) };
    let (turned, control) = (turned.to_radians() * rearward, control.to_radians() * rearward);
    // Levels off near its largest lift instead of growing for ever.
    let lift = 1.15 * (slope * (angle + tail.effect * turned) / 1.15).tanh();
    let drag =
        0.007 * friction(density, speed, tail.area / tail.span) + lift * lift / (PI * tail.effective_aspect);
    // The fixed part stalls, whatever the control does: then it is a plate, bent where the control starts. The
    // control's share of it is close to the square of its effect (thin aerofoil theory). When it is bent away from the
    // wind, there is also less dead air behind it. Together they come within 3% of a wing with a flap that NASA tried
    // at 75 to 90 degrees (M. Maisel and others, TM-88373, 1986, figure 6). A control that keeps its whole effect would
    // agree as well, but some gliders would then never leave a long spin, as real ones do.
    let whole = if tail.effect == 1.0 { control } else { 0.0 };
    let separated = 1.0 / (1.0 + (-((angle + whole).abs() - TAIL_STALLS.0 / slope) / TAIL_STALLS.1).exp());
    let away = if tail.effect < 1.0 && angle * control < 0.0 { control.sin().powi(2) } else { 0.0 };
    let bent = (angle + tail.effect * tail.effect * control).sin();
    let square = plate(bent, tail.effective_aspect) * (1.0 - 0.5 * away);
    let lift = lift * (1.0 - separated) + square * cosine * separated;
    let drag = drag * (1.0 - separated) + (0.02 + (square * sine).abs()) * separated;
    let pressure = 0.5 * density * speed * speed * tail.area;
    let (push, pull) = (lift * cosine + drag * sine, (drag * cosine - lift * sine) * rearward);
    // Where the wind blows along it, it is a short plate, whose vortices push harder at large angles.
    let vortices = short_plate(angle + tail.effect * turned, tail.area / (tail.span * tail.span));
    let more =
        if vortices.abs() > push.abs() { (1.0 - rearward * rearward) * (vortices - push) } else { 0.0 };
    (pressure * (push + more), pressure * pull)
}

/// What a control over the rear of a wing does there for each radian that it turns down, from thin aerofoil theory
/// (Glauert 1927), or what it does at some angle.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hinged {
    /// How much of its angle counts as angle of attack.
    pub turns: f64,
    /// How far it moves the range of lift coefficients where the flow stays laminar.
    pub shifts: f64,
    /// Moment coefficient about the quarter chord, nose down.
    pub twists: f64,
    /// Drag coefficient, for the squared sine of the angle once the air no longer follows. A. D. Young, "The Aerodynamic
    /// Characteristics of Flaps", R. & M. 2622, 1947, for plain flaps.
    pub drags: f64,
}

/// Real controls do 15% less than in theory, whose air has no friction. That is usual for those of this depth without gaps.
pub const FOLLOWED: f64 = 0.85;
/// They lose more of their moment, because friction spoils the rear end most. Estimated.
const TWISTED: f64 = 0.75;
/// Up to this angle, the air follows a plain flap, degrees; beyond, it turns further by this much at most, more and more
/// slowly. Within a tenth of the usual curve for flaps of a fifth of the chord: 80% of the effect at 20 degrees, 62% at 30,
/// 53% at 40 and 43% at 60.
const FOLLOWS: (f64, f64) = (12.0, 12.0);
const GIVES_UP: f64 = 18.0;

impl Hinged {
    /// For one over this part of the chord.
    pub fn at(depth: f64) -> Self {
        let hinge = (2.0 * depth - 1.0).acos();
        Self {
            turns: 1.0 - (hinge - hinge.sin()) / PI,
            shifts: 2.0 * hinge.sin(),
            twists: hinge.sin() * (1.0 - depth),
            drags: 1.7 * depth.powf(1.38),
        }
    }

    fn over(self, part: f64) -> Self {
        Self {
            turns: self.turns * part,
            shifts: self.shifts * part,
            twists: self.twists * part,
            drags: self.drags * part,
        }
    }

    /// What it does at this angle, radians, as an aileron: how strong it is was measured on gliders, as a whole.
    fn turned(self, angle: f64) -> Self {
        Self { drags: 0.0, ..self.over(angle) }
    }

    /// The same as a flap.
    fn bent(self, angle: f64) -> Self {
        let degrees = angle.to_degrees().abs();
        let beyond = (degrees - FOLLOWS.0).max(0.0);
        let followed = degrees.min(FOLLOWS.0) + FOLLOWS.1 * (1.0 - (-beyond / GIVES_UP).exp());
        let bent = self.over(followed.to_radians() * angle.signum());
        let drags = angle.sin().powi(2) - FOLLOWS.0.to_radians().sin().powi(2);
        Self {
            turns: FOLLOWED * bent.turns,
            shifts: bent.shifts,
            twists: TWISTED * bent.twists,
            drags: self.drags * drags.max(0.0),
        }
    }
}

impl std::ops::Add for Hinged {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self {
            turns: self.turns + other.turns,
            shifts: self.shifts + other.shifts,
            twists: self.twists + other.twists,
            drags: self.drags + other.drags,
        }
    }
}

/// Drag coefficient of open airbrakes, for the area that stands out of the wing. German rules counted on 1.75; H. Zacher
/// measured 1.5 on average, give or take 0.5, on ten types (OSTIV Publications, "Ergebnisse neuerer Messungen mit
/// Segelflugzeugen").
const BRAKES_DRAG: f64 = 1.75;
/// Lift that airbrakes take away where they stand, for each part of the chord that they are high. Those on top only: lift
/// coefficient, at every angle, as the University of Stuttgart measured on the FX 67-K-170 (W. Stafiej, "Loading
/// Consequences of the Wing Upper Surface Air Brake", OSTIV 1978): 11 degrees for 0.15 with the gap. Those on both sides:
/// part of the lift, so that the slowest flight gets faster as Zacher measured.
const BRAKES_LOSE: (f64, f64) = (7.3, 5.0);

/// How far behind the quarter chord the lift of separated flow stands, in chords: at usual angles, as measured on
/// stalled aerofoils (Leishman and Beddoes, 1989), then up to the middle of a plate square to the flow.
const SHIFTS: [f64; 2] = [0.12, 0.13];

/// Push on a plate that is short across the wind, for its area. Vortices roll over its edges, so that it goes on pushing
/// harder up to large angles. Within a tenth of what H. Winter measured for aspect ratios from 0.35 to 2 (NACA TM 798,
/// 1936, figure 3).
fn short_plate(angle: f64, aspect: f64) -> f64 {
    let sine = angle.sin();
    let slope = 2.0 * PI * aspect / (2.0 + aspect.hypot(2.0));
    let stalls = (14.0 + 33.0 / (1.0 + (aspect / 1.3).powi(5))).to_radians();
    let separated = 1.0 / (1.0 + (-(sine.abs().asin() - stalls) / TAIL_STALLS.1).exp());
    let whole = slope * sine * angle.cos().abs() + 3.1 * sine * sine.abs();
    whole + separated * (plate(sine, aspect) - whole)
}

/// Part of the push on a stalled wing that is suction in the dead air behind it; the rest is pressure on the side of the
/// wind. Estimated, as for any plate: 0.5 to 0.8 agree about as well with wings measured while they turn.
const SUCTION: f64 = 0.6;
/// How hard wind along the wing drags the dead air to the lee side: change of suction from the middle to a tip, compared
/// with the pressure of the wind times the sine of the slip. NACA's wings on a spinning balance (Technical Note 612)
/// want 1.0, and NASA's glider in flight (TP-3022) 0.5.
const DRAGGED: f64 = 0.6;

/// How much the push on a stalled wing changes from moment to moment, compared with the pressure of the wind.
/// Estimated: aeroplanes that shake heavily while they stall have 0.02 to 0.05.
const UNSTEADY: f64 = 0.03;
/// Swirls behind the wing, compared with the pressure lost there. Half of that is the loss of speed, and swirls in a
/// wake have about 0.3 of it (Wygnanski, Champagne and Marasli, 1986).
const SWIRLS: f64 = 0.15;

/// Lift coefficient from which the slow air on the wing thickens before it lets go, and drag that it adds, per squared
/// lift coefficient. Estimated: hardly any polar was measured so slowly. Without it, some gliders never leave a spin,
/// and a wing drops on fewer types than pilots report. If it starts at 1.0, the slowest measured points of the LS1 and
/// the Duo Discus are 10% off. How some types stall is on a knife edge here: a tenth more or less changes it.
const THICKENS: (f64, f64) = (1.25, 0.3);

/// Length of a glider's wings compared with their chord, where it hardly matters: once stalled.
const SLENDER: f64 = 18.0;

impl Section {
    /// Lift, drag and pitching moment coefficients, the last about the quarter chord, and which part of the flow has
    /// separated. `out` is the part of the way to the tip, `aileron` and `flaps` what these do at their angles, and
    /// `friction` compared with that at `USUAL_FLOW`.
    ///
    /// The flow lets go from the trailing edge first, then further and further forward. While it does, lift is lost
    /// at once, drag grows with the square of what is lost (Kirchhoff's flow past a plate), and what lift is left
    /// moves back, which pushes the nose down.
    pub fn coefficients(
        &self,
        angle: f64,
        out: f64,
        aileron: Hinged,
        flaps: Hinged,
        friction: f64,
        skin: &Skin,
    ) -> [f64; 4] {
        let a = angle - self.zero_lift + aileron.turns + flaps.turns;
        // A lowered aileron makes its slice stall earlier. Lowered flaps give more lift before the stall,
        // by about 60% of what they add below it (usual in wind tunnels).
        let [lifts, stalls] = skin.lift();
        let limit = self.stall * stalls + self.tip * out * out - 0.3 * aileron.turns + 0.6 * flaps.turns;
        let shift = flaps.shifts;
        let above = 1.0 / (1.0 + (-(a - limit) / self.stall_width).exp());
        let below = 1.0 / (1.0 + ((a + 0.8 * self.stall) / self.stall_width).exp());
        let separated = above + below;
        let attached = self.lift_slope * lifts * a.clamp(-0.6, 0.6);
        // A plate, which the camber, the round nose and the control turn a little.
        let sine = angle.sin();
        let square = plate((angle + 0.5 * (a - angle)).sin(), SLENDER);
        let lift = attached * (1.0 - separated) + square * angle.cos() * separated;
        let outside = self.drag_below * (self.laminar_low + shift - attached).max(0.0).powi(2)
            + self.drag_above * (attached - self.laminar_high - shift).max(0.0).powi(2)
            + THICKENS.1 * (attached - THICKENS.0 - shift).max(0.0).powi(2);
        let drag = ((friction * skin.drag(self.drag) + outside).min(0.1) + flaps.drags) * (1.0 - separated)
            + (0.03 + square * sine) * separated * separated;
        // A lowered aileron or flap also twists the wing nose down.
        let own = self.moment - aileron.twists - flaps.twists;
        let square = lift * angle.cos() + drag * sine;
        let back = (SHIFTS[0] + SHIFTS[1] * sine * sine) * separated * (2.0 - separated);
        [lift, drag, own * (1.0 - separated) - back * square, separated]
    }
}

fn station(wing: &[Station], span: f64) -> Station {
    let i = (1..wing.len() - 1).find(|&i| span < wing[i].span).unwrap_or(wing.len() - 1);
    let (a, b) = (&wing[i - 1], &wing[i]);
    let t = ((span - a.span) / (b.span - a.span)).clamp(0.0, 1.0);
    let mix = |p: f64, q: f64| p + (q - p) * t;
    Station {
        span,
        chord: mix(a.chord, b.chord),
        leading_edge: mix(a.leading_edge, b.leading_edge),
        incidence: mix(a.incidence, b.incidence),
    }
}

/// Flow at `p` caused by a unit vortex that arrives from the rear at `left`, crosses to `right`
/// and leaves towards the rear. Closer to it than its `core`, metres, the flow gets slower again:
/// without one, it would be endlessly fast on the line itself.
fn horseshoe(left: DVec3, right: DVec3, p: DVec3, core: f64) -> DVec3 {
    let core = core * core;
    let trailing = |from: DVec3| {
        let r = p - from;
        let (far, beside) = (r.length().max(1e-6), r.x * r.x + r.y * r.y);
        DVec3::Z.cross(r) * ((far + r.z) / (far * (beside + core)))
    };
    let (a, b) = (p - left, p - right);
    let cross = a.cross(b);
    let around = cross.length_squared() + core * (right - left).length_squared();
    let bound = if around < 1e-9 {
        DVec3::ZERO
    } else {
        cross / around * (right - left).dot(a.normalize_or_zero() - b.normalize_or_zero())
    };
    (trailing(right) - trailing(left) + bound) / (4.0 * PI)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glider::twin_iii;

    /// Induced drag for each squared lift at some height, from the lift of every slice and the flow
    /// that all of them, and the ground, cause there.
    fn induced(height: f64) -> f64 {
        let frame = Airframe::new(twin_iii());
        let mut wake = Wake::default();
        let steady = vec![DVec3::new(0.0, 0.08, 1.0) * 27.0; frame.sample_count()];
        let ground = Mirror { up: DVec3::Y, height };
        let mut flow = steady.clone();
        for _ in 0..400 {
            flow.copy_from_slice(&steady);
            frame.mirror(ground, &wake, &mut flow);
            frame.load(&flow, 1.225, &Controls::default(), &mut wake, 1.0);
        }
        let (mut lift, mut drag) = (0.0, 0.0);
        for (i, s) in frame.slices.iter().enumerate() {
            let own = wake.circulation[i] * s.width;
            let row = &frame.influence[i * SLICES..(i + 1) * SLICES];
            let down: f64 = row.iter().zip(&wake.circulation).map(|(a, b)| a * b).sum();
            lift += own;
            drag -= own * (down + flow[i].y - steady[i].y);
        }
        drag / (lift * lift)
    }

    /// Wieselsberger (1922), from Prandtl's theory of the biplane: what the ground takes off.
    #[test]
    fn the_ground_reduces_induced_drag_as_theory_says() {
        let far = induced(1e6);
        // The formula counts from the wing, which is above the centre of gravity and rises outwards.
        let wing = 0.15 + 0.4 * 9.0 * 3.5f64.to_radians().tan();
        for part in [0.08, 0.12, 0.2, 0.3, 0.45] {
            let left = induced(part * 18.0 - wing) / far;
            let theory = 1.0 - (1.0 - 1.32 * part) / (1.05 + 7.4 * part);
            println!("height {part} span: {left:.3} of the induced drag, theory {theory:.3}");
            assert!((left - theory).abs() < 0.06);
        }
    }
}
