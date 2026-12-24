//! Eddies too small for the grid, down to a few metres. They shake the glider.
//!
//! A block of frozen turbulence with the spectrum Kolmogorov found, E = 1.5 ε^(2/3) k^(-5/3),
//! repeated through space and carried along by the wind. The simulated air says how strong it is
//! at each place through ε, the rate at which eddies die out.

use rayon::prelude::*;
use std::f64::consts::PI;

const SIDE: usize = 64;
/// Width of the block, metres.
const WIDTH: f64 = 320.0;
/// Shorter waves average out over the wing.
const SHORTEST: f64 = 12.0;
const SHELLS: usize = 14;
const WAVES: usize = 14;

pub struct Gusts {
    /// Wind for ε = 1 m²/s³: east, north, up.
    values: Vec<[f32; 3]>,
}

impl Gusts {
    /// `longest` is the length of the smallest eddies the grid shows properly, metres.
    pub fn new(longest: f64) -> Self {
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut random = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let (low, high) = (2.0 * PI / longest.min(WIDTH), 2.0 * PI / SHORTEST);
        let unit = 2.0 * PI / WIDTH;
        let mut waves = Vec::new();
        for shell in 0..SHELLS {
            let edge = |s: usize| low * (high / low).powf(s as f64 / SHELLS as f64);
            let (a, b) = (edge(shell), edge(shell + 1));
            let energy = 2.25 * (a.powf(-2.0 / 3.0) - b.powf(-2.0 / 3.0));
            for _ in 0..WAVES {
                let k = a * (b / a).powf(random());
                let (cos, turn) = (2.0 * random() - 1.0, 2.0 * PI * random());
                let sin = (1.0f64 - cos * cos).sqrt();
                // Whole waves only, so that the block repeats without a seam.
                let mut whole = [sin * turn.cos(), sin * turn.sin(), cos].map(|d| (d * k / unit).round());
                if whole == [0.0; 3] {
                    whole[shell % 3] = 1.0;
                }
                let length = whole.iter().map(|x| x * x).sum::<f64>().sqrt();
                let d = whole.map(|x| x / length);
                // Air moves across the wave, never along it, or it would pile up.
                let any = [random() - 0.5, random() - 0.5, random() - 0.5];
                let along = any[0] * d[0] + any[1] * d[1] + any[2] * d[2];
                let mut across = [0, 1, 2].map(|i| any[i] - along * d[i]);
                let size = across.iter().map(|x| x * x).sum::<f64>().sqrt();
                let strength = (4.0 * energy / WAVES as f64).sqrt();
                across = across.map(|x| x / size * strength);
                waves.push((whole, across, 2.0 * PI * random()));
            }
        }
        let mut values = vec![[0.0f32; 3]; SIDE.pow(3)];
        values.par_chunks_mut(SIDE).enumerate().for_each(|(row, values)| {
            let (y, z) = ((row % SIDE) as f64, (row / SIDE) as f64);
            for (whole, across, phase) in &waves {
                let step = 2.0 * PI / SIDE as f64;
                let start = step * (whole[1] * y + whole[2] * z) + phase;
                for (x, value) in values.iter_mut().enumerate() {
                    let wave = (start + step * whole[0] * x as f64).cos();
                    for (v, a) in value.iter_mut().zip(across) {
                        *v += (a * wave) as f32;
                    }
                }
            }
        });
        Self { values }
    }

    /// Wind for ε = 1 at a position in metres; multiply by the cube root of ε.
    pub fn at(&self, position: [f64; 3]) -> [f32; 3] {
        let place = position.map(|p| (p / WIDTH).rem_euclid(1.0) * SIDE as f64);
        let low = place.map(|p| p as usize % SIDE);
        let part = [0, 1, 2].map(|i| (place[i] - place[i].floor()) as f32);
        let mut wind = [0.0; 3];
        for corner in 0..8usize {
            let bit = |i: usize| corner >> i & 1;
            let weight: f32 = (0..3).map(|i| if bit(i) == 1 { part[i] } else { 1.0 - part[i] }).product();
            let [x, y, z] = [0, 1, 2].map(|i| (low[i] + bit(i)) % SIDE);
            let value = self.values[(z * SIDE + y) * SIDE + x];
            for i in 0..3 {
                wind[i] += weight * value[i];
            }
        }
        wind
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Differences between two points, along the line that joins them, against those that
    /// Kolmogorov's spectrum gives for the same range of wavelengths.
    #[test]
    fn small_eddies_follow_kolmogorov() {
        let gusts = Gusts::new(280.0);
        for r in [20.0, 40.0, 80.0] {
            let (mut sum, count) = (0.0, 30_000);
            for a in 0..count {
                let at = [(a * 37 % 3203) as f64, (a * 101 % 3191) as f64, (a * 53 % 3163) as f64]
                    .map(|x| x * 0.1);
                let axis = a % 3;
                let mut other = at;
                other[axis] += r;
                sum += (gusts.at(other)[axis] - gusts.at(at)[axis]).powi(2) as f64;
            }
            let (low, high, steps) = (2.0 * PI / 280.0, 2.0 * PI / SHORTEST, 4000);
            let expected: f64 = (0..steps)
                .map(|s| {
                    let k = low * f64::powf(high / low, (s as f64 + 0.5) / steps as f64);
                    let x = k * r;
                    let spectrum = 1.5 * k.powf(-5.0 / 3.0);
                    let width = k * f64::ln(high / low) / steps as f64;
                    4.0 * spectrum * (1.0 / 3.0 - (x.sin() - x * x.cos()) / x.powi(3)) * width
                })
                .sum();
            let found = sum / count as f64;
            println!("{r} m: {found:.1}, expected {expected:.1}");
            assert!((found / expected - 1.0).abs() < 0.25);
        }
    }
}
