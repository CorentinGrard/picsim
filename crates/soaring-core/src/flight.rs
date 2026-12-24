//! The glider in motion.

use crate::aero::{Airframe, Controls, Load, Wake};
use crate::air::{self, Air};
use crate::geo::{Frame, Geodetic};
use crate::glider::Glider;
use glam::{DMat3, DQuat, DVec3};

pub const GRAVITY: f64 = 9.80665;
/// The simulation always advances by this much, whatever the display does.
pub const STEP: f64 = 1.0 / 240.0;
/// Delay of the variometer, as for a good electronic one, seconds. Mechanical ones take about 3.
const VARIO_DELAY: f64 = 1.5;

#[derive(Clone, Debug)]
pub struct State {
    /// Centre of gravity, earth-centred.
    pub position: DVec3,
    /// Relative to the ground, in earth-centred axes, m/s.
    pub velocity: DVec3,
    /// Turns body axes (x right, y up, z rear) into earth-centred ones.
    pub attitude: DQuat,
    /// Turn rate in body axes, rad/s.
    pub rotation: DVec3,
}

/// Steady straight glide.
#[derive(Clone, Copy, Debug)]
pub struct Trim {
    /// Angle between the fuselage and the airflow, radians.
    pub angle_of_attack: f64,
    /// Angle of the flight path below the horizon, radians.
    pub descent: f64,
    /// Trim lever that holds it with the stick released.
    pub trim: f64,
    pub sink: f64,
}

/// What instruments and pilot can feel.
#[derive(Clone, Copy, Debug, Default)]
pub struct Readings {
    /// Airspeed as the instrument shows it, m/s.
    pub indicated_airspeed: f64,
    pub true_airspeed: f64,
    pub height: f64,
    pub climb: f64,
    /// Climb once speed changes are taken out. Like the real probe, it is fooled by horizontal gusts.
    pub total_energy_climb: f64,
    /// The same as the variometer shows it, late and smoothed.
    pub vario: f64,
    /// Degrees. Positive when the air comes from the right.
    pub sideslip: f64,
    pub angle_of_attack: f64,
    /// Load on the pilot across the wing, in g.
    pub load_factor: f64,
}

pub struct Flight {
    pub airframe: Airframe,
    pub state: State,
    pub controls: Controls,
    pub readings: Readings,
    pub time: f64,
    wake: Wake,
    flow: Vec<DVec3>,
    pending: f64,
    /// Position and attitude one step ago.
    before: (DVec3, DQuat),
}

impl Flight {
    /// Starts in a steady glide relative to the air at that place.
    pub fn new(glider: Glider, place: Geodetic, heading: f64, airspeed: f64, air: &impl Air) -> Self {
        let airframe = Airframe::new(glider);
        let mut wake = Wake::default();
        let glide = trim(&airframe, airspeed, air::density(place.height), 0.0, &mut wake)
            .expect("no steady glide at this speed");
        let frame = Frame::at(place);
        let turn = DMat3::from_rotation_y(-heading);
        let pitch = glide.angle_of_attack - glide.descent;
        let attitude = DQuat::from_mat3(&(frame.axes * turn * DMat3::from_rotation_x(pitch))).normalize();
        let along = DVec3::new(0.0, -glide.descent.sin(), -glide.descent.cos());
        let state = State {
            position: frame.origin,
            velocity: frame.axes * turn * along * airspeed + air.velocity(frame.origin),
            attitude,
            rotation: DVec3::ZERO,
        };
        let before = (state.position, state.attitude);
        let flow = vec![DVec3::ZERO; airframe.sample_count()];
        let controls = Controls { trim: glide.trim, ..Default::default() };
        let mut flight = Self {
            airframe,
            state,
            controls,
            readings: Readings::default(),
            time: 0.0,
            wake,
            flow,
            pending: 0.0,
            before,
        };
        flight.step(air);
        flight.readings.total_energy_climb = -glide.sink;
        flight.readings.vario = -glide.sink;
        flight
    }

    /// Advances by `seconds`, in whole steps. What is left over waits for the next call.
    pub fn advance(&mut self, seconds: f64, air: &impl Air) {
        self.pending += seconds;
        while self.pending >= STEP {
            self.pending -= STEP;
            self.step(air);
        }
    }

    /// Position and attitude to display. Steps and pictures rarely fall at the same instant, so
    /// this blends the last two steps; otherwise the view would shake.
    pub fn shown(&self) -> (DVec3, DQuat) {
        let part = self.pending / STEP;
        (self.before.0.lerp(self.state.position, part), self.before.1.slerp(self.state.attitude, part))
    }

    /// Wind at the glider: east, up and south, m/s.
    pub fn wind(&self) -> DVec3 {
        let s = &self.state;
        let middle = *self.flow.last().unwrap();
        let axes = Frame::at(Geodetic::from_ecef(s.position)).axes;
        axes.transpose() * (s.attitude * middle + s.velocity)
    }

    pub fn step(&mut self, air: &impl Air) {
        self.before = (self.state.position, self.state.attitude);
        let place = Geodetic::from_ecef(self.state.position);
        let up = Frame::at(place).axes.y_axis;
        let density = air::density(place.height);
        let load = self.air_load(air, density);

        let g = &self.airframe.glider;
        let s = &mut self.state;
        let felt = load.force / g.mass;
        let acceleration = s.attitude * felt - up * GRAVITY;
        s.velocity += acceleration * STEP;
        s.position += s.velocity * STEP;

        let inertia = DVec3::from(g.inertia);
        let turning = s.rotation.cross(inertia * s.rotation);
        s.rotation += (load.moment - turning) / inertia * STEP;
        s.attitude = (s.attitude * DQuat::from_scaled_axis(s.rotation * STEP)).normalize();
        self.time += STEP;

        let middle = *self.flow.last().unwrap();
        let speed = middle.length();
        let climb = s.velocity.dot(up);
        let last = &self.readings;
        let gaining = if last.true_airspeed > 0.0 {
            (speed * speed - last.true_airspeed.powi(2)) / (2.0 * GRAVITY * STEP)
        } else {
            0.0
        };
        let total_energy_climb = climb + gaining;
        let vario = last.vario + (total_energy_climb - last.vario) * STEP / VARIO_DELAY;
        self.readings = Readings {
            indicated_airspeed: speed * (density / air::SEA_LEVEL_DENSITY).sqrt(),
            true_airspeed: speed,
            height: place.height,
            climb,
            total_energy_climb,
            vario,
            sideslip: (-middle.x).atan2(middle.z).to_degrees(),
            angle_of_attack: middle.y.atan2(middle.z).to_degrees(),
            load_factor: felt.y / GRAVITY,
        };
    }

    fn air_load(&mut self, air: &impl Air, density: f64) -> Load {
        let s = &self.state;
        let back = s.attitude.inverse();
        for (flow, point) in self.flow.iter_mut().zip(self.airframe.sample_points()) {
            let wind = air.velocity(s.position + s.attitude * point);
            *flow = back * (wind - s.velocity) - s.rotation.cross(point);
        }
        self.airframe.load(&self.flow, density, &self.controls, &mut self.wake, STEP)
    }
}

/// Finds the steady glide at a true airspeed, or nothing if the glider cannot hold it.
pub fn trim(frame: &Airframe, airspeed: f64, density: f64, airbrakes: f64, wake: &mut Wake) -> Option<Trim> {
    let weight = frame.glider.mass * GRAVITY;
    let mut unknowns = [0.02f64, 0.0f64]; // angle of attack, trim lever
    let mut solve = |u: [f64; 2]| {
        let flow = DVec3::new(0.0, u[0].sin(), u[0].cos()) * airspeed;
        let controls = Controls { trim: u[1], airbrakes, ..Default::default() };
        let load = frame.settled_load(&vec![flow; frame.sample_count()], density, &controls, wake);
        let along = load.force.dot(flow) / airspeed;
        let across = (load.force.length_squared() - along * along).sqrt() * load.force.y.signum();
        // In a steady glide the air carries exactly the weight and does not turn the glider.
        let error = [(across.signum() * load.force.length() - weight) / weight, load.moment.x / weight];
        (error, along.atan2(across))
    };
    for _ in 0..40 {
        let (e, descent) = solve(unknowns);
        if e[0].abs() < 1e-7 && e[1].abs() < 1e-7 {
            let [angle_of_attack, trim] = unknowns;
            return (trim.abs() <= 1.5).then_some(Trim {
                angle_of_attack,
                descent,
                trim,
                sink: airspeed * descent.sin(),
            });
        }
        let d = 1e-5;
        let (a, _) = solve([unknowns[0] + d, unknowns[1]]);
        let (b, _) = solve([unknowns[0], unknowns[1] + d]);
        let j = [[(a[0] - e[0]) / d, (b[0] - e[0]) / d], [(a[1] - e[1]) / d, (b[1] - e[1]) / d]];
        let determinant = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        if determinant.abs() < 1e-12 {
            return None;
        }
        let step = [
            (e[0] * j[1][1] - e[1] * j[0][1]) / determinant,
            (e[1] * j[0][0] - e[0] * j[1][0]) / determinant,
        ];
        unknowns[0] -= step[0].clamp(-0.05, 0.05);
        unknowns[1] -= step[1].clamp(-0.5, 0.5);
    }
    None
}
