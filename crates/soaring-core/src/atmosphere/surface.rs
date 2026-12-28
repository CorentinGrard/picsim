//! How the sun, the ground and the sea heat the air.

use super::vapour::{HEAT_CAPACITY, LATENT_HEAT, saturation};
use std::f64::consts::PI;

/// How one kind of ground shares out the sun's energy.
///
/// Albedo and roughness are typical values from T. R. Oke, "Boundary Layer Climates" (1987), and
/// J. Wieringa (1992). `evaporation` is estimated: half for vegetation with water, less for dry
/// ground, between Oke's ranges for temperate and semi-arid land. It is that of a late spring in Languedoc, and
/// changes with the soil and the season (see `Cover::gives`).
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
    /// Part of the place that is water. The numbers above, but the roughness, are those of the land beside it.
    pub water: f32,
}

/// Moisture of the soil (see `climate::soil`) and temperature, °C, for which `Cover::evaporation` is given.
pub const USUAL_SOIL: f32 = 0.45;
const USUAL_WARMTH: f32 = 22.0;
/// Even a marsh warms the air a little.
const MOST_EVAPORATION: f32 = 0.9;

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
            // Water, and anything unknown is sea.
            _ => return Self { roughness: 0.0002, water: 1.0, ..Self::default() },
        };
        Self { albedo, storage, evaporation, roughness, water: 0.0 }
    }

    /// The mean of a few places.
    pub fn mean(of: &[Self]) -> Self {
        let mut sum = Self::default();
        let land: f32 = of.iter().map(|c| 1.0 - c.water).sum();
        for one in of {
            let part = (1.0 - one.water) / land.max(1e-6);
            sum.albedo += part * one.albedo;
            sum.storage += part * one.storage;
            sum.evaporation += part * one.evaporation;
            sum.roughness += one.roughness.ln() / of.len() as f32;
            sum.water += one.water / of.len() as f32;
        }
        Self { roughness: sum.roughness.exp(), ..sum }
    }

    /// What land gives to the air for the sunlight it receives: heat, W/m², and water, kg/m² each second. `open` is how
    /// much of the infrared that a clear sky lets go is lost (see `clouds::opens`), `soil` how much water the soil holds,
    /// from 0 to 1, and `celsius` the temperature of the air.
    ///
    /// The part of the energy that evaporates water grows with both: with the soil as in the model that its moisture
    /// comes from (Fan and van den Dool 2004), with warmth as over wet ground (Priestley and Taylor 1972).
    pub fn gives(&self, sunlight: f32, open: f32, soil: f32, celsius: f32) -> [f32; 2] {
        /// Net loss by infrared under a clear sky, W/m².
        const INFRARED: f32 = 90.0;
        let net = (1.0 - self.albedo) * sunlight - INFRARED * open;
        // At night the ground cools the air, gently.
        if net <= 0.0 {
            return [0.2 * net, 0.0];
        }
        let part = self.evaporation * soil / USUAL_SOIL * by_warmth(celsius) / by_warmth(USUAL_WARMTH);
        let part = part.clamp(0.0, MOST_EVAPORATION);
        let given = net * (1.0 - self.storage);
        [given * (1.0 - part), given * part / LATENT_HEAT]
    }
}

/// Water in the soil, from 0 to 1, with which grass and fields use this `part` of the energy they give to the air to
/// evaporate water, at a temperature in °C: what `Cover::gives` does, backwards.
pub fn soil_that_evaporates(part: f32, celsius: f32) -> f32 {
    (part / Cover::of(30).evaporation * USUAL_SOIL * by_warmth(USUAL_WARMTH) / by_warmth(celsius))
        .clamp(0.0, 1.0)
}

/// Part of the energy received by wet ground that evaporates water, but for a constant, at a temperature in °C.
fn by_warmth(celsius: f32) -> f32 {
    /// Pa/K, near sea level.
    const PSYCHROMETRIC: f32 = 66.0;
    let t = celsius.clamp(-20.0, 45.0);
    let slope = 4098.0 * 610.8 * (17.27 * t / (t + 237.3)).exp() / (t + 237.3).powi(2);
    slope / (slope + PSYCHROMETRIC)
}

/// What the sea, at a temperature in °C, gives to air with a certain `density`, `wind`, m/s, temperature, °C, and
/// `water`, kg per kg, at a `pressure` in Pa: heat, W/m², and water, kg/m² each second.
pub fn sea_gives(sea: f32, density: f32, wind: f32, air: f32, water: f32, pressure: f32) -> [f32; 2] {
    /// Exchange between the sea and the air above it, and what calm air adds to the wind, m/s (Large and Pond 1982,
    /// and Beljaars 1995).
    const EXCHANGE: f32 = 1.1e-3;
    const CALM: f32 = 0.5;
    /// Air warmer than the sea lies still on it. Estimated from the same work.
    const STILL: f32 = 0.6;
    let through = density * EXCHANGE * wind.hypot(CALM) * if air > sea { STILL } else { 1.0 };
    // Salt keeps 2% of the vapour back.
    let holds = 0.98 * saturation(sea as f64 + 273.15, pressure as f64) as f32;
    [through * HEAT_CAPACITY * (sea - air), through * (holds - water)]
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
/// it: see `sky`.
pub fn sun_colour(up: f64) -> [f64; 3] {
    let degrees = up.max(0.0).asin().to_degrees();
    let mass = 1.0 / (up.max(0.0) + 0.50572 * (degrees + 6.07995).powf(-1.6364));
    crate::sky::sunlight(mass)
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
            let [heat, _] = Cover::of(class).gives(total, 1.0, USUAL_SOIL, USUAL_WARMTH);
            assert!((200.0..450.0).contains(&heat), "class {class}");
        }
        // The sea hardly does.
        let [heat, water] = sea_gives(19.0, 1.2, 5.0, 18.0, 0.010, 101_300.0);
        assert!(
            (3.0..15.0).contains(&heat) && (20.0..120.0).contains(&(water * LATENT_HEAT)),
            "{heat}, {water}"
        );
    }

    #[test]
    fn the_soil_follows_from_what_evaporates() {
        for (soil, celsius) in [(0.15, 30.0), (0.45, 22.0), (0.7, 12.0)] {
            let [heat, water] = Cover::of(30).gives(800.0, 1.0, soil, celsius);
            let vapour = water * LATENT_HEAT;
            let found = soil_that_evaporates(vapour / (heat + vapour), celsius);
            assert!((found - soil).abs() < 1e-3, "{found}, not {soil}");
        }
    }

    #[test]
    fn dry_soil_warms_the_air_more() {
        let grass = Cover::of(30);
        let of = |soil: f32, celsius: f32| grass.gives(800.0, 1.0, soil, celsius);
        let (dry, wet) = (of(0.25, 30.0), of(0.6, 30.0));
        assert!(dry[0] > 1.5 * wet[0] && dry[1] < 0.5 * wet[1], "{dry:?} {wet:?}");
        // The energy is the same, however it is shared.
        assert!((dry[0] + dry[1] * LATENT_HEAT - wet[0] - wet[1] * LATENT_HEAT).abs() < 0.1);
        // In winter, the same soil evaporates less.
        assert!(of(0.45, 5.0)[1] < 0.75 * of(0.45, 25.0)[1]);
    }
}
