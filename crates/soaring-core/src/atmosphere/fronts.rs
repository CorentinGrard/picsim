//! The steady rain of fronts.
//!
//! Along a front, air rises a few centimetres each second over hundreds of kilometres, and rains for hours from thick
//! clouds of middle height. The country is too small to make air rise like that. So how much of its water condenses is
//! told, by the weather service or by whoever chooses the weather, and the country does the rest: it falls as snow, melts,
//! dries up in dry air on its way, cools that air, and wets the ground.
//!
//! Steady rain is far from even. The rule was found in a fine weather model (AROME of Météo-France, cells of 1.5 km), at
//! 121 places 10 km apart around LFNL, in 50 hours of rain without storms on five days of 2025. See question 44 of
//! docs/open-questions.md.

use super::layers::{ICE, Layers, noise, stretch};
use crate::geo::EQUATOR;
use std::f64::consts::PI;
use std::ops::Range;

/// Less rain than this on average is none, mm/h.
const LEAST: f64 = 0.02;
/// Rain falls where a pattern of noise is higher than a number, and as its excess to the power of 3. That number is the
/// first of these for 1 mm/h on average, and falls by the second each time that rain gets 2.7 times stronger: a lot of rain
/// is more even than a little. With this, 65, 42, 14 and 2% of the land stay dry with 0.2, 0.55, 1.7 and 5.5 mm/h, where
/// the model has 69, 46, 16 and 2%.
const DRY: (f64, f64) = (-0.5, 0.6);
/// Length of the widest bumps of the pattern, on the map of `geo::square`, metres: 83 km around LFNL. Then how much weaker
/// each next size is, half as wide as the last one, and how many there are. Rain is then as alike over 10, 20 and 30 km
/// (0.60, 0.30 and 0.11) as in the model (0.59, 0.31 and 0.15).
const BUMP: f64 = 115_000.0;
const WEAKER: f64 = 0.85;
const SIZES: u32 = 4;
/// Bumps until the pattern comes again.
const MANY: i64 = 64;
/// Spread of the noise of one size.
const SPREAD: f64 = 0.216;
/// Heights between which water condenses if no cloud is known there, metres.
const USUAL: (f64, f64) = (3000.0, 6000.0);
/// The cloud is at least so thick, metres.
const THICK: f64 = 1000.0;

/// How much of the sky clouds of middle height must cover for so much rain, mm/h. Estimated: all of it for any real rain.
pub(super) fn cloud_for(rain: f64) -> f64 {
    1.0 - (-rain.max(0.0) / 0.1).exp()
}

/// Rain at a place, mm/h, if that is its mean around and `noise` the pattern there, which is 0 on average with a spread
/// of 1.
fn at(mean: f64, noise: f64) -> f64 {
    if mean < LEAST {
        return 0.0;
    }
    let up = DRY.1 * mean.ln() - DRY.0;
    // What the power of 3 is on average.
    let (density, below) = ((-0.5 * up * up).exp() / (2.0 * PI).sqrt(), part_below(up));
    let usual = (up * up * up + 3.0 * up) * below + (up * up + 2.0) * density;
    mean * (noise + up).max(0.0).powi(3) / usual
}

/// Part of the numbers of a normal distribution that are lower than `x` (Abramowitz and Stegun 1964, 26.2.17).
fn part_below(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.231_641_9 * x.abs());
    let sum = t
        * (0.319_381_530
            + t * (-0.356_563_782 + t * (1.781_477_937 + t * (-1.821_255_978 + t * 1.330_274_429))));
    let above = (-0.5 * x * x).exp() / (2.0 * PI).sqrt() * sum;
    if x > 0.0 { 1.0 - above } else { above }
}

/// The pattern at a place (see `geo::square`). The wind carries it, the finer bumps with the lower wind, so that it slowly
/// changes on its way.
fn pattern(carried: &Layers, (x, y): (f64, f64)) -> f64 {
    let stretch = stretch(y);
    let (mut sum, mut whole) = (0.0, 0.0);
    for size in 0..SIZES {
        let gone = carried.gone[if size < SIZES / 2 { 1 } else { 0 }];
        let place = [x * EQUATOR - gone[0] * stretch, (1.0 - y) * EQUATOR - gone[1] * stretch];
        let strong = WEAKER.powi(size as i32);
        sum += strong * noise(place.map(|a| a / (BUMP * MANY as f64)), MANY << size, 40 + size as u64);
        whole += strong * strong;
    }
    sum / (SPREAD * whole.sqrt())
}

/// Rain at a place, mm/h, if that is its mean around.
pub fn rain(mean: f64, carried: &Layers, place: (f64, f64)) -> f64 {
    if mean < LEAST { 0.0 } else { at(mean, pattern(carried, place)) }
}

/// The levels between which it condenses, given their lower sides and the top of the last one, metres.
pub fn within(layers: &Layers, faces: &[f32]) -> Range<usize> {
    let droplets = layers.layers[..ICE].iter().filter(|l| l.cover > 0.0);
    let (base, top) = droplets
        .max_by(|a, b| a.cover.total_cmp(&b.cover))
        .map_or(USUAL, |l| (l.base, l.top.max(l.base + THICK)));
    let level = |z: f64| faces.partition_point(|f| (*f as f64) < z).min(faces.len() - 1);
    let from = level(base).min(faces.len() - 2);
    from..level(top).max(from + 1)
}

#[cfg(test)]
mod tests {
    use super::super::course::Course;
    use super::super::weather::Weather;
    use super::*;
    use crate::geo;

    /// Rain at 121 places 10 km apart, as the service tells it: the mean of an hour.
    fn an_hour(mean: f64, course: &Course, hour: f64, middle: (f64, f64)) -> Vec<f64> {
        const MOMENTS: usize = 7;
        let mut sums = vec![0.0; 121];
        for i in 0..MOMENTS {
            let layers = course.layers(hour + i as f64 / MOMENTS as f64);
            for (c, sum) in sums.iter_mut().enumerate() {
                let [north, east] = [c / 11, c % 11].map(|a| (a as f64 - 5.0) * 10.0 / 6371.0);
                let place = (middle.0 + north, middle.1 + east / middle.0.cos());
                *sum += rain(mean, &layers, geo::square(place.0, place.1)) / MOMENTS as f64;
            }
        }
        sums
    }

    #[test]
    fn steady_rain_is_as_uneven_as_in_a_fine_model() {
        let course = Course::from(Weather { wind_speed: 8.0, wind_aloft: 14.0, ..Weather::default() });
        let mut over = [0.0; 3];
        // Rain, part of the places with less than 0.1 mm/h, and the spread as a part of the mean.
        for (mean, dry, spread) in
            [(0.2, 0.69, 2.41), (0.55, 0.46, 1.89), (1.7, 0.16, 1.12), (5.5, 0.02, 0.80)]
        {
            let (mut all, mut found) = (0.0, [0.0; 2]);
            let mut alike = [0.0; 3];
            let mut hours = 0.0;
            for i in 0..240 {
                let middle =
                    ((43.0 + 0.7 * (i % 12) as f64).to_radians(), (0.9 * (i / 12) as f64).to_radians());
                let rains = an_hour(mean, &course, 6.0 + (i % 7) as f64, middle);
                let own = rains.iter().sum::<f64>() / 121.0;
                all += own / 240.0;
                if own < 0.1 {
                    continue;
                }
                let varies = rains.iter().map(|r| (r - own).powi(2)).sum::<f64>() / 121.0;
                hours += 1.0;
                found[0] += rains.iter().filter(|r| **r < 0.1).count() as f64 / 121.0;
                found[1] += varies.sqrt() / own;
                for (k, alike) in alike.iter_mut().enumerate() {
                    // Eastwards and northwards: rain is more alike along the wind that carries it.
                    let apart = k + 1;
                    let east = (0..121).filter(|c| c % 11 + apart < 11).map(|c| (c, c + apart));
                    let north = (0..121 - 11 * apart).map(|c| (c, c + 11 * apart));
                    let (sum, many) = east.chain(north).fold((0.0, 0.0), |(sum, many), (a, b)| {
                        (sum + (rains[a] - own) * (rains[b] - own), many + 1.0)
                    });
                    *alike += sum / many / varies;
                }
            }
            let [lacks, varies] = found.map(|f| f / hours);
            let alike = alike.map(|a| a / hours);
            println!(
                "{mean} mm/h: {all:.2}, dry {lacks:.2} ({dry}), spread {varies:.2} ({spread}), {alike:.2?}"
            );
            assert!((all / mean - 1.0).abs() < 0.15, "{all} mm/h on average, not {mean}");
            assert!((lacks - dry).abs() < 0.12, "{lacks} is dry, not {dry}");
            assert!((varies / spread - 1.0).abs() < 0.3, "it varies by {varies}, not {spread}");
            (0..3).for_each(|k| over[k] += alike[k] / 4.0);
        }
        println!("alike over 10, 20 and 30 km: {over:.2?}");
        for (found, wanted) in over.into_iter().zip([0.59, 0.31, 0.15]) {
            assert!((found - wanted).abs() < 0.12, "{found}, not {wanted}");
        }
    }

    #[test]
    fn it_rains_from_a_cloud() {
        let faces: Vec<f32> = (0..60).map(|k| k as f32 * 250.0).collect();
        let of = |weather: Weather| {
            let within = within(&Course::from(weather).layers(12.0), &faces);
            (faces[within.start] as f64, faces[within.end] as f64)
        };
        assert_eq!(of(Weather::default()), USUAL, "nothing is known, and it isn't the usual cloud");
        let (base, top) = of(Weather { rain: 1.0, ..Weather::default() });
        assert!(base > 2000.0 && base < 4500.0 && top > 5000.0 && top < 9000.0, "from {base} to {top} m");
        assert!(Weather { rain: 1.0, ..Weather::default() }.dims() > 0.5, "it rains from a blue sky");
    }
}
