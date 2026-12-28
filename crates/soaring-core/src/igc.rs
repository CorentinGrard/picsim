//! IGC files, in which flight recorders keep flights: written for other programs, and read from any recorder.
//!
//! The format is appendix A of the "Technical specification for GNSS flight recorders" of the International Gliding
//! Commission. A file only tells where the glider was, every few seconds. To show such a flight, `Track::fly` works
//! out the rest as flight analysis programs do: the wind from the drift of full circles, bank and load from the way
//! the path curves, and what the air did from the sink that the glider would have had in still air.

use crate::aero::{Airframe, Controls};
use crate::air::{SEA_LEVEL_DENSITY, density, standard};
use crate::flight::GRAVITY;
use crate::geo::{Frame, Geodetic};
use crate::glider::Glider;
use crate::gliders;
use crate::recording::{Moment, Recording, attitude};
use glam::DVec3;
use std::fmt::Write;

/// A date as year, month and day.
pub type Date = [i64; 3];

/// One line of the track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    /// Seconds since midnight UTC of the first day.
    pub time: f64,
    /// Degrees.
    pub lat: f64,
    pub lon: f64,
    /// From satellites, and from the pressure in the standard atmosphere, metres.
    pub height: f64,
    pub pressure: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub date: Option<Date>,
    pub pilot: String,
    pub glider: String,
    pub registration: String,
    pub fixes: Vec<Fix>,
}

/// Seconds between the fixes that are written.
const WRITTEN_EVERY: f64 = 1.0;

/// What the file says about a flight.
pub struct About<'a> {
    pub date: Date,
    /// Start, hours UTC.
    pub hour: f64,
    pub glider: &'a str,
    pub version: &'a str,
}

/// Writes a flight as an IGC file. `pressure_at` gives the air's pressure, Pa, at a time of
/// the recording, seconds, and a place.
pub fn write(recording: &Recording, about: &About, pressure_at: impl Fn(f64, Geodetic) -> f64) -> String {
    let [year, month, day] = about.date;
    let mut text = String::new();
    let mut line = |words: std::fmt::Arguments| {
        let _ = text.write_fmt(words);
        // Lines end this way on every computer.
        text.push_str("\r\n");
    };
    // XXX stands for whoever is not an approved maker of recorders.
    line(format_args!("AXXXSIM"));
    line(format_args!("HFDTE{day:02}{month:02}{:02}", year.rem_euclid(100)));
    line(format_args!("HFPLTPILOTINCHARGE:"));
    line(format_args!("HFGTYGLIDERTYPE:{}", plain(about.glider)));
    line(format_args!("HFGIDGLIDERID:"));
    line(format_args!("HFDTMGPSDATUM:WGS84"));
    line(format_args!("HFRFWFIRMWAREVERSION:{}", plain(about.version)));
    line(format_args!("HFFTYFRTYPE:PicSim,simulated flight"));
    line(format_args!("I013638FXA"));
    line(format_args!("LXXXThis flight was simulated"));
    let mut next = f64::MIN;
    for m in &recording.moments {
        if m.time < next {
            continue;
        }
        next = if next == f64::MIN { m.time.ceil() } else { next + WRITTEN_EVERY };
        let place = Geodetic::from_ecef(m.position);
        let time = (about.hour * 3600.0 + m.time).round() as i64;
        let (h, min, s) = (time / 3600 % 24, time / 60 % 60, time % 60);
        // Thousandths of minutes.
        let angle = |degrees: f64| {
            let all = (degrees.abs() * 60_000.0).round() as i64;
            (all / 60_000, all % 60_000)
        };
        let ((lat, lat_min), (lon, lon_min)) = (angle(place.lat.to_degrees()), angle(place.lon.to_degrees()));
        let (north, east) =
            (if place.lat < 0.0 { 'S' } else { 'N' }, if place.lon < 0.0 { 'W' } else { 'E' });
        let metres = |height: f64| {
            let height = height.round() as i64;
            if height < 0 { format!("-{:04}", -height) } else { format!("{height:05}") }
        };
        let (pressure, height) = (metres(altitude(pressure_at(m.time, place))), metres(place.height));
        line(format_args!(
            "B{h:02}{min:02}{s:02}{lat:02}{lat_min:05}{north}{lon:03}{lon_min:05}{east}A{pressure}{height}000"
        ));
    }
    text
}

/// Letters that the format allows.
fn plain(words: &str) -> String {
    words.chars().map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { '?' }).collect()
}

/// Height of a pressure, Pa, in the standard atmosphere, metres.
fn altitude(pressure: f64) -> f64 {
    let (mut low, mut high) = (-1000.0, 20_000.0);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if standard(middle).0 > pressure { low = middle } else { high = middle }
    }
    low
}

/// Nothing without an engine goes faster over the ground, m/s: a position further away is a mistake.
const FASTEST: f64 = 150.0;

/// A pause between two fixes that is worth a doubt, and the longest one after the first of all and before the last,
/// seconds.
const PAUSE: f64 = 60.0;
const LONE: f64 = 3600.0;
const DAY: f64 = 24.0 * 3600.0;

/// The same fix with the days added that make it come after another. `None` if nothing flies there in that time.
fn next_to(last: &Fix, mut fix: Fix) -> Option<Fix> {
    fix.time += (last.time / DAY).floor() * DAY;
    if fix.time < last.time - DAY / 2.0 {
        // Past midnight.
        fix.time += DAY;
    }
    let passed = fix.time - last.time;
    let place = |f: &Fix| Geodetic::from_degrees(f.lat, f.lon, 0.0).to_ecef();
    (passed > 0.0 && place(&fix).distance(place(last)) < FASTEST * passed.min(60.0)).then_some(fix)
}

/// Reads any IGC file. Lines that make no sense are left out.
pub fn read(text: &str) -> Option<Track> {
    let mut track = Track::default();
    for line in text.lines() {
        // Some recorders write names in other alphabets: never cut in the middle of a letter.
        let line = line.trim();
        let after = |word: &str| {
            line.get(..word.len()).filter(|l| l.eq_ignore_ascii_case(word)).map(|_| &line[word.len()..])
        };
        let value = |rest: &str| rest.split_once(':').map_or(rest, |(_, value)| value).trim().to_string();
        if let Some(rest) = after("HFDTE").or(after("HODTE")).or(after("HPDTE")) {
            track.date = track.date.or(date(rest));
        } else if let Some(rest) = after("HFPLT").or(after("HOPLT")).or(after("HPPLT")) {
            track.pilot = value(rest);
        } else if let Some(rest) = after("HFGTY").or(after("HOGTY")).or(after("HPGTY")) {
            track.glider = value(rest);
        } else if let Some(rest) = after("HFGID").or(after("HOGID")).or(after("HPGID")) {
            track.registration = value(rest);
        } else if line.starts_with('B')
            && let Some(fix) = fix(line)
        {
            // One wrong time must not cost all that comes before it: if the last fix came after a pause and this one goes
            // on from the fix before that, then the last one was wrong.
            if let [.., before, last] = track.fixes[..]
                && last.time - before.time > PAUSE
                && let Some(right) = next_to(&before, fix)
                && right.time < last.time
            {
                track.fixes.pop();
                track.fixes.push(right);
                continue;
            }
            match (&track.fixes[..], track.fixes.last().and_then(|last| next_to(last, fix))) {
                (_, Some(right)) => track.fixes.push(right),
                // Either of the first two may be the wrong one: the later one is replaced again if it is.
                ([] | [_], None) => track.fixes = vec![fix],
                _ => {}
            }
        }
    }
    if let [.., before, last] = track.fixes[..]
        && last.time - before.time > LONE
    {
        track.fixes.pop();
    }
    if let [first, second, ..] = track.fixes[..]
        && second.time - first.time > LONE
    {
        track.fixes.remove(0);
    }
    (track.fixes.len() > 10).then_some(track)
}

/// "251226", with something before it in newer files: "DATE:251226,01".
fn date(words: &str) -> Option<Date> {
    let digits: Vec<i64> = words.chars().filter_map(|c| c.to_digit(10)).take(6).map(|d| d as i64).collect();
    let [a, b, c, d, e, f] = digits[..] else { return None };
    let (day, month, year) = (a * 10 + b, c * 10 + d, e * 10 + f);
    // The first of these recorders were made in the nineties.
    let year = if year < 80 { 2000 + year } else { 1900 + year };
    ((1..=31).contains(&day) && (1..=12).contains(&month)).then_some([year, month, day])
}

fn fix(line: &str) -> Option<Fix> {
    let number = |from: usize, to: usize| line.get(from..to)?.trim().parse::<f64>().ok();
    let (h, m, s) = (number(1, 3)?, number(3, 5)?, number(5, 7)?);
    if h >= 24.0 || m >= 60.0 || s > 60.0 {
        return None;
    }
    let lat = number(7, 9)? + number(9, 14)? / 60_000.0;
    let lon = number(15, 18)? + number(18, 23)? / 60_000.0;
    let south = match line.get(14..15)? {
        "N" => 1.0,
        "S" => -1.0,
        _ => return None,
    };
    let west = match line.get(23..24)? {
        "E" => 1.0,
        "W" => -1.0,
        _ => return None,
    };
    let (pressure, height) = (number(25, 30)?, number(30, 35).unwrap_or(0.0));
    // V: the satellites gave no height. Some recorders write 0 instead.
    let flat = line.get(24..25)? != "A" || height == 0.0;
    let known = (lat != 0.0 || lon != 0.0) && lat <= 90.0 && lon <= 180.0;
    known.then_some(Fix {
        time: h * 3600.0 + m * 60.0 + s,
        lat: lat * south,
        lon: lon * west,
        height: if flat { pressure } else { height },
        pressure,
    })
}

/// How the glider moved at one instant, seen from a frame near the flight: x east, y up, z south.
#[derive(Clone, Copy, Debug)]
struct Motion {
    time: f64,
    place: DVec3,
    velocity: DVec3,
    change: DVec3,
}

/// Slower than this over the ground, it doesn't fly, m/s.
const ROLLING: f64 = 12.0;
/// Time around an instant that tells the motion there, seconds, or this many fixes if they are far apart. Long
/// enough to hide that places are only known to 2 m.
const AROUND: f64 = 3.2;
const NEIGHBOURS: f64 = 2.2;
/// Steepest bank and load to believe.
const MOST_LOAD: f64 = 3.0;

impl Track {
    pub fn length(&self) -> f64 {
        self.fixes.last().map_or(0.0, |f| f.time - self.fixes[0].time)
    }

    /// Hour of the first fix, UTC.
    pub fn hour(&self) -> f64 {
        self.fixes[0].time / 3600.0
    }

    /// Makes a flight out of the track. `ground` gives the height of the ground at a latitude and a longitude in
    /// degrees, if it is known there. The wind is read from the circles. `wind` is what somebody says that it was at
    /// each height, towards east and north, for the heights where the glider flew straight.
    pub fn fly(
        &self,
        glider: Glider,
        ground: impl Fn(f64, f64) -> Option<f64>,
        wind: Option<&dyn Fn(f64) -> [f64; 2]>,
    ) -> Recording {
        let frame = Airframe::new(glider);
        let first = self.fixes[0];
        let middle = self.fixes[self.fixes.len() / 2];
        let local = Frame::at(Geodetic::from_degrees(middle.lat, middle.lon, 0.0));
        let begin = first.time;

        // Heights count from the ellipsoid in some files and from the sea in others, and pressure changes from day
        // to day. The ground tells the difference when the flight begins or ends on it.
        let below = frame.glider.wheels.iter().map(|w| w.radius - w.height).fold(0.0, f64::max)
            - frame.glider.cg_below;
        let lift = self.height_error(&ground).map_or(0.0, |e| below - e);
        let points: Vec<(f64, DVec3)> = self
            .fixes
            .iter()
            .map(|f| {
                (
                    f.time - begin,
                    local.to_local(Geodetic::from_degrees(f.lat, f.lon, f.height + lift).to_ecef()),
                )
            })
            .collect();

        let each = 0.5;
        let count = (self.length() / each) as usize + 1;
        let mut from = 0;
        let motions: Vec<Motion> = (0..count)
            .map(|i| {
                let time = i as f64 * each;
                while from + 1 < points.len() && points[from + 1].0 < time {
                    from += 1;
                }
                motion(&points, from, time)
            })
            .collect();
        let circles = circles(&motions, |place| {
            wind.map_or([0.0; 2], |wind| wind(Geodetic::from_ecef(local.to_ecef(place)).height))
        });
        let polar = Polar::new(&frame);
        let stance = frame.glider.stance();

        let mut moments = Vec::with_capacity(count);
        let mut before = None;
        for m in &motions {
            let position = local.to_ecef(m.place);
            let place = Geodetic::from_ecef(position);
            let here = Frame::at(place);
            // From the frame of the flight to the one below the glider: up is not the same 50 km away.
            let (velocity, change) = (local.axes * m.velocity, local.axes * m.change);
            let up = here.axes.y_axis;
            let clearance = ground(place.lat.to_degrees(), place.lon.to_degrees())
                .map_or(f64::INFINITY, |g| place.height - g - below);
            let level = velocity - up * velocity.dot(up);
            let flies = level.length() > ROLLING || clearance > 30.0;

            let (said, off) = (wind.map_or([0.0; 2], |wind| wind(place.height)), circles.at(m.time));
            let [east, north] = [said[0] + off[0], said[1] + off[1]];
            let blows = here.axes * DVec3::new(east, 0.0, -north);
            let density = density(place.height);
            let thin = (density / SEA_LEVEL_DENSITY).sqrt();
            let slowest = frame.glider.stall / 3.6 / thin;
            // Through the air. A wrong wind must not stop it in flight.
            let mut through = level - blows * if flies { 1.0 } else { 0.0 };
            if flies && through.length() < slowest {
                through = through.normalize_or(level.normalize_or(here.axes.x_axis)) * slowest;
            }
            let speed = through.length();
            let mut felt = change + up * GRAVITY;
            if flies {
                // Lift is square to the path. The rest is drag, and mistakes of the recorder.
                let along = through.normalize();
                felt -= along * felt.dot(along);
                felt = felt.clamp_length(0.3 * GRAVITY, MOST_LOAD * GRAVITY);
            } else {
                felt = up * GRAVITY;
            }
            let load = felt.length() / GRAVITY;
            // What the glider sinks by itself. The air did the rest.
            let sink = if flies { polar.sink(speed * thin, load) / thin } else { 0.0 };
            let moves = if flies { velocity.dot(up) + sink } else { 0.0 };
            let path = through - up * sink;
            let turned = if !flies && level.length() < 1.5 {
                // Standing, it looks where it did, or where it will go.
                before.unwrap_or_else(|| {
                    let goes =
                        motions.iter().find(|m| (m.velocity * DVec3::new(1.0, 0.0, 1.0)).length() > 5.0);
                    let goes = goes.map_or(here.axes.x_axis, |m| local.axes * m.velocity);
                    attitude(goes - up * goes.dot(up), up, stance)
                })
            } else if !flies {
                attitude(level, up, stance)
            } else {
                attitude(path, felt, polar.attack(speed * thin, load))
            };
            before = Some(turned);
            let back = turned.inverse();
            let wheels = !flies && clearance < 5.0;
            moments.push(Moment {
                time: m.time,
                position,
                velocity,
                attitude: turned,
                rotation: DVec3::ZERO,
                controls: Controls {
                    flaps: frame.glider.best_flaps(speed * thin, load),
                    wheel_up: frame.glider.wheel_drag.is_some() && clearance > 150.0,
                    ..Default::default()
                },
                flow: back * (blows * if flies { 1.0 } else { 0.0 } + up * moves - velocity),
                felt: back * felt,
                bent: polar.bent(load),
                clearance,
                carried: if wheels { frame.glider.mass * GRAVITY } else { 0.0 },
                cable: None,
                tug: None,
            });
        }
        for i in 0..moments.len().saturating_sub(1) {
            let turn = moments[i].attitude.inverse() * moments[i + 1].attitude;
            let length = moments[i + 1].time - moments[i].time;
            moments[i].rotation = turn.to_scaled_axis() / length;
        }
        Recording { about: String::new(), moments }
    }

    /// How much too high the file says it is, metres, from where the glider stands at the start or at the end.
    fn height_error(&self, ground: &impl Fn(f64, f64) -> Option<f64>) -> Option<f64> {
        let still = |fixes: &mut dyn Iterator<Item = &Fix>| {
            let fixes: Vec<&Fix> = fixes.take(8).collect();
            let [a, .., b] = fixes[..] else { return None };
            let place = |f: &Fix| Geodetic::from_degrees(f.lat, f.lon, 0.0).to_ecef();
            let speed = place(a).distance(place(b)) / (a.time - b.time).abs();
            let heights =
                fixes.iter().map(|f| Some(f.height - ground(f.lat, f.lon)?)).collect::<Option<Vec<_>>>()?;
            let error = heights.iter().sum::<f64>() / heights.len() as f64;
            // Far more than any mistake: it was flying.
            (speed < 3.0 && error.abs() < 250.0).then_some(error)
        };
        still(&mut self.fixes.iter()).or_else(|| still(&mut self.fixes.iter().rev()))
    }
}

/// Position, speed and acceleration at `time`: the curve of second degree closest to the fixes around it.
fn motion(points: &[(f64, DVec3)], near: usize, time: f64) -> Motion {
    let gap = |i: usize| points.get(i + 1).map_or(1.0, |p| p.0 - points[i].0);
    let reach = AROUND.max(NEIGHBOURS * gap(near.min(points.len() - 1)));
    // Sums of the powers of time, and of the places they weigh.
    let (mut s, mut p) = ([0.0; 5], [DVec3::ZERO; 3]);
    let first = (0..=near).rev().take_while(|&i| time - points[i].0 < reach).last().unwrap_or(near);
    for &(at, place) in points[first..].iter().take_while(|(at, _)| at - time < reach) {
        let t = at - time;
        let weight = (1.0 - (t / reach).powi(2)).max(0.0).powi(2);
        for (k, sum) in s.iter_mut().enumerate() {
            *sum += weight * t.powi(k as i32);
        }
        for (k, sum) in p.iter_mut().enumerate() {
            *sum += place * (weight * t.powi(k as i32));
        }
    }
    let inside = glam::DMat3::from_cols(
        DVec3::new(s[0], s[1], s[2]),
        DVec3::new(s[1], s[2], s[3]),
        DVec3::new(s[2], s[3], s[4]),
    );
    if s[0] > 0.0 && inside.determinant().abs() > 1e-6 * s[0].powi(3) {
        let [a, b, c] =
            [0, 1, 2].map(|k| DVec3::new(p[0][k], p[1][k], p[2][k])).map(|p| inside.inverse() * p);
        let of = |k: usize| DVec3::new(a[k], b[k], c[k]);
        return Motion { time, place: of(0), velocity: of(1), change: of(2) * 2.0 };
    }
    // Too few fixes around: straight from one to the next.
    let (a, b) = (points[near], points[(near + 1).min(points.len() - 1)]);
    let velocity = if b.0 > a.0 { (b.1 - a.1) / (b.0 - a.0) } else { DVec3::ZERO };
    Motion { time, place: a.1 + velocity * (time - a.0).max(0.0), velocity, change: DVec3::ZERO }
}

/// Wind by time, from the circles of the flight: a glider that circles at a steady speed is carried along, so the
/// speeds over the ground lie on a circle whose middle is the wind. Only what differs from the wind that was said.
struct Winds(Vec<(f64, [f64; 2])>);

fn circles(motions: &[Motion], said: impl Fn(DVec3) -> [f64; 2]) -> Winds {
    let mut winds = Vec::new();
    let heading = |m: &Motion| m.velocity.x.atan2(-m.velocity.z);
    let (mut from, mut turned) = (0, 0.0);
    for i in 1..motions.len() {
        let mut turn = heading(&motions[i]) - heading(&motions[i - 1]);
        turn -= std::f64::consts::TAU * (turn / std::f64::consts::TAU).round();
        // Straight, or the other way round.
        if turn.abs() < 0.03 || turn * turned < 0.0 {
            (from, turned) = (i, 0.0);
            continue;
        }
        turned += turn;
        if turned.abs() < std::f64::consts::TAU {
            continue;
        }
        let circle = &motions[from..=i];
        if let Some((wind, speed)) = middle(circle.iter().map(|m| [m.velocity.x, -m.velocity.z]))
            && (15.0..70.0).contains(&speed)
            && wind[0].hypot(wind[1]) < 0.8 * speed
        {
            let said = said(circle[circle.len() / 2].place);
            winds.push(((circle[0].time + motions[i].time) / 2.0, [wind[0] - said[0], wind[1] - said[1]]));
        }
        (from, turned) = (i, 0.0);
    }
    Winds(winds)
}

/// Middle and radius of the circle closest to some points (I. Kåsa 1976).
fn middle(points: impl Iterator<Item = [f64; 2]> + Clone) -> Option<([f64; 2], f64)> {
    let n = points.clone().count() as f64;
    let mean = points.clone().fold([0.0; 2], |sum, p| [sum[0] + p[0] / n, sum[1] + p[1] / n]);
    let (mut xx, mut yy, mut xy, mut xr, mut yr, mut rr) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for p in points {
        let (x, y) = (p[0] - mean[0], p[1] - mean[1]);
        let r = x * x + y * y;
        (xx, yy, xy, xr, yr, rr) = (xx + x * x, yy + y * y, xy + x * y, xr + x * r, yr + y * r, rr + r);
    }
    let whole = xx * yy - xy * xy;
    if whole < 1e-3 * (xx + yy).powi(2) {
        return None;
    }
    let (x, y) = ((xr * yy - yr * xy) / (2.0 * whole), (yr * xx - xr * xy) / (2.0 * whole));
    Some(([x + mean[0], y + mean[1]], (x * x + y * y + rr / n).sqrt()))
}

impl Winds {
    /// Mean of the circles flown within a few minutes, or of the closest ones.
    fn at(&self, time: f64) -> [f64; 2] {
        const LASTS: f64 = 240.0;
        let mut sum = [0.0; 3];
        let closest = self.0.iter().map(|w| (w.0 - time).abs()).fold(f64::MAX, f64::min);
        for (at, wind) in &self.0 {
            let weight = (-(((at - time).abs() - closest) / LASTS)).exp();
            sum = [sum[0] + weight * wind[0], sum[1] + weight * wind[1], sum[2] + weight];
        }
        if sum[2] > 0.0 { [sum[0] / sum[2], sum[1] / sum[2]] } else { [0.0; 2] }
    }
}

/// What the glider does in still air, by indicated airspeed, m/s.
struct Polar {
    slowest: f64,
    /// Sink, m/s, and angle of attack, radians, every 2 m/s.
    glides: Vec<[f64; 2]>,
    bent: f64,
}

const APART: f64 = 2.0;

impl Polar {
    fn new(frame: &Airframe) -> Self {
        let slowest = 1.04 * gliders::slowest(frame) / 3.6;
        let fastest = frame.glider.never_exceed / 3.6;
        let mut glides: Vec<[f64; 2]> = Vec::new();
        let mut speed = slowest;
        while speed < fastest {
            let glide = gliders::glide_at(frame, speed * 3.6).map(|g| [g.sink, g.angle_of_attack]);
            glides.push(glide.or(glides.last().copied()).unwrap_or([1.0, 0.0]));
            speed += APART;
        }
        let mut swing = crate::bending::Swing::default();
        if let Some(beam) = frame.beam() {
            beam.settle(&mut swing, frame.glider.mass * GRAVITY, 0.0, 1.0);
        }
        Self { slowest, glides, bent: swing.at[0] }
    }

    /// A turn at some load is as a straight glide at a lower speed.
    fn at(&self, speed: f64, load: f64) -> [f64; 2] {
        let at = ((speed / load.max(0.1).sqrt() - self.slowest) / APART)
            .clamp(0.0, self.glides.len() as f64 - 1.001);
        let (a, b, t) = (self.glides[at as usize], self.glides[at as usize + 1], at.fract());
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }

    fn sink(&self, speed: f64, load: f64) -> f64 {
        self.at(speed, load)[0] * load.max(0.1).powf(1.5)
    }

    fn attack(&self, speed: f64, load: f64) -> f64 {
        self.at(speed, load)[1]
    }

    fn bent(&self, load: f64) -> [f64; 2] {
        [self.bent * load, 0.0]
    }
}

/// The glider that a pilot meant: the one whose name shares the most with these words. Recorders let them write
/// whatever they like, such as "LS-4b", "Discus 2c 18m" or "ASK21".
pub fn glider_called(words: &str) -> Option<&'static str> {
    let simple =
        |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let asked = simple(words);
    if asked.len() < 2 {
        return None;
    }
    gliders::all()
        .filter_map(|(id, name)| {
            // Without its maker: "Schleicher ASK 21" is written "ASK 21".
            let types = [simple(id), simple(name), simple(name.split_once(' ').map_or(name, |n| n.1))];
            types.iter().filter(|t| t.len() > 1 && asked.contains(t.as_str())).map(|t| (t.len(), id)).max()
        })
        .max_by_key(|(length, id)| (*length, std::cmp::Reverse(*id)))
        .map(|(_, id)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_fixes_of_all_ages() {
        assert_eq!(date("251226"), Some([2026, 12, 25]));
        assert_eq!(date("DATE:010799,01"), Some([1999, 7, 1]));
        assert_eq!(date("991332"), None);
        let f = fix("B1101355206343N00006198WA0058700558").unwrap();
        assert_eq!((f.time, f.height, f.pressure), (39695.0, 558.0, 587.0));
        assert!((f.lat - 52.10572).abs() < 1e-5 && (f.lon + 0.1033).abs() < 1e-5);
        // Without satellites, and below the sea.
        assert_eq!(fix("B1101355206343S00006198EV-001200000").unwrap().height, -12.0);
        for wrong in
            ["B", "B110135", "B1101355206343X00006198WA0058700558", "Bé101355206343N00006198WA0058700558"]
        {
            assert_eq!(fix(wrong), None);
        }
    }

    #[test]
    fn gliders_by_the_names_that_pilots_write() {
        for (words, id) in
            [("LS-4b", "ls4"), ("ASK21", "ask21"), ("Schleicher ASW 28-18E", "asw28-18"), ("ASW-20", "asw20")]
        {
            assert_eq!(glider_called(words), Some(id), "{words}");
        }
        assert_eq!(glider_called("Concorde"), None);
        assert_eq!(glider_called(""), None);
    }
}
