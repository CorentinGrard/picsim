//! How the sun and the ground heat the air.

use super::vapour::LATENT_HEAT;
use std::f64::consts::PI;

/// How one kind of ground shares out the sun's energy.
///
/// Albedo and roughness are typical values from T. R. Oke, "Boundary Layer Climates" (1987), and
/// J. Wieringa (1992). `evaporation` is estimated: half for vegetation with water, less for dry
/// ground, between Oke's ranges for temperate and semi-arid land. It changes with the season and
/// the last rain, and decides much of where thermals start.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cover {
    /// Part of the sunlight reflected.
    pub albedo: f32,
    /// Part of the net radiation that goes into the ground.
    pub storage: f32,
    /// Part of the rest that evaporates water and doesn't warm the air.
    pub evaporation: f32,
    /// Roughness length, metres.
    pub roughness: f32,
}

impl Cover {
    /// From the classes of ESA WorldCover.
    pub fn of(class: u8) -> Self {
        let (albedo, storage, evaporation, roughness) = match class {
            10 => (0.13, 0.08, 0.50, 1.0),   // trees
            20 => (0.17, 0.12, 0.35, 0.25),  // shrubs: garrigue
            30 => (0.20, 0.15, 0.45, 0.04),  // grass
            40 => (0.20, 0.18, 0.45, 0.10),  // crops, vineyards
            50 => (0.17, 0.30, 0.30, 0.8),   // buildings
            60 => (0.25, 0.28, 0.15, 0.02),  // rock, bare soil
            70 => (0.70, 0.30, 0.60, 0.002), // snow
            90 | 95 => (0.15, 0.20, 0.75, 0.1),
            100 => (0.20, 0.15, 0.45, 0.05),
            _ => (0.07, 0.85, 0.80, 0.0002), // water, and anything unknown is sea
        };
        Self { albedo, storage, evaporation, roughness }
    }

    /// Heat given to the air for the sunlight received, W/m².
    pub fn heat(&self, sunlight: f32) -> f32 {
        /// Net loss by infrared under a clear sky, W/m².
        const INFRARED: f32 = 90.0;
        let net = (1.0 - self.albedo) * sunlight - INFRARED;
        // At night the ground cools the air, gently.
        if net > 0.0 { net * (1.0 - self.storage) * (1.0 - self.evaporation) } else { 0.2 * net }
    }

    /// Water given to the air, kg/m² each second: the energy that evaporates it is not in `heat`.
    pub fn moisture(&self, sunlight: f32) -> f32 {
        let heat = self.heat(sunlight).max(0.0);
        heat * self.evaporation / (1.0 - self.evaporation) / LATENT_HEAT
    }
}

/// Direction of the sun (east, north, up) for a day of the year and a time in hours, UTC.
/// Formulas of Spencer (1971), good to a fraction of a degree.
pub fn sun(day: f64, hour: f64, lat: f64, lon: f64) -> [f64; 3] {
    let g = 2.0 * PI * (day - 1.0 + (hour - 12.0) / 24.0) / 365.0;
    let declination = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos()
        + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    let minutes = 229.18
        * (0.000075 + 0.001868 * g.cos()
            - 0.032077 * g.sin()
            - 0.014615 * (2.0 * g).cos()
            - 0.040849 * (2.0 * g).sin());
    let angle = (hour + minutes / 60.0 - 12.0) * PI / 12.0 + lon;
    let ((sd, cd), (sl, cl), (sa, ca)) = (declination.sin_cos(), lat.sin_cos(), angle.sin_cos());
    [-cd * sa, cl * sd - sl * cd * ca, sl * sd + cl * cd * ca]
}

/// Sunlight on a surface facing the sun, and from the whole sky on level ground, W/m², in clear air.
/// Meinel and Meinel (1976), with the air mass of Kasten and Young (1989).
pub fn clear_sky(up: f64) -> (f64, f64) {
    if up <= 0.0 {
        return (0.0, 0.0);
    }
    let degrees = up.asin().to_degrees();
    let mass = 1.0 / (up + 0.50572 * (degrees + 6.07995).powf(-1.6364));
    let direct = 1361.0 * 0.7f64.powf(mass.powf(0.678));
    (direct, 0.1 * direct)
}

/// Red, green and blue left in sunlight after crossing the air, compared with the same light above
/// it. Molecules scatter blue most (Bodhaine and others 1999); fair-weather haze takes another tenth.
pub fn sun_colour(up: f64) -> [f64; 3] {
    let degrees = up.max(0.0).asin().to_degrees();
    let mass = 1.0 / (up.max(0.0) + 0.50572 * (degrees + 6.07995).powf(-1.6364));
    [0.042, 0.098, 0.22].map(|molecules| (-(molecules + 0.1) * mass).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sun_is_where_almanacs_put_it() {
        let (lat, lon) = (43.8f64.to_radians(), 3.78f64.to_radians());
        // Summer solstice, solar noon at this longitude: 90 - 43.8 + 23.44 = 69.6 degrees, due south.
        let s = sun(172.0, 12.0 - 3.78 / 15.0 + 0.03, lat, lon);
        assert!((s[2].asin().to_degrees() - 69.6).abs() < 0.2, "{s:?}");
        assert!(s[0].abs() < 0.01 && s[1] < 0.0);
        // At the equinox it rises due east at about six, solar time.
        let s = sun(80.0, 6.0 - 3.78 / 15.0 + 0.12, lat, lon);
        assert!(s[0] > 0.99 && s[2].abs() < 0.03, "{s:?}");
    }

    #[test]
    fn summer_noon_heats_the_air_as_measured() {
        let (direct, sky) = clear_sky(69.6f64.to_radians().sin());
        let total = (direct * 69.6f64.to_radians().sin() + sky) as f32;
        assert!((900.0..1050.0).contains(&total), "{total} W/m²");
        // Flux towers around the Mediterranean report 200 to 400 W/m² over land at that time.
        for class in [10, 20, 30, 40, 50, 60] {
            assert!((200.0..450.0).contains(&Cover::of(class).heat(total)), "class {class}");
        }
        assert!(Cover::of(80).heat(total) < 40.0);
    }
}
