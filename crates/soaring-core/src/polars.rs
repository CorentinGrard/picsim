//! How fast real gliders sink at each speed, from `data/polars.csv`, and how far ours may be from them.
//!
//! The limits come from the measurements themselves. Laurson and Zacher give 2% as the accuracy of a polar measured
//! beside a known glider, and up to 4.8% for a single point. Two measurements of the same type, by other people or on
//! another glider of that type, usually differ by 3%, and by less than 8% at nine speeds in ten. Ours is fitted to the
//! measured ones, so it can be closer to them than a second real glider, but closer than 2% would mean nothing.

use crate::aero::Airframe;
use crate::glider::Glider;
use crate::gliders::glides_at;

const POLARS: &str = include_str!("../data/polars.csv");

#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub key: &'static str,
    /// Measured in flight, or else published by the maker.
    pub measured: bool,
    /// Empty when it is not on the internet.
    pub link: &'static str,
    pub text: &'static str,
}

#[derive(Clone, Copy, Debug)]
enum Load {
    Mass(f64),
    /// kg per m² of wing.
    Wing(f64),
}

/// One polar of one type.
#[derive(Clone, Debug)]
pub struct Polar {
    pub id: &'static str,
    pub source: Source,
    /// What was flown, when it is not quite our glider: such a polar is shown, but not judged by.
    pub version: &'static str,
    load: Load,
    /// Airspeed in km/h and sink in m/s, in air of sea-level density.
    pub points: Vec<[f64; 2]>,
}

/// Parts of a polar, by speed: up to that of the best glide, to 1.45 times that, and faster.
pub const PARTS: [&str; 3] = ["slow", "cruise", "fast"];
/// How far the sink may be from the measured one in each part, on average.
pub const LIMITS: [f64; 3] = [0.03, 0.03, 0.05];

/// How far the sink is from the measured one in each part, on average: 0.1 when ours sinks 10% faster. None for a part
/// that was not measured, and infinite if ours cannot fly so slowly.
pub type Off = [Option<f64>; 3];

fn lines(kind: &'static str, fields: usize) -> impl Iterator<Item = Vec<&'static str>> {
    POLARS
        .lines()
        .map(move |l| l.splitn(fields, ',').map(str::trim).collect::<Vec<_>>())
        .filter(move |f| f[0] == kind)
}

fn source(key: &str) -> Source {
    let f =
        lines("source", 5).find(|f| f[1] == key).unwrap_or_else(|| panic!("no source {key} in polars.csv"));
    Source { key: f[1], measured: f[2] == "measured", link: f[3], text: f[4] }
}

pub fn polars() -> impl Iterator<Item = Polar> {
    lines("polar", 6).map(|f| {
        let number =
            |text: &str| -> f64 { text.parse().unwrap_or_else(|_| panic!("{}: {text} in polars.csv", f[1])) };
        let (load, unit) = f[4].split_once(' ').expect("a mass or a wing loading with its unit");
        let numbers: Vec<f64> = f[5].split_whitespace().map(number).collect();
        Polar {
            id: f[1],
            source: source(f[2]),
            version: f[3],
            load: if unit == "kg" { Load::Mass(number(load)) } else { Load::Wing(number(load)) },
            points: numbers.as_chunks::<2>().0.to_vec(),
        }
    })
}

impl Polar {
    /// Mass at which it was measured, kg, for our wing of this area, m².
    pub fn mass(&self, area: f64) -> f64 {
        match self.load {
            Load::Mass(mass) => mass,
            Load::Wing(load) => load * area,
        }
    }

    /// Sink of our glider at each of its speeds and at its mass, m/s. None where ours cannot fly.
    pub fn flown(&self, ours: &Glider) -> Vec<Option<f64>> {
        let people = self.mass(Airframe::new(ours.clone()).wing_area()) - ours.empty;
        let frame = Airframe::new(ours.clone().loaded(people, 0.0));
        let speeds: Vec<f64> = self.points.iter().map(|p| p[0]).collect();
        glides_at(&frame, &speeds).into_iter().map(|t| t.map(|t| t.sink)).collect()
    }

    /// Part that a point belongs to. None below the speed of the lowest sink, where little decides much.
    pub fn part(&self, point: [f64; 2]) -> Option<usize> {
        let better = |a: &&[f64; 2], b: &&[f64; 2]| (a[0] / a[1]).total_cmp(&(b[0] / b[1]));
        let best = self.points.iter().max_by(better)?[0];
        let lowest = self.points.iter().min_by(|a, b| a[1].total_cmp(&b[1]))?[0];
        let times = point[0] / best;
        (point[0] >= lowest).then_some(if times <= 1.05 { 0 } else { 1 + (times > 1.45) as usize })
    }

    pub fn off(&self, ours: &Glider) -> Off {
        let flown = self.flown(ours);
        [0, 1, 2].map(|part| {
            let here = |(p, ours): (&[f64; 2], &Option<f64>)| {
                (self.part(*p) == Some(part)).then(|| ours.map_or(f64::INFINITY, |s| s / p[1] - 1.0))
            };
            middle(self.points.iter().zip(&flown).filter_map(here))
        })
    }
}

fn middle(numbers: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = numbers.fold((0.0, 0), |(sum, count), n| (sum + n, count + 1));
    (count > 0).then_some(sum / count as f64)
}

/// The polars to judge a type by: those that were measured, or else the maker's.
pub fn judges(id: &str) -> Vec<Polar> {
    let mut all: Vec<Polar> = polars().filter(|p| p.id == id && p.version.is_empty()).collect();
    if all.iter().any(|p| p.source.measured) {
        all.retain(|p| p.source.measured);
    }
    all
}

/// How far a glider is from those of its type, on average. None if there are none.
pub fn off(ours: &Glider) -> Option<Off> {
    let each: Vec<Off> = judges(ours.id).iter().map(|p| p.off(ours)).collect();
    (!each.is_empty()).then(|| [0, 1, 2].map(|part| middle(each.iter().filter_map(|o| o[part]))))
}

/// Whether it sinks as the real one does.
pub fn within(off: &Off) -> bool {
    off.iter().zip(LIMITS).all(|(off, limit)| off.is_none_or(|off| off.abs() <= limit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gliders::glider;

    #[test]
    fn measured_polars_are_believable() {
        for p in polars() {
            let name = format!("{} from {}", p.id, p.source.key);
            assert!(glider(p.id).is_some(), "{name}: no such glider");
            assert!(p.points.len() >= 3, "{name}: too few points");
            assert!(p.points.windows(2).all(|w| w[0][0] < w[1][0]), "{name}: speeds out of order");
            let best = p.points.iter().map(|p| p[0] / 3.6 / p[1]).fold(0.0, f64::max);
            assert!((15.0..65.0).contains(&best), "{name}: glides {best:.0} to 1");
            let area = Airframe::new(glider(p.id).unwrap()).wing_area();
            let load = p.mass(area) / area;
            assert!((15.0..60.0).contains(&load), "{name}: {load:.0} kg/m²");
        }
    }
}
