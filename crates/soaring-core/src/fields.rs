//! Finds open country away from airfields, where a student can learn to land in a field.

use crate::geo::{Frame, Geodetic};
use crate::ground::{ASPHALT, Ground};
use crate::launch::room;
use glam::DVec3;

/// How far from home to look, metres, and in how many directions.
const RINGS: [f64; 6] = [6_000.0, 8_000.0, 10_000.0, 12_000.0, 14_000.0, 16_000.0];
const WAYS: usize = 16;
/// Airfields within this distance would be too easy, metres.
const AWAY: f64 = 4_500.0;
/// Fields are looked for every so many metres, up to that many steps away from the middle.
const STEP: f64 = 200.0;
const STEPS: i32 = 6;
/// Shortest field, metres, in the best of so many directions, and at how many of the looked at points there must be
/// one.
const LONG: f64 = 400.0;
const AXES: usize = 8;
const ENOUGH: usize = 3;
/// Steepest field, metres for each metre, and how far hills may rise above the place, metres.
const LEVEL: f64 = 0.04;
const HILLS: f64 = 150.0;
/// Among how many good places one is chosen.
const CHOICE: usize = 5;

fn moved(from: Geodetic, east: f64, south: f64) -> Geodetic {
    Geodetic::from_ecef(Frame::at(from).to_ecef(DVec3::new(east, 0.0, south)))
}

fn open(ground: &dyn Ground, place: Geodetic) -> bool {
    let surface = ground.surface(place, 0.0, 0.0);
    let rise = |east: f64, south: f64| {
        (ground.height(place, east, south) - ground.height(place, -east, -south)).abs() / 100.0
    };
    surface != ASPHALT && surface.safe_speed.is_infinite() && rise(50.0, 0.0).hypot(rise(0.0, 50.0)) < LEVEL
}

/// Whether a field is long enough, measured from a point in it both ways.
fn long(ground: &dyn Ground, place: Geodetic) -> bool {
    let half = std::f64::consts::PI;
    let axes = (0..AXES).map(|i| i as f64 / AXES as f64 * half);
    axes.into_iter().any(|a| room(ground, place, a) + room(ground, place, a + half) >= LONG)
}

/// A place on the ground with long fields around it. `knows` tells whether the ground is known, and `chance`, from 0 to 1, chooses among the best places.
pub fn country(
    ground: &dyn Ground,
    knows: impl Fn(Geodetic) -> bool,
    home: Geodetic,
    airfields: &[Geodetic],
    chance: f64,
) -> Option<Geodetic> {
    let mut places = Vec::new();
    for far in RINGS {
        for way in 0..WAYS {
            let angle = way as f64 / WAYS as f64 * std::f64::consts::TAU;
            let middle = moved(home, far * angle.sin(), -far * angle.cos());
            let here = middle.to_ecef();
            // Heights differ too, but by much less than this distance.
            if !knows(middle) || airfields.iter().any(|a| a.to_ecef().distance(here) < AWAY) {
                continue;
            }
            let level = ground.height(middle, 0.0, 0.0);
            let around = (-STEPS..=STEPS).flat_map(|e| (-STEPS..=STEPS).map(move |s| (e, s)));
            let around = around.map(|(e, s)| moved(middle, e as f64 * STEP, s as f64 * STEP));
            let around: Vec<_> = around.collect();
            if around.iter().any(|&p| !knows(p) || ground.height(p, 0.0, 0.0) > level + HILLS) {
                continue;
            }
            let fields: Vec<_> = around.into_iter().filter(|&p| open(ground, p)).collect();
            places.push((fields, Geodetic { height: level, ..middle }));
        }
    }
    places.sort_by_key(|(fields, _)| std::cmp::Reverse(fields.len()));
    let good = places.into_iter().filter_map(|(fields, middle)| {
        let good: Vec<_> = fields.into_iter().filter(|&p| long(ground, p)).collect();
        // Above the fields themselves.
        let mean = good.iter().map(|p| p.to_ecef()).sum::<DVec3>() / good.len() as f64;
        (good.len() >= ENOUGH).then(|| Geodetic { height: middle.height, ..Geodetic::from_ecef(mean) })
    });
    let good: Vec<_> = good.take(CHOICE).collect();
    good.get((chance.clamp(0.0, 0.999) * good.len() as f64) as usize).copied()
}
