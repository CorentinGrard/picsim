//! The air the glider flies in.

use glam::DVec3;

/// Air density at sea level in the standard atmosphere, kg/m³.
pub const SEA_LEVEL_DENSITY: f64 = 1.225;

/// Standard atmosphere, valid up to 11 km.
pub fn density(height: f64) -> f64 {
    let t = 1.0 - 2.25577e-5 * height.clamp(-1000.0, 11_000.0);
    SEA_LEVEL_DENSITY * t.powf(4.2559)
}

/// Movement of the air. The glider asks at many points, so lift can differ from one wing tip to the other.
pub trait Air {
    /// Velocity of the air at an earth-centred position, in earth-centred axes, m/s.
    fn velocity(&self, position: DVec3) -> DVec3;
}

pub struct StillAir;

impl Air for StillAir {
    fn velocity(&self, _: DVec3) -> DVec3 {
        DVec3::ZERO
    }
}

impl<F: Fn(DVec3) -> DVec3> Air for F {
    fn velocity(&self, position: DVec3) -> DVec3 {
        self(position)
    }
}
