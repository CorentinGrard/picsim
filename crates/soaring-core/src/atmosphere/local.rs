//! The weather of each place, for the detailed simulation: what the chosen weather becomes near the sea, over hills or
//! inland, as `Country` finds it.
//!
//! The chosen weather is that of ordinary land inside the country when the flight starts; that of a weather service is
//! true where it was asked for, at every hour. Everywhere else, the country says by how much the air differs from there.

use super::country::{Country, WIDTH};
use super::course::Course;
use super::flow::REFERENCE;
use super::fog::{Fog, Foggy};
use super::grid::Grid;
use super::layers::{Layers, Moist};
use super::real_day::{Level, Profile};
use super::region::Region;
use super::storms::{Storms, Stormy};
use super::vapour::{Vapour, dew_point, from_dew_point, saturation};
use super::weather::Weather;
use crate::geo::{self, Geodetic};
use crate::tileset::Tileset;
use rayon::prelude::*;
use std::io::Write;
use std::sync::Arc;
use std::thread::JoinHandle;

/// Hours between two views of the country. Its air passes steadily from one to the next.
const EVERY: f64 = 300.0 / 3600.0;
/// Waves over mountains are worked out apart (see `Waves`), and the country would count them once more. So above the
/// thermals, only what is wider than they are is kept: averages over so many cells each way.
const WIDER: usize = 6;
/// Where these averages start, metres above the usual top of thermals, and over how much they take over. Thermals count as
/// at least that high: winds of the sea return above them.
const CALM: (f32, f32) = (400.0, 500.0);
const RETURN: f32 = 800.0;
/// Lower down, the same is done with the wind on days when it blows harder than so many m/s at such a height, metres, and
/// fully with so many more: it then makes waves, and hides the winds of the sea and of slopes.
const WINDY: (f32, f32, f32) = (6.0, 2500.0, 6.0);
/// Heights at which the weather of a place is told, metres.
const HEIGHTS: [(f32, f32); 3] = [(50.0, 5000.0), (100.0, 8000.0), (300.0, 15_000.0)];
/// Lowest top of the thermals of a place, metres above its ground.
const LEAST: f32 = 100.0;
/// Up to this part of their height, thermals keep the air evenly mixed. Higher up, they bring down the air above.
const MIXED: f32 = 0.7;

/// The air of a column of the country.
#[derive(Clone, Debug, Default)]
struct Column {
    /// Wind towards the east and the north, m/s, potential temperature minus `REFERENCE`, K, and water, kg per kg, at each
    /// level.
    air: Vec<[f32; 4]>,
    /// Height of the ground, and of the thermals above it, metres.
    ground: f32,
    top: f32,
    /// Potential temperature and water of the air that thermals mix.
    mixed: [f32; 2],
}

impl Column {
    /// Adds a part of another one.
    fn add(&mut self, other: &Self, part: f32) {
        self.air.resize(other.air.len(), [0.0; 4]);
        for (sum, air) in self.air.iter_mut().zip(&other.air) {
            (0..4).for_each(|i| sum[i] += air[i] * part);
        }
        self.ground += other.ground * part;
        self.top += other.top * part;
        (0..2).for_each(|i| self.mixed[i] += other.mixed[i] * part);
    }
}

/// The air of the whole country at an hour, without the small and the short-lived.
struct View {
    hour: f64,
    /// Cells around the earth, and the south-west one.
    around: f64,
    corner: [i64; 2],
    n: usize,
    columns: Vec<Column>,
    /// Part of each that is water.
    water: Vec<f32>,
    /// How wet rain has left each, from 0 to 1. Empty if it hasn't anywhere.
    wet: Vec<f32>,
    storms: Arc<Storms>,
    fog: Arc<Fog>,
    moist: Arc<Moist>,
}

impl View {
    /// The country now, after what `before` showed.
    fn of(country: &Country, before: Option<&Storms>) -> Self {
        let (flow, square) = (country.flow(), country.square());
        let (n, nz) = (square.n, flow.grid.nz);
        let place = |c: usize| square.index([c % n, c / n]);
        // The country in rows from the south-west, whatever its order in memory.
        let raw: Vec<Column> = (0..n * n)
            .into_par_iter()
            .map(|c| {
                let c = place(c);
                let (i, j) = (c % n, c / n);
                let (east, north) = (j * n + (i + 1) % n, (j + 1) % n * n + i);
                let (now, open) = (&flow.now, &flow.open);
                let air: Vec<[f32; 4]> = (0..nz)
                    .map(|k| {
                        [
                            0.5 * (now.u[c * nz + k] + now.u[east * nz + k]),
                            0.5 * (now.v[c * nz + k] + now.v[north * nz + k]),
                            now.t[c * nz + k],
                            now.q[c * nz + k],
                        ]
                    })
                    .collect();
                let (ground, top) = (open.height[c], country.mixing().top[c].max(LEAST));
                let first = (open.first[c] as usize).min(nz - 1);
                let until =
                    flow.grid.centres.partition_point(|z| *z < ground + MIXED * top).clamp(first + 1, nz);
                let mean = |which: usize| {
                    air[first..until].iter().map(|a| a[which]).sum::<f32>() / (until - first) as f32
                };
                let mixed = [mean(2), mean(3)];
                Column { air, ground, top, mixed }
            })
            .collect();
        let near = blur(&raw, n, &[0.25, 0.5, 0.25]);
        let even = [1.0 / (2 * WIDER + 1) as f32; 2 * WIDER + 1];
        let far = blur(&near, n, &even);
        let centres = &flow.grid.centres;
        let windy = ((country.wind_around(WINDY.1) - WINDY.0) / WINDY.2).clamp(0.0, 1.0);
        let columns: Vec<Column> = near
            .into_par_iter()
            .zip(far)
            .map(|(mut near, far)| {
                let from = far.ground + far.top.max(RETURN) + CALM.0;
                for (k, z) in centres.iter().enumerate() {
                    let part = ((z - from) / CALM.1).clamp(0.0, 1.0);
                    for i in 0..4 {
                        let part = if i < 2 { part.max(windy) } else { part };
                        near.air[k][i] += (far.air[k][i] - near.air[k][i]) * part;
                    }
                }
                near
            })
            .collect();
        let water = (0..n * n).map(|c| country.covers()[place(c)].water).collect();
        let wet: Vec<f32> = (0..n * n).map(|c| country.wetness(place(c))).collect();
        let wet = if wet.iter().any(|w| *w > 0.01) { wet } else { Vec::new() };
        let storms = Storms::of(country, |c, k| [columns[c].air[k][0], columns[c].air[k][1]]);
        let storms = Arc::new(if let Some(before) = before { storms.after(before) } else { storms });
        let (hour, around, corner) = (country.hour(), square.around as f64, square.corner);
        let fog = Arc::new(Fog::of(country, &storms.own));
        Self { hour, around, corner, n, columns, water, wet, storms, fog, moist: country.moist() }
    }

    /// The column at a place, given in the square of the whole earth (see `geo::square`). Outside the country, the
    /// nearest one, which has the air of the weather.
    fn at(&self, (x, y): (f64, f64)) -> Column {
        let split = |axis: usize, at: f64| {
            let at = (at * self.around - self.corner[axis] as f64 - 0.5).clamp(0.0, self.n as f64 - 1.001);
            (at as usize, at.fract() as f32)
        };
        let ((i, fx), (j, fy)) = (split(0, x), split(1, 1.0 - y));
        let mut sum = Column::default();
        for (di, dj, part) in [
            (0, 0, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ] {
            sum.add(&self.columns[(j + dj) * self.n + i + di], part);
        }
        sum
    }

    /// What land is like: the average of the columns that are neither warmer nor cooler than most, nor with higher
    /// or lower thermals.
    fn ordinary(&self) -> Column {
        // The sides are held to the weather.
        let inner = self.n / 8..self.n - self.n / 8;
        let mut land: Vec<&Column> = (0..self.n * self.n)
            .filter(|c| {
                inner.contains(&(c % self.n)) && inner.contains(&(c / self.n)) && self.water[*c] < 0.1
            })
            .map(|c| &self.columns[c])
            .collect();
        if land.is_empty() {
            land = self.columns.iter().collect();
        }
        for by in [|c: &Column| c.mixed[0], |c: &Column| c.ground + c.top] {
            land.sort_by(|a, b| by(a).total_cmp(&by(b)));
            land = land[land.len() / 4..land.len() - land.len() / 4].to_vec();
        }
        let mut sum = Column::default();
        land.iter().for_each(|c| sum.add(c, 1.0 / land.len() as f32));
        sum
    }
}

/// Averages each column with its neighbours, with these weights each way. Past the sides, the last ones count again.
fn blur(columns: &[Column], n: usize, weights: &[f32]) -> Vec<Column> {
    let half = weights.len() / 2;
    let pass = |from: &[Column], eastwards: bool| -> Vec<Column> {
        (0..n * n)
            .into_par_iter()
            .map(|c| {
                let (i, j) = (c % n, c / n);
                let mut sum = Column::default();
                for (a, weight) in weights.iter().enumerate() {
                    let near = |at: usize| (at + a).saturating_sub(half).min(n - 1);
                    sum.add(&from[if eastwards { j * n + near(i) } else { near(j) * n + i }], *weight);
                }
                sum
            })
            .collect()
    };
    pass(&pass(columns, true), false)
}

/// Where the chosen weather is true.
#[derive(Clone)]
enum Origin {
    /// Over ordinary land at the start of the flight, which was like this.
    Land(Box<(Weather, Column)>),
    /// At this place (see `geo::square`), always.
    Place((f64, f64)),
}

/// The country and the ground it takes its relief from.
type Inside = Box<(Country, Region)>;

/// The country with somebody to simulate it.
enum Work {
    Here(Inside),
    /// It is being taken to its next view.
    Away(JoinHandle<Option<(Inside, View)>>),
    /// The simulation has failed: the last view stays.
    Lost,
}

/// The country around the detailed simulation, and what it tells of the weather there.
pub struct Around {
    work: Option<Work>,
    /// From just before the present time on.
    views: Vec<Arc<View>>,
    origin: Origin,
    course: Course,
    /// Levels of the country, and those at which the weather of a place is told.
    centres: Vec<f32>,
    levels: Grid,
    /// Whether views are worked out ahead: not before the flight, when nobody waits.
    flying: bool,
}

impl Around {
    /// The country around `place` from an hour, UTC, until the flight of `course` starts. Nothing if `tell`, which hears
    /// how much is done, returns false, or if the simulation fails.
    pub fn new(
        tiles: Arc<Tileset>,
        place: Geodetic,
        course: &Course,
        from: f64,
        mut tell: impl FnMut(f32) -> bool,
    ) -> Option<Self> {
        let start = course.start();
        let whole = start.hour - from;
        // Until then, it takes most of the time.
        let (country, region) = Country::at(tiles, place, course, from, |done| tell(0.8 * done))?;
        let mut around = Self::begin(country, region, place, course);
        while around.last().hour < start.hour {
            around.go_on();
            let done = ((around.last().hour - from) / whole).min(1.0) as f32;
            if matches!(around.work, Some(Work::Lost)) || !tell(0.8 + 0.2 * done) {
                return None;
            }
        }
        around.settle();
        Some(around)
    }

    fn begin(country: Country, region: Region, place: Geodetic, course: &Course) -> Self {
        let views = vec![Arc::new(View::of(&country, None))];
        let origin = Origin::Place(geo::square(place.lat, place.lon));
        let centres = country.flow().grid.centres.clone();
        let mut faces = vec![0.0];
        for (step, until) in HEIGHTS {
            while *faces.last().unwrap() < until {
                faces.push(faces.last().unwrap() + step);
            }
        }
        Self {
            work: Some(Work::Here(Box::new((country, region)))),
            views,
            origin,
            course: course.clone(),
            centres,
            levels: Grid::new(1, WIDTH as f32, faces),
            flying: false,
        }
    }

    /// The flight starts at the last view: the chosen weather is true there and then.
    fn settle(&mut self) {
        let start = self.course.start();
        if start.profile.is_none() {
            self.origin = Origin::Land(Box::new((start.clone(), self.last().ordinary())));
        }
    }

    /// Bytes that `save` writes.
    pub const SAVED: usize = Country::SAVED;

    pub fn save(&self, file: &mut impl Write) -> std::io::Result<()> {
        match &self.work {
            Some(Work::Here(work)) => work.0.save(file),
            _ => unreachable!("nothing is worked out ahead before the flight"),
        }
    }

    /// What `save` wrote, for a flight that starts at `place`.
    pub fn load(tiles: Arc<Tileset>, place: Geodetic, course: &Course, bytes: &[u8]) -> Option<Self> {
        let (country, region) = Country::load(tiles, place, course, bytes)?;
        let mut around = Self::begin(country, region, place, course);
        around.settle();
        Some(around)
    }

    #[cfg(test)]
    fn tiles(&self) -> Arc<Tileset> {
        match &self.work {
            Some(Work::Here(work)) => work.1.tiles().clone(),
            _ => unreachable!("the flight has not begun"),
        }
    }

    fn last(&self) -> &View {
        self.views.last().unwrap()
    }

    /// Takes the country to its next view at once.
    fn go_on(&mut self) {
        let next = match self.work.take() {
            Some(Work::Here(work)) => next(work, self.last().storms.clone()),
            Some(Work::Away(work)) => work.join().unwrap_or(None),
            Some(Work::Lost) | None => None,
        };
        if let Some((work, view)) = next {
            self.work = Some(Work::Here(work));
            self.views.push(Arc::new(view));
        } else {
            self.work = Some(Work::Lost);
        }
    }

    /// Forgets what came before an hour, UTC, and sees to it that the next view is ready or being worked out. The country
    /// moves with `place`.
    pub fn advance(&mut self, hour: f64, place: Geodetic) {
        let old = self.views.partition_point(|v| v.hour <= hour).saturating_sub(1);
        self.views.drain(..old);
        while self.last().hour < hour && !matches!(self.work, Some(Work::Lost)) {
            self.go_on();
        }
        if self.views.len() > 2 || !self.flying {
            return;
        }
        self.work = match self.work.take() {
            Some(Work::Here(mut work)) => {
                // One core for a few seconds in five minutes: the others have the air nearby and the picture to work out.
                let storms = self.last().storms.clone();
                let ahead = move || {
                    let pool = rayon::ThreadPoolBuilder::new()
                        .num_threads(1)
                        .build()
                        .expect("cannot start a thread");
                    pool.install(|| {
                        let (country, region) = &mut *work;
                        country.follow(region, place);
                        next(work, storms)
                    })
                };
                let thread = std::thread::Builder::new().name("country".into()).spawn(ahead);
                Some(Work::Away(thread.expect("cannot start a thread")))
            }
            away => away,
        };
    }

    /// The same country at the present time, for whoever only looks at it.
    pub fn seen(&self) -> Self {
        Self {
            work: None,
            views: self.views.clone(),
            origin: self.origin.clone(),
            course: self.course.clone(),
            centres: self.centres.clone(),
            levels: self.levels.clone(),
            flying: false,
        }
    }

    /// The weather goes on like this from now on.
    pub fn goes_on(&mut self, course: &Course) {
        self.course = course.clone();
        self.flying = true;
        if let Some(Work::Here(work)) = &mut self.work {
            work.0.goes_on(course);
        }
    }

    /// The column at a place at an hour, UTC, between the views around it.
    fn column(&self, place: (f64, f64), hour: f64) -> Column {
        let next = self.views.partition_point(|v| v.hour <= hour).clamp(1, self.views.len().max(2) - 1);
        let (a, b) = (&self.views[next - 1], self.views.get(next));
        let first = a.at(place);
        let Some(b) = b else { return first };
        let part = ((hour - a.hour) / (b.hour - a.hour)).clamp(0.0, 1.0) as f32;
        let mut sum = Column::default();
        sum.add(&first, 1.0 - part);
        sum.add(&b.at(place), part);
        sum
    }

    /// The weather at a place and an hour, UTC.
    pub fn weather(&self, place: Geodetic, hour: f64) -> Weather {
        let here = self.column(geo::square(place.lat, place.lon), hour);
        let (known, there) = self.known(hour);
        let everywhere = matches!(self.origin, Origin::Land(_));
        let levels = &self.levels;
        let base = known.background(levels, place.lat);
        let warmer = here.mixed[0] - there.mixed[0];
        let pressures = Vapour::new(levels, &base.t, &base.q, (known.pressure * 100.0) as f32);
        let profile = levels.centres.iter().enumerate().map(|(k, z)| {
            let more = between(&self.centres, &here.air, *z);
            let less = between(&self.centres, &there.air, *z);
            // Of the chosen wind, the country keeps what the ground and the sea leave.
            let wind = [(more[0], less[0], base.u[k]), (more[1], less[1], base.v[k])]
                .map(|(here, there, known)| if everywhere { here } else { known + here - there } as f64);
            let potential = (base.t[k] + more[2] - less[2]) as f64;
            let water = (base.q[k] + more[3] - less[3]).max(0.2 * base.q[k]) as f64;
            let kelvin = (potential + REFERENCE as f64) * pressures.exner[k] as f64;
            let humidity = (water / saturation(kelvin, pressures.pressure[k] as f64)).clamp(0.01, 1.0);
            Level { height: *z as f64, wind, potential, humidity }
        });
        let mut levels: Vec<Level> = profile.collect();
        // Air that is heavier than the air below it would tumble down at once.
        for k in 1..levels.len() {
            levels[k].potential = levels[k].potential.max(levels[k - 1].potential);
        }
        let pressure = known.pressure_at_station();
        let temperature = known.temperature + warmer as f64 * (pressure / 1e5).powf(0.2857);
        let water = from_dew_point(known.dew_point.min(known.temperature) + 273.15, pressure);
        let water = (water + (here.mixed[1] - there.mixed[1]) as f64).max(0.2 * water);
        // The warm air that stops thermals lies about level, whatever the ground does below.
        let higher = here.ground + here.top - there.ground - there.top;
        let mixed_to = known.mixed_to + higher as f64;
        let mut weather = Weather {
            temperature,
            dew_point: (dew_point(water, pressure) - 273.15).min(temperature),
            mixed_to: mixed_to.max((here.ground + LEAST) as f64),
            profile: Some(Profile(levels)),
            soil: self.course.soil((place.lat, place.lon)),
            ..known
        };
        // The wind that carries clouds.
        let [east, north] = weather.wind(weather.condensation().min(weather.mixed_to));
        weather.wind_speed = east.hypot(north);
        weather.wind_from = (-east).atan2(-north).to_degrees().rem_euclid(360.0);
        weather
    }

    /// How the air differs around a place from that at it, at some heights above the sea, metres, as far as `reach` metres
    /// each way.
    pub fn uneven(&self, place: Geodetic, hour: f64, reach: f64, heights: &[f32]) -> Uneven {
        let middle = geo::square(place.lat, place.lon);
        let around = self.last().around;
        let half = (reach / WIDTH).ceil() as i64 + 1;
        let corner = [middle.0, 1.0 - middle.1].map(|at| (at * around).floor() as i64 - half);
        let side = 2 * half as usize + 1;
        let here = self.column(middle, hour);
        // Above the thermals, the air goes with the waves.
        let calm = here.ground + here.top.max(RETURN);
        let mut air = Vec::with_capacity(side * side * heights.len());
        let (mut most, mut highest) = (0.0f32, 0.0f32);
        for c in 0..side * side {
            let at = [c % side, c / side];
            let [x, y] = [0, 1].map(|a| (corner[a] as f64 + at[a] as f64 + 0.5) / around);
            let there = self.column((x, 1.0 - y), hour);
            // Warmth and water differ as they do here only where thermals mix the air of both places. The simulated ones
            // make their own way through the layer that stops them.
            let [mixed, top] =
                [MIXED, 1.0].map(|part| (here.ground + part * here.top).min(there.ground + part * there.top));
            highest = highest.max(top);
            for z in heights {
                let [a, b] = [&there, &here].map(|column| between(&self.centres, &column.air, *z));
                let wind = 1.0 - ((z - calm) / CALM.0).clamp(0.0, 1.0);
                let rest = 1.0 - ((z - mixed) / (top - mixed).max(1.0)).clamp(0.0, 1.0);
                let more: [f32; 4] = std::array::from_fn(|i| (a[i] - b[i]) * if i < 2 { wind } else { rest });
                most = most.max(more[0].hypot(more[1]));
                air.push(more);
            }
        }
        let mixed = heights.partition_point(|z| *z < highest);
        Uneven { around, corner, side, air, most, mixed }
    }

    /// The views just before and just after an hour, UTC.
    fn beside(&self, hour: f64) -> [&View; 2] {
        let next = self.views.partition_point(|v| v.hour <= hour).clamp(1, self.views.len().max(2) - 1);
        let before = &self.views[next - 1];
        [before, self.views.get(next).unwrap_or(before)]
    }

    /// The layers of cloud far above the thermals at an hour, UTC.
    pub fn layers(&self, hour: f64) -> Layers {
        let [a, b] = self.beside(hour);
        let part = if b.hour > a.hour { ((hour - a.hour) / (b.hour - a.hour)).clamp(0.0, 1.0) } else { 1.0 };
        self.course.layers(hour).over([a.moist.clone(), b.moist.clone()], part as f32)
    }

    /// Its fog and low cloud at an hour, UTC, if there are any.
    pub fn fog(&self, hour: f64) -> Option<Foggy> {
        let views = self.beside(hour);
        let fogs = views.map(|v| v.fog.clone());
        if !fogs.iter().any(|f| f.is_any()) {
            return None;
        }
        Some(Foggy { fogs, carried: views.map(|v| self.course.layers(v.hour)) })
    }

    /// How wet rain has left the ground at an hour, UTC, from 0 to 1, at a place (see `geo::square`). Nothing if it hasn't
    /// anywhere.
    pub fn wet(&self, hour: f64) -> Option<impl Fn((f64, f64)) -> f32 + Sync> {
        let [a, b] = self.beside(hour);
        let part = if b.hour > a.hour { ((hour - a.hour) / (b.hour - a.hour)).clamp(0.0, 1.0) } else { 1.0 };
        let of = |view: &View, (x, y): (f64, f64)| {
            if view.wet.is_empty() {
                return 0.0;
            }
            let [i, j] = [x, 1.0 - y].map(|at| at * view.around);
            let near = |axis: usize, at: f64| {
                let at = (at - view.corner[axis] as f64 - 0.5).clamp(0.0, view.n as f64 - 1.001);
                (at as usize, at.fract() as f32)
            };
            let ((i, fx), (j, fy)) = (near(0, i), near(1, j));
            let row = |j: usize| view.wet[j * view.n + i] * (1.0 - fx) + view.wet[j * view.n + i + 1] * fx;
            row(j) * (1.0 - fy) + row(j + 1) * fy
        };
        let any = !a.wet.is_empty() || !b.wet.is_empty();
        any.then_some(move |place| of(a, place) * (1.0 - part as f32) + of(b, place) * part as f32)
    }

    /// Its showers and storms at an hour, UTC, if there are any.
    pub fn storms(&self, hour: f64) -> Option<Stormy> {
        let stormy = Stormy(self.beside(hour).map(|v| v.storms.clone()));
        stormy.is_any().then_some(stormy)
    }

    /// Where cumulus stand over the country at an hour, UTC.
    pub fn sky(&self, hour: f64) -> Sky {
        let view = self.last();
        let next = self.views.partition_point(|v| v.hour <= hour).clamp(1, self.views.len().max(2) - 1);
        let (a, b) = (&self.views[next - 1], self.views.get(next).unwrap_or(&self.views[next - 1]));
        // The country may have moved from one to the other.
        let b = if a.corner == b.corner { b } else { a };
        let part =
            if b.hour > a.hour { ((hour - a.hour) / (b.hour - a.hour)).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let mix = |x: f32, y: f32| x + (y - x) * part;
        let (known, there) = self.known(hour);
        let pressure = known.pressure_at_station();
        let colder = (pressure / 1e5).powf(0.2857);
        let water = from_dew_point(known.dew_point.min(known.temperature) + 273.15, pressure);
        let spread = |warmer: f32, wetter: f32| {
            let water = (water + wetter as f64).max(0.2 * water);
            known.temperature + warmer as f64 * colder - (dew_point(water, pressure) - 273.15)
        };
        // Where bases are exactly, and how they change from there: 125 m for each degree, as pilots learn.
        let base = known.condensation() - 125.0 * spread(0.0, 0.0);
        let fogs = [&a.fog.banks, &b.fog.banks];
        let cells = a.columns.iter().zip(&b.columns).enumerate().map(|(c, (a, b))| {
            let [warm, wet] = [0, 1].map(|i| mix(a.mixed[i], b.mixed[i]) - there.mixed[i]);
            let base = (base + 125.0 * spread(warm, wet).max(0.0)) as f32;
            let top =
                known.mixed_to as f32 + mix(a.ground + a.top, b.ground + b.top) - there.ground - there.top;
            // Fog keeps the sun from the ground: no thermals, no cumulus.
            let [fog, next] =
                fogs.map(|of| of.get(c).map_or(0.0, |bank| bank.stops * (bank.cover / WHOLE).min(1.0)));
            let foggy = (mix(fog, next) / FOGGY.0).min(1.0);
            [base, top - base - foggy * FOGGY.1]
        });
        Sky { around: view.around, corner: a.corner, n: a.n, cells: cells.collect() }
    }

    /// The weather that is known at an hour, and what the country has where it is true.
    fn known(&self, hour: f64) -> (Weather, Column) {
        match &self.origin {
            Origin::Land(land) => (Weather { hour, ..land.0.clone() }, land.1.clone()),
            Origin::Place(at) => (self.course.at(hour), self.column(*at, hour)),
        }
    }

    /// Lowest base of cumulus and highest top of thermals to expect over the country, metres above the sea, but for a few
    /// places.
    pub fn extent(&self, hour: f64) -> (f64, f64) {
        const FEW: usize = 20;
        let view = self.last();
        let half = view.n / 2;
        let (mut bases, mut tops) = (Vec::new(), Vec::new());
        for j in (half / 2..half + half / 2).step_by(4) {
            for i in (half / 2..half + half / 2).step_by(4) {
                let [x, y] = [i, j].map(|a| a as f64 + 0.5);
                let (x, y) =
                    ((view.corner[0] as f64 + x) / view.around, (view.corner[1] as f64 + y) / view.around);
                let (lat, lon) = geo::from_square(x, 1.0 - y);
                let weather = self.weather(Geodetic { lat, lon, height: 0.0 }, hour);
                tops.push(weather.mixed_to);
                // Over the sea, thermals are too low to make any.
                if weather.condensation() < weather.mixed_to {
                    bases.push(weather.condensation());
                }
            }
        }
        bases.sort_by(f64::total_cmp);
        tops.sort_by(f64::total_cmp);
        let base = bases.get(bases.len() / FEW).copied().unwrap_or(f64::MAX);
        (base, tops[tops.len() - 1 - tops.len() / FEW])
    }
}

/// Values at a height, from those at the centres of levels.
fn between(centres: &[f32], of: &[[f32; 4]], z: f32) -> [f32; 4] {
    let next = centres.partition_point(|c| *c <= z).clamp(1, centres.len() - 1);
    let part = ((z - centres[next - 1]) / (centres[next] - centres[next - 1])).clamp(0.0, 1.0);
    std::array::from_fn(|i| of[next - 1][i] + (of[next][i] - of[next - 1][i]) * part)
}

/// Light that fog stops per metre where it leaves no cumulus, and how much is then taken from the second number of
/// `Sky`, metres, for the pictures to know.
const FOGGY: (f32, f32) = (0.005, 5000.0);
/// How much of the sky it has to cover for that: with more gaps, some cumulus are left. Estimated.
const WHOLE: f32 = 0.67;

/// Where cumulus stand over the country, to draw those far away.
pub struct Sky {
    /// Cells around the earth, and the south-west one.
    around: f64,
    corner: [i64; 2],
    /// Cells along each side.
    pub n: usize,
    /// Height of the bases above the sea, and how far thermals go on above them, metres: they make no clouds if that is
    /// negative, and far below that over fog. In rows from the south-west.
    pub cells: Vec<[f32; 2]>,
}

impl Sky {
    /// Where a place is on this map, from 0 to 1 eastwards and northwards, and the part of it that a part of the way
    /// around the earth takes.
    pub fn at(&self, place: Geodetic) -> ([f64; 2], f64) {
        let (x, y) = geo::square(place.lat, place.lon);
        let scale = self.around / self.n as f64;
        let corner = self.corner.map(|c| c as f64 / self.n as f64);
        ([x * scale - corner[0], (1.0 - y) * scale - corner[1]], scale)
    }

    /// The same numbers at a place, between the cells around it.
    pub fn look(&self, place: Geodetic) -> [f32; 2] {
        let last = self.n as f64 - 1.001;
        let [x, y] = self.at(place).0.map(|at| (at * self.n as f64 - 0.5).clamp(0.0, last));
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract() as f32, y.fract() as f32);
        let of = |i: usize, j: usize| self.cells[j * self.n + i];
        let mix = |a: [f32; 2], b: [f32; 2], part: f32| [0, 1].map(|k| a[k] + (b[k] - a[k]) * part);
        mix(mix(of(i, j), of(i + 1, j), fx), mix(of(i, j + 1), of(i + 1, j + 1), fx), fy)
    }
}

/// How the air differs from place to place around the middle of the detailed simulation.
pub struct Uneven {
    /// Cells of the country around the earth, and the south-west one of those kept.
    around: f64,
    corner: [i64; 2],
    side: usize,
    /// Wind towards the east and the north, m/s, warmth, K, and water, kg per kg, at each height of each of them.
    air: Vec<[f32; 4]>,
    /// The largest difference in wind, m/s.
    pub most: f32,
    /// Heights, from the lowest, at which warmth and water differ.
    pub mixed: usize,
}

impl Uneven {
    /// The four columns around a place, given as parts of the way around the earth eastwards and northwards, and how much
    /// each counts.
    pub fn near(&self, place: [f64; 2]) -> [(&[[f32; 4]], f32); 4] {
        let split = |a: usize| {
            let at =
                (place[a] * self.around - self.corner[a] as f64 - 0.5).clamp(0.0, self.side as f64 - 1.001);
            (at as usize, at.fract() as f32)
        };
        let ((i, fx), (j, fy)) = (split(0), split(1));
        let levels = self.air.len() / (self.side * self.side);
        [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)]
            .map(|(di, dj, part)| (&self.air[((j + dj) * self.side + i + di) * levels..][..levels], part))
    }
}

/// Simulates the country until its next view, which comes after the storms `before`. Nothing if that fails.
fn next(mut work: Inside, before: Arc<Storms>) -> Option<(Inside, View)> {
    let until = work.0.hour() + EVERY;
    while work.0.hour() < until {
        work.0.step();
        if work.0.is_lost() {
            return None;
        }
    }
    let view = View::of(&work.0, Some(&before));
    Some((work, view))
}

#[cfg(test)]
mod tests {
    use super::super::country::Land;
    use super::super::layers::LUMPED;
    use super::super::live::Atmosphere;
    use super::super::swell::Swell;
    use super::super::wave::Waves;
    use super::*;
    use std::path::PathBuf;

    /// Middle of the coast.
    fn coast() -> Geodetic {
        Geodetic::from_degrees(43.4, 4.0, 0.0)
    }

    /// Somewhere so many km north of it.
    fn inland(km: f64) -> Geodetic {
        Geodetic::from_degrees(43.4 + km / 111.2, 4.0, 0.0)
    }

    /// A hot day with a light wind, at 14 h, when the wind of the sea has come inland.
    fn hot_day() -> Course {
        let day = Weather {
            day: 176.0,
            hour: 14.0,
            wind_speed: 0.5,
            wind_aloft: 0.5,
            temperature: 30.0,
            dew_point: 14.0,
            station: 0.0,
            mixed_to: 1800.0,
            sea: 21.0,
            ..Weather::default()
        };
        day.into()
    }

    /// The country around a straight coast, with flat land in the north, once the flight begins.
    fn around() -> Around {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let course = hot_day();
        let mut country = Country::new(Land::coast(coast(), 64), course.clone());
        while country.hour() < 14.0 {
            country.step();
        }
        let region = Region::new(nowhere, coast(), 64, WIDTH);
        let mut around = Around::begin(country, region, coast(), &course);
        around.settle();
        around
    }

    /// Compared with five days measured in the south of France: Drobinski and others 2006, Ann. Geophys. 24. They found 3
    /// to 6.5 m/s at the coast, in a layer 700 to 1500 m thick that reaches 50 to 150 km inland in the end.
    #[test]
    #[ignore = "slow"]
    fn the_wind_of_the_sea_comes_inland() {
        let around = around();
        let at = |km: f64| around.weather(inland(km), 14.0);
        let from_sea = |km: f64, z: f64| at(km).wind(z)[1];
        let strongest = (1..20).map(|i| from_sea(4.0, 50.0 * i as f64)).fold(f64::MIN, f64::max);
        let depth = (1..60).map(|i| 50.0 * i as f64).find(|z| from_sea(4.0, *z) < 0.0).unwrap();
        let back = (1..60).map(|i| from_sea(4.0, 50.0 * i as f64)).fold(f64::MAX, f64::min);
        let reach = (0..60).map(|i| i as f64).find(|km| from_sea(*km, 100.0) < 1.0).unwrap();
        println!("{strongest:.1} m/s up to {depth:.0} m and {back:.1} m/s above, {reach} km inland");
        assert!((3.0..6.5).contains(&strongest) && (500.0..1500.0).contains(&depth));
        assert!(back < -1.0 && (20.0..60.0).contains(&reach));
        // The air of the sea is cooler, and thermals are lower in it.
        let (sea, near, far) = (at(-20.0), at(4.0), at(50.0));
        for w in [&sea, &near, &far] {
            println!(
                "{:.1} °C, dew point {:.1}, thermals to {:.0} m",
                w.temperature, w.dew_point, w.mixed_to
            );
        }
        assert!(sea.temperature < near.temperature - 1.0 && near.temperature < far.temperature - 2.0);
        assert!(sea.mixed_to < 400.0 && near.mixed_to < 0.6 * far.mixed_to);
        // Far from the sea, the day is the chosen one.
        let chosen = hot_day().start().clone();
        assert!(
            (far.temperature - chosen.temperature).abs() < 1.0
                && (far.mixed_to - chosen.mixed_to).abs() < 250.0
        );
    }

    /// A glider flies inland from the sea, through the front.
    #[test]
    #[ignore = "slow"]
    fn a_glider_crosses_the_front() {
        let around = around();
        let nowhere = around.tiles();
        let from = |km: f64| inland(-10.0 + km);
        let region = Region::new(nowhere, from(0.0), 64, 160.0);
        let far = hot_day().start().clone();
        let waves = Arc::new(Swell::steady(Arc::new(Waves::new(region.tiles(), &far, coast()))));
        let mut air = Atmosphere::within(region, far, 60.0, (14.0, 0.0), waves, Some(around));
        // The mean of the middle of the square, 3 km wide, 300 m high, and the largest lift there at 800 m.
        let look = |air: &Atmosphere, place: Geodetic| {
            let (n, nz) = (air.region.n, air.flow.grid.nz);
            let at = air.region.cells(place).map(|c| c as i64);
            let level = |z: f32| air.flow.grid.centres.partition_point(|c| *c < z);
            let (low, high) = (level(300.0), level(800.0));
            let mut sum = [0.0f64; 4];
            for j in -10..10 {
                for i in -10..10 {
                    let wrap = |a: i64| a.rem_euclid(n as i64) as usize;
                    let c = (wrap(at[1] + j) * n + wrap(at[0] + i)) * nz;
                    let now = &air.flow.now;
                    let all = [now.v[c + low], now.t[c + low], now.q[c + low], now.w[c + high]];
                    (0..4).for_each(|a| sum[a] += all[a] as f64 / 400.0);
                }
            }
            sum
        };
        let mut before: Option<[f64; 4]> = None;
        let (mut most, mut lifts, mut away) = ([0.0f64; 4], Vec::new(), Vec::new());
        while air.flow.time < 1800.0 {
            let km = 0.030 * air.flow.time;
            air.step(from(km));
            let now = look(&air, from(km));
            if let Some(before) = before {
                (0..4).for_each(|a| most[a] = most[a].max((now[a] - before[a]).abs()));
            }
            before = Some(now);
            // Once thermals have grown.
            let wanted = air.weather.wind(300.0)[1];
            away.push((now[0] - wanted).abs());
            lifts.push((km - 10.0, now[3], now[0], wanted, now[1]));
        }
        for (km, lift, wind, wanted, warm) in lifts.iter().step_by(lifts.len() / 40) {
            println!("{km:5.1} km: lift {lift:5.2} m/s, wind {wind:5.2} for {wanted:5.2} m/s, {warm:.2} K");
        }
        let mean = away.iter().sum::<f64>() / away.len() as f64;
        println!("largest changes in a step: {most:.3?}; wind off by {mean:.2} m/s");
        assert!(mean < 0.5 && most[0] < 0.4 && most[1] < 0.4);
        // Winds that meet can only go up: there, and nowhere else.
        let lift = |from: f64, to: f64| {
            let there: Vec<f64> = lifts.iter().filter(|l| (from..to).contains(&l.0)).map(|l| l.1).collect();
            there.iter().sum::<f64>() / there.len() as f64
        };
        // Where the wind of the sea ends.
        let end = lifts.iter().find(|l| l.0 > 10.0 && l.3 < 2.0).expect("the glider has crossed it").0;
        let (front, behind) = (lift(end - 4.0, end + 4.0), lift(0.0, end - 12.0));
        println!("lift {front:.2} m/s at the front, {behind:.2} m/s behind it, on average over 3 km");
        assert!(front > 0.12 && behind.abs() < 0.08);
    }

    /// Between the coast and the front, the low air gets warmer and drier inland, inside the square too.
    #[test]
    #[ignore = "slow"]
    fn warmth_and_water_differ_inside_the_square() {
        let around = around();
        let middle = 12.0;
        let region = Region::new(around.tiles(), inland(middle), 64, 160.0);
        // What the country has 300 m high.
        let wanted = |around: &Around, km: f64| {
            let weather = around.weather(inland(km), 14.5);
            let base = weather.background(&around.levels, inland(km).lat);
            let k = around.levels.centres.partition_point(|z| *z < 300.0);
            [base.t[k], base.q[k] * 1e3]
        };
        let [south, north] = [-2.5, 2.5].map(|km| wanted(&around, middle + km));
        let wanted = [0, 1].map(|i| north[i] - south[i]);
        let far = hot_day().start().clone();
        let waves = Arc::new(Swell::steady(Arc::new(Waves::new(region.tiles(), &far, coast()))));
        let mut air = Atmosphere::within(region, far, 60.0, (14.0, 0.0), waves, Some(around));
        let (mut sum, mut count) = ([0.0f32; 2], 0.0);
        while air.flow.time < 2400.0 {
            air.step(inland(middle));
            if air.flow.time < 1200.0 {
                continue;
            }
            // Means over 8 km from west to east and 1.6 km the other way, 5 km apart.
            let (n, nz) = (air.region.n, air.flow.grid.nz);
            let at = air.region.cells(inland(middle)).map(|c| c as i64);
            let k = air.flow.grid.centres.partition_point(|z| *z < 300.0);
            let mean = |j: i64| {
                let mut sum = [0.0f32; 2];
                for a in 0..50 * 10 {
                    let (i, j) = (at[0] + a % 50 - 25, at[1] + j + a / 50 - 5);
                    let wrap = |a: i64| a.rem_euclid(n as i64) as usize;
                    let c = (wrap(j) * n + wrap(i)) * nz + k;
                    sum[0] += air.flow.now.t[c] / 500.0;
                    sum[1] += air.flow.now.q[c] * 1e3 / 500.0;
                }
                sum
            };
            let (south, north) = (mean(-16), mean(16));
            (0..2).for_each(|i| sum[i] += north[i] - south[i]);
            count += 1.0;
        }
        let found = sum.map(|s| s / count);
        println!("over 5 km, {found:.2?} K and g/kg more inland, and {wanted:.2?} in the country");
        assert!(wanted[0] > 0.2);
        assert!((0.6..1.5).contains(&(found[0] / wanted[0])));
        assert!((found[1] - wanted[1]).abs() < 0.4 * wanted[1].abs().max(0.2));
    }

    /// The country is simulated ahead of a long flight, and moves with it.
    #[test]
    #[ignore = "slow"]
    fn storms_are_not_taken_for_fog() {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let day = Weather {
            day: 200.0,
            hour: 12.0,
            temperature: 30.0,
            dew_point: 18.0,
            mixed_to: 1800.0,
            wind_speed: 4.0,
            wind_aloft: 14.0,
            ..Weather::default()
        };
        let course = Course::from(day.unstable(1.0));
        let mut region = Region::new(nowhere, coast(), 64, WIDTH);
        let mut country = Country::new(Land::of(&mut region), course.clone());
        let (mut stormy, mut tallest) = (0, 0.0f32);
        for half in 1..=5 {
            while country.hour() < 12.0 + 0.5 * half as f64 {
                country.step();
            }
            let view = View::of(&country, None);
            let storms = &view.storms;
            stormy += storms.own.iter().filter(|own| **own == 1.0).count();
            for (c, bank) in view.fog.banks.iter().enumerate().filter(|(_, bank)| bank.stops > 0.0) {
                assert!(storms.own.get(c).is_none_or(|own| *own < 1.0), "fog in a storm");
                tallest = tallest.max(bank.top - bank.base.max(0.0));
                // Clouds that the air makes at the top of thermals are lumps, not sheets.
                assert!(bank.base < 600.0 || bank.cover < LUMPED, "a smooth sheet {:.0} m high", bank.base);
            }
        }
        println!("{stormy} columns of storms, the thickest low layer has {tallest:.0} m");
        assert!(stormy > 50 && tallest < 1600.0);
    }

    #[test]
    #[ignore = "slow"]
    fn the_country_goes_with_the_glider() {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let start = Weather { hour: 5.0, wind_speed: 4.0, wind_aloft: 8.0, ..Weather::default() };
        // A front comes: the wind turns, and the air gets cooler above.
        let later =
            Weather { hour: 7.0, wind_from: 270.0, wind_speed: 12.0, wind_aloft: 20.0, ..start.clone() };
        let course = Course::new(start, [later]);
        let mut region = Region::new(nowhere, coast(), 64, WIDTH);
        let mut country = Country::new(Land::of(&mut region), course.clone());
        while country.hour() < 5.0 {
            country.step();
        }
        let mut around = Around::begin(country, region, coast(), &course);
        around.settle();
        around.goes_on(&course);
        let mut before: Option<Weather> = None;
        for minute in 0..=120 {
            // 100 km/h.
            let (hour, place) = (5.0 + minute as f64 / 60.0, inland(100.0 / 60.0 * minute as f64));
            around.advance(hour, place);
            let now = around.weather(place, hour);
            if let Some(before) = before {
                let gusts = [500.0, 3000.0].map(|z| {
                    let ([a, b], [c, d]) = (now.wind(z), before.wind(z));
                    (a - c).hypot(b - d)
                });
                assert!(
                    gusts.iter().all(|g| *g < 1.0),
                    "at minute {minute}, the wind changes by {gusts:?} m/s"
                );
                assert!((now.temperature - before.temperature).abs() < 0.3);
            }
            before = Some(now);
        }
        let last = before.unwrap();
        println!("{:.0}° {:.1} m/s, {:.1} °C", last.wind_from, last.wind_speed, last.temperature);
        // At 3000 m, there is nothing in the way.
        let ([east, north], wanted) = (last.wind(3000.0), course.at(7.0).wind(3000.0));
        assert!(
            (east - wanted[0]).hypot(north - wanted[1]) < 2.0,
            "{east:.1} {north:.1} m/s for {wanted:.1?}"
        );
        let view = around.last();
        let middle = view.corner[1] as f64 + view.n as f64 / 2.0;
        let km =
            (middle / view.around - 1.0 + geo::square(inland(200.0).lat, 0.0).1).abs() * view.around * WIDTH
                / 1000.0;
        println!("the country is {km:.0} km from the glider");
        assert!(km < 45.0 && view.hour >= 7.0);
    }
}
