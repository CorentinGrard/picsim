//! The air of a real day, as weather services describe it for each hour: temperature, moisture and wind at about
//! fifteen pressures between the ground and the stratosphere.
//!
//! Only the state of the air far around is taken from there, hour by hour. Thermals, clouds, waves and rotors are
//! then simulated like on any other day: weather services know nothing of anything smaller than a few kilometres.

use super::flow::REFERENCE;
use super::sheets;
use super::surface::soil_that_evaporates;
use super::vapour::{condensation_height, from_dew_point, saturation};
use super::weather::{STRATOSPHERE, Weather};

/// The air at one height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// Above the sea, metres.
    pub height: f64,
    /// Towards the east and the north, m/s.
    pub wind: [f64; 2],
    /// Potential temperature, minus `REFERENCE`, K.
    pub potential: f64,
    /// Relative, from 0 to 1.
    pub humidity: f64,
}

/// The air at all heights, from its lowest level to its highest.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile(pub Vec<Level>);

impl Profile {
    pub fn at(&self, z: f64) -> Level {
        let levels = &self.0;
        let next = levels.partition_point(|l| l.height <= z);
        if next == 0 {
            return levels[0];
        }
        let a = levels[next - 1];
        let Some(b) = levels.get(next) else {
            return Level { height: z, potential: a.potential + STRATOSPHERE * (z - a.height), ..a };
        };
        let part = (z - a.height) / (b.height - a.height);
        let mix = |a: f64, b: f64| a + (b - a) * part;
        Level {
            height: z,
            wind: [mix(a.wind[0], b.wind[0]), mix(a.wind[1], b.wind[1])],
            potential: mix(a.potential, b.potential),
            humidity: mix(a.humidity, b.humidity),
        }
    }

    /// The air when a part of the change from this one to `other` is done, from 0 to 1.
    pub(super) fn towards(&self, other: &Self, part: f64) -> Self {
        // With the heights of both, nothing jumps when one hour follows the other.
        let mut heights: Vec<f64> = self.0.iter().chain(&other.0).map(|l| l.height).collect();
        heights.sort_by(f64::total_cmp);
        heights.dedup_by(|b, a| *b - *a < 1.0);
        let level = |&height: &f64| {
            let (a, b) = (self.at(height), other.at(height));
            let mix = |a: f64, b: f64| a + (b - a) * part;
            Level {
                height,
                wind: [mix(a.wind[0], b.wind[0]), mix(a.wind[1], b.wind[1])],
                potential: mix(a.potential, b.potential),
                humidity: mix(a.humidity, b.humidity),
            }
        };
        Self(heights.iter().map(level).collect())
    }
}

/// What a weather service says for one hour at one pressure.
#[derive(Clone, Copy, Debug)]
pub struct Said {
    /// hPa.
    pub pressure: f64,
    /// Above the sea, metres.
    pub height: f64,
    /// °C.
    pub temperature: f64,
    /// Relative, %.
    pub humidity: f64,
    /// Where it comes from, degrees, and its speed, m/s.
    pub wind_from: f64,
    pub wind_speed: f64,
}

impl Said {
    /// Whether there is such air anywhere on earth: files may be damaged.
    fn is_sound(&self) -> bool {
        (1.0..1100.0).contains(&self.pressure)
            && (-500.0..50_000.0).contains(&self.height)
            && (-120.0..60.0).contains(&self.temperature)
            && (0.0..=150.0).contains(&self.humidity)
            && (0.0..150.0).contains(&self.wind_speed)
            && self.wind_from.abs() <= 720.0
    }
}

/// The same for the whole column.
#[derive(Clone, Debug)]
pub struct Hour {
    /// Two metres above the ground, °C.
    pub temperature: f64,
    pub dew_point: f64,
    /// At sea level, hPa.
    pub pressure: f64,
    /// How much of the sky is covered by clouds of middle height and by high ones, from 0 to 1.
    pub middle: f64,
    pub high: f64,
    /// The same for low ones, if it is known.
    pub low: Option<f64>,
    /// Steady rain, mm/h: without what falls from showers and storms, which come by themselves.
    pub rain: f64,
    /// Thickness of the air that thermals mix, metres.
    pub mixed: f64,
    /// What the ground gives to the air: heat, and the heat in the water that evaporates, W/m², both upwards or both
    /// downwards. Few services tell, and nothing is known at sea.
    pub given: Option<[f64; 2]>,
    pub levels: Vec<Said>,
}

/// Levels closer to the ground than this are left out, metres: services give them even underground.
const CLEAR: f64 = 60.0;
/// The flight goes on while the day gets warmer: thermals reach the height of the warmest of the next hours.
const AHEAD: f64 = 3.0;
/// Lowest and highest top of thermals and cumulus that the simulation can follow, metres. Over high mountains and hot
/// highlands, they reach far above 4000 m.
const TOPS: (f64, f64) = (600.0, 6000.0);
/// Humidity from which waves may make clouds, and the heights where that is looked for, metres.
const MOIST: f64 = 0.65;
const WAVES: f64 = 8000.0;
const LAPSE: f64 = 0.2857;
const KELVIN: f64 = 273.15;

/// All hours of a day, from midnight UTC.
#[derive(Clone, Debug)]
pub struct RealDay(pub Vec<Hour>);

impl RealDay {
    /// Between two hours of the day. Nothing if the service left something out.
    fn at(&self, hour: f64) -> Option<Hour> {
        let last = self.0.len().checked_sub(1)?;
        let hour = hour.clamp(0.0, last as f64);
        let (a, b) = (&self.0[hour as usize], &self.0[(hour as usize + 1).min(last)]);
        let part = hour.fract();
        let mix = |a: f64, b: f64| a + (b - a) * part;
        let levels = a
            .levels
            .iter()
            .filter_map(|a| {
                let b = b.levels.iter().find(|b| b.pressure == a.pressure)?;
                let [ax, ay] = towards(a.wind_from, a.wind_speed);
                let [bx, by] = towards(b.wind_from, b.wind_speed);
                let (x, y) = (mix(ax, bx), mix(ay, by));
                Some(Said {
                    pressure: a.pressure,
                    height: mix(a.height, b.height),
                    temperature: mix(a.temperature, b.temperature),
                    humidity: mix(a.humidity, b.humidity),
                    wind_from: (-x).atan2(-y).to_degrees().rem_euclid(360.0),
                    wind_speed: x.hypot(y),
                })
            })
            .collect();
        Some(Hour {
            temperature: mix(a.temperature, b.temperature),
            dew_point: mix(a.dew_point, b.dew_point),
            pressure: mix(a.pressure, b.pressure),
            middle: mix(a.middle, b.middle),
            high: mix(a.high, b.high),
            low: a.low.zip(b.low).map(|(a, b)| mix(a, b)),
            rain: mix(a.rain, b.rain),
            mixed: mix(a.mixed, b.mixed),
            given: None,
            levels,
        })
    }

    /// Water in the soil on that day, from 0 to 1 (see `climate::soil`): as much as ours needs to share out the heat of the
    /// day as the service says. Nothing if it doesn't say, or if the sun hardly warmed the ground.
    pub fn soil(&self) -> Option<f64> {
        /// What the ground must give for that hour to count, W/m².
        const STRONG: f64 = 100.0;
        let mut sums = [0.0; 3];
        for hour in &self.0 {
            let [heat, vapour] = hour.given?;
            let whole = (heat + vapour).abs();
            if whole > STRONG {
                sums[0] += whole;
                sums[1] += (vapour * (heat + vapour).signum()).max(0.0);
                sums[2] += whole * hour.temperature;
            }
        }
        let [whole, vapour, warmth] = sums;
        (whole > 0.0).then(|| soil_that_evaporates((vapour / whole) as f32, (warmth / whole) as f32) as f64)
    }

    /// The weather for a flight that starts at this hour, UTC, on this day of the year. `station` is the height of the
    /// ground there, metres. Nothing if too little is known.
    pub fn weather(&self, day: f64, hour: f64, station: f64) -> Option<Weather> {
        let now = self.at(hour)?;
        let high = |l: &Said| l.height > station + CLEAR && l.is_sound();
        let mut said: Vec<Said> = now.levels.iter().copied().filter(high).collect();
        said.sort_by(|a, b| a.height.total_cmp(&b.height));
        said.dedup_by(|b, a| b.height - a.height < 1.0);
        if said.len() < 4 || said.last()?.height < 5000.0 {
            return None;
        }
        let potential = |l: &Said| (l.temperature + KELVIN) * (1000.0 / l.pressure).powf(LAPSE);
        let mut weather = Weather {
            day,
            hour,
            temperature: now.temperature,
            dew_point: now.dew_point.min(now.temperature),
            station,
            pressure: now.pressure,
            middle: now.middle,
            high: now.high,
            rain: now.rain,
            soil: self.soil().unwrap_or(Weather::default().soil),
            ..Weather::default()
        };
        let below = weather.pressure_at_station();
        let on_ground = |temperature: f64| (temperature + KELVIN) * (1e5 / below).powf(LAPSE);

        // By day, the thermometer stands in the hot air just above the ground: the air above it counts. By night, the
        // lowest air is the coldest.
        let lowest = on_ground(now.temperature).min(potential(&said[0]));
        let kelvin = lowest * (below / 1e5).powf(LAPSE);
        let water = from_dew_point(weather.dew_point + KELVIN, below);
        // The amount of low cloud counts for more than the moisture. They come from different models: in 7% of the hours
        // when more than 80% of the sky was covered, no low level was moister than 80% (six days of 2025, 25 places).
        let moistest = said.iter().filter(|l| sheets::is_low(l.height)).map(|l| l.humidity / 100.0);
        weather.low = now.low.unwrap_or_else(|| sheets::usual_cover(moistest.fold(0.0, f64::max)));
        let mut levels = vec![Level {
            height: station,
            wind: towards(said[0].wind_from, said[0].wind_speed),
            potential: lowest - REFERENCE as f64,
            humidity: (water / saturation(kelvin, below)).min(1.0),
        }];
        for l in &said {
            // Air that is heavier than the air below it would tumble down at once.
            let least = levels.last()?.potential;
            levels.push(Level {
                height: l.height,
                wind: towards(l.wind_from, l.wind_speed),
                potential: (potential(l) - REFERENCE as f64).max(least),
                humidity: (l.humidity / 100.0).clamp(0.01, 1.0),
            });
        }
        let profile = Profile(levels);

        let coming = (0..=(AHEAD * 2.0) as usize).filter_map(|i| self.at(hour + i as f64 / 2.0));
        let (warmest, mixed) =
            coming.fold((f64::MIN, 0.0_f64), |(t, m), h| (h.temperature.max(t), h.mixed.max(m)));
        let hot = on_ground(warmest) - REFERENCE as f64;
        let mut top = station;
        while top < TOPS.1 && profile.at(top + 20.0).potential <= hot {
            top += 20.0;
        }
        let top = top.max(station + mixed);
        let clouds =
            station + condensation_height(warmest + KELVIN, now.dew_point.min(warmest) + KELVIN, below);
        weather.profile = Some(profile);
        let top = if clouds < top { weather.top_of_clouds(clouds, hot).max(top) } else { top };
        weather.mixed_to = top.clamp(TOPS.0.max(station + 300.0), TOPS.1);
        let profile = weather.profile.as_ref()?;

        // How the day is described in a few words, and how fast clouds drift.
        let [east, north] = profile.at(clouds.min(weather.mixed_to)).wind;
        weather.wind_speed = east.hypot(north);
        weather.wind_from = (-east).atan2(-north).to_degrees().rem_euclid(360.0);
        let [east, north] = profile.at(5000.0).wind;
        weather.wind_aloft = east.hypot(north);
        let from = weather.mixed_to + 600.0;
        let moistest = (0..)
            .map(|i| from + i as f64 * 100.0)
            .take_while(|&z| z < WAVES)
            .map(|z| (profile.at(z).humidity, z))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|&(humidity, _)| humidity >= MOIST);
        weather.moist_at = moistest.map_or(0.0, |(_, z)| z);
        Some(weather.within_reason())
    }
}

/// Wind towards the east and the north.
fn towards(from: f64, speed: f64) -> [f64; 2] {
    let (sin, cos) = from.to_radians().sin_cos();
    [-speed * sin, -speed * cos]
}

impl Weather {
    /// How high the air of a cumulus rises that starts at the height `base` with this potential temperature, metres.
    fn top_of_clouds(&self, base: f64, potential: f64) -> f64 {
        const STEP: f64 = 20.0;
        const HEAT: f64 = 2.5e6;
        const WARMS: f64 = 1005.0;
        const GAS: f64 = 287.04;
        let sounding = self.sounding();
        let mut kelvin = (potential + REFERENCE as f64) * (sounding.at(base).0 / 1e5).powf(LAPSE);
        let mut z = base;
        while z < TOPS.1 && kelvin > sounding.at(z).1 {
            let holds = saturation(kelvin, sounding.at(z).0);
            // What condenses warms the air while it rises.
            let part = (1.0 + HEAT * holds / (GAS * kelvin))
                / (1.0 + 0.622 * HEAT * HEAT * holds / (WARMS * GAS * kelvin * kelvin));
            kelvin -= 0.00976 * part * STEP;
            z += STEP;
        }
        z
    }
}
