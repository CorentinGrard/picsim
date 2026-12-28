//! How the weather goes on during a flight: what it is at some hours, and in between.
//!
//! It only tells the air far around: the wind, temperature and moisture at each height, and the clouds far above the
//! thermals. What the simulated air makes of it is up to that air (see `Atmosphere::goes_on`).
//!
//! It may also tell how the weather differs from place to place: because a weather service says so, or because a change
//! comes from one side, like a front.

use super::layers::{self, CARRIED, Layer, Layers, SLOTS};
use super::weather::{Sounding, Weather};
use crate::geo::Geodetic;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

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
    elsewhere: Elsewhere,
}

/// The weather away from the place that a course tells of.
#[derive(Clone, Debug, Default, PartialEq)]
enum Elsewhere {
    /// The same everywhere.
    #[default]
    Same,
    /// Changes move over the land, towards the east and the north, m/s: they reach `place` when the course says so.
    Moves { place: Geodetic, speed: [f64; 2] },
    /// What is known at the crossings of some latitudes and longitudes, radians, each time from the lowest, in rows from the
    /// south-west.
    Known { lats: Vec<f64>, lons: Vec<f64>, courses: Vec<Course> },
}

/// Changes move at this part of the wind 5,000 m high, a rule that forecasters use for lows and their fronts, and at so
/// many m/s at least. Estimated.
const STEERED: f64 = 0.5;
const SLOWEST: f64 = 4.0;
/// Hours between two looks at the layers of cloud if they differ from place to place, and how far away they are looked for,
/// metres: as far as the country goes.
const LAYERS_EVERY: f64 = 0.5;
const LAYERS_WITHIN: f64 = 110_000.0;
/// Air near the ground, kg/m³, and by how much the wind may make the pressure differ from that at the start, hPa: lows and
/// highs end somewhere.
const DENSITY: f64 = 1.2;
const DEEPEST: f64 = 15.0;
/// Metres for a radian of latitude.
const RADIAN: f64 = 6_371_000.0;

/// The same angle between -π and π: the shorter way around the earth.
fn shorter(angle: f64) -> f64 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The layers of cloud at an hour, and the wind that carries each of them and the sheets of low cloud, towards the east and
/// the north, m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Above {
    hour: f64,
    layers: [Layer; SLOTS],
    wind: [[f64; 2]; CARRIED],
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
        Self { states, earlier, above, elsewhere: Elsewhere::Same }
    }

    /// The same course around `place`, with changes that come from the side where the wind far above comes from, instead of
    /// everywhere at once.
    pub fn coming_to(self, place: Geodetic) -> Self {
        // Whoever starts later finds the same wind.
        let (first, last) = (self.earlier.first().unwrap_or(self.start()), self.states.last());
        let last = last.expect("there is always a start");
        if last.hour <= first.hour {
            return self;
        }
        let (a, b) = (first.wind(layers::MIDDLE), last.wind(layers::MIDDLE));
        let [east, north] = [0, 1].map(|i| 0.5 * (a[i] + b[i]));
        let wind = east.hypot(north);
        if wind < 0.1 {
            return self;
        }
        let speed = [east, north].map(|w| w / wind * (STEERED * wind).max(SLOWEST));
        self.placed(Elsewhere::Moves { place, speed })
    }

    /// The same course with those of other places, which stand at the crossings of these latitudes and longitudes, radians,
    /// both from the lowest, in rows from the south-west. Its own place must be among them.
    pub fn among(self, lats: Vec<f64>, lons: Vec<f64>, courses: Vec<Course>) -> Self {
        let rising = |of: &[f64]| of.len() > 1 && of.windows(2).all(|two| two[1] > two[0]);
        if !rising(&lats) || !rising(&lons) || courses.len() != lats.len() * lons.len() {
            return self;
        }
        self.placed(Elsewhere::Known { lats, lons, courses })
    }

    fn placed(self, elsewhere: Elsewhere) -> Self {
        let mut all = Self { elsewhere, ..self };
        if all.elsewhere != Elsewhere::Same {
            // Where layers are at some height somewhere, that is where they are looked for everywhere.
            let (first, last) = (all.above[0].hour, all.above[all.above.len() - 1].hour);
            let many = ((last - first) / LAYERS_EVERY).ceil() as usize;
            all.above = (0..=many)
                .map(|i| {
                    let hour = (first + i as f64 * LAYERS_EVERY).min(last);
                    let own = Above::of(&all.known_at(hour));
                    Above { layers: all.everywhere(hour, own.layers), ..own }
                })
                .collect();
        }
        all
    }

    /// Layers of cloud that cover as much as `own`, at the heights where they are somewhere around.
    fn everywhere(&self, hour: f64, own: [Layer; SLOTS]) -> [Layer; SLOTS] {
        let around: Vec<[Layer; SLOTS]> = match &self.elsewhere {
            Elsewhere::Same => return own,
            Elsewhere::Known { courses, .. } => courses.iter().map(|c| c.known_at(hour).layers()).collect(),
            Elsewhere::Moves { speed, .. } => {
                let far = LAYERS_WITHIN / speed[0].hypot(speed[1]) / HOUR;
                (-2..=2).map(|i| self.known_at(hour + far * i as f64 / 2.0).layers()).collect()
            }
        };
        std::array::from_fn(|s| {
            let all = || around.iter().chain([&own]).map(|layers| layers[s]);
            let sum: f64 = all().map(|l| l.cover).sum();
            if sum <= 0.0 {
                return own[s];
            }
            let mean = |of: fn(&Layer) -> f64| all().map(|l| of(&l) * l.cover).sum::<f64>() / sum;
            // Too little to be seen, but not nothing: there is some elsewhere.
            const HARDLY: f64 = 1e-4;
            Layer { base: mean(|l| l.base), top: mean(|l| l.top), cover: own[s].cover.max(HARDLY) }
        })
    }

    /// The same day from the first hour that is known.
    pub(super) fn since_morning(&self) -> Self {
        let mut all = self.earlier.iter().chain(&self.states).cloned();
        let first = all.next().expect("there is always a start");
        let elsewhere = match &self.elsewhere {
            Elsewhere::Known { lats, lons, courses } => Elsewhere::Known {
                lats: lats.clone(),
                lons: lons.clone(),
                courses: courses.iter().map(Self::since_morning).collect(),
            },
            other => other.clone(),
        };
        Self::new(first, all).placed(elsewhere)
    }

    /// What the air at the start is made from (see `Weather::signature`).
    pub(super) fn signature(&self) -> String {
        let of = |w: &Weather| format!("{} {}", w.hour, w.signature());
        let own = self.earlier.iter().map(of).chain([self.start().signature()]).collect::<Vec<_>>().join(" ");
        match &self.elsewhere {
            Elsewhere::Same => own,
            // What comes later here has already come somewhere else.
            Elsewhere::Moves { place, speed } => {
                let later: Vec<_> = self.later().iter().map(of).collect();
                format!("{own} {place:?} {speed:?} {}", later.join(" "))
            }
            Elsewhere::Known { lats, lons, courses } => {
                let all: Vec<_> = courses.iter().map(Self::signature).collect();
                format!("{own} {lats:?} {lons:?} {}", all.join(" "))
            }
        }
    }

    /// Whether the weather differs from place to place.
    pub fn differs(&self) -> bool {
        self.elsewhere != Elsewhere::Same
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
        self.changed(&change)
    }

    fn changed(&self, change: &dyn Fn(Weather) -> Weather) -> Self {
        let others = self.earlier.iter().chain(self.later()).cloned().map(change);
        let elsewhere = match &self.elsewhere {
            Elsewhere::Known { lats, lons, courses } => Elsewhere::Known {
                lats: lats.clone(),
                lons: lons.clone(),
                courses: courses.iter().map(|c| c.changed(change)).collect(),
            },
            other => other.clone(),
        };
        Self::new(change(self.start().clone()), others).placed(elsewhere)
    }

    /// The weather at an hour, UTC. Before the start and after the last hour that is known, nothing changes.
    pub fn at(&self, hour: f64) -> Weather {
        let (a, b, part) = around(&self.states, |w| w.hour, hour);
        Weather { hour, ..self.states[a].towards(&self.states[b], part) }
    }

    /// The same, but for the hours before the start, which `at` leaves out.
    fn known_at(&self, hour: f64) -> Weather {
        let (a, b, part) = self.beside(hour);
        Weather { hour, ..a.towards(b, part) }
    }

    /// What is known before and after an hour, and how far it is from the first to the second, from 0 to 1.
    fn beside(&self, hour: f64) -> (&Weather, &Weather, f64) {
        if hour >= self.start().hour || self.earlier.is_empty() {
            let (a, b, part) = around(&self.states, |w| w.hour, hour);
            return (&self.states[a], &self.states[b], part);
        }
        let of = |i: usize| self.earlier.get(i).unwrap_or(&self.states[0]);
        let next = self.earlier.partition_point(|w| w.hour <= hour);
        let (a, b) = (of(next.max(1) - 1), of(next));
        let part = if b.hour > a.hour { ((hour - a.hour) / (b.hour - a.hour)).clamp(0.0, 1.0) } else { 0.0 };
        (a, b, part)
    }

    /// Water in the soil at a place, latitude and longitude in radians, from 0 to 1.
    pub fn soil(&self, place: (f64, f64)) -> f64 {
        let Elsewhere::Known { lats, lons, courses } = &self.elsewhere else { return self.start().soil };
        let ((i, x), (j, y)) = nearest(lats, lons, place);
        let row = |j: usize| {
            let at = |i: usize| courses[j * lons.len() + i].start().soil;
            at(i) * (1.0 - x) + at(i + 1) * x
        };
        row(j) * (1.0 - y) + row(j + 1) * y
    }

    /// Pressure at sea level at an hour, UTC, hPa, `metres` east and north of a place at a latitude where it is that of
    /// this course. The wind follows the lines of equal pressure, with the low on its left north of the equator, and is
    /// faster where they are closer (geostrophic wind). So the wind above the thermals tells how the pressure differs.
    fn pressure(&self, hour: f64, lat: f64, metres: [f64; 2]) -> f64 {
        let (a, b, part) = self.beside(hour);
        let mix = |a: f64, b: f64| a + (b - a) * part;
        let of = |w: &Weather| {
            let (sin, cos) = w.wind_from.to_radians().sin_cos();
            [-w.wind_speed * sin, -w.wind_speed * cos]
        };
        let ([a_east, a_north], [b_east, b_north]) = (of(a), of(b));
        let (east, north) = (mix(a_east, b_east), mix(a_north, b_north));
        let turns = 2.0 * 7.2921e-5 * lat.sin();
        let differs = 0.01 * DENSITY * turns * (north * metres[0] - east * metres[1]);
        mix(a.pressure, b.pressure) + differs.clamp(-DEEPEST, DEEPEST)
    }

    /// Pressure at sea level somewhere at an hour, UTC, compared with that at `home`, for which `at` holds. Both places are
    /// latitudes and longitudes, radians.
    fn pressed(&self, home: (f64, f64), (lat, lon): (f64, f64), hour: f64) -> f64 {
        let metres = [shorter(lon - home.1) * home.0.cos(), lat - home.0].map(|a| a * RADIAN);
        let there = match &self.elsewhere {
            Elsewhere::Same => self.pressure(hour, home.0, metres),
            Elsewhere::Moves { speed, .. } => {
                // What comes with the change is known. Along it, the pressure differs as the wind says.
                let whole = speed[0].hypot(speed[1]);
                let along = [speed[0] / whole, speed[1] / whole];
                let far = metres[0] * along[0] + metres[1] * along[1];
                let beside = [0, 1].map(|i| metres[i] - far * along[i]);
                self.pressure(hour - far / whole / HOUR, home.0, beside)
            }
            Elsewhere::Known { lats, lons, courses } => {
                let ((i, x), (j, y)) = nearest(lats, lons, (lat, lon));
                let at = |i: usize, j: usize| courses[j * lons.len() + i].pressure(hour, home.0, [0.0; 2]);
                let row = |j: usize| at(i, j) * (1.0 - x) + at(i + 1, j) * x;
                row(j) * (1.0 - y) + row(j + 1) * y
            }
        };
        there / self.pressure(hour, home.0, [0.0; 2])
    }

    /// The weather at an hour, UTC, at a place that may be far away: latitude and longitude, radians.
    pub fn over(&self, (lat, lon): (f64, f64), hour: f64) -> Weather {
        match &self.elsewhere {
            Elsewhere::Same => self.known_at(hour),
            Elsewhere::Moves { place, speed } => {
                let [east, north] =
                    [shorter(lon - place.lon) * place.lat.cos(), lat - place.lat].map(|a| a * RADIAN);
                let late = (east * speed[0] + north * speed[1]) / (speed[0].powi(2) + speed[1].powi(2));
                Weather { hour, ..self.known_at(hour - late / HOUR) }
            }
            Elsewhere::Known { lats, lons, courses } => {
                let ((i, x), (j, y)) = nearest(lats, lons, (lat, lon));
                let at = |i: usize, j: usize| courses[j * lons.len() + i].known_at(hour);
                let row = |j: usize| at(i, j).towards(&at(i + 1, j), x);
                let (south, north) = (row(j), row(j + 1));
                // The air of a high place begins higher up.
                let counts =
                    [(i, j, true), (i + 1, j, x > 0.0), (i, j + 1, y > 0.0), (i + 1, j + 1, x * y > 0.0)];
                let stations = counts.iter().filter(|c| c.2).map(|c| at(c.0, c.1).station);
                let station = stations.fold(f64::MIN, f64::max);
                Weather { station, ..south.towards(&north, y) }
            }
        }
    }

    /// The same weather for whoever starts at a later hour.
    pub fn starting_at(&self, hour: f64) -> Self {
        let elsewhere = match &self.elsewhere {
            Elsewhere::Known { lats, lons, courses } => Elsewhere::Known {
                lats: lats.clone(),
                lons: lons.clone(),
                courses: courses.iter().map(|c| c.starting_at(hour)).collect(),
            },
            other => other.clone(),
        };
        Self::new(self.at(hour), self.earlier.iter().chain(&self.states).cloned()).placed(elsewhere)
    }

    /// The clouds far above the thermals at an hour, UTC.
    pub fn layers(&self, hour: f64) -> Layers {
        let (above, first) = (&self.above, &self.above[0]);
        let (a, b, part) = around(above, |a| a.hour, hour);
        // As if the first wind that is known had blown since midnight.
        let mut gone = first.wind.map(|w| w.map(|w| w * hour.min(first.hour) * HOUR));
        let mut blow = |from: &[[f64; 2]; CARRIED], to: &[[f64; 2]; CARRIED], hours: f64| {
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

    /// Pressure and temperature all along a flight that starts at a place, latitude and longitude in radians.
    pub fn soundings(&self, home: (f64, f64)) -> Soundings {
        /// Hours between two of them. The pressure changes too little meanwhile to notice.
        const EVERY: f64 = 1.0 / 6.0;
        let (from, last) = (self.states[0].hour, self.states[self.states.len() - 1].hour);
        let count = ((last - from) / EVERY).ceil() as usize + 1;
        let all = (0..count).map(|i| self.at((from + i as f64 * EVERY).min(last)).sounding()).collect();
        Soundings { from, every: EVERY, all, course: Arc::new(self.clone()), home }
    }
}

/// The places before and after another one in rows of latitudes and longitudes, and how far it is from the first to the
/// second, from 0 to 1: eastwards, then northwards.
fn nearest(lats: &[f64], lons: &[f64], (lat, lon): (f64, f64)) -> ((usize, f64), (usize, f64)) {
    let near = |of: &[f64], at: f64| {
        let next = of.partition_point(|a| *a <= at).clamp(1, of.len() - 1);
        (next - 1, ((at - of[next - 1]) / (of[next] - of[next - 1])).clamp(0.0, 1.0))
    };
    let middle = lons[lons.len() / 2];
    (near(lons, middle + shorter(lon - middle)), near(lats, lat))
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
    course: Arc<Course>,
    home: (f64, f64),
}

impl Soundings {
    /// How many times stronger the pressure is over a place than at the start of the flight, at an hour, UTC.
    pub fn pressed(&self, place: Geodetic, hour: f64) -> f64 {
        self.course.pressed(self.home, (place.lat, place.lon), hour)
    }

    /// The same as `at`, but at a place, at its height.
    pub fn over(&self, place: Geodetic, hour: f64) -> (f64, f64) {
        let (pressure, kelvin) = self.at(hour, place.height);
        (pressure * self.pressed(place, hour), kelvin)
    }

    /// Pa and K where the flight starts, at an hour, UTC, and a height above sea level, metres.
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

    /// So many metres towards the east and the north of a place.
    fn beside(place: Geodetic, east: f64, north: f64) -> (f64, f64) {
        (place.lat + north / RADIAN, place.lon + east / RADIAN / place.lat.cos())
    }

    #[test]
    fn changes_come_from_where_the_wind_comes_from() {
        // At this place, the date changes a few kilometres further east.
        let place = Geodetic::from_degrees(-20.0, 179.95, 0.0);
        let start = Weather { hour: 10.0, wind_from: 270.0, wind_aloft: 20.0, ..Weather::default() };
        let later = Weather { hour: 13.0, pressure: 1004.0, ..start.clone() };
        let course = Course::new(start, [later]).coming_to(place);
        assert!(
            course.differs()
                && course.over((place.lat, place.lon), 11.5).pressure == course.at(11.5).pressure
        );
        // 36 km each hour: what the west has now comes here later, and the east had it from here.
        for (km, hours) in [(-72.0, 2.0), (-18.0, 0.5), (36.0, -1.0)] {
            for hour in [10.0, 11.5, 13.5] {
                let (lat, lon) = beside(place, km * 1000.0, 50_000.0);
                let there = course.over((lat, (lon + PI).rem_euclid(TAU) - PI), hour).pressure;
                assert!((there - course.at(hour + hours).pressure).abs() < 1e-6, "{km} km, {hour} h");
            }
        }
        // Whoever starts later finds the same front, even when nothing changes any more at the place itself.
        for (hour, late) in [(12.0, course.starting_at(12.0)), (13.5, course.starting_at(13.5))] {
            let east = beside(place, 60_000.0, 0.0);
            assert!((course.over(east, hour).pressure - late.over(east, hour).pressure).abs() < 1e-6);
            assert!(late.differs());
        }
        // Where the wind only turns round, nobody knows from where, and without changes there is nothing to come.
        let back = Weather { hour: 12.0, wind_from: 90.0, ..course.start().clone() };
        assert!(!Course::new(course.start().clone(), [back]).coming_to(place).differs());
        assert!(!Course::from(course.start().clone()).coming_to(place).differs());
    }

    #[test]
    fn the_weather_lies_between_that_of_the_places_around() {
        let degrees = |d: [f64; 3]| d.map(f64::to_radians).to_vec();
        let place = Geodetic::from_degrees(45.0, 5.0, 0.0);
        let at = |i: usize, j: usize| {
            let there = Weather {
                hour: 9.0,
                pressure: 1000.0 + i as f64,
                station: 100.0 * j as f64,
                ..Weather::default()
            };
            let later = Weather { hour: 12.0, pressure: there.pressure + 3.0 * j as f64, ..there.clone() };
            Course::new(there, [later])
        };
        let all: Vec<Course> = (0..9).map(|p| at(p % 3, p / 3)).collect();
        let own = all[4].clone();
        let course = own.clone().among(degrees([44.0, 45.0, 46.0]), degrees([4.0, 5.0, 6.0]), all.clone());
        assert!(course.differs());
        for hour in [9.0, 10.5, 12.0] {
            assert!(
                (course.over((place.lat, place.lon), hour).pressure - own.at(hour).pressure).abs() < 1e-9
            );
            let north_east = course.over((45.5_f64.to_radians(), 5.25_f64.to_radians()), hour);
            assert!((north_east.pressure - 1001.25 - 1.5 * (hour - 9.0)).abs() < 1e-9);
            // Beyond the last places, it is as there.
            let far = course.over((50.0_f64.to_radians(), -3.0_f64.to_radians()), hour);
            assert!((far.pressure - all[6].at(hour).pressure).abs() < 1e-9 && far.station == 200.0);
            // For whoever starts later, too.
            let late = course.starting_at(10.0);
            assert!(
                (late.over((50.0_f64.to_radians(), -3.0_f64.to_radians()), 12.0).pressure - 1006.0).abs()
                    < 1e-9
            );
        }
        // Too few of them, or in the wrong order: only the own place counts.
        assert!(
            !own.clone()
                .among(degrees([44.0, 45.0, 46.0]), degrees([4.0, 5.0, 6.0]), all[..6].to_vec())
                .differs()
        );
        assert!(!own.among(degrees([46.0, 45.0, 44.0]), degrees([4.0, 5.0, 6.0]), all).differs());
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
        let soundings = course.soundings((0.7, 0.1));
        for hour in [10.0, 10.05, 11.5, 13.0, 15.0] {
            let (exact, given) = (course.at(hour).sounding().at(1500.0), soundings.at(hour, 1500.0));
            assert!((exact.0 - given.0).abs() < 1.0 && (exact.1 - given.1).abs() < 0.01);
        }
        assert_eq!(soundings.at(3.0, 500.0), start.sounding().at(500.0));
    }

    /// Buys Ballot's law: with the wind in the back, the low is on the left in the north, and on the right in the south.
    /// At 45°, a geostrophic wind of 10 m/s goes with 1.2 hPa in 100 km.
    #[test]
    fn the_pressure_falls_to_the_left_of_the_wind() {
        let start = Weather { hour: 10.0, wind_from: 270.0, wind_speed: 10.0, ..Weather::default() };
        for (lat, left) in [(45.0, 1.0), (-45.0, -1.0)] {
            let home = Geodetic::from_degrees(lat, 10.0, 1000.0);
            let soundings = Course::from(start.clone()).soundings((home.lat, home.lon));
            let there = |east: f64, north: f64| {
                let (lat, lon) = beside(home, east, north);
                1018.0 * (soundings.pressed(Geodetic { lat, lon, height: 0.0 }, 10.0) - 1.0)
            };
            assert!(there(0.0, 0.0).abs() < 1e-9 && there(100e3, 0.0).abs() < 0.01);
            assert!((there(0.0, 100e3) + 1.24 * left).abs() < 0.02, "{}", there(0.0, 100e3));
            assert_eq!(soundings.over(home, 10.0), soundings.at(10.0, 1000.0));
        }
    }

    /// Before a front, the pressure is still high where it has not come yet.
    #[test]
    fn a_front_brings_its_pressure() {
        let place = Geodetic::from_degrees(45.0, 5.0, 0.0);
        let start = Weather { hour: 10.0, wind_from: 270.0, wind_aloft: 20.0, ..Weather::default() };
        let later = Weather { hour: 13.0, pressure: 1004.0, ..start.clone() };
        let course = Course::new(start, [later]).coming_to(place);
        let soundings = course.soundings((place.lat, place.lon));
        for (east, hour) in [(0.0, 11.0), (-50e3, 11.0), (80e3, 12.0), (30e3, 15.0)] {
            let (lat, lon) = beside(place, east, 0.0);
            let (known, home) = (course.over((lat, lon), hour).pressure, course.at(hour).pressure);
            let given = home * soundings.pressed(Geodetic { lat, lon, height: 0.0 }, hour);
            assert!((given - known).abs() < 0.02, "{east} m at {hour} h: {given}, not {known}");
        }
    }
}
