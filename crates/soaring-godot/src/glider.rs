use crate::terrain::Terrain;
use glam::{DMat3, DVec3};
use godot::prelude::*;
use soaring_core::aero::Controls;
use soaring_core::air::StillAir;
use soaring_core::flight::Flight;
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::twin_iii;

/// The glider being flown.
///
/// Set the controls, call `advance` every frame, then place the model with `placement`.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct GliderFlight {
    /// Stick to the right, stick back and right pedal are positive, from -1 to 1.
    #[var]
    aileron: f64,
    #[var]
    elevator: f64,
    #[var]
    rudder: f64,
    /// 0 closed, 1 open.
    #[var]
    airbrakes: f64,
    /// Nose up is positive.
    #[var]
    trim: f64,
    flight: Option<Flight>,
}

#[godot_api]
impl GliderFlight {
    /// Starts in a steady glide. Angles in degrees, height in metres above sea level, speed in km/h.
    #[func]
    fn start(&mut self, latitude: f64, longitude: f64, height: f64, heading: f64, speed: f64) {
        let place = Geodetic::from_degrees(latitude, longitude, height);
        let flight = Flight::new(twin_iii(), place, heading.to_radians(), speed / 3.6);
        let c = flight.controls;
        (self.aileron, self.elevator, self.rudder) = (c.aileron, c.elevator, c.rudder);
        (self.airbrakes, self.trim) = (c.airbrakes, c.trim);
        self.flight = Some(flight);
    }

    #[func]
    fn advance(&mut self, seconds: f64) {
        let Some(flight) = &mut self.flight else { return };
        flight.controls = Controls {
            aileron: self.aileron.clamp(-1.0, 1.0),
            elevator: self.elevator.clamp(-1.0, 1.0),
            rudder: self.rudder.clamp(-1.0, 1.0),
            airbrakes: self.airbrakes.clamp(0.0, 1.0),
            trim: self.trim.clamp(-1.0, 1.0),
        };
        // After a long freeze, slow down rather than catch up all at once.
        flight.advance(seconds.min(0.1), &StillAir);
    }

    /// Where to draw the glider, in the terrain's coordinates. The origin is the centre of gravity.
    #[func]
    fn placement(&self, terrain: Gd<Terrain>) -> Transform3D {
        let Some(flight) = &self.flight else { return Transform3D::IDENTITY };
        let (origin, attitude) = flight.shown();
        crate::terrain::placement(
            &terrain.bind().frame(),
            &Frame { origin, axes: DMat3::from_quat(attitude) },
        )
    }

    /// Position of the datum (wing leading edge at the root) from the centre of gravity.
    #[func]
    fn datum(&self) -> Vector3 {
        let g = twin_iii();
        Vector3::new(0.0, g.cg_below as f32, -g.cg_aft as f32)
    }

    /// Right half of the wing, one entry per station: distance out, chord, leading edge aft of the datum, incidence in degrees.
    #[func]
    fn wing_shape(&self) -> PackedVector4Array {
        twin_iii()
            .wing
            .iter()
            .map(|s| Vector4::new(s.span as f32, s.chord as f32, s.leading_edge as f32, s.incidence as f32))
            .collect()
    }

    /// Speeds in km/h, heights in metres, climb in m/s, angles in degrees.
    #[func]
    fn readings(&self) -> VarDictionary {
        let Some(flight) = &self.flight else { return VarDictionary::new() };
        let r = flight.readings;
        let g = &flight.airframe.glider;
        let place = Geodetic::from_ecef(flight.state.position);
        let axes = Frame::at(place).axes.transpose() * DMat3::from_quat(flight.state.attitude);
        let nose = -axes.z_axis;
        let level = nose.cross(DVec3::Y).normalize_or_zero();
        vdict! {
            "airspeed" => r.indicated_airspeed * 3.6,
            "never_exceed" => g.never_exceed,
            "height" => r.height,
            "climb" => r.climb,
            "vario" => r.total_energy_climb,
            "sideslip" => r.sideslip,
            "load" => r.load_factor,
            "heading" => nose.x.atan2(-nose.z).to_degrees().rem_euclid(360.0),
            "bank" => (-axes.x_axis.y).atan2(axes.x_axis.dot(level)).to_degrees(),
            "pitch" => nose.y.clamp(-1.0, 1.0).asin().to_degrees(),
        }
    }
}
