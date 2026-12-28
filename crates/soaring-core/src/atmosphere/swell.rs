//! Mountain waves that change with the weather.
//!
//! Waves are solved for air that comes at the mountains always in the same way (see `wave.rs`). When the weather
//! changes, they are solved again for every ten minutes to come, and the air passes slowly from one solution to the
//! next. Real waves take about as long to settle: energy goes up through them in ten minutes to an hour.

use super::course::Course;
use super::wave::{WaveClouds, Waves};
use crate::geo::Geodetic;
use crate::tileset::Tileset;
use std::sync::Arc;
use std::thread::JoinHandle;

/// Seconds from one solution to the next.
const SPAN: f64 = 600.0;

/// The waves of two moments, and what lies between.
pub struct Swell {
    waves: [Arc<Waves>; 2],
    /// Those moments, in seconds of the simulated air.
    from: f64,
    until: f64,
    /// Smooth clouds at both, on the same map. None if there are none at either.
    pub clouds: Option<[Arc<WaveClouds>; 2]>,
}

impl Swell {
    /// Waves that stay.
    pub fn steady(waves: Arc<Waves>) -> Self {
        Self::between([waves.clone(), waves], 0.0, f64::MAX)
    }

    fn between(waves: [Arc<Waves>; 2], from: f64, until: f64) -> Self {
        let clouds = match waves.each_ref().map(|w| w.clouds.clone()) {
            [Some(a), Some(b)] => Some([a, b]),
            // They shrink to nothing where they are, or grow from it.
            [Some(a), None] => Some([a.clone(), Arc::new(a.gone())]),
            [None, Some(b)] => Some([Arc::new(b.gone()), b]),
            [None, None] => None,
        };
        Self { waves, from, until, clouds }
    }

    /// Whether both are the same.
    pub(super) fn stays(&self) -> bool {
        Arc::ptr_eq(&self.waves[0], &self.waves[1])
    }

    /// Those that the air goes to.
    pub(super) fn last(&self) -> Arc<Waves> {
        self.waves[1].clone()
    }

    /// How far the air has gone from the first waves to the second, from 0 to 1.
    pub fn part(&self, time: f64) -> f32 {
        if self.stays() {
            return 0.0;
        }
        ((time - self.from) / (self.until - self.from)).clamp(0.0, 1.0) as f32
    }

    /// See `Waves::at`.
    pub fn at(&self, place: (f64, f64), height: f64, time: f64) -> [f32; 4] {
        let first = self.waves[0].at(place, height);
        if self.stays() {
            return first;
        }
        let (second, part) = (self.waves[1].at(place, height), self.part(time));
        std::array::from_fn(|i| first[i] + (second[i] - first[i]) * part)
    }

    /// See `Waves::roughness`.
    pub fn roughness(&self, place: (f64, f64), height: f64, time: f64) -> f32 {
        let first = self.waves[0].roughness(place, height);
        if self.stays() {
            return first;
        }
        first + (self.waves[1].roughness(place, height) - first) * self.part(time)
    }

    /// See `Waves::far_from`.
    pub fn far_from(&self, place: Geodetic) -> bool {
        self.waves[1].far_from(place)
    }
}

/// Solves the waves of the next minutes while the air of the present ones is simulated.
pub(super) struct Forecast {
    course: Course,
    /// Hour, UTC, when the clock of the air was zero.
    began: f64,
    tiles: Arc<Tileset>,
    /// Around which place.
    place: Geodetic,
    /// Those that come after the ones in use, if they are others.
    coming: Option<JoinHandle<Arc<Waves>>>,
}

impl Forecast {
    /// Takes over from the waves in use, which are those of `time`, seconds of the simulated air. Takes a moment.
    pub fn new(
        course: Course,
        began: f64,
        tiles: Arc<Tileset>,
        place: Geodetic,
        now: Arc<Waves>,
        time: f64,
    ) -> (Self, Swell) {
        let mut forecast = Self { course, began, tiles, place, coming: None };
        let next = forecast.after(&now, time);
        forecast.look_ahead(time + SPAN);
        (forecast, Swell::between([now, next], time, time + SPAN))
    }

    fn weather(&self, time: f64) -> super::weather::Weather {
        self.course.over((self.place.lat, self.place.lon), self.began + time / 3600.0)
    }

    /// The waves that follow those of `time` by one span, worked out at once.
    fn after(&self, waves: &Arc<Waves>, time: f64) -> Arc<Waves> {
        let (now, then) = (self.weather(time), self.weather(time + SPAN));
        if then.waves_like(&now) {
            return waves.clone();
        }
        Arc::new(Waves::new(&self.tiles, &then, self.place))
    }

    /// Starts working out the waves that follow those of `time` by one span.
    fn look_ahead(&mut self, time: f64) {
        let (now, then) = (self.weather(time), self.weather(time + SPAN));
        self.coming = None;
        if then.waves_like(&now) {
            return;
        }
        let (tiles, place) = (self.tiles.clone(), self.place);
        // One core for a few seconds: the others have the air and the picture to work out.
        let work = move || {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().expect("cannot start a thread");
            pool.install(|| Arc::new(Waves::new(&tiles, &then, place)))
        };
        self.coming = std::thread::Builder::new().name("waves".into()).spawn(work).ok();
    }

    /// The waves for `time`, if those in use have had their day.
    pub fn next(&mut self, swell: &Swell, time: f64) -> Option<Swell> {
        if time < swell.until {
            return None;
        }
        let (last, from) = (swell.waves[1].clone(), swell.until);
        // It has had ten minutes for a few seconds of work.
        let next = match self.coming.take().map(JoinHandle::join) {
            Some(Ok(waves)) => waves,
            _ => self.after(&last, from),
        };
        self.look_ahead(from + SPAN);
        Some(Swell::between([last, next], from, from + SPAN))
    }

    /// The same around another place, where the air has gone. Takes a moment.
    pub fn elsewhere(&mut self, place: Geodetic, time: f64) -> Swell {
        self.place = place;
        let now = Arc::new(Waves::new(&self.tiles, &self.weather(time), place));
        let next = self.after(&now, time);
        self.look_ahead(time + SPAN);
        Swell::between([now, next], time, time + SPAN)
    }
}
