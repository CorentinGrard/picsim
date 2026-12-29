use crate::glider::GliderFlight;
use crate::terrain::{Terrain, placement};
use godot::prelude::*;
use soaring_core::air::{Air, StillAir, standard};
use soaring_core::atmosphere::course::Soundings;
use soaring_core::flight::Flight;
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::ground::Ground;
use soaring_core::igc;
use soaring_core::recording::{Moment, Recording};
use soaring_core::story::{Story, in_the_air};
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};

/// A flight that is shown again.
pub struct Replay {
    recording: Recording,
    /// Hour of its start, UTC, and time that is shown, seconds.
    began: f64,
    time: f64,
    /// It comes from a flight recorder, which knows nothing of the controls.
    track: bool,
    /// Where the winch stands: the far end of a cable without an aeroplane.
    pub winch: Option<glam::DVec3>,
    /// What the instruments measure.
    day: Day,
}

/// Pressure and temperature of the day at an hour, without any wind: a recording knows what it met. The second number is
/// `Soundings::pressed` where the glider is.
struct Day(f64, f64, Option<Soundings>);

impl Air for Day {
    fn velocity(&self, _: glam::DVec3) -> glam::DVec3 {
        glam::DVec3::ZERO
    }

    fn state(&self, height: f64) -> (f64, f64) {
        self.2.as_ref().map_or_else(
            || standard(height),
            |day| {
                let (pressure, kelvin) = day.at(self.0, height);
                (pressure * self.1, kelvin)
            },
        )
    }
}

impl Replay {
    pub fn hour(&self) -> f64 {
        (self.began + self.time / 3600.0).rem_euclid(24.0)
    }

    pub fn now(&self) -> Option<Moment> {
        self.recording.at(self.time)
    }
}

/// Seconds between two points of the line drawn behind a glider: a tight turn must look round. In very long flights,
/// they are further apart, so that there are never more than this many.
const TRAIL: f64 = 0.25;
const POINTS: f64 = 40_000.0;
/// Its colour shows the climb over so many seconds before and after, or each gust would show.
const CALMS: f64 = 4.0;

/// Longest file of a flight recorder that makes sense, bytes.
const LONGEST: u64 = 60_000_000;

fn read_track(path: &str) -> Option<igc::Track> {
    if std::fs::metadata(path).ok()?.len() > LONGEST {
        return None;
    }
    // Older recorders write names in the alphabet of their country.
    igc::read(&String::from_utf8_lossy(&std::fs::read(path).ok()?))
}

/// Keeping flights and showing them again.
#[godot_api(secondary)]
impl GliderFlight {
    /// Seconds kept of the flight so far.
    #[func]
    fn kept_time(&self) -> f64 {
        self.kept.length()
    }

    /// Keeps the flight in the file `path`, ending in ".flight", with a description that only the game reads, and next to it as an
    /// IGC file for other programs. `date` is year, month and day, and `hour` that of the start, UTC. Returns whether it worked.
    #[func]
    fn keep(
        &mut self,
        path: GString,
        about: GString,
        date: PackedInt64Array,
        hour: f64,
        version: GString,
    ) -> bool {
        let path = std::path::PathBuf::from(path.to_string());
        self.kept.about = about.to_string();
        let soundings = self.air.as_ref().map(|air| air.soundings());
        let write = || -> std::io::Result<()> {
            // Whole or not at all, even if the computer stops meanwhile.
            let part = path.with_extension("part");
            let mut file = BufWriter::new(File::create(&part)?);
            self.kept.write(&mut file)?;
            file.flush()?;
            std::fs::rename(&part, &path)?;
            let date = [0, 1, 2].map(|i| date.get(i).unwrap_or(1));
            let about = igc::About { date, hour, glider: self.glider.name, version: &version.to_string() };
            let pressure = |time: f64, place: Geodetic| match &soundings {
                Some(soundings) => soundings.over(place, hour + time / 3600.0).0,
                None => StillAir.state(place.height).0,
            };
            std::fs::write(path.with_extension("igc"), igc::write(&self.kept, &about, pressure))
        };
        match write() {
            Ok(()) => true,
            Err(error) => {
                godot_error!("Cannot keep the flight in {}: {error}", path.display());
                false
            }
        }
    }

    /// The description of a kept flight, or nothing if it cannot be read.
    #[func]
    fn about(path: GString) -> GString {
        let read = || Recording::read_about(&mut BufReader::new(File::open(path.to_string()).ok()?)).ok();
        GString::from(&read().unwrap_or_default())
    }

    /// What a file of a flight recorder says: `date` (year, month, day), `hour` of its start (UTC), `length` in
    /// seconds, names of the `pilot`, the `glider` and its `registration`, `id` of that glider here or nothing, where it starts, `at`
    /// (latitude and longitude) and whether the start and the end are over the `known` terrain. Empty if it cannot be read.
    #[func]
    fn look_into(&self, path: GString) -> VarDictionary {
        let Some(track) = read_track(&path.to_string()) else { return VarDictionary::new() };
        let (first, last) = (track.fixes[0], track.fixes[track.fixes.len() - 1]);
        let known = [first, last].iter().all(|f| self.finest(f.lat, f.lon).is_some());
        let date: PackedInt64Array = track.date.into_iter().flatten().collect();
        let highest = track.fixes.iter().map(|f| f.height).fold(f64::MIN, f64::max);
        vdict! {
            "date" => &date,
            "hour" => track.hour().rem_euclid(24.0),
            "length" => track.length(),
            "pilot" => &GString::from(&track.pilot),
            "glider" => &GString::from(&track.glider),
            "registration" => &GString::from(&track.registration),
            "id" => igc::glider_called(&track.glider).unwrap_or(""),
            "at" => &PackedFloat64Array::from([first.lat, first.lon]),
            "highest" => highest,
            "known" => known,
        }
    }

    /// What a logbook tells of a kept flight: `length` in seconds, `heights` above the sea at `count` moments, evenly in time,
    /// `places` on the way (latitudes and longitudes), how far it has `flown` without its circles, metres, and its best
    /// `climb`, the mean of a minute, m/s. Empty if the file cannot be read.
    #[func]
    fn story(path: GString, count: i64) -> VarDictionary {
        let path = path.to_string();
        let count = count.clamp(2, 10_000) as usize;
        if path.to_lowercase().ends_with(".igc") {
            return read_track(&path).map_or_else(VarDictionary::new, |t| told(&Story::of_track(&t, count)));
        }
        let read = || Recording::read(&mut BufReader::new(File::open(&path).ok()?)).ok();
        read().map_or_else(VarDictionary::new, |r| told(&Story::of_recording(&r, count)))
    }

    /// The same of the flight so far.
    #[func]
    fn story_so_far(&self, count: i64) -> VarDictionary {
        told(&Story::of_recording(&self.kept, count.clamp(2, 10_000) as usize))
    }

    /// The last `seconds` of the flight as the air saw them, without the wind that carried it: `points`, metres east and
    /// north, and how fast the air rose at each, `lifts`, m/s.
    #[func]
    fn circles(&self, seconds: f64) -> VarDictionary {
        let found = in_the_air(&self.kept, seconds);
        let points: PackedVector2Array =
            found.iter().map(|(p, _)| Vector2::new(p.x as f32, p.y as f32)).collect();
        let lifts: PackedFloat32Array = found.iter().map(|(_, lift)| *lift as f32).collect();
        vdict! { "points" => &points, "lifts" => &lifts }
    }

    /// Shows the flight kept in a file, from its start. The glider must have been chosen before. `began` is the hour
    /// of its start, UTC. A file of a flight recorder also works: what it doesn't tell is worked out, with the wind
    /// of the weather if `weather_wind`.
    #[func]
    fn replay(&mut self, path: GString, began: f64, weather_wind: bool) -> bool {
        let path = path.to_string();
        let track = path.to_lowercase().ends_with(".igc");
        let recording = if track {
            let weather = self.course.at(began);
            let wind = |height: f64| weather.wind(height);
            read_track(&path).map(|t| {
                let wind: Option<&dyn Fn(f64) -> [f64; 2]> = if weather_wind { Some(&wind) } else { None };
                t.fly(self.glider.clone(), |lat, lon| self.finest(lat, lon), wind)
            })
        } else {
            let read = || Recording::read(&mut BufReader::new(File::open(&path)?));
            read().map_err(|error| godot_error!("Cannot read {path}: {error}")).ok()
        };
        let Some(recording) = recording.filter(|r| !r.moments.is_empty()) else { return false };
        let first = recording.moments[0].clone();
        let place = Geodetic::from_ecef(first.position);
        let mut flight =
            Flight::new(self.glider.clone(), place, 0.0, 1.43 * self.glider.stall / 3.6, &StillAir);
        flight.instruments.set(self.subscale);
        flight.yarn = self.yarn.clone();
        self.flight = Some(flight);
        let winch =
            recording.moments.iter().find(|m| m.cable.is_some() && m.tug.is_none()).and_then(|m| m.cable);
        self.kept = Recording::default();
        let time = first.time;
        let day = Day(began, 1.0, self.air.as_ref().map(|air| air.soundings()));
        self.replay = Some(Replay { recording, began, time, track, winch, day });
        self.show(time, 0.0);
        true
    }

    #[func]
    fn is_replay(&self) -> bool {
        self.replay.is_some()
    }

    /// Length of the flight that is shown, seconds.
    #[func]
    fn replay_length(&self) -> f64 {
        self.replay.as_ref().map_or(0.0, |r| r.recording.length())
    }

    /// Hour of the simulated air, UTC, whatever is shown.
    #[func]
    fn air_hour(&self) -> f64 {
        self.air.as_ref().map_or(self.course.start().hour, |air| air.conditions().0)
    }

    /// Time that is shown, seconds.
    #[func]
    fn replay_time(&self) -> f64 {
        self.replay.as_ref().map_or(0.0, |r| r.time)
    }

    /// Shows the flight at a time, `seconds` after what was shown before, or 0 after a jump.
    #[func]
    fn show(&mut self, time: f64, seconds: f64) {
        let (Some(flight), Some(replay)) = (&mut self.flight, &mut self.replay) else { return };
        replay.time = time.clamp(0.0, replay.recording.length());
        let Some(moment) = replay.now() else { return };
        flight.instruments.subscale = self.subscale;
        replay.day.0 = replay.began + replay.time / 3600.0;
        let place = Geodetic::from_ecef(moment.position);
        replay.day.1 = replay.day.2.as_ref().map_or(1.0, |day| day.pressed(place, replay.day.0));
        flight.show(&moment, seconds, &replay.day);
        self.waits = false;
        let c = moment.controls;
        (self.aileron, self.elevator, self.rudder) = (c.aileron, c.elevator, c.rudder);
        (self.airbrakes, self.trim) = (c.airbrakes, c.trim);
        (self.flaps, self.wheel_up) = (c.flaps, c.wheel_up);
    }

    /// Lift that the flight recorder found and that the simulated air has at the same place now, m/s. Nothing for a
    /// flight that was simulated, or while the air is not known there.
    #[func]
    fn compare(&self) -> PackedFloat64Array {
        let none = PackedFloat64Array::new();
        let (Some(flight), Some(replay), Some(air)) = (&self.flight, &self.replay, &self.air) else {
            return none;
        };
        let place = Geodetic::from_ecef(flight.state.position);
        let clearance = flight.readings.clearance;
        if !replay.track || !clearance.is_finite() || clearance < 5.0 {
            return none;
        }
        match air.wind_at(place, place.height - clearance) {
            Some([_, _, up]) => PackedFloat64Array::from([flight.wind().y, up]),
            None => none,
        }
    }

    /// Flies on from what is shown.
    #[func]
    fn take_over(&mut self) {
        let Some(ground) = self.ground() else { return };
        let shown = self.hour();
        let (Some(flight), Some(replay)) = (&mut self.flight, self.replay.take()) else { return };
        self.ahead = self.air.as_ref().map_or(0.0, |air| shown - air.conditions().0);
        flight.take_over();
        flight.ground = Some(Box::new(ground));
        // What came before stays part of the flight.
        self.kept = replay.recording;
        self.kept.moments.retain(|m| m.time <= replay.time);
        self.hands = None;
        self.load = 1.0;
    }

    /// The path of the flight that is shown: `points`, `every` so many seconds, how fast it climbs around each,
    /// `climbs`, m/s, and its `heights` above the sea. `trail_place` tells where the points are.
    #[func]
    fn trail(&self) -> VarDictionary {
        let Some(replay) = &self.replay else { return VarDictionary::new() };
        let recording = &replay.recording;
        let frame = self.trail_frame();
        let every = TRAIL.max(recording.length() / POINTS);
        let count = (recording.length() / every) as usize + 1;
        let moments = || (0..count).filter_map(|i| recording.at(i as f64 * every));
        let points: PackedVector3Array = moments()
            .map(|m| {
                let p = frame.to_local(m.position);
                Vector3::new(p.x as f32, p.y as f32, p.z as f32)
            })
            .collect();
        let heights: PackedFloat32Array =
            moments().map(|m| Geodetic::from_ecef(m.position).height as f32).collect();
        // Means come from the height gained, so that no gust is left.
        let around = (CALMS / every).ceil() as usize;
        let climbs: PackedFloat32Array = (0..heights.len())
            .map(|i| {
                let (from, to) = (i.saturating_sub(around), (i + around).min(heights.len() - 1));
                (heights[to] - heights[from]) / ((to - from).max(1) as f64 * every) as f32
            })
            .collect();
        vdict! { "points" => &points, "climbs" => &climbs, "heights" => &heights, "every" => every }
    }

    #[func]
    fn trail_place(&self, terrain: Gd<Terrain>) -> Transform3D {
        placement(&terrain.bind().frame(), &self.trail_frame())
    }
}

fn told(story: &Story) -> VarDictionary {
    let heights: PackedFloat32Array = story.heights.iter().copied().collect();
    let places: PackedVector2Array =
        story.places.iter().map(|p| Vector2::new(p[0] as f32, p[1] as f32)).collect();
    vdict! {
        "length" => story.length,
        "heights" => &heights,
        "places" => &places,
        "flown" => story.flown,
        "climb" => story.climb,
    }
}

impl GliderFlight {
    fn trail_frame(&self) -> Frame {
        let first = self.replay.as_ref().and_then(|r| r.recording.moments.first());
        first.map_or(Frame::at(Geodetic::from_degrees(0.0, 0.0, 0.0)), |m| {
            Frame::at(Geodetic::from_ecef(m.position))
        })
    }

    /// Height of the ground at a place in degrees, if the terrain is known there in detail.
    fn finest(&self, latitude: f64, longitude: f64) -> Option<f64> {
        let ground = self.ground()?;
        let place = Geodetic::from_degrees(latitude, longitude, 0.0);
        ground.knows(place).then(|| ground.height(place, 0.0, 0.0))
    }
}
