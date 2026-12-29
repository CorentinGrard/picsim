//! What a logbook tells of a flight: how high it was, where it went, how far and how well it climbed.

use crate::geo::{Frame, Geodetic};
use crate::igc::Track;
use crate::recording::Recording;
use glam::{DVec2, DVec3};

/// Seconds between two places of the way, and how far it may be from the straight lines that stand for it, metres.
/// Circles are narrower than that, so they don't count as distance.
const STEP: f64 = 4.0;
const STRAIGHT: f64 = 400.0;
/// The best climb is the mean over so many seconds: some three circles.
const CLIMBS: f64 = 60.0;

#[derive(Clone, Debug, Default)]
pub struct Story {
    /// Seconds.
    pub length: f64,
    /// Metres above the sea, evenly in time.
    pub heights: Vec<f32>,
    /// Latitudes and longitudes on the way, degrees.
    pub places: Vec<[f64; 2]>,
    /// Without the circles, metres.
    pub flown: f64,
    /// Best mean climb without a launch, m/s, or 0.
    pub climb: f64,
}

/// A place at a time, seconds, and whether something pulled the glider there.
struct Point {
    time: f64,
    place: Geodetic,
    pulled: bool,
}

impl Story {
    /// `count` is that of the heights.
    pub fn of_recording(flight: &Recording, count: usize) -> Self {
        // Enough of them for everything here.
        let every = 1.0 / crate::recording::EVERY;
        let point = |m: &crate::recording::Moment| Point {
            time: m.time,
            place: Geodetic::from_ecef(m.position),
            pulled: m.cable.is_some(),
        };
        Self::of(flight.moments.iter().step_by(every as usize).map(point).collect(), count)
    }

    pub fn of_track(track: &Track, count: usize) -> Self {
        let first = track.fixes.first().map_or(0.0, |f| f.time);
        let point = |f: &crate::igc::Fix| Point {
            time: f.time - first,
            place: Geodetic::from_degrees(f.lat, f.lon, f.height),
            pulled: false,
        };
        Self::of(track.fixes.iter().map(point).collect(), count)
    }

    fn of(points: Vec<Point>, count: usize) -> Self {
        let (Some(first), Some(last)) = (points.first(), points.last()) else { return Self::default() };
        let height = |time: f64| {
            let next = points.partition_point(|p| p.time <= time).clamp(1, points.len().max(2) - 1);
            let Some(b) = points.get(next) else { return first.place.height };
            let a = &points[next - 1];
            let part = ((time - a.time) / (b.time - a.time).max(1e-9)).clamp(0.0, 1.0);
            a.place.height + (b.place.height - a.place.height) * part
        };
        let length = last.time - first.time;
        let moment = |i: usize| first.time + length * i as f64 / (count.max(2) - 1) as f64;
        let heights = (0..count).map(|i| height(moment(i)) as f32).collect();

        let mut way: Vec<&Point> = Vec::new();
        for point in &points {
            if way.last().is_none_or(|w| point.time - w.time >= STEP) {
                way.push(point);
            }
        }
        let frame = Frame::at(Geodetic { height: 0.0, ..first.place });
        let flat = |p: &&Point| {
            let at = frame.to_local(Geodetic { height: 0.0, ..p.place }.to_ecef());
            DVec2::new(at.x, at.z)
        };
        let corners = straightened(&way.iter().map(flat).collect::<Vec<_>>());
        let flown = corners.windows(2).map(|c| c[0].distance(c[1])).sum();

        // Nobody climbs by themselves behind an aeroplane.
        let free = points.iter().rposition(|p| p.pulled).map_or(first.time, |i| points[i].time);
        let steps = ((last.time - CLIMBS - free) / STEP).max(-1.0) as i64;
        let climb = (0..=steps).map(|i| free + i as f64 * STEP);
        let climb = climb.map(|t| (height(t + CLIMBS) - height(t)) / CLIMBS).fold(0.0, f64::max);
        let places = way.iter().map(|p| [p.place.lat.to_degrees(), p.place.lon.to_degrees()]).collect();
        Self { length, heights, places, flown, climb }
    }
}

/// The corners of a line that stays close to another one (Douglas and Peucker 1973).
fn straightened(line: &[DVec2]) -> Vec<DVec2> {
    let Some(last) = line.len().checked_sub(1) else { return Vec::new() };
    let mut kept = vec![false; line.len()];
    (kept[0], kept[last]) = (true, true);
    let mut parts = vec![(0, last)];
    while let Some((from, to)) = parts.pop() {
        let (a, along) = (line[from], line[to] - line[from]);
        let away = |p: DVec2| {
            let part = ((p - a).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0);
            p.distance(a + along * part)
        };
        let farthest = (from + 1..to).max_by(|&i, &j| away(line[i]).total_cmp(&away(line[j])));
        if let Some(i) = farthest.filter(|&i| away(line[i]) > STRAIGHT) {
            kept[i] = true;
            parts.extend([(from, i), (i, to)]);
        }
    }
    line.iter().zip(kept).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

/// The last `seconds` of a flight as the air saw them: metres east and north, with how fast the air rose there, m/s. A
/// thermal drifts with the wind, so its circles lie on each other here, and not over the ground.
pub fn in_the_air(flight: &Recording, seconds: f64) -> Vec<(DVec2, f64)> {
    let from = flight.length() - seconds;
    let Some(last) = flight.moments.last() else { return Vec::new() };
    let frame = Frame::at(Geodetic::from_ecef(last.position));
    let turn = frame.axes.transpose();
    let mut drift = DVec3::ZERO;
    let mut before = None;
    let mut found = Vec::new();
    for m in flight.moments.iter().filter(|m| m.time >= from) {
        let wind = turn * (m.velocity + m.attitude * m.flow);
        drift += wind * (m.time - before.unwrap_or(m.time));
        before = Some(m.time);
        let at = frame.to_local(m.position) - drift;
        found.push((DVec2::new(at.x, -at.z), wind.y));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(time: f64, east: f64, north: f64, height: f64, pulled: bool) -> Point {
        let frame = Frame::at(Geodetic::from_degrees(43.8, 3.8, 0.0));
        let place = Geodetic::from_ecef(frame.to_ecef(DVec3::new(east, 0.0, -north)));
        Point { time, place: Geodetic { height, ..place }, pulled }
    }

    #[test]
    fn circles_are_not_distance() {
        // Ten kilometres to the east, then ten minutes of circles, then back.
        let mut points: Vec<Point> =
            (0..400).map(|i| point(i as f64, 25.0 * i as f64, 0.0, 1000.0, false)).collect();
        for i in 0..600 {
            let a = i as f64 * 0.25;
            points.push(point(
                400.0 + i as f64,
                10_000.0 + 100.0 * a.sin(),
                100.0 * a.cos(),
                1000.0 + 2.0 * i as f64,
                false,
            ));
        }
        points
            .extend((0..=400).map(|i| {
                point(1000.0 + i as f64, 10_000.0 - 25.0 * i as f64, 0.0, 2200.0 - i as f64, false)
            }));
        let story = Story::of(points, 100);
        assert!((story.flown - 20_000.0).abs() < 400.0, "{} m", story.flown);
        assert!((story.climb - 2.0).abs() < 0.01, "{} m/s", story.climb);
        assert_eq!(story.length, 1400.0);
        assert_eq!(story.heights.len(), 100);
        assert!((story.heights[99] - 1800.0).abs() < 1.0);
    }

    #[test]
    fn a_launch_is_no_climb() {
        let points = (0..400).map(|i| {
            let up = if i < 100 { 4.0 * i as f64 } else { 400.0 - 0.7 * (i - 100) as f64 };
            point(i as f64, 20.0 * i as f64, 0.0, up, i <= 100)
        });
        assert_eq!(Story::of(points.collect(), 10).climb, 0.0);
    }

    #[test]
    fn a_flight_of_a_moment_has_a_story() {
        assert_eq!(Story::of(vec![], 10).heights.len(), 0);
        assert_eq!(Story::of(vec![point(0.0, 0.0, 0.0, 500.0, false)], 10).heights, vec![500.0; 10]);
    }
}
