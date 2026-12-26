//! The glider in motion.

use crate::aero::{Airframe, Controls, Load, Mirror, Wake};
use crate::air::{self, Air, Water};
use crate::gear::{Contacts, Damage, Motion};
use crate::geo::{Frame, Geodetic};
use crate::glider::Glider;
use crate::ground::Ground;
use crate::instruments::{Around, Instruments};
use crate::launch::Launch;
use crate::magnetism::Magnetism;
use crate::scenery::{self, Moving, Obstacle};
use crate::skin::Skin;
use crate::yarn::Yarn;
use glam::{DMat3, DQuat, DVec3};

pub const GRAVITY: f64 = 9.80665;
/// The simulation always advances by this much, whatever the display does.
pub const STEP: f64 = 1.0 / 240.0;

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
    /// Airspeed that would press as much on the pitot tube at sea level, m/s.
    pub indicated_airspeed: f64,
    pub true_airspeed: f64,
    pub height: f64,
    pub climb: f64,
    /// Climb once speed changes are taken out. Like the real probe, it is fooled by horizontal gusts.
    pub total_energy_climb: f64,
    /// Degrees. Positive when the air comes from the right.
    pub sideslip: f64,
    pub angle_of_attack: f64,
    /// Load on the pilot across the wing, in g.
    pub load_factor: f64,
    /// How hard separated flow shakes the glider, m/s2 (root mean square). It can be felt from about `FELT`.
    pub shaking: f64,
    /// Height of the lowest wheel above the ground, metres. Infinite when the ground is unknown.
    pub clearance: f64,
    /// Speed over the ground, m/s.
    pub ground_speed: f64,
    /// What falls on the glider, and what its wing carries.
    pub water: Water,
    pub skin: Skin,
}

/// How the last landing went. It starts at the first touch, and again after half a minute in the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    /// When the wheels first touched.
    pub time: f64,
    /// Airspeed and sink rate then, m/s.
    pub airspeed: f64,
    pub sink: f64,
    /// Most felt since, in g.
    pub hardest: f64,
    /// Distance covered over the ground since, metres.
    pub distance: f64,
    /// Whether it has come to a stop.
    pub stopped: bool,
}

/// The weakest shaking that half of all people notice, m/s2 (ISO 2631-1).
pub const FELT: f64 = 0.015;

/// A descent the gear must take without any damage, m/s (CS 22.473).
pub const FIRM: f64 = 1.77;

/// Nothing stands higher above the ground, metres: large pylons.
const TALLEST: f64 = 110.0;

pub struct Flight {
    pub airframe: Airframe,
    pub state: State,
    pub controls: Controls,
    /// The truth, and what the cockpit shows.
    pub readings: Readings,
    pub instruments: Instruments,
    pub(crate) magnetism: Magnetism,
    pub time: f64,
    /// The ground below, if the glider can touch it.
    pub ground: Option<Box<dyn Ground>>,
    pub contacts: Contacts,
    pub landing: Option<Landing>,
    /// What pulls it off the ground, until the cable has been put away.
    pub launch: Option<Launch>,
    /// The yaw string, once somebody has tied one.
    pub yarn: Option<Yarn>,
    /// When the wheels last touched, and until when the ground is known to be far.
    pub(crate) touched: f64,
    pub(crate) far_until: f64,
    /// What stands around, and the frame it is seen from. Looked up again after some metres.
    pub(crate) around: Option<(Frame, Vec<Obstacle>)>,
    pub(crate) wake: Wake,
    pub(crate) flow: Vec<DVec3>,
    near_ground: Vec<DVec3>,
    pub(crate) pending: f64,
    /// What the pilot feels, m/s², in body axes.
    pub(crate) felt: DVec3,
    /// Position and attitude of the hull one step ago.
    pub(crate) before: (DVec3, DQuat),
    /// The instruments show another place and time.
    woken: bool,
}

impl Flight {
    /// Starts in a steady glide relative to the air at that place.
    pub fn new(glider: Glider, place: Geodetic, heading: f64, airspeed: f64, air: &impl Air) -> Self {
        let airframe = Airframe::new(glider);
        let mut wake = Wake::default();
        let weather = air.state(place.height);
        let density = air::density_of(weather);
        let flaps = airframe.glider.best_flaps(airspeed * (density / air::SEA_LEVEL_DENSITY).sqrt(), 1.0);
        let held = Controls { flaps, wheel_up: airframe.glider.wheel_drag.is_some(), ..Default::default() };
        let glide =
            trim_with(&airframe, airspeed, density, held, &mut wake).expect("no steady glide at this speed");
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
        let flow = vec![DVec3::ZERO; airframe.sample_count()];
        let controls = Controls { trim: glide.trim, ..held };
        let magnetism = Magnetism::new(YEAR);
        let around = Around {
            static_pressure: weather.0,
            temperature: weather.1,
            airspeed,
            at_probe: airspeed,
            felt: DVec3::Y * GRAVITY,
            field: attitude.inverse() * (frame.axes * magnetism.at(place)),
            rotation: DVec3::ZERO,
        };
        let mut instruments = Instruments::new(&around, 1013.25);
        instruments.settle(-glide.sink, &around);
        let mut flight = Self {
            airframe,
            state,
            controls,
            readings: Readings::default(),
            instruments,
            magnetism,
            time: 0.0,
            ground: None,
            contacts: Contacts::default(),
            landing: None,
            launch: None,
            yarn: None,
            touched: f64::MIN,
            far_until: 0.0,
            around: None,
            wake,
            near_ground: flow.clone(),
            flow,
            pending: 0.0,
            felt: DVec3::Y * GRAVITY,
            before: (DVec3::ZERO, DQuat::IDENTITY),
            woken: false,
        };
        flight.step(air);
        flight.readings.total_energy_climb = -glide.sink;
        flight
    }

    /// Puts the glider on the ground, still, on its first two wheels with the wings level.
    pub fn stand(&mut self, latitude: f64, longitude: f64, heading: f64, ground: Box<dyn Ground>) {
        let mut place = Geodetic { lat: latitude, lon: longitude, height: 0.0 };
        place.height = ground.height(place, 0.0, 0.0) + self.below();
        let frame = Frame::at(place);
        let pitch = self.airframe.glider.stance();
        let turn = DMat3::from_rotation_y(-heading) * DMat3::from_rotation_x(pitch);
        self.state = State {
            position: frame.origin,
            velocity: DVec3::ZERO,
            attitude: DQuat::from_mat3(&(frame.axes * turn)).normalize(),
            rotation: DVec3::ZERO,
        };
        self.wake = Wake::default();
        // The wings already hang from the hull.
        if let Some(beam) = self.airframe.beam() {
            beam.settle(&mut self.wake.swing, self.airframe.glider.mass * GRAVITY, 0.0, 1.0);
        }
        self.before = self.hull();
        self.contacts = Contacts::default();
        (self.landing, self.launch, self.far_until, self.around) = (None, None, 0.0, None);
        (self.readings, self.woken) = (Readings::default(), true);
        self.ground = Some(ground);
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
        let (part, now) = (self.pending / STEP, self.hull());
        (self.before.0.lerp(now.0, part), self.before.1.slerp(now.1, part))
    }

    /// Where the hull is: beside the state of the whole glider, by as much as it swings against the wings.
    pub(crate) fn hull(&self) -> (DVec3, DQuat) {
        let (s, swing) = (&self.state, &self.wake.swing);
        let up = self.airframe.hull(&self.wake)[0];
        let roll = self.airframe.beam().map_or(0.0, |b| -b.against.hull * swing.at[1]);
        (s.position + s.attitude * DVec3::Y * up, s.attitude * DQuat::from_rotation_z(roll))
    }

    /// Height of the wing tips above where they would be without any load, seen from the hull, metres: the left one,
    /// then the right one.
    pub fn tips(&self) -> [f64; 2] {
        let [together, against] = self.wake.swing.at;
        [together - against, together + against]
    }

    /// For the drawing: factors of u², u³, u⁴ and u⁵ in the height of each wing, where `u` is a part of its span.
    pub fn bent(&self) -> [glam::DVec4; 2] {
        let Some(b) = self.airframe.beam() else { return [glam::DVec4::ZERO; 2] };
        let [together, against] = self.wake.swing.at;
        [-1.0, 1.0].map(|side| b.together.shape * together + b.against.shape * (side * against))
    }

    /// Wind at the glider: east, up and south, m/s.
    pub fn wind(&self) -> DVec3 {
        let s = &self.state;
        let middle = *self.flow.last().unwrap();
        let axes = Frame::at(Geodetic::from_ecef(s.position)).axes;
        axes.transpose() * (s.attitude * middle + s.velocity)
    }

    pub fn step(&mut self, air: &impl Air) {
        self.before = self.hull();
        let place = Geodetic::from_ecef(self.state.position);
        let up = Frame::at(place).axes.y_axis;
        let weather = air.state(place.height);
        let density = air::density_of(weather);
        let axes = Frame::at(place).axes;
        let clearance = self.clearance(place);
        let mirror = self
            .ground
            .is_some()
            .then(|| Mirror { up: self.state.attitude.inverse() * up, height: clearance + self.below() });
        // A tow plane leaves its whirls in the air.
        let whirls = self.launch.as_ref().and_then(|l| l.whirls(self.state.position, density));
        let mut load = match whirls {
            Some(whirls) => {
                self.air_load(&|place: DVec3| air.velocity(place) + whirls.at(place), density, mirror)
            }
            None => self.air_load(air, density, mirror),
        };
        // A wing tip may touch long before the wheels, in a steep bank or along a slope.
        if clearance < self.airframe.span() {
            let pushed = self.touch(place, axes);
            load.force += pushed.force;
            load.moment += pushed.moment;
        }

        if clearance < TALLEST {
            let pushed = self.collide(place);
            load.force += pushed.force;
            load.moment += pushed.moment;
        }

        if let (Some(launch), Some(ground)) = (&mut self.launch, &self.ground) {
            let pulled = launch.step(&self.state, air, ground.as_ref(), self.contacts.touching(), STEP);
            load.force += pulled.force;
            load.moment += pulled.moment;
            if launch.is_over() {
                self.launch = None;
            }
        }

        self.airframe.swing(&load, &mut self.wake, STEP);
        let water = air.water(self.state.position);
        self.readings.water = water;
        self.wake.skin.gather(water, weather.1, self.readings.true_airspeed, STEP);
        let g = &self.airframe.glider;
        let s = &mut self.state;
        let felt = load.force / g.mass;
        let acceleration = s.attitude * felt - up * GRAVITY;
        // People and instruments sit in the hull.
        let felt = felt + DVec3::Y * self.airframe.hull(&self.wake)[2];
        s.velocity += acceleration * STEP;
        s.position += s.velocity * STEP;

        let inertia = DVec3::from(g.inertia);
        let turning = s.rotation.cross(inertia * s.rotation);
        s.rotation += (load.moment - turning) / inertia * STEP;
        s.attitude = (s.attitude * DQuat::from_scaled_axis(s.rotation * STEP)).normalize();
        self.time += STEP;

        let last = self.readings;
        self.felt = felt;
        self.read(felt, clearance, weather);
        let speed = self.readings.true_airspeed;
        if last.true_airspeed > 0.0 {
            let gaining = (speed * speed - last.true_airspeed.powi(2)) / (2.0 * GRAVITY * STEP);
            self.readings.total_energy_climb += gaining;
        }
        let field = self.state.attitude.inverse() * (axes * self.magnetism.at(place));
        let around = Around {
            static_pressure: weather.0,
            temperature: weather.1,
            airspeed: speed,
            at_probe: speed,
            felt,
            field,
            rotation: self.state.rotation,
        };
        if self.woken {
            // They have been standing here for a while.
            self.instruments = Instruments::new(&around, self.instruments.subscale);
            self.instruments.settle(0.0, &around);
            self.woken = false;
        }
        self.instruments.step(&around, STEP);
        if let Some(yarn) = &mut self.yarn {
            yarn.step(*self.flow.last().unwrap(), self.state.rotation, felt, density, STEP);
        }
        self.follow_landing();
    }

    /// Works out what can be read from the state and from the air at the middle of the glider.
    pub(crate) fn read(&mut self, felt: DVec3, clearance: f64, weather: (f64, f64)) {
        let middle = *self.flow.last().unwrap();
        let place = Geodetic::from_ecef(self.state.position);
        let up = Frame::at(place).axes.y_axis;
        let speed = middle.length();
        let climb = self.state.velocity.dot(up);
        self.readings = Readings {
            indicated_airspeed: speed * (air::density_of(weather) / air::SEA_LEVEL_DENSITY).sqrt(),
            true_airspeed: speed,
            height: place.height,
            climb,
            total_energy_climb: climb,
            sideslip: (-middle.x).atan2(middle.z).to_degrees(),
            angle_of_attack: middle.y.atan2(middle.z).to_degrees(),
            load_factor: felt.y / GRAVITY,
            shaking: self.wake.shaking / self.airframe.glider.mass,
            clearance,
            ground_speed: (self.state.velocity - up * climb).length(),
            water: self.readings.water,
            skin: self.wake.skin,
        };
    }

    /// Height above sea level of the ground below, if the glider is close to it.
    pub fn ground_height(&self) -> Option<f64> {
        let r = &self.readings;
        (r.clearance < 200.0).then(|| r.height - r.clearance - self.below())
    }

    /// How far the lowest wheel hangs below the centre of gravity when the glider is level.
    fn below(&self) -> f64 {
        let g = &self.airframe.glider;
        g.wheels.iter().map(|w| w.radius - w.height).fold(0.0, f64::max) - g.cg_below
    }

    /// Height of the wheels above the ground, looked up only as often as needed.
    fn clearance(&mut self, place: Geodetic) -> f64 {
        /// Nothing in the flight envelope closes in on the ground faster, m/s.
        const FASTEST: f64 = 150.0;
        let Some(ground) = &self.ground else { return f64::INFINITY };
        if self.time < self.far_until {
            return self.readings.clearance + self.readings.climb * STEP;
        }
        let clearance = place.height - ground.height(place, 0.0, 0.0) - self.below();
        self.far_until = self.time + (clearance - 60.0).clamp(0.0, 300.0) / FASTEST;
        clearance
    }

    fn touch(&mut self, place: Geodetic, axes: DMat3) -> Load {
        let Some(ground) = &self.ground else { return Load::default() };
        let (g, s, c) = (&self.airframe.glider, &self.state, &self.controls);
        let local = axes.transpose();
        let attitude = local * DMat3::from_quat(s.attitude);
        let motion = Motion {
            attitude,
            velocity: local * s.velocity,
            rotation: attitude * s.rotation,
            height: place.height,
            rudder: c.rudder,
            brake: ((c.airbrakes - g.brake_from) / (1.0 - g.brake_from)).clamp(0.0, 1.0),
            ground: &|east, south| ground.height(place, east, south),
            surface: &|east, south| ground.surface(place, east, south),
        };
        self.contacts.push(
            &g.wheels,
            &g.skids,
            c.wheel_up && g.wheel_drag.is_some(),
            DVec3::new(0.0, g.cg_below, -g.cg_aft),
            &motion,
            STEP,
        )
    }

    /// Runs into trees, buildings and cables.
    fn collide(&mut self, place: Geodetic) -> Load {
        /// Distance flown before looking around again, metres.
        const AGAIN: f64 = 5.0;
        let Some(ground) = &self.ground else { return Load::default() };
        let (g, s) = (&self.airframe.glider, &self.state);
        let near = |(frame, _): &(Frame, _)| (frame.origin - s.position).length() < AGAIN;
        if !self.around.as_ref().is_some_and(near) {
            let reach = self.airframe.span() / 2.0 + AGAIN + 1.0;
            self.around = Some((Frame::at(place), ground.obstacles(place, reach)));
        }
        let (frame, obstacles) = self.around.as_ref().unwrap();
        if obstacles.is_empty() {
            return Load::default();
        }
        let local = frame.axes.transpose();
        let attitude = local * DMat3::from_quat(s.attitude);
        let moving = Moving {
            attitude,
            position: frame.to_local(s.position),
            velocity: local * s.velocity,
            rotation: attitude * s.rotation,
        };
        let datum = DVec3::new(0.0, g.cg_below, -g.cg_aft);
        scenery::collide(obstacles, &g.skids, datum, &moving, &mut self.contacts.damage)
    }

    fn follow_landing(&mut self) {
        /// Longer than any bounce, shorter than any circuit, seconds.
        const AWAY: f64 = 30.0;
        let r = self.readings;
        if self.launch.as_ref().is_some_and(|l| l.holds()) {
            // Rolling behind a cable is no landing.
            self.landing = None;
            return;
        }
        if self.contacts.touching() {
            if self.landing.is_none() || self.time - self.touched > AWAY {
                self.landing = Some(Landing {
                    time: self.time,
                    airspeed: r.indicated_airspeed,
                    sink: -r.climb,
                    hardest: 0.0,
                    distance: 0.0,
                    stopped: false,
                });
            }
            self.touched = self.time;
        }
        if let Some(landing) = &mut self.landing {
            landing.hardest = landing.hardest.max(r.load_factor);
            if self.time - self.touched < AWAY && !landing.stopped {
                landing.distance += r.ground_speed * STEP;
                landing.stopped = self.contacts.touching() && r.ground_speed < 0.1;
            }
        }
    }

    pub fn damage(&self) -> Option<Damage> {
        self.contacts.damage
    }

    fn air_load(&mut self, air: &impl Air, density: f64, mirror: Option<Mirror>) -> Load {
        let s = &self.state;
        let back = s.attitude.inverse();
        for (flow, point) in self.flow.iter_mut().zip(self.airframe.sample_points()) {
            let wind = air.velocity(s.position + s.attitude * point);
            *flow = back * (wind - s.velocity) - s.rotation.cross(point);
        }
        // The outer half of a broken wing carries nothing any more.
        let lost = match self.contacts.damage {
            Some(Damage { part: "left wing", .. }) => -1.0,
            Some(Damage { part: "right wing", .. }) => 1.0,
            _ => 0.0,
        };
        if lost != 0.0 {
            let inner = self.airframe.span() / 4.0;
            for (flow, point) in self.flow.iter_mut().zip(self.airframe.sample_points()) {
                if point.x * lost > inner {
                    *flow = DVec3::ZERO;
                }
            }
        }
        // Kept apart: the instruments and the pilot care about the air, not about the mirror.
        if let Some(mirror) = mirror {
            self.near_ground.copy_from_slice(&self.flow);
            if self.airframe.mirror(mirror, &self.wake, &mut self.near_ground) {
                return self.airframe.load(&self.near_ground, density, &self.controls, &mut self.wake, STEP);
            }
        }
        self.airframe.load(&self.flow, density, &self.controls, &mut self.wake, STEP)
    }
}

/// The field of the earth changes a little every year; clouds and wind don't care which one it is.
const YEAR: f64 = 2026.5;

/// Finds the steady glide at a true airspeed, or nothing if the glider cannot hold it.
pub fn trim(frame: &Airframe, airspeed: f64, density: f64, airbrakes: f64, wake: &mut Wake) -> Option<Trim> {
    trim_with(frame, airspeed, density, Controls { airbrakes, ..Default::default() }, wake)
}

/// The same with flaps, airbrakes and wheel as in `held`.
pub fn trim_with(
    frame: &Airframe,
    airspeed: f64,
    density: f64,
    held: Controls,
    wake: &mut Wake,
) -> Option<Trim> {
    let weight = frame.glider.mass * GRAVITY;
    let mut unknowns = [0.02f64, 0.0f64]; // angle of attack, trim lever
    let mut solve = |u: [f64; 2]| {
        let flow = DVec3::new(0.0, u[0].sin(), u[0].cos()) * airspeed;
        let controls = Controls { trim: u[1], ..held };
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
