//! The air the glider flies in.

use glam::DVec3;

/// Air density at sea level in the standard atmosphere, kg/m³.
pub const SEA_LEVEL_DENSITY: f64 = 1.225;

/// Standard atmosphere, valid up to 11 km.
pub fn density(height: f64) -> f64 {
    let t = 1.0 - 2.25577e-5 * height.clamp(-1000.0, 11_000.0);
    SEA_LEVEL_DENSITY * t.powf(4.2559)
}

/// Gas constant of dry air, J/(kg K).
const GAS: f64 = 287.05;

/// Pressure, Pa, and temperature, K, in the standard atmosphere, up to 20 km. Altimeters are built for it.
pub fn standard(height: f64) -> (f64, f64) {
    if height < 11_000.0 {
        let t = 1.0 - 2.25577e-5 * height;
        (101_325.0 * t.powf(5.25588), 288.15 * t)
    } else {
        (22_632.0 * (-(height - 11_000.0) / 6_341.6).exp(), 216.65)
    }
}

/// Water freezes at this temperature, K.
pub const FREEZES: f64 = 273.15;

/// Water that hits a glider, kg in each cubic metre of air. Snow does not stick to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Water {
    pub rain: f64,
    pub hail: f64,
    /// Droplets of a cloud, too small to fall.
    pub cloud: f64,
    /// Vapour that the air can still take from something wet, which gets colder by it. None in a cloud.
    pub lack: f64,
}

/// Movement of the air. The glider asks at many points, so lift can differ from one wing tip to the other.
pub trait Air {
    /// Velocity of the air at an earth-centred position, in earth-centred axes, m/s.
    fn velocity(&self, position: DVec3) -> DVec3;

    /// Pressure, Pa, and temperature, K, at a height above sea level.
    fn state(&self, height: f64) -> (f64, f64) {
        standard(height)
    }

    /// Drops and hail there.
    fn water(&self, _: DVec3) -> Water {
        Water::default()
    }
}

/// kg/m³.
pub fn density_of((pressure, temperature): (f64, f64)) -> f64 {
    pressure / (GAS * temperature)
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
