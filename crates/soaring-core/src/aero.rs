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
    /// Fraction covered by the aileron, positive on the right wing and negative on the left.
    aileron: f64,
    airbrake: f64,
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
}

/// What the air remembers from one step to the next, and where the wings that it bends are.
#[derive(Clone, Debug)]
pub struct Wake {
    pub swing: Swing,
    circulation: Vec<f64>,
    /// Upward flow at the tailplane. It arrives later than it leaves the wing.
    at_tail: f64,
}

impl Default for Wake {
    fn default() -> Self {
        Self { swing: Swing::default(), circulation: vec![0.0; SLICES], at_tail: 0.0 }
    }
}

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
                    let (a, b) = (left.abs().min(right.abs()), left.abs().max(right.abs()));
                    ((b.min(to) - a.max(from)) / (b - a)).clamp(0.0, 1.0)
                };
                let wash_at_tail =
                    horseshoe(DVec3::new(left, at.y, at.z), DVec3::new(right, at.y, at.z), tail).y;
                // A short, wide slice changes its own flow so much that larger steps would overshoot.
                let own = 0.5 * s.chord * glider.section.lift_slope / (PI * (right - left));
                Slice {
                    at,
                    ends: [left, right].map(|x| DVec3::new(x, height(x), at.z)),
                    chord: s.chord,
                    width: right - left,
                    rearward,
                    upward,
                    aileron: covered(glider.aileron_span) * x.signum(),
                    airbrake: covered(glider.airbrake_span),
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
        Self { glider, slices, influence, beam }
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
        for (flow, point) in flow.iter_mut().zip(points) {
            let height = ground.height + point.dot(ground.up);
            let below = point - ground.up * (2.0 * height.max(0.3));
            let sum = self
                .slices
                .iter()
                .zip(&wake.circulation)
                .fold(DVec3::ZERO, |sum, (s, c)| sum + horseshoe(s.ends[0], s.ends[1], below) * *c);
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
            (if lowered > 0.0 { lowered * down } else { lowered * up }).to_radians() * g.aileron_effect
        };

        let old = wake.circulation.clone();
        let half = self.span() / 2.0;
        let mut pushed = [0.0; 2];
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
            let deflection =
                if s.aileron == 0.0 { 0.0 } else { aileron(s.aileron.signum()) * s.aileron.abs() };
            let brake = s.airbrake * c.airbrakes;
            let (mut lift, mut drag) = g.section.coefficients(v.y.atan2(v.x), deflection, c.flaps);
            lift -= g.airbrake_lift * brake;
            drag += g.airbrake_drag * brake;

            let wanted = 0.5 * speed * s.chord * lift;
            wake.circulation[i] += (wanted - old[i]) * s.response;

            let along = (s.rearward * v.x + upward * v.y) / speed;
            let across = (upward * v.x - s.rearward * v.y) / speed;
            let pressure = 0.5 * density * speed * speed * s.chord * s.width;
            let lift = density * speed * wake.circulation[i] * s.width;
            let force = across * lift + along * (pressure * drag);
            load.add(at, force);
            if let Some(b) = &self.beam {
                let u = s.at.x.abs() / half;
                pushed[0] += force.y * b.together.height(u);
                pushed[1] += force.y * b.against.height(u) * s.at.x.signum();
            }
            // A lowered aileron or flap also twists the slice nose down.
            let moment = g.section.moment - 0.6 * (deflection + FLAP_EFFECT * c.flaps.to_radians());
            load.moment.x += pressure * s.chord * moment;
        }

        wake.swing.push = pushed;

        let hull = DVec3::Y * self.hull(wake)[1];
        let t = flow[SLICES] - hull;
        let wash: f64 = self.slices.iter().zip(&wake.circulation).map(|(s, c)| s.wash_at_tail * c).sum();
        let delay = g.tailplane.aft / t.length().max(5.0);
        wake.at_tail += (wash - wake.at_tail) * (dt / delay).min(1.0);

        let elevator = travel(c.elevator, g.tailplane.travel) + travel(c.trim, g.trim_travel);
        let elevator = elevator.clamp(-g.tailplane.travel.0, g.tailplane.travel.1);
        // Elevator up (stick back) pushes the tail down.
        let (lift, drag) = tail_force(&g.tailplane, DVec2::new(t.z, t.y + wake.at_tail), elevator, density);
        load.add(self.point(&g.tailplane), DVec3::new(0.0, lift, drag));
        // Right pedal pushes the tail to the left.
        let (side, drag) = tail_force(&g.fin, DVec2::new(t.z, t.x), travel(c.rudder, g.fin.travel), density);
        load.add(self.point(&g.fin), DVec3::new(side, 0.0, drag));

        let b = flow[SLICES + 1] - hull;
        let half = 0.5 * density;
        let wheel = if c.wheel_up { 0.0 } else { g.wheel_drag.unwrap_or(0.0) };
        load.force += b * (half * b.length() * (g.body_drag + wheel));
        load.force.x += half * b.x.abs() * b.x * g.body_side * 0.6;
        // A slender body turns away from the flow (Munk).
        load.moment.x += density * g.body_volume * 0.9 * b.z * b.y;
        load.moment.y -= density * g.body_volume * 0.9 * b.z * b.x;
        load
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

/// Force across and along the axis. `flow` is (rearward, across).
fn tail_force(tail: &Tail, flow: DVec2, control: f64, density: f64) -> (f64, f64) {
    let speed = flow.length().max(0.1);
    let angle = flow.y.atan2(flow.x);
    let slope = 2.0 * PI * tail.effective_aspect / (tail.effective_aspect + 2.2);
    let wanted = slope * (angle + (tail.incidence + tail.effect * control).to_radians());
    // Levels off near its largest lift instead of growing for ever.
    let lift = 1.15 * (wanted / 1.15).tanh() * angle.cos();
    let drag = 0.007 + lift * lift / (PI * tail.effective_aspect) + 1.2 * angle.sin().powi(2);
    let pressure = 0.5 * density * speed * speed * tail.area;
    let (along, across) = (flow.x / speed, flow.y / speed);
    (pressure * (lift * along + drag * across), pressure * (drag * along - lift * across))
}

/// What a flap over the last 17% of the chord does, from thin aerofoil theory (Glauert 1927): the part of its
/// angle that counts as angle of attack, less 15% as for ailerons, and how far it moves the range of
/// lift coefficients where the flow stays laminar, per radian. 17% is usual; the true depth varies.
pub const FLAP_EFFECT: f64 = 0.43;
pub const FLAP_SHIFT: f64 = 1.50;

impl Section {
    /// Lift and drag coefficients. `aileron` is the change in angle of attack that it causes, and `flaps` an
    /// angle in degrees.
    pub fn coefficients(&self, angle: f64, aileron: f64, flaps: f64) -> (f64, f64) {
        let flaps = flaps.to_radians();
        let a = angle - self.zero_lift + aileron + FLAP_EFFECT * flaps;
        // A lowered aileron makes its slice stall earlier. Lowered flaps give more lift before the stall,
        // by about 60% of what they add below it (usual in wind tunnels).
        let limit = self.stall - 0.3 * aileron + 0.6 * FLAP_EFFECT * flaps;
        let shift = FLAP_SHIFT * flaps;
        let above = 1.0 / (1.0 + (-(a - limit) / self.stall_width).exp());
        let below = 1.0 / (1.0 + ((a + 0.8 * self.stall) / self.stall_width).exp());
        let separated = above + below;
        let attached = self.lift_slope * a.clamp(-0.6, 0.6);
        let lift = attached * (1.0 - separated) + (2.0 * angle).sin() * 0.9 * separated;
        let outside = self.drag_below * (self.laminar_low + shift - attached).max(0.0).powi(2)
            + self.drag_above * (attached - self.laminar_high - shift).max(0.0).powi(2);
        // Past about 12 degrees, the air no longer follows a flap.
        let outside = outside + 0.08 * (flaps.abs() - 0.21).max(0.0);
        let drag = (self.drag + outside).min(0.1) * (1.0 - separated)
            + (0.03 + 1.8 * angle.sin().powi(2)) * separated;
        (lift, drag)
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
/// and leaves towards the rear.
fn horseshoe(left: DVec3, right: DVec3, p: DVec3) -> DVec3 {
    let trailing = |from: DVec3| {
        let r = p - from;
        DVec3::Z.cross(r) / (r.length() * (r.length() - r.z))
    };
    let (a, b) = (p - left, p - right);
    let cross = a.cross(b);
    let bound = if cross.length_squared() < 1e-9 {
        DVec3::ZERO
    } else {
        cross / cross.length_squared() * (right - left).dot(a.normalize() - b.normalize())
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
