//! How the weather goes on during a flight: what it is at some hours, and in between.
//!
//! It only tells the air far around: the wind, temperature and moisture at each height, and the clouds far above the
//! thermals. What the simulated air makes of it is up to that air (see `Atmosphere::goes_on`).

use super::layers::{self, Layer, Layers, SLOTS};
use super::weather::{Sounding, Weather};

/// Seconds in an hour.
const HOUR: f64 = 3600.0;

/// The weather at some hours, each with its own `hour`, from the start of the flight.
#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    states: Vec<Weather>,
    /// What is known of the hours before the start. It only matters to the air of the country, and to where clouds far
    /// above the thermals are.
    earlier: Vec<Weather>,
    /// These clouds at all hours that are known, before the start too.
    above: Vec<Above>,
}

/// The layers of cloud at an hour, and the wind that carries each of them, towards the east and the north, m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Above {
    hour: f64,
    layers: [Layer; SLOTS],
    wind: [[f64; 2]; SLOTS],
}

impl Above {
    fn of(weather: &Weather) -> Self {
        let wind = std::array::from_fn(|s| weather.wind(layers::middle(s)));
        Self { hour: weather.hour, layers: weather.layers(), wind }
    }
}

impl From<Weather> for Course {
    /// The same all along.
    fn from(weather: Weather) -> Self {
        Self::new(weather, [])
    }
}

impl Course {
    /// `others` are the weather at other hours of the same day. Those before the start only tell how the day began.
    pub fn new(start: Weather, others: impl IntoIterator<Item = Weather>) -> Self {
        let (mut states, mut earlier): (Vec<_>, Vec<_>) = others
            .into_iter()
            .filter(|w| (w.hour - start.hour).abs() > 1e-3)
            .partition(|w| w.hour > start.hour);
        earlier.sort_by(|a, b| a.hour.total_cmp(&b.hour));
        earlier.dedup_by(|b, a| b.hour - a.hour < 1e-3);
        states.push(start);
        states.sort_by(|a, b| a.hour.total_cmp(&b.hour));
        states.dedup_by(|b, a| b.hour - a.hour < 1e-3);
        let above = earlier.iter().chain(&states).map(Above::of).collect();
        Self { states, earlier, above }
    }

    /// The same day from the first hour that is known.
    pub(super) fn since_morning(&self) -> Self {
        let mut all = self.earlier.iter().chain(&self.states).cloned();
        let first = all.next().expect("there is always a start");
        Self::new(first, all)
    }

    /// What the air at the start is made from (see `Weather::signature`).
    pub(super) fn signature(&self) -> String {
        let of = |w: &Weather| format!("{} {}", w.hour, w.signature());
        self.earlier.iter().map(of).chain([self.start().signature()]).collect::<Vec<_>>().join(" ")
    }

    pub fn start(&self) -> &Weather {
        &self.states[0]
    }

    /// Those that are known after the start.
    pub fn later(&self) -> &[Weather] {
        &self.states[1..]
    }

    /// Those that are known before it.
    pub fn earlier(&self) -> &[Weather] {
        &self.earlier
    }

    /// The same course with each weather changed.
    pub fn map(&self, change: impl Fn(Weather) -> Weather) -> Self {
        let others = self.earlier.iter().chain(self.later()).cloned().map(&change);
        Self::new(change(self.start().clone()), others)
    }

    /// The weather at an hour, UTC. Before the start and after the last hour that is known, nothing changes.
    pub fn at(&self, hour: f64) -> Weather {
        let (a, b, part) = around(&self.states, |w| w.hour, hour);
        Weather { hour, ..self.states[a].towards(&self.states[b], part) }
    }

    /// The same weather for whoever starts at a later hour.
    pub fn starting_at(&self, hour: f64) -> Self {
        Self::new(self.at(hour), self.earlier.iter().chain(&self.states).cloned())
    }

    /// The clouds far above the thermals at an hour, UTC.
    pub fn layers(&self, hour: f64) -> Layers {
        let (above, first) = (&self.above, &self.above[0]);
        let (a, b, part) = around(above, |a| a.hour, hour);
        // As if the first wind that is known had blown since midnight.
        let mut gone = first.wind.map(|w| w.map(|w| w * hour.min(first.hour) * HOUR));
        let mut blow = |from: &[[f64; 2]; SLOTS], to: &[[f64; 2]; SLOTS], hours: f64| {
            for (gone, (from, to)) in gone.iter_mut().zip(from.iter().zip(to)) {
                (0..2).for_each(|i| gone[i] += (from[i] + to[i]) / 2.0 * hours.max(0.0) * HOUR);
            }
        };
        for pair in above[..=a].windows(2) {
            blow(&pair[0].wind, &pair[1].wind, pair[1].hour - pair[0].hour);
        }
        let mix = |a: f64, b: f64| a + (b - a) * part;
        let now = std::array::from_fn(|s| [0, 1].map(|i| mix(above[a].wind[s][i], above[b].wind[s][i])));
        blow(&above[a].wind, &now, hour - above[a].hour);
        let along = first.wind.map(|[east, north]| {
            let speed = east.hypot(north);
            if speed > 0.1 { [east / speed, north / speed] } else { [1.0, 0.0] }
        });
        let layers = std::array::from_fn(|s| above[a].layers[s].towards(&above[b].layers[s], part));
        Layers::new(layers, along, gone)
    }

    /// Pressure and temperature all along a flight.
    pub fn soundings(&self) -> Soundings {
        /// Hours between two of them. The pressure changes too little meanwhile to notice.
        const EVERY: f64 = 1.0 / 6.0;
        let (from, last) = (self.states[0].hour, self.states[self.states.len() - 1].hour);
        let count = ((last - from) / EVERY).ceil() as usize + 1;
        let all = (0..count).map(|i| self.at((from + i as f64 * EVERY).min(last)).sounding()).collect();
        Soundings { from, every: EVERY, all }
    }
}

/// The items of a list before and after an hour, and how far it is from the first to the second, from 0 to 1.
fn around<T>(list: &[T], hour_of: impl Fn(&T) -> f64, hour: f64) -> (usize, usize, f64) {
    let next = list.partition_point(|item| hour_of(item) <= hour);
    if next == 0 || next == list.len() {
        let only = next.max(1) - 1;
        return (only, only, 0.0);
    }
    let (a, b) = (hour_of(&list[next - 1]), hour_of(&list[next]));
    (next - 1, next, (hour - a) / (b - a))
}

/// The pressure and temperature at each height, as they change with the weather.
#[derive(Clone, Debug)]
pub struct Soundings {
    from: f64,
    every: f64,
    all: Vec<Sounding>,
}

impl Soundings {
    /// Pa and K at an hour, UTC, and a height above sea level, metres.
    pub fn at(&self, hour: f64, z: f64) -> (f64, f64) {
        let at = ((hour - self.from) / self.every).clamp(0.0, (self.all.len() - 1) as f64);
        let (a, part) = (self.all[at as usize].at(z), at.fract());
        if part == 0.0 {
            return a;
        }
        let b = self.all[at as usize + 1].at(z);
        (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turning() -> Course {
        let start = Weather { hour: 10.0, wind_from: 350.0, wind_speed: 5.0, ..Weather::default() };
        let later = Weather { hour: 12.0, wind_from: 30.0, wind_speed: 15.0, high: 0.8, ..start.clone() };
        let before = Weather { hour: 9.0, ..start.clone() };
        Course::new(start, [later, before])
    }

    #[test]
    fn the_weather_changes_from_one_hour_to_the_next() {
        let course = turning();
        assert_eq!(course.later().len(), 1);
        assert_eq!(&course.at(10.0), course.start());
        let half = course.at(11.0);
        // The short way round, through north.
        assert!((half.wind_from - 10.0).abs() < 1e-9 && (half.wind_speed - 10.0).abs() < 1e-9);
        assert!((half.high - 0.4).abs() < 1e-9 && half.hour == 11.0);
        // Nothing is known of what comes before and after.
        assert_eq!(course.at(8.0).wind_from, 350.0);
        assert_eq!(course.at(20.0).wind_from, 30.0);
    }

    #[test]
    fn it_is_the_same_for_whoever_starts_later() {
        let (course, late) = (turning(), turning().starting_at(11.0));
        for hour in [11.0, 11.7, 12.0, 14.0] {
            let (a, b) = (course.at(hour), late.at(hour));
            assert!((a.wind_from - b.wind_from).abs() < 1e-9 && (a.wind_speed - b.wind_speed).abs() < 1e-9);
        }
        assert!(turning().starting_at(13.0).later().is_empty());
    }

    #[test]
    fn high_clouds_drift_without_a_jump() {
        let course = turning();
        let moved = |hour: f64| {
            let [a, b] = [hour, hour + 0.01].map(|h| course.layers(h));
            for (a, b) in a.layers.iter().zip(&b.layers) {
                assert!((a.cover - b.cover).abs() < 0.006 && a.base.min(a.top) >= 0.0);
            }
            [0, 1].map(|axis| b.gone[2][axis] - a.gone[2][axis])
        };
        let mut last = moved(8.5);
        for i in 1..400 {
            let next = moved(8.5 + i as f64 / 100.0);
            // Less than 30 m/s for 36 s, and it changes by a few metres.
            assert!(next[0].hypot(next[1]) < 1100.0 && (next[0] - last[0]).hypot(next[1] - last[1]) < 12.0);
            last = next;
        }
        // The same clouds stand at the same places for the air of the country, which starts in the morning, and nearly so for
        // whoever starts later.
        for (other, most) in [(course.since_morning(), 1.0), (course.starting_at(11.0), 6000.0)] {
            let [a, b] = [&course, &other].map(|c| c.layers(11.8));
            for (a, b) in a.layers.iter().zip(&b.layers) {
                assert!((a.cover - b.cover).abs() < 0.01 && (a.base - b.base).abs() < 300.0);
            }
            let off = (a.gone[2][0] - b.gone[2][0]).hypot(a.gone[2][1] - b.gone[2][1]);
            assert!(off < most, "{off} m");
        }
    }

    #[test]
    fn the_pressure_falls_smoothly() {
        let start = Weather { hour: 10.0, ..Weather::default() };
        let course = Course::new(start.clone(), [Weather { hour: 13.0, pressure: 1009.0, ..start.clone() }]);
        let soundings = course.soundings();
        for hour in [10.0, 10.05, 11.5, 13.0, 15.0] {
            let (exact, given) = (course.at(hour).sounding().at(1500.0), soundings.at(hour, 1500.0));
            assert!((exact.0 - given.0).abs() < 1.0 && (exact.1 - given.1).abs() < 0.01);
        }
        assert_eq!(soundings.at(3.0, 500.0), start.sounding().at(500.0));
    }
}
