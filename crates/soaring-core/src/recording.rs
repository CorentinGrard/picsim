//! Flights kept to be seen again, exactly as they were flown.
//!
//! A recording holds the motion of the glider, its controls and the air it met, ten times a second. Shown again
//! through the same `Flight`, everything that follows from them works as it did: instruments, wings, yaw string. The
//! pilot can also take over at any moment and fly on from there.

use crate::aero::Controls;
use crate::flight::{Flight, State};
use crate::geo::{Frame, Geodetic};
use crate::instruments::Around;
use glam::{DMat3, DQuat, DVec3};
use std::io::{self, Read, Write};

/// Time between two moments, seconds.
pub const EVERY: f64 = 0.1;

/// Everything about the glider at one instant.
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    /// Since the start, seconds.
    pub time: f64,
    /// Earth-centred, as in `State`.
    pub position: DVec3,
    pub velocity: DVec3,
    pub attitude: DQuat,
    pub rotation: DVec3,
    pub controls: Controls,
    /// Air that meets the middle of the glider, and acceleration that the pilot feels, in body axes.
    pub flow: DVec3,
    pub felt: DVec3,
    /// How far the wings are bent (see `Swing::at`).
    pub bent: [f64; 2],
    /// Height of the wheels above the ground, and what they carry, N.
    pub clearance: f64,
    pub carried: f64,
    /// The far end of the cable or of the rope, if one holds the glider.
    pub cable: Option<DVec3>,
    /// The aeroplane that tows it.
    pub tug: Option<(DVec3, DQuat)>,
}

#[derive(Clone, Debug, Default)]
pub struct Recording {
    /// Written by whoever records: glider, weather, date and so on. Only they read it.
    pub about: String,
    pub moments: Vec<Moment>,
}

const MAGIC: &[u8] = b"SOARINGSIM FLIGHT 1\n";
/// Longest description and longest flight that make sense, to stay away from nonsense files.
const LONGEST: (u32, u32) = (1 << 20, 10 * 3600 * 48);

impl Recording {
    /// Seconds.
    pub fn length(&self) -> f64 {
        self.moments.last().map_or(0.0, |m| m.time)
    }

    /// Keeps the flight as it is now, if it is time to.
    pub fn follow(&mut self, flight: &Flight) {
        if self.moments.last().is_none_or(|last| flight.time - last.time > EVERY - 1e-6) {
            self.moments.push(flight.moment());
        }
    }

    /// The flight at any time, between the moments that were kept.
    pub fn at(&self, time: f64) -> Option<Moment> {
        let last = self.moments.len().checked_sub(1)?;
        let next = self.moments.partition_point(|m| m.time <= time);
        if next == 0 || next > last {
            return Some(self.moments[next.min(last)].clone());
        }
        let (a, b) = (&self.moments[next - 1], &self.moments[next]);
        let length = b.time - a.time;
        Some(a.between(b, (time - a.time) / length, length))
    }

    pub fn write(&self, to: &mut impl Write) -> io::Result<()> {
        to.write_all(MAGIC)?;
        to.write_all(&(self.about.len() as u32).to_le_bytes())?;
        to.write_all(self.about.as_bytes())?;
        to.write_all(&(self.moments.len() as u32).to_le_bytes())?;
        for m in &self.moments {
            m.write(to)?;
        }
        Ok(())
    }

    pub fn read(from: &mut impl Read) -> io::Result<Self> {
        let about = Self::read_about(from)?;
        let count = u32::from_le_bytes(take(from)?);
        if count > LONGEST.1 {
            return Err(io::Error::other("too long to be a flight"));
        }
        let moments = (0..count).map(|_| Moment::read(from)).collect::<io::Result<Vec<_>>>()?;
        // Times that go backwards would leave `at` lost.
        if moments.windows(2).any(|m| m[1].time <= m[0].time) {
            return Err(io::Error::other("the flight is damaged"));
        }
        Ok(Self { about, moments })
    }

    /// Only the description, which comes first.
    pub fn read_about(from: &mut impl Read) -> io::Result<String> {
        if take::<{ MAGIC.len() }>(from)? != MAGIC {
            return Err(io::Error::other("not a recorded flight"));
        }
        let length = u32::from_le_bytes(take(from)?);
        if length > LONGEST.0 {
            return Err(io::Error::other("the flight is damaged"));
        }
        let mut about = vec![0; length as usize];
        from.read_exact(&mut about)?;
        String::from_utf8(about).map_err(io::Error::other)
    }
}

fn take<const N: usize>(from: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

impl Moment {
    /// Part of the way to the next one, which comes `length` seconds later.
    fn between(&self, next: &Self, part: f64, length: f64) -> Self {
        let (a, b, t) = (self, next, part);
        let near = if t < 0.5 { a } else { b };
        let mix = |a: f64, b: f64| a + (b - a) * t;
        // Goes through both places at both speeds.
        let (t2, t3) = (t * t, t * t * t);
        let position = a.position
            + (b.position - a.position) * (3.0 * t2 - 2.0 * t3)
            + a.velocity * length * (t3 - 2.0 * t2 + t)
            + b.velocity * length * (t3 - t2);
        let (c, d) = (&a.controls, &b.controls);
        Self {
            time: mix(a.time, b.time),
            position,
            velocity: a.velocity.lerp(b.velocity, t),
            attitude: a.attitude.slerp(b.attitude, t),
            rotation: a.rotation.lerp(b.rotation, t),
            controls: Controls {
                aileron: mix(c.aileron, d.aileron),
                elevator: mix(c.elevator, d.elevator),
                rudder: mix(c.rudder, d.rudder),
                airbrakes: mix(c.airbrakes, d.airbrakes),
                trim: mix(c.trim, d.trim),
                flaps: mix(c.flaps, d.flaps),
                wheel_up: near.controls.wheel_up,
            },
            flow: a.flow.lerp(b.flow, t),
            felt: a.felt.lerp(b.felt, t),
            bent: [0, 1].map(|i| mix(a.bent[i], b.bent[i])),
            clearance: if a.clearance.is_finite() { mix(a.clearance, b.clearance) } else { b.clearance },
            carried: mix(a.carried, b.carried),
            cable: a.cable.zip(b.cable).map(|(a, b)| a.lerp(b, t)),
            tug: a.tug.zip(b.tug).map(|(a, b)| (a.0.lerp(b.0, t), a.1.slerp(b.1, t))),
        }
    }

    fn write(&self, to: &mut impl Write) -> io::Result<()> {
        let c = &self.controls;
        let holds = c.wheel_up as u8 | (self.cable.is_some() as u8) << 1 | (self.tug.is_some() as u8) << 2;
        to.write_all(&[holds])?;
        // Places need every digit, the rest does not.
        let mut exact = vec![self.time];
        exact.extend(self.position.to_array());
        exact.extend(self.cable.iter().flat_map(|p| p.to_array()));
        exact.extend(self.tug.iter().flat_map(|t| t.0.to_array()));
        for value in exact {
            to.write_all(&value.to_le_bytes())?;
        }
        let mut rest = Vec::with_capacity(40);
        rest.extend(self.velocity.to_array());
        rest.extend(self.attitude.to_array());
        rest.extend(self.rotation.to_array());
        rest.extend([c.aileron, c.elevator, c.rudder, c.airbrakes, c.trim, c.flaps]);
        rest.extend(self.flow.to_array());
        rest.extend(self.felt.to_array());
        rest.extend(self.bent);
        rest.extend([self.clearance, self.carried]);
        rest.extend(self.tug.iter().flat_map(|t| t.1.to_array()));
        for value in rest {
            to.write_all(&(value as f32).to_le_bytes())?;
        }
        Ok(())
    }

    fn read(from: &mut impl Read) -> io::Result<Self> {
        let [holds] = take(from)?;
        fn exact<const N: usize>(from: &mut impl Read) -> io::Result<[f64; N]> {
            let mut all = [0.0; N];
            for value in &mut all {
                *value = f64::from_le_bytes(take(from)?);
                if !value.is_finite() {
                    return Err(io::Error::other("the flight is damaged"));
                }
            }
            Ok(all)
        }
        fn rest<const N: usize>(from: &mut impl Read) -> io::Result<[f64; N]> {
            let mut all = [0.0; N];
            for value in &mut all {
                *value = f32::from_le_bytes(take(from)?) as f64;
                if !value.is_finite() {
                    return Err(io::Error::other("the flight is damaged"));
                }
            }
            Ok(all)
        }
        let turned = |a: [f64; 4]| {
            let a = DQuat::from_array(a);
            let sound = (a.length() - 1.0).abs() < 0.01;
            sound.then(|| a.normalize()).ok_or(io::Error::other("the flight is damaged"))
        };
        let [time] = exact(from)?;
        let position = DVec3::from_array(exact(from)?);
        let cable = if holds & 2 != 0 { Some(DVec3::from_array(exact(from)?)) } else { None };
        let tug = if holds & 4 != 0 { Some(DVec3::from_array(exact(from)?)) } else { None };
        Ok(Self {
            time,
            position,
            velocity: DVec3::from_array(rest(from)?),
            attitude: turned(rest(from)?)?,
            rotation: DVec3::from_array(rest(from)?),
            controls: {
                let [aileron, elevator, rudder, airbrakes, trim, flaps] = rest(from)?;
                Controls { aileron, elevator, rudder, airbrakes, trim, flaps, wheel_up: holds & 1 != 0 }
            },
            flow: DVec3::from_array(rest(from)?),
            felt: DVec3::from_array(rest(from)?),
            bent: rest(from)?,
            clearance: match f32::from_le_bytes(take(from)?) as f64 {
                // The ground may be too far to know.
                clearance if clearance.is_nan() => return Err(io::Error::other("the flight is damaged")),
                clearance => clearance,
            },
            carried: rest::<1>(from)?[0],
            cable,
            tug: match tug {
                Some(place) => Some((place, turned(rest(from)?)?)),
                None => None,
            },
        })
    }
}

impl Flight {
    /// The flight now, to be kept.
    pub fn moment(&self) -> Moment {
        let s = &self.state;
        Moment {
            time: self.time,
            position: s.position,
            velocity: s.velocity,
            attitude: s.attitude,
            rotation: s.rotation,
            controls: self.controls,
            flow: *self.flow.last().unwrap(),
            felt: self.felt,
            bent: self.wake.swing.at,
            clearance: self.readings.clearance,
            carried: self.contacts.loads().sum(),
            cable: self.launch.as_ref().filter(|l| l.holds()).and_then(|l| l.cable.places().last().copied()),
            tug: self.launch.as_ref().and_then(|l| l.tug()).map(|tug| (tug.position, tug.attitude)),
        }
    }

    /// Shows a recorded moment, `seconds` after the one shown before. The instruments follow as they did in flight.
    /// After a jump to another time, `seconds` is 0 and they settle at once.
    pub fn show(&mut self, m: &Moment, seconds: f64, air: &impl crate::air::Air) {
        self.state =
            State { position: m.position, velocity: m.velocity, attitude: m.attitude, rotation: m.rotation };
        self.controls = m.controls;
        self.time = m.time;
        *self.flow.last_mut().unwrap() = m.flow;
        self.felt = m.felt;
        self.wake.swing.at = m.bent;
        self.contacts.rest_on(m.carried);
        (self.landing, self.launch) = (None, None);
        self.pending = 0.0;
        self.before = self.hull();
        let place = Geodetic::from_ecef(m.position);
        let weather = air.state(place.height);
        self.read(m.felt, m.clearance, weather);
        let field = m.attitude.inverse() * (Frame::at(place).axes * self.magnetism.at(place));
        let speed = m.flow.length();
        let around = Around {
            static_pressure: weather.0,
            temperature: weather.1,
            airspeed: speed,
            at_probe: speed,
            felt: m.felt,
            field,
            rotation: m.rotation,
        };
        let density = crate::air::density_of(weather);
        if seconds <= 0.0 {
            let subscale = self.instruments.subscale;
            self.instruments = crate::instruments::Instruments::new(&around, subscale);
            self.instruments.settle(self.readings.climb, &around);
        }
        // Instruments and wool need short steps.
        const SHORT: f64 = 1.0 / 120.0;
        let steps = (seconds.min(1.0) / SHORT).ceil() as usize;
        for _ in 0..steps {
            let step = seconds.min(1.0) / steps as f64;
            self.instruments.step(&around, step);
            if let Some(yarn) = &mut self.yarn {
                yarn.step(m.flow, m.rotation, m.felt, density, step);
            }
        }
    }

    /// Flies on by itself from the moment shown last.
    pub fn take_over(&mut self) {
        let mut wake = crate::aero::Wake::default();
        if let Some(beam) = self.airframe.beam() {
            beam.settle(&mut wake.swing, self.felt.y * self.airframe.glider.mass, 0.0, 1.0);
        }
        self.wake = wake;
        self.contacts = Default::default();
        (self.far_until, self.around, self.touched) = (0.0, None, f64::MIN);
    }
}

/// Attitude of a glider that flies along `along` through the air, with its lift along `lift` and this angle of attack.
pub fn attitude(along: DVec3, lift: DVec3, attack: f64) -> DQuat {
    let back = -along.normalize();
    let up = (lift - back * lift.dot(back)).normalize_or(back.any_orthonormal_vector());
    let axes = DMat3::from_cols(up.cross(back), up, back);
    (DQuat::from_mat3(&axes) * DQuat::from_rotation_x(attack)).normalize()
}
