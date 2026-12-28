//! The day: what the air is like at each height before mountains, sun and clouds change it.

use super::flow::{Background, GRAVITY, REFERENCE};
use super::fronts;
use super::grid::Grid;
use super::layers::{self, LEAST};
use super::rain::liquid;
use super::real_day::Profile;
use super::vapour::{Vapour, condensation_height, from_dew_point, saturation, saturation_over_ice};
use super::wave::Upstream;
use crate::air::density_of;

/// The day to simulate.
#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    /// Day of the year, 1 to 365.
    pub day: f64,
    /// Time when it is like this, hours UTC: that when the flight starts, unless a `Course` tells what comes next.
    pub hour: f64,
    /// Wind above the thermals: where it comes from, in degrees, and its speed, m/s.
    pub wind_from: f64,
    pub wind_speed: f64,
    /// Its speed at 5000 m, m/s. It changes steadily in between.
    pub wind_aloft: f64,
    /// Height above sea level of the inversion, the warm air that stops thermals and clouds, metres.
    pub mixed_to: f64,
    /// Jump in temperature there, K.
    pub inversion: f64,
    /// Warming with height above it, in potential temperature, K/m.
    pub stability: f64,
    /// Relative humidity just above it, from 0 to 1. It gets drier with height.
    pub humidity: f64,
    /// Temperature and dew point near the ground, °C, and the height where they are measured, metres.
    /// Their difference decides where clouds start.
    pub temperature: f64,
    pub dew_point: f64,
    pub station: f64,
    /// Height above sea level of a layer of moist air, where waves make smooth clouds, metres. None below 1 m.
    pub moist_at: f64,
    /// Pressure at sea level, hPa.
    pub pressure: f64,
    /// The air of a real day. It replaces what the numbers above say of wind, temperature and moisture at each
    /// height; they still describe it.
    pub profile: Option<Profile>,
    /// How much of the sky is covered by clouds of middle height and by high ones, from 0 to 1: the air up there is as
    /// moist as that takes. If there is a `profile`, that counts, and these two are only what somebody was told.
    pub middle: f64,
    pub high: f64,
    /// The same for sheets of low cloud. On a real day, cumulus count too, as weather services count them. See `sheets.rs`.
    pub low: f64,
    /// Steady rain of a front, mm/h on average around: see `fronts.rs`. Showers and storms come by themselves.
    pub rain: f64,
    /// Temperature of the sea, °C, and how much water the soil holds, from 0 to 1. `climate` knows the usual ones.
    pub sea: f64,
    pub soil: f64,
}

/// Where the clouds of middle height and the high ones are if somebody asks for some, metres.
const CHOSEN: [f64; 2] = [5000.0, 10_000.0];
/// How far their moist air is from the thermals at least, metres, and how far it fades into the dry air around, as a part
/// of half its thickness.
const APART: f64 = 700.0;
const FADES: f64 = 0.3;
/// Relative humidity of the air between the thermals and the cloud of a front that rains. Estimated: a little less makes
/// no cloud of its own.
const RAINED: f64 = 0.85;

impl Default for Weather {
    /// A good day in late spring, with the wind on the north face of Pic Saint-Loup and cumulus
    /// from 1400 m.
    fn default() -> Self {
        Self {
            day: 152.0,
            hour: 12.5,
            wind_from: 340.0,
            wind_speed: 7.0,
            wind_aloft: 7.0,
            mixed_to: 1900.0,
            inversion: 3.0,
            stability: 0.004,
            humidity: DRY,
            temperature: 25.0,
            dew_point: 15.0,
            station: 180.0,
            moist_at: 0.0,
            pressure: 1018.0,
            profile: None,
            middle: 0.0,
            high: 0.0,
            low: 0.0,
            rain: 0.0,
            sea: 17.6,
            soil: 0.45,
        }
    }
}

/// Warming with height between cloud base and the inversion, in potential temperature, K/m.
/// Less than inside a cloud (about 0.005), more than below: clouds grow there but dry thermals
/// don't. Soundings on cumulus days show 0.002 to 0.004.
const CLOUD_LAYER: f64 = 0.003;
/// Relative humidity just below the inversion, and above it, typical of fair weather.
const MOIST: f64 = 0.75;
const DRY: f64 = 0.35;
/// The same in the middle of the moist layer, and how thick that is, metres. Estimated: soundings on days with
/// lenticular clouds show such layers a few hundred metres thick.
const LAYER_HUMIDITY: f64 = 0.88;
const LAYER: f64 = 700.0;
/// Clouds of a real day grow by themselves: the air starts with a little less water than makes one everywhere.
const FULL: f64 = 0.97;
/// The wind stops changing here, and the air becomes much more stable: the stratosphere, metres.
const TROPOPAUSE: f64 = 11_000.0;
pub(super) const STRATOSPHERE: f64 = 0.018;
/// Height at which `wind_aloft` is given, metres.
const ALOFT: f64 = 5000.0;
/// How much faster the wind may get on the way there, 1/s: more is torn into turbulence, but for thin layers. And how many
/// times that wind the one at the height of jets may reach, with less below. Above LFNL, that at 9,000 to 10,000 m is 1.1
/// to 1.8 times the one at 5,600 m in half of the hours, and 2.6 times or less in 95% (six days of 2025, 25 places,
/// Open-Meteo).
const SHEAR: f64 = 0.02;
const JET: (f64, f64) = (9500.0, 2.0);
/// What the air gives to clouds that grow through it.
#[derive(Clone, Copy, Debug)]
pub struct Growth {
    /// Energy that a kg of rising air gains on its way (CAPE), and what it must bring to get through warmer layers, J/kg.
    pub energy: f64,
    pub stops: f64,
    /// Height that it reaches, metres.
    pub top: f64,
}

impl Growth {
    /// How likely the simulated clouds are to rain (1), and to grow into storms (2). Found by simulating the usual day of
    /// July made more and more unstable, and four real days.
    pub fn threat(&self) -> usize {
        let through = self.stops < 100.0;
        [1000.0, 1500.0].iter().filter(|&&least| through && self.energy >= least).count()
    }
}

impl Weather {
    /// The same weather with air above the thermals that lets clouds grow through it: not at all for 0, and to violent
    /// storms for 1. The warm air that stops them gets thinner, the air above colder and moister, as Weisman and Klemp
    /// did to study storms (1982, Mon. Wea. Rev. 110).
    pub fn unstable(self, part: f64) -> Self {
        let part = part.clamp(0.0, 1.0);
        let towards = |usual: f64, most: f64| usual + (most - usual) * part;
        Self {
            inversion: towards(self.inversion, 0.5),
            stability: towards(self.stability, 0.0035),
            humidity: towards(self.humidity, 0.7),
            ..self
        }
    }

    /// How unstable it was made, as `unstable` wants it.
    pub fn storms(&self) -> f64 {
        let usual = Self::default().inversion;
        ((usual - self.inversion) / (usual - 0.5)).clamp(0.0, 1.0)
    }

    /// How far clouds grow through the air above, if the sun and the relief lift the air near the ground.
    pub fn growth(&self) -> Growth {
        let sounding = self.sounding();
        let (cp, latent) = (1004.0, 2.5e6);
        let gravity = GRAVITY as f64;
        let kelvin = self.temperature + 273.15;
        let water = from_dew_point(self.dew_point.min(self.temperature) + 273.15, self.pressure_at_station());
        let base = self.condensation();
        // In a cloud, heat, height and vapour together stay the same.
        let whole = cp * kelvin + gravity * self.station + latent * water;
        let step = 100.0;
        let mut growth = Growth { energy: 0.0, stops: 0.0, top: base };
        // Energy that is left on the way, and the least that ever was.
        let (mut left_over, mut least) = (0.0, 0.0f64);
        for z in ((base / step).ceil() as usize..160).map(|i| i as f64 * step) {
            let (pressure, around) = sounding.at(z);
            let left = |t: f64| cp * t + gravity * z + latent * saturation(t, pressure) - whole;
            let (mut cold, mut warm) = (150.0, 330.0);
            for _ in 0..30 {
                let middle = 0.5 * (cold + warm);
                if left(middle) > 0.0 { warm = middle } else { cold = middle }
            }
            // Vapour makes air lighter.
            let lighter = |t: f64, q: f64| t * (1.0 + 0.61 * q);
            let moist = self.humidity_above(z).min(1.0) * saturation(around, pressure);
            let push =
                gravity * (lighter(cold, saturation(cold, pressure)) / lighter(around, moist) - 1.0) * step;
            left_over += push;
            least = least.min(left_over);
            // Nothing gets through so much.
            if least < -300.0 {
                break;
            }
            if push > 0.0 {
                growth.energy += push;
                growth.stops = 0.0 - least;
                growth.top = z;
            }
        }
        growth
    }

    /// The weather when only a part of the change from this one to `other` is done, from 0 to 1.
    pub(super) fn towards(&self, other: &Self, part: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * part;
        // The wind turns the short way round.
        let turn = (other.wind_from - self.wind_from + 180.0).rem_euclid(360.0) - 180.0;
        let nearest = if part < 0.5 { self } else { other };
        // A layer of moist air comes or goes: it is never halfway to the ground.
        let both = self.moist_at >= 1.0 && other.moist_at >= 1.0;
        let profile = match (&self.profile, &other.profile) {
            (Some(a), Some(b)) => Some(a.towards(b, part)),
            _ => nearest.profile.clone(),
        };
        Self {
            day: self.day,
            hour: mix(self.hour, other.hour),
            wind_from: (self.wind_from + turn * part).rem_euclid(360.0),
            wind_speed: mix(self.wind_speed, other.wind_speed),
            wind_aloft: mix(self.wind_aloft, other.wind_aloft),
            mixed_to: mix(self.mixed_to, other.mixed_to),
            inversion: mix(self.inversion, other.inversion),
            stability: mix(self.stability, other.stability),
            humidity: mix(self.humidity, other.humidity),
            temperature: mix(self.temperature, other.temperature),
            dew_point: mix(self.dew_point, other.dew_point),
            station: self.station,
            moist_at: if both { mix(self.moist_at, other.moist_at) } else { nearest.moist_at },
            pressure: mix(self.pressure, other.pressure),
            profile,
            middle: mix(self.middle, other.middle),
            high: mix(self.high, other.high),
            low: mix(self.low, other.low),
            rain: mix(self.rain, other.rain),
            sea: mix(self.sea, other.sea),
            soil: mix(self.soil, other.soil),
        }
    }

    /// Whether mountains make the same waves in both.
    pub(super) fn waves_like(&self, other: &Self) -> bool {
        let air = |w: &Self| Self {
            hour: 0.0,
            middle: 0.0,
            high: 0.0,
            low: 0.0,
            rain: 0.0,
            sea: 0.0,
            soil: 0.0,
            ..w.clone()
        };
        air(self) == air(other)
    }

    /// Height above sea level where rising air condenses, metres. Above `mixed_to`, the day is blue.
    pub fn condensation(&self) -> f64 {
        self.station
            + condensation_height(
                self.temperature + 273.15,
                self.dew_point.min(self.temperature) + 273.15,
                self.pressure_at_station(),
            )
    }

    /// Pa.
    pub(super) fn pressure_at_station(&self) -> f64 {
        let kelvin = self.temperature + 273.15;
        self.pressure * 100.0 * (-(GRAVITY as f64) * self.station / (287.04 * kelvin)).exp()
    }

    /// What the air is made from, to recognise air that was saved.
    pub(super) fn signature(&self) -> String {
        format!("{self:?}")
    }

    /// The same without what no weather on earth can be, for numbers that come from a file or from the internet. What is
    /// not a number is as usual, but for the sea and the soil, which are then unknown.
    pub fn within_reason(self) -> Self {
        let usual = Self::default();
        let sound = |value: f64, usual: f64, least: f64, most: f64| {
            if value.is_finite() { value.clamp(least, most) } else { usual }
        };
        let part = |value: f64| sound(value, 0.0, 0.0, 1.0);
        let temperature = sound(self.temperature, usual.temperature, -60.0, 55.0);
        let profile = self.profile.filter(|p| {
            p.0.iter().all(|l| {
                (-500.0..50_000.0).contains(&l.height)
                    && l.wind[0].hypot(l.wind[1]) < 150.0
                    && (-100.0..1000.0).contains(&l.potential)
                    && (0.0..=1.0).contains(&l.humidity)
            })
        });
        Self {
            day: sound(self.day, usual.day, 0.0, 366.0),
            hour: sound(self.hour, usual.hour, -48.0, 72.0),
            wind_from: sound(self.wind_from, usual.wind_from, -360.0, 720.0),
            // Twice as much at the height of jets is as fast as they ever get.
            wind_speed: sound(self.wind_speed, usual.wind_speed, 0.0, 55.0),
            wind_aloft: sound(self.wind_aloft, usual.wind_aloft, 0.0, 55.0),
            mixed_to: sound(self.mixed_to, usual.mixed_to, 100.0, 7000.0),
            inversion: sound(self.inversion, usual.inversion, 0.0, 30.0),
            stability: sound(self.stability, usual.stability, 0.0, 0.03),
            humidity: part(self.humidity),
            temperature,
            dew_point: sound(self.dew_point, usual.dew_point, -80.0, 40.0).min(temperature),
            station: sound(self.station, usual.station, -500.0, 6000.0),
            moist_at: sound(self.moist_at, usual.moist_at, 0.0, 12_000.0),
            pressure: sound(self.pressure, usual.pressure, 850.0, 1090.0),
            profile,
            middle: part(self.middle),
            high: part(self.high),
            low: part(self.low),
            rain: sound(self.rain, 0.0, 0.0, 50.0),
            sea: self.sea.clamp(-2.0, 40.0),
            soil: self.soil.clamp(-1.0, 1.0),
        }
    }

    /// Wind towards the east and the north at a height above sea level, m/s, without thermals or relief.
    pub fn wind(&self, z: f64) -> [f64; 2] {
        if let Some(profile) = &self.profile {
            return profile.at(z).wind;
        }
        let (sin, cos) = self.wind_from.to_radians().sin_cos();
        let more = self.wind_aloft - self.wind_speed;
        let from = self.mixed_to.min(ALOFT - 1000.0).min(ALOFT - more.abs() / SHEAR);
        let part = ((z.min(TROPOPAUSE) - from) / (ALOFT - from)).max(0.0);
        let high = ((z - ALOFT) / (JET.0 - ALOFT)).clamp(0.0, 1.0);
        let most = (1.0 + (JET.1 - 1.0) * high) * self.wind_aloft.max(self.wind_speed);
        let speed = (self.wind_speed + part * more).clamp(0.5, most.max(0.5));
        [-speed * sin, -speed * cos]
    }

    /// Potential temperature at a height above sea level, minus `REFERENCE`, K.
    pub fn potential(&self, z: f64) -> f64 {
        self.potentials()(z)
    }

    /// The same for many heights, which takes less time.
    fn potentials(&self) -> impl Fn(f64) -> f64 {
        let ground = self.potential_on_ground();
        let clouds = if self.profile.is_none() { self.condensation().min(self.mixed_to) } else { 0.0 };
        move |z| {
            if let Some(profile) = &self.profile {
                return profile.at(z).potential;
            }
            let over = z - self.mixed_to;
            let below = ground + CLOUD_LAYER * (z.min(self.mixed_to) - clouds).max(0.0);
            // The jump is spread over 150 m, as soundings show it.
            let jump = if over < 0.0 {
                0.0
            } else {
                self.inversion * (over / 150.0).min(1.0) + self.stability * over
            };
            below + jump + (STRATOSPHERE - self.stability) * (z - TROPOPAUSE).max(0.0)
        }
    }

    /// That of the air near the ground, which thermals carry up.
    pub(super) fn potential_on_ground(&self) -> f64 {
        (self.temperature + 273.15) * (1e5 / self.pressure_at_station()).powf(0.2857) - REFERENCE as f64
    }

    /// Relative humidity above the inversion.
    fn humidity_above(&self, z: f64) -> f64 {
        if let Some(profile) = &self.profile {
            return profile.at(z).humidity;
        }
        let up = ((z - self.mixed_to) / (TROPOPAUSE - self.mixed_to)).clamp(0.0, 1.0);
        let usual = self.humidity + (DRY.min(self.humidity) - self.humidity) * up;
        if self.moist_at < 1.0 {
            return usual;
        }
        let off = (z - self.moist_at) / (LAYER / 2.0);
        usual + (LAYER_HUMIDITY - usual).max(0.0) * (1.0 - off * off).max(0.0).sqrt()
    }

    /// Relative humidity that the chosen clouds far above the thermals need at each height, from 0 to 1: 0 elsewhere.
    fn chosen(&self, sounding: &Sounding) -> impl Fn(f64) -> f64 {
        let middle = self.middle.max(fronts::cloud_for(self.rain));
        let clouds = [middle, self.high].into_iter().zip(CHOSEN).filter(|(cover, _)| *cover >= LEAST);
        let clouds: Vec<(f64, f64, f64)> = clouds
            .filter(|_| self.profile.is_none())
            .map(|(cover, usual)| {
                let (thick, full) = layers::wanted(cover);
                (usual.max(self.mixed_to + APART + thick / 2.0), thick / 2.0, full)
            })
            .collect();
        // The rain of a front has long moistened the air that it falls through.
        let rained = clouds.first().map_or((0.0, 0.0), |c| (c.0, RAINED * fronts::cloud_for(self.rain)));
        move |z| {
            let there = clouds.iter().map(|(middle, half, full)| {
                full * (1.0 - ((z - middle).abs() / half - 1.0) / FADES).clamp(0.0, 1.0)
            });
            let full = there.fold(if z < rained.0 { rained.1 } else { 0.0 }, f64::max);
            if full > 0.0 { full * over_ice(sounding.at(z)) } else { 0.0 }
        }
    }

    /// Part of the sky that clouds far above the thermals cover at each height, metres, from one to another.
    pub(super) fn covers(&self, from: f64, to: f64, step: f64) -> Vec<f64> {
        let sounding = self.sounding();
        let chosen = self.chosen(&sounding);
        (0..=((to - from) / step) as usize)
            .map(|i| {
                let z = from + i as f64 * step;
                let humidity = self.profile.as_ref().map_or_else(|| chosen(z), |p| p.at(z).humidity);
                layers::cover(humidity / over_ice(sounding.at(z)))
            })
            .collect()
    }

    /// Pressure, Pa, and temperature, K, every 100 m from sea level.
    pub fn sounding(&self) -> Sounding {
        const LAPSE: f64 = 0.2857;
        let mut pressure = self.pressure * 100.0;
        let potentials = self.potentials();
        let air = (0..=200)
            .map(|i| {
                let potential = potentials(i as f64 * 100.0) + REFERENCE as f64;
                let here = (pressure, potential * (pressure / 1e5).powf(LAPSE));
                // The weight of the next 100 m.
                pressure *= (-(GRAVITY as f64) * 100.0 / (287.04 * here.1)).exp();
                here
            })
            .collect();
        Sounding(air)
    }

    /// What mountains meet at a height above sea level.
    pub fn upstream(&self, sounding: &Sounding, z: f64) -> Upstream {
        let (above, below) = (self.potential(z + 50.0), self.potential(z - 50.0));
        // Thermals mix the lowest air: it is neutral.
        let mean = (above + below) / 2.0 + REFERENCE as f64;
        let stability = GRAVITY as f64 / mean * ((above - below) / 100.0).max(0.0);
        Upstream { wind: self.wind(z), stability, density: density_of(sounding.at(z)) }
    }

    /// Bottom and top of the layer where waves make clouds, metres. Lower down, there is only the air that
    /// cumulus form in.
    pub fn moist_layer(&self) -> Option<(f64, f64)> {
        let from = self.moist_at - LAYER / 2.0;
        (self.moist_at >= 1.0 && from > self.mixed_to + 200.0).then_some((from, self.moist_at + LAYER / 2.0))
    }

    /// Where air of the moist layer condenses: how far it must rise from a height above sea level, metres.
    pub fn rise_to_cloud(&self, sounding: &Sounding, z: f64) -> f64 {
        let (pressure, kelvin) = sounding.at(z);
        let water = self.humidity_above(z) * saturation(kelvin, pressure);
        let lapse = 0.00976;
        let (mut low, mut high) = (0.0, 4000.0);
        for _ in 0..24 {
            let up = 0.5 * (low + high);
            let (p, _) = sounding.at(z + up);
            if saturation(kelvin - lapse * up, p) > water { low = up } else { high = up }
        }
        low
    }

    pub fn background(&self, grid: &Grid, lat: f64) -> Background {
        let nz = grid.nz;
        let top = grid.faces[nz] as f64;
        let pressure = self.pressure_at_station();
        let clouds = self.condensation().min(self.mixed_to);
        let each =
            |f: &dyn Fn(f64) -> f64| grid.centres.iter().map(|&z| f(z as f64) as f32).collect::<Vec<_>>();
        let t = each(&self.potentials());
        let water = from_dew_point(self.dew_point.min(self.temperature) + 273.15, pressure);
        let sea_level = (self.pressure * 100.0) as f32;
        let holds = Vapour::new(grid, &t, &vec![water as f32; nz], sea_level);
        let sounding = self.sounding();
        let chosen = self.chosen(&sounding);
        let q = (0..nz)
            .map(|k| {
                let z = grid.centres[k] as f64;
                let part = ((z - clouds) / (self.mixed_to - clouds).max(1.0)).clamp(0.0, 1.0);
                let above = ((z - self.mixed_to) / 150.0).clamp(0.0, 1.0);
                let most = holds.holds(k, t[k]) as f64;
                // More would be cloud at once, everywhere: droplets, and ice where it is cold.
                let there = sounding.at(z);
                let full = FULL * (1.0 - (1.0 - over_ice(there)) * (1.0 - liquid(there.1 as f32) as f64));
                if let Some(profile) = &self.profile {
                    return (profile.at(z).humidity.min(full) * most) as f32;
                }
                let humidity = 1.0 + (MOIST - 1.0) * if self.mixed_to > clouds { part } else { 0.0 };
                let below = water.min(humidity * most);
                let usual = below + (self.humidity_above(z) * most - below).min(0.0) * above;
                usual.max(chosen(z).min(full) * most * above) as f32
            })
            .collect();
        Background {
            u: each(&|z| self.wind(z)[0]),
            v: each(&|z| self.wind(z)[1]),
            t,
            q,
            pressure: sea_level,
            coriolis: (2.0 * 7.2921e-5 * lat.sin()) as f32,
            sponge: each(&|z| 0.02 * ((z - top + 1200.0) / 1200.0).clamp(0.0, 1.0).powi(2)),
            slow: None,
        }
    }
}

/// Water that air at this pressure, Pa, and temperature, K, can hold beside ice, as a part of what it can hold beside
/// droplets.
pub(super) fn over_ice((pressure, kelvin): (f64, f64)) -> f64 {
    if kelvin >= 273.15 { 1.0 } else { saturation_over_ice(kelvin, pressure) / saturation(kelvin, pressure) }
}

/// Pressure and temperature of the day at each height.
#[derive(Clone, Debug)]
pub struct Sounding(Vec<(f64, f64)>);

impl Sounding {
    /// Pa and K at a height above sea level, metres.
    pub fn at(&self, z: f64) -> (f64, f64) {
        let at = (z / 100.0).clamp(0.0, self.0.len() as f64 - 1.001);
        let (a, b) = (self.0[at as usize], self.0[at as usize + 1]);
        let part = at.fract();
        ((a.0.ln() * (1.0 - part) + b.0.ln() * part).exp(), a.1 * (1.0 - part) + b.1 * part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_wind_is_stronger_than_a_jet() {
        for (low, aloft, mixed_to) in
            [(0.3, 39.0, 4000.0), (12.0, 32.0, 800.0), (19.0, 0.0, 2000.0), (3.0, 4.0, 3400.0)]
        {
            let day = Weather { wind_speed: low, wind_aloft: aloft, mixed_to, ..Weather::default() };
            let at = |z: f64| {
                let [east, north] = day.wind(z);
                east.hypot(north)
            };
            assert!((at(5000.0) - aloft.max(0.5)).abs() < 1e-9 && (at(0.0) - low.max(0.5)).abs() < 1e-9);
            for z in (0..150).map(|i| i as f64 * 100.0) {
                let more = 1.0 + ((z - 5000.0) / 4500.0).clamp(0.0, 1.0);
                assert!(
                    at(z) <= more * low.max(aloft).max(0.5) + 1e-9 && (at(z + 100.0) - at(z)).abs() < 2.01,
                    "{} at {z} m",
                    at(z)
                );
            }
        }
    }

    #[test]
    fn chosen_clouds_make_the_air_moist_up_there_only() {
        let day = Weather::default();
        let grey = Weather { middle: 0.4, high: 0.9, ..day.clone() };
        assert_ne!(day.signature(), grey.signature());
        let grid = Grid::new(1, 2000.0, Grid::levels(0.0, 80.0, 1600.0, 15_000.0));
        let [dry, moist] = [&day, &grey].map(|w| w.background(&grid, 0.76).q);
        for (k, z) in grid.centres.iter().enumerate() {
            let more = moist[k] / dry[k];
            match z {
                4900.0..5100.0 | 9000.0..11_000.0 => assert!(more > 1.3, "{more} at {z} m"),
                0.0..4000.0 | 6200.0..7500.0 => assert_eq!(more, 1.0, "at {z} m"),
                _ => {}
            }
        }
    }
}
