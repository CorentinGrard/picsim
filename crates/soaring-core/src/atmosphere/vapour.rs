//! Water in the air: how much stays vapour, and what happens when the rest condenses.
//!
//! The simulated air carries two quantities that condensation doesn't change: all its water, and the
//! temperature it would have with that water still vapour (liquid water potential temperature). The
//! cloud follows from them: whatever exceeds saturation is droplets. This is the usual way to
//! simulate fair-weather cumulus (Siebesma and others 2003). There is no rain and no ice.

use super::flow::{GRAVITY, REFERENCE};
use super::grid::Grid;
use super::rain::liquid;

pub const HEAT_CAPACITY: f32 = 1004.7;
/// Heat released by condensation, J/kg.
pub const LATENT_HEAT: f32 = 2.5e6;
const GAS: f64 = 287.04;
/// Heat released when water freezes, J/kg.
pub const ICE_HEAT: f32 = 3.336e5;
/// Weight of a water molecule compared with one of air.
const WEIGHTS: f64 = 0.622;
/// Vapour makes air lighter by this much more than its share, as if it were warmer.
const LIGHTER: f32 = 0.608;

/// Largest pressure of vapour over water, Pa, at a temperature in K. Bolton (1980), within 0.3%.
fn saturation_pressure(kelvin: f64) -> f64 {
    let celsius = kelvin - 273.15;
    611.2 * (17.67 * celsius / (celsius + 243.5)).exp()
}

/// The same over ice (Magnus's formula, as the World Meteorological Organization gives it).
fn saturation_pressure_over_ice(kelvin: f64) -> f64 {
    let celsius = kelvin - 273.15;
    611.2 * (22.46 * celsius / (celsius + 272.62)).exp()
}

/// Water vapour that air can hold without making ice, kg per kg.
pub fn saturation_over_ice(kelvin: f64, pressure: f64) -> f64 {
    let e = saturation_pressure_over_ice(kelvin);
    WEIGHTS * e / (pressure - (1.0 - WEIGHTS) * e)
}

/// Water vapour that air can hold, kg per kg.
pub fn saturation(kelvin: f64, pressure: f64) -> f64 {
    let e = saturation_pressure(kelvin);
    WEIGHTS * e / (pressure - (1.0 - WEIGHTS) * e)
}

/// Water in air whose dew point is known, kg per kg.
pub fn from_dew_point(dew_point: f64, pressure: f64) -> f64 {
    saturation(dew_point, pressure)
}

/// Dew point of air that holds so much water, K.
pub fn dew_point(water: f64, pressure: f64) -> f64 {
    let e = water * pressure / (WEIGHTS + (1.0 - WEIGHTS) * water);
    let x = (e / 611.2).ln();
    273.15 + 243.5 * x / (17.67 - x)
}

/// Where air rising from the ground condenses: height above that ground, metres. Exact for dry
/// ascent; about 125 m for each degree between temperature and dew point, as pilots learn.
pub fn condensation_height(kelvin: f64, dew_point: f64, pressure: f64) -> f64 {
    let water = from_dew_point(dew_point, pressure);
    let lapse = GRAVITY as f64 / HEAT_CAPACITY as f64;
    let (mut low, mut high) = (0.0, 8000.0);
    for _ in 0..40 {
        let z = 0.5 * (low + high);
        let t = kelvin - lapse * z;
        let p = pressure * (t / kelvin).powf(GRAVITY as f64 / (GAS * lapse));
        if saturation(t, p) > water { low = z } else { high = z }
    }
    low
}

/// Places where the curve of saturation is matched exactly, K from the usual temperature of a level.
const NODES: [f32; 5] = [-14.0, -8.0, 0.0, 8.0, 14.0];

/// What condensation needs to know at each level.
pub struct Vapour {
    /// Temperature divided by potential temperature.
    pub exner: Vec<f32>,
    /// Pressure, Pa.
    pub pressure: Vec<f32>,
    /// Usual potential temperature minus `REFERENCE`.
    usual: Vec<f32>,
    /// Potential temperature gained when a kg per kg condenses.
    warming: Vec<f32>,
    /// Potential temperature by which a kg per kg of vapour makes air lighter.
    lighter: Vec<f32>,
    /// Curve of saturation, by divided differences between the `NODES`.
    curve: [Vec<f32>; 5],
    /// Buoyancy of the air around, as a temperature.
    around: Vec<f32>,
    /// Inside a cloud, gain in buoyancy for a gain in temperature, and in water.
    pub cloudy: [Vec<f32>; 2],
}

impl Vapour {
    /// `t` (minus `REFERENCE`) and `q` describe the usual air; `sea_level` is its pressure there, Pa. Clouds are water,
    /// however cold they are: true for the low ones, down to about -15 °C.
    pub fn new(grid: &Grid, t: &[f32], q: &[f32], sea_level: f32) -> Self {
        Self::made(grid, t, q, sea_level, false)
    }

    /// The same for clouds that turn to ice as they get colder.
    pub fn icy(grid: &Grid, t: &[f32], q: &[f32], sea_level: f32) -> Self {
        Self::made(grid, t, q, sea_level, true)
    }

    fn made(grid: &Grid, t: &[f32], q: &[f32], sea_level: f32, icy: bool) -> Self {
        let nz = grid.nz;
        let of = |f: &dyn Fn(usize) -> f32| (0..nz).map(f).collect::<Vec<f32>>();
        // Air at rest: the pressure at each level carries the weight of what is above.
        let mut exner = vec![0.0f32; nz];
        let mut now = (sea_level as f64 / 1e5).powf(GAS / HEAT_CAPACITY as f64);
        let mut z = 0.0f64;
        for k in 0..nz {
            let warm = (REFERENCE + t[k]) as f64 * (1.0 + LIGHTER as f64 * q[k] as f64);
            now -= GRAVITY as f64 / (HEAT_CAPACITY as f64 * warm) * (grid.centres[k] as f64 - z);
            z = grid.centres[k] as f64;
            exner[k] = now as f32;
        }
        let pressure = of(&|k| (1e5 * (exner[k] as f64).powf(HEAT_CAPACITY as f64 / GAS)) as f32);
        // Part of a cloud that is ice at each level. It is that of the usual air, so that heat is neither made nor lost.
        let ice = of(&|k| if icy { 1.0 - liquid(exner[k] * (REFERENCE + t[k])) } else { 0.0 });
        let mut curve: [Vec<f32>; 5] = std::array::from_fn(|_| vec![0.0; nz]);
        for k in 0..nz {
            let middle = exner[k] as f64 * (REFERENCE + t[k]) as f64;
            let mut d = NODES.map(|x| {
                let (kelvin, pressure, ice) = (middle + x as f64, pressure[k] as f64, ice[k] as f64);
                (1.0 - ice) * saturation(kelvin, pressure) + ice * saturation_over_ice(kelvin, pressure)
            });
            for order in 1..NODES.len() {
                for i in (order..NODES.len()).rev() {
                    d[i] = (d[i] - d[i - 1]) / (NODES[i] - NODES[i - order]) as f64;
                }
            }
            for (curve, d) in curve.iter_mut().zip(d) {
                curve[k] = d as f32;
            }
        }
        let mut vapour = Self {
            warming: of(&|k| (LATENT_HEAT + ICE_HEAT * ice[k]) / (HEAT_CAPACITY * exner[k])),
            lighter: of(&|k| LIGHTER * (REFERENCE + t[k])),
            usual: t.to_vec(),
            exner,
            pressure,
            curve,
            around: vec![0.0; nz],
            cloudy: [vec![0.0; nz], vec![0.0; nz]],
        };
        let mut around = vec![0.0; nz];
        vapour.buoyancy(t, q, &mut around);
        vapour.around = around;
        // Slopes inside a cloud, measured on the function itself.
        let at = |dt: f32, dq: f32| {
            let t: Vec<f32> = t.iter().map(|t| t + dt).collect();
            let q = of(&|k| vapour.holds(k, vapour.usual[k]) * 1.05 + dq);
            let mut out = vec![0.0; nz];
            vapour.buoyancy(&t, &q, &mut out);
            out
        };
        let (base, warmer, wetter) = (at(0.0, 0.0), at(0.1, 0.0), at(0.0, 1e-4));
        let cloudy = [of(&|k| (warmer[k] - base[k]) / 0.1), of(&|k| (wetter[k] - base[k]) / 1e-4)];
        vapour.cloudy = cloudy;
        vapour
    }

    /// Usual temperature at level `k`, K.
    pub fn kelvin(&self, k: usize) -> f32 {
        self.exner[k] * (REFERENCE + self.usual[k])
    }

    /// Potential temperature gained when a kg per kg condenses at level `k`, K.
    pub fn warms(&self, k: usize) -> f32 {
        self.warming[k]
    }

    /// Temperature gained when a kg per kg condenses at level `k`, K.
    pub fn heat(&self, k: usize) -> f32 {
        self.warming[k] * self.exner[k]
    }

    /// Vapour that air can hold at level `k`, for a potential temperature minus `REFERENCE`.
    pub fn holds(&self, k: usize, t: f32) -> f32 {
        holds(self.exner[k] * (t - self.usual[k]), self.curve.each_ref().map(|c| c[k])).0
    }

    /// How full of water air is at level `k`, compared with what it can hold beside ice, or beside droplets if that is less
    /// cold than freezing: for a potential temperature minus `REFERENCE`, and water, kg per kg.
    pub fn full(&self, k: usize, t: f32, q: f32) -> f64 {
        let kelvin = (self.exner[k] * (REFERENCE + t)) as f64;
        let holds = if kelvin < 273.15 { saturation_over_ice } else { saturation };
        q as f64 / holds(kelvin, self.pressure[k] as f64)
    }

    /// Droplets, kg per kg, in each cell of a column.
    #[inline(always)]
    pub fn cloud(&self, t: &[f32], q: &[f32], out: &mut [f32]) {
        let len = out.len();
        let (t, q) = (&t[..len], &q[..len]);
        let (exner, usual, warming) = (&self.exner[..len], &self.usual[..len], &self.warming[..len]);
        let [a, b, c, d, e] = self.curve.each_ref().map(|c| &c[..len]);
        // Most columns are far from saturation: one look at the curve is enough to know.
        let mut wet = 0u32;
        for k in 0..len {
            let most = holds(exner[k] * (t[k] - usual[k]), [a[k], b[k], c[k], d[k], e[k]]).0;
            wet |= (q[k] > most) as u32;
        }
        if wet == 0 {
            out.fill(0.0);
            return;
        }
        for k in 0..len {
            out[k] = condense(t[k], q[k], exner[k], usual[k], warming[k], [a[k], b[k], c[k], d[k], e[k]]);
        }
    }

    /// Droplets as `cloud` gives them or, in clear air, how much water is missing for the first ones,
    /// as a negative number.
    pub fn excess(&self, t: &[f32], q: &[f32], out: &mut [f32]) {
        self.cloud(t, q, out);
        for k in 0..out.len() {
            if out[k] <= 0.0 {
                let (exner, warms) = (self.exner[k], self.warming[k] * self.exner[k]);
                let curve = self.curve.each_ref().map(|c| c[k]);
                let (most, slope) = holds(exner * (t[k] - self.usual[k]), curve);
                out[k] = (q[k] - most) / (1.0 + warms * slope);
            }
        }
    }

    /// Droplets, kg per kg, that air saturated at level `k` has at levels `below` and `above` if it moves there
    /// without mixing. Negative below, where it is no longer saturated.
    pub fn lifted(&self, k: usize, below: usize, above: usize) -> [f32; 2] {
        let nz = self.exner.len();
        let (t, q) = (vec![self.usual[k]; nz], vec![self.holds(k, self.usual[k]); nz]);
        let mut out = vec![0.0; nz];
        self.excess(&t, &q, &mut out);
        [out[below], out[above]]
    }

    /// How much each cell of a column wants to rise, as a difference in temperature with the air around, K.
    #[inline(always)]
    pub fn buoyancy(&self, t: &[f32], q: &[f32], out: &mut [f32]) {
        self.cloud(t, q, out);
        let len = out.len();
        let (t, q, warming) = (&t[..len], &q[..len], &self.warming[..len]);
        let (lighter, around) = (&self.lighter[..len], &self.around[..len]);
        for k in 0..len {
            // Condensing warms the air, but takes light vapour away and adds the weight of droplets.
            let gain = warming[k] - lighter[k] * ((1.0 + LIGHTER) / LIGHTER);
            out[k] = t[k] + lighter[k] * q[k] + gain * out[k] - around[k];
        }
    }
}

/// Vapour that air can hold `x` degrees from the usual temperature, and how that grows per degree.
#[inline(always)]
fn holds(x: f32, c: [f32; 5]) -> (f32, f32) {
    let x = if x > 22.0 { 22.0 } else { x };
    let x = if x < -22.0 { -22.0 } else { x };
    let (mut value, mut slope) = (c[4], 0.0);
    for i in [3, 2, 1, 0] {
        slope = slope * (x - NODES[i]) + value;
        value = value * (x - NODES[i]) + c[i];
    }
    (value, slope)
}

#[inline(always)]
fn condense(t: f32, q: f32, exner: f32, usual: f32, warming: f32, curve: [f32; 5]) -> f32 {
    let x = exner * (t - usual);
    // Heat released, as a temperature: droplets warm the air, which can then hold more vapour.
    let warms = warming * exner;
    let (most, slope) = holds(x, curve);
    let first = ((q - most) / (1.0 + warms * slope)).max(0.0);
    let (most, slope) = holds(x + warms * first, curve);
    (first + (q - most - first) / (1.0 + warms * slope)).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summer() -> (Grid, Vapour) {
        let grid = Grid::new(4, 100.0, Grid::levels(0.0, 50.0, 2000.0, 3000.0));
        let (t, q) = (vec![-2.0; grid.nz], vec![0.008; grid.nz]);
        let vapour = Vapour::new(&grid, &t, &q, 101_325.0);
        (grid, vapour)
    }

    #[test]
    fn pressure_and_saturation_match_tables() {
        // Smithsonian tables: 23.4 hPa at 20 °C, 6.11 at 0 °C.
        assert!((saturation_pressure(293.15) - 2337.0).abs() < 15.0);
        assert!((saturation_pressure(273.15) - 611.0).abs() < 2.0);
        let (grid, vapour) = summer();
        let k = grid.centres.iter().position(|&z| z > 1500.0).unwrap();
        // Standard atmosphere: 845.6 hPa at 1500 m, a little more in warm air.
        assert!((84_000.0..86_000.0).contains(&vapour.pressure[k]), "{}", vapour.pressure[k]);
    }

    #[test]
    fn clouds_start_where_pilots_expect() {
        for (temperature, dew_point) in [(25.0, 13.0), (30.0, 10.0), (12.0, 6.0)] {
            let height = condensation_height(273.15 + temperature, 273.15 + dew_point, 99_000.0);
            let rule = 125.0 * (temperature - dew_point);
            println!("{temperature} °C, dew point {dew_point} °C: {height:.0} m, rule of thumb {rule:.0} m");
            assert!((height / rule - 1.0).abs() < 0.05);
        }
    }

    #[test]
    fn droplets_leave_the_air_exactly_saturated() {
        let (grid, vapour) = summer();
        for k in (0..grid.nz).step_by(7) {
            for warm in [-6.0f32, 0.0, 5.0] {
                let t = vec![-2.0 + warm; grid.nz];
                let holds = vapour.holds(k, t[k]);
                for extra in [-1e-3f32, 1e-3, 3e-3] {
                    let mut out = vec![0.0; grid.nz];
                    vapour.cloud(&t, &vec![holds + extra; grid.nz], &mut out);
                    let drops = out[k] as f64;
                    if extra < 0.0 {
                        assert_eq!(drops, 0.0);
                        continue;
                    }
                    let kelvin = vapour.exner[k] as f64 * (REFERENCE + t[k]) as f64
                        + (LATENT_HEAT / HEAT_CAPACITY) as f64 * drops;
                    let left = (holds + extra) as f64 - drops;
                    let most = saturation(kelvin, vapour.pressure[k] as f64);
                    assert!((left / most - 1.0).abs() < 0.004, "level {k}, {warm} K: {left} against {most}");
                }
            }
        }
    }

    #[test]
    fn cloud_rises_along_the_moist_adiabat() {
        // Saturated air cools more slowly than a dry thermal as it rises (AMS Glossary, "moist-adiabatic
        // lapse rate"), so its potential temperature grows, by about 5 K/km here.
        let (grid, vapour) = summer();
        let k = grid.centres.iter().position(|&z| z > 1500.0).unwrap();
        let water = vapour.holds(k, -2.0) + 1e-3;
        let mut drops = vec![0.0; grid.nz];
        vapour.cloud(&vec![-2.0; grid.nz], &vec![water; grid.nz], &mut drops);
        let height = grid.centres[k + 4] - grid.centres[k];
        let gained = (vapour.warming[k + 4] * drops[k + 4] - vapour.warming[k] * drops[k]) / height;

        let (l, cp, dry) = (LATENT_HEAT as f64, HEAT_CAPACITY as f64, GRAVITY as f64 / HEAT_CAPACITY as f64);
        let m = k + 2;
        let kelvin = (vapour.exner[m] * (REFERENCE - 2.0) + LATENT_HEAT / HEAT_CAPACITY * drops[m]) as f64;
        let most = saturation(kelvin, vapour.pressure[m] as f64);
        let wet = dry * (1.0 + l * most / (GAS * kelvin))
            / (1.0 + l * l * most * WEIGHTS / (cp * GAS * kelvin * kelvin));
        let expected = (dry - wet) / vapour.exner[m] as f64;
        println!("potential temperature grows by {:.2} K/km, theory {:.2}", gained * 1e3, expected * 1e3);
        assert!((gained as f64 / expected - 1.0).abs() < 0.03);
    }
}
