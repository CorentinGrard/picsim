//! Mountain waves: the wind goes on rising and sinking far behind and far above a mountain.
//!
//! Air pushed up by a mountain in a stable atmosphere is heavier than its surroundings, falls back, and
//! oscillates like a spring. This solves the equations of that motion for the real relief over 190 km,
//! the wind and the temperature at each height: waves stand still while the wind blows through them. When the weather
//! changes, `swell.rs` has them solved again.
//!
//! - Equations: steady, linear, without heat or friction except a slow loss (Taylor-Goldstein), solved for each
//!   horizontal wavelength in turn, as in 3DVOM, with which the UK Met Office forecasts lee waves
//!   (Vosper 2003, Q. J. R. Meteorol. Soc. 129).
//! - At the top, waves leave upwards and none comes back. Where the wind grows with height or the air above is
//!   less stable, they are reflected on the way and stay trapped, in long trains behind the mountain.
//! - Linear theory holds for small waves. `Waves::at` limits the movement where it would turn the wind around,
//!   and `Waves::roughness` tells where the waves are so steep that they break into turbulence.
//! - Rotors, the rough air that turns back under the crests, are not here: they grow by themselves in the
//!   simulated air, which these waves press on from above (see `live.rs`).

use super::weather::{Sounding, Weather};
use crate::geo::{self, EQUATOR, Geodetic, TileId};
use crate::tileset::Tileset;
use rayon::prelude::*;
use std::f64::consts::TAU;
use std::ops::{Add, Mul, Sub};
use std::sync::Arc;

/// Cells along the side of the square, and their width in metres.
const N: usize = 256;
const WIDTH: f64 = 750.0;
/// Levels solved, and their distance, metres.
const LEVELS: usize = 160;
const STEP: f64 = 100.0;
/// Every other level is kept, up to 11 km.
const KEPT: usize = 56;
const APART: f64 = 2.0 * STEP;
/// How fast waves lose their strength, 1/s. Thermals and turbulence near the ground absorb part of them each
/// time they come down. Trains are seen to fade over 30 to 100 km, which this gives.
const LOSS: f64 = 2.5e-4;
/// Waves shorter than this belong to the simulated air, which knows the relief better, metres.
const SHORTEST: f64 = 2200.0;
/// Stable air becomes turbulent where the wind changes too fast with height: stability divided by the square of
/// that change, under this (Miles 1961, Howard 1961).
const BREAKS: f32 = 0.25;
/// Size of the eddies it then has, metres. Estimated: free air is usually given 30 to 150 m. With this, waves
/// that just turn over get as rough as those measured behind the Medicine Bow Mountains, 0.25 m^(2/3)/s
/// (Strauss and others 2015, Q. J. R. Meteorol. Soc. 141).
const EDDY: f32 = 50.0;
/// Waves so oblique that the wind hardly crosses them are left out, m/s.
const CROSSING: f64 = 2.5;

#[derive(Clone, Copy, Debug, Default)]
struct Complex {
    re: f64,
    im: f64,
}

const fn complex(re: f64, im: f64) -> Complex {
    Complex { re, im }
}

impl Add for Complex {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        complex(self.re + o.re, self.im + o.im)
    }
}

impl Sub for Complex {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        complex(self.re - o.re, self.im - o.im)
    }
}

impl Mul for Complex {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        complex(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}

impl Complex {
    fn inverse(self) -> Self {
        let size = self.re * self.re + self.im * self.im;
        complex(self.re / size, -self.im / size)
    }

    fn times(self, a: f64) -> Self {
        complex(self.re * a, self.im * a)
    }

    /// The square root with a positive imaginary part.
    fn root(self) -> Self {
        let size = self.re.hypot(self.im);
        let im = ((size - self.re) / 2.0).max(0.0).sqrt();
        let re = ((size + self.re) / 2.0).max(0.0).sqrt();
        complex(if self.im < 0.0 { -re } else { re }, im)
    }

    fn exp(self) -> Self {
        let (sin, cos) = self.im.sin_cos();
        complex(cos, sin).times(self.re.exp())
    }
}

/// Fourier transform of `N` numbers in place, or its inverse without the division (Cooley and Tukey 1965).
fn transform(values: &mut [Complex], back: bool) {
    let n = values.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            values.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let turn = if back { TAU } else { -TAU } / size as f64;
        for start in (0..n).step_by(size) {
            for k in 0..size / 2 {
                let (sin, cos) = (turn * k as f64).sin_cos();
                let (a, b) = (values[start + k], values[start + k + size / 2] * complex(cos, sin));
                values[start + k] = a + b;
                values[start + k + size / 2] = a - b;
            }
        }
        size *= 2;
    }
}

/// The same for a square, row after row.
fn transform_square(values: &mut [Complex], back: bool) {
    for _ in 0..2 {
        values.chunks_mut(N).for_each(|row| transform(row, back));
        for j in 0..N {
            for i in 0..j {
                values.swap(j * N + i, i * N + j);
            }
        }
    }
}

/// The air that comes towards the mountains, at one height.
#[derive(Clone, Copy, Debug)]
pub struct Upstream {
    /// Wind towards the east and the north, m/s.
    pub wind: [f64; 2],
    /// Stability: square of the frequency at which displaced air oscillates, 1/s².
    pub stability: f64,
    /// kg/m³.
    pub density: f64,
}

/// How the air moves in the waves, compared with the undisturbed wind.
pub struct Waves {
    /// Middle of the square in the whole earth's square (see `geo::square`), and width of a cell there.
    middle: (f64, f64),
    cell: f64,
    /// Height above sea level of the lowest level, metres.
    base: f64,
    /// Wind speed at each level kept, m/s.
    speed: Vec<f32>,
    /// East, north and up, m/s, then how far the air is above its usual height, metres. Level by level.
    values: Vec<[f32; 4]>,
    /// Cube root of the energy that turbulence takes from breaking waves, m^(2/3)/s. Level by level.
    rough: Vec<f32>,
    /// Clouds in the crests, if some air is moist enough.
    pub clouds: Option<Arc<WaveClouds>>,
}

/// Smooth clouds in the crests of the waves, above the cumulus (lenticular clouds). Air condenses where it
/// rises enough and evaporates as it comes down, so they stand still in the wind.
pub struct WaveClouds {
    /// Columns along the side of the map, from north to south and from west to east.
    pub side: usize,
    /// Its north-west corner and the width of a column, in the whole earth's square (see `geo::square`).
    pub corner: (f64, f64),
    pub cell: f64,
    /// For each column: height of the middle, half thickness (negative without a cloud, more so further from
    /// one), both in metres, and droplets in the middle, kg/m³.
    pub columns: Vec<[f32; 4]>,
    /// Lowest and highest cloud, metres.
    pub low: f32,
    pub high: f32,
}

impl WaveClouds {
    fn new(waves: &Waves, weather: &Weather, sounding: &Sounding) -> Option<Self> {
        /// Columns for each cell of the waves, and distance between the heights tried, metres.
        const FINER: usize = 2;
        const TRY: f64 = 50.0;
        /// Droplets gained for each metre that saturated air rises, kg/m³, near -5 °C.
        const GAIN: f32 = 1.2e-6;
        let (from, to) = weather.moist_layer()?;
        let count = ((to - from + 2400.0) / TRY) as usize;
        let from = from - 1200.0;
        // How far air of each height must rise to condense.
        let needed: Vec<f32> =
            (0..count).map(|i| weather.rise_to_cloud(sounding, from + i as f64 * TRY) as f32).collect();
        let (side, cell) = (N * FINER, waves.cell / FINER as f64);
        let half = side as f64 / 2.0 * cell;
        let corner = (waves.middle.0 - half, waves.middle.1 - half);
        let columns: Vec<[f32; 4]> = (0..side * side)
            .into_par_iter()
            .map(|c| {
                let place = (
                    corner.0 + ((c % side) as f64 + 0.5) * cell,
                    corner.1 + ((c / side) as f64 + 0.5) * cell,
                );
                let (mut most, mut at, mut thick) = (f32::MIN, 0, 0.0f32);
                for i in 0..count {
                    let above = waves.at(place, from + i as f64 * TRY)[3];
                    let origin = (i as f32 - above / TRY as f32).clamp(0.0, count as f32 - 1.001);
                    let (k, part) = (origin as usize, origin.fract());
                    let excess = above - needed[k] * (1.0 - part) - needed[k + 1] * part;
                    if excess > most {
                        (most, at) = (excess, i);
                    }
                    // Counts the part of the step that is inside.
                    thick += (excess / 20.0 + 0.5).clamp(0.0, 1.0) * TRY as f32;
                }
                let half = if most > 0.0 { thick / 2.0 } else { most.max(-400.0) };
                [(from + at as f64 * TRY) as f32, half, most.max(0.0) * GAIN, 0.0]
            })
            .collect();
        let cloudy = || columns.iter().filter(|c| c[1] > 0.0);
        let low = cloudy().map(|c| c[0] - c[1]).reduce(f32::min)?;
        let high = cloudy().map(|c| c[0] + c[1]).reduce(f32::max)?;
        Some(Self { side, corner, cell, columns, low, high })
    }

    /// The same places without any cloud: what these become when the air dries.
    pub(super) fn gone(&self) -> Self {
        const CLEAR: f32 = -100.0;
        let columns = self.columns.iter().map(|c| [c[0], c[1].min(CLEAR), 0.0, 0.0]).collect();
        Self { columns, ..*self }
    }
}

impl Waves {
    /// `tiles` tell the relief. Takes a fraction of a second.
    pub fn new(tiles: &Tileset, weather: &Weather, place: Geodetic) -> Self {
        let relief = survey(tiles, place);
        let base = relief.iter().sum::<f64>() / relief.len() as f64;
        let relief: Vec<f64> = relief
            .iter()
            .enumerate()
            .map(|(c, height)| {
                // Fades towards the sides, where the square repeats itself.
                let keep = |a: usize| {
                    let s = ((a as f64 + 0.5).min(N as f64 - a as f64 - 0.5) / (0.1 * N as f64)).min(1.0);
                    s * s * (3.0 - 2.0 * s)
                };
                (height - base) * keep(c % N) * keep(c / N)
            })
            .collect();
        let sounding = weather.sounding();
        let mut waves = Self::over(&relief, |z| weather.upstream(&sounding, base + z), LOSS);
        waves.base = base;
        waves.middle = geo::square(place.lat, place.lon);
        waves.cell = WIDTH / (EQUATOR * place.lat.cos());
        waves.clouds = WaveClouds::new(&waves, weather, &sounding).map(Arc::new);
        waves
    }

    /// Waves over a relief given in metres, from south to north and from west to east.
    fn over(relief: &[f64], upstream: impl Fn(f64) -> Upstream, loss: f64) -> Self {
        let air: Vec<Upstream> = (0..=LEVELS + 1).map(|j| upstream(j as f64 * STEP)).collect();
        let mut spectrum: Vec<Complex> = relief.iter().map(|h| complex(*h, 0.0)).collect();
        transform_square(&mut spectrum, false);
        let number = |i: usize| {
            let i = if i > N / 2 { i as f64 - N as f64 } else { i as f64 };
            i * TAU / (N as f64 * WIDTH)
        };
        // For each wave: w and displacement, then east and north, two real fields in one complex number.
        let columns: Vec<Vec<[Complex; 2]>> = (0..N * N)
            .into_par_iter()
            .map(|c| {
                let (k, l) = (number(c % N), number(c / N));
                solve(&air, k, l, spectrum[c].times(1.0 / (N * N) as f64), loss)
            })
            .collect();
        let mut values = vec![[0.0f32; 4]; N * N * KEPT];
        values.par_chunks_mut(N * N).enumerate().for_each(|(level, values)| {
            for pair in 0..2 {
                let mut field: Vec<Complex> =
                    columns.iter().map(|c| c.get(level).map_or(Complex::default(), |v| v[pair])).collect();
                transform_square(&mut field, true);
                for (value, f) in values.iter_mut().zip(field) {
                    let first = if pair == 0 { 2 } else { 0 };
                    (value[first], value[first + 1]) = (f.re as f32, f.im as f32);
                }
            }
        });
        let speed: Vec<f32> =
            (0..KEPT).map(|j| air[2 * j].wind[0].hypot(air[2 * j].wind[1]) as f32).collect();
        let rough = breaking(&air, &values);
        Self { middle: (0.5, 0.5), cell: 1.0, base: 0.0, speed, values, rough, clouds: None }
    }

    /// Waves at `place`, in the train behind a long ridge that stands 16 km to the west, over flat land.
    #[cfg(test)]
    pub fn behind_a_ridge(weather: &Weather, place: Geodetic, height: f64) -> Self {
        let relief: Vec<f64> = (0..N * N)
            .map(|c| {
                let x = ((c % N) as f64 - N as f64 / 2.0) * WIDTH + 16_000.0;
                height / (1.0 + (x / 1500.0).powi(2))
            })
            .collect();
        let sounding = weather.sounding();
        let mut waves = Self::over(&relief, |z| weather.upstream(&sounding, z), LOSS);
        waves.middle = geo::square(place.lat, place.lon);
        waves.cell = WIDTH / (EQUATOR * place.lat.cos());
        waves
    }

    /// Whether a place is so far from the middle that waves should be worked out again around it.
    pub fn far_from(&self, place: Geodetic) -> bool {
        let (x, y) = geo::square(place.lat, place.lon);
        let away = (x - self.middle.0).abs().max((y - self.middle.1).abs());
        away > 0.2 * N as f64 * self.cell
    }

    /// Column and row of a place of the whole earth's square, and level of a height above sea level. Nothing
    /// outside of the square.
    fn cells(&self, (x, y): (f64, f64), height: f64) -> Option<[f64; 3]> {
        let half = N as f64 / 2.0;
        // Rows go north, while `y` goes south.
        let column = (x - self.middle.0) / self.cell + half - 0.5;
        let row = (self.middle.1 - y) / self.cell + half - 0.5;
        let inside = 2.0..N as f64 - 3.0;
        let level = ((height - self.base) / APART).clamp(0.0, KEPT as f64 - 1.001);
        (inside.contains(&column) && inside.contains(&row)).then_some([column, row, level])
    }

    /// How rough breaking waves make the air at a place: cube root of the energy that small eddies lose,
    /// m^(2/3)/s. Pilots call 0.1 light, 0.3 moderate and 0.5 severe.
    pub fn roughness(&self, place: (f64, f64), height: f64) -> f32 {
        let Some(at) = self.cells(place, height) else { return 0.0 };
        (0..8usize)
            .map(|corner| {
                let index = |axis: usize| at[axis] as usize + (corner >> axis & 1);
                let part = |axis: usize| {
                    let part = at[axis].fract() as f32;
                    if corner >> axis & 1 == 1 { part } else { 1.0 - part }
                };
                self.rough[(index(2) * N + index(1)) * N + index(0)] * part(0) * part(1) * part(2)
            })
            .sum()
    }

    /// Movement added to the wind at a place of the whole earth's square and a height above sea level: east,
    /// north and up, m/s, then how far the air is above its usual height, metres.
    pub fn at(&self, place: (f64, f64), height: f64) -> [f32; 4] {
        let Some([column, row, level]) = self.cells(place, height) else { return [0.0; 4] };
        // The ground of the model is the mean height: below it, waves fade.
        let near = ((height - self.base + 200.0) / 200.0).clamp(0.0, 1.0) as f32;
        let (i, j, k) = (column as usize, row as usize, level as usize);
        let weights = |t: f32| {
            // A smooth curve through four points (Catmull and Rom 1974).
            let (t2, t3) = (t * t, t * t * t);
            [
                0.5 * (-t3 + 2.0 * t2 - t),
                0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
                0.5 * (-3.0 * t3 + 4.0 * t2 + t),
                0.5 * (t3 - t2),
            ]
        };
        let (across, along) = (weights(column.fract() as f32), weights(row.fract() as f32));
        let up = level.fract() as f32;
        let mut sum = [0.0f32; 4];
        for (z, part) in [(k, 1.0 - up), (k + 1, up)] {
            for (b, wb) in along.iter().enumerate() {
                let row = &self.values[z * N * N + (j + b - 1) * N + i - 1..][..4];
                for (value, wa) in row.iter().zip(across) {
                    let weight = part * wb * wa;
                    for n in 0..4 {
                        sum[n] += weight * value[n];
                    }
                }
            }
        }
        let speed = self.speed[k] * (1.0 - up) + self.speed[k + 1] * up;
        limited(sum, speed).map(|v| v * near)
    }
}

/// A wave cannot stop the wind, whose speed is given: it breaks before.
fn limited(moves: [f32; 4], speed: f32) -> [f32; 4] {
    let part = moves[0].hypot(moves[1]) / (0.8 * speed).max(0.1);
    let limit = 1.0 / (1.0 + part.powi(4)).sqrt().sqrt();
    moves.map(|v| v * limit)
}

/// Turbulence of breaking waves (see `Waves::rough`), from the movement at each level kept: that which the waves
/// would have if nothing limited them, so that what they lose becomes turbulence.
fn breaking(air: &[Upstream], values: &[[f32; 4]]) -> Vec<f32> {
    let mut rough = vec![0.0; values.len()];
    // Stability where the air at a level comes from.
    let stability = |level: f32| {
        let at = level.clamp(0.0, air.len() as f32 - 1.001);
        let of = |j: usize| air[j].stability as f32;
        of(at as usize) * (1.0 - at.fract()) + of(at as usize + 1) * at.fract()
    };
    rough.par_chunks_mut(N * N).enumerate().for_each(|(level, rough)| {
        if level == 0 || level == KEPT - 1 {
            return;
        }
        for (c, rough) in rough.iter_mut().enumerate() {
            let [below, here, above] = [level - 1, level, level + 1].map(|l| values[l * N * N + c]);
            let from = stability(2.0 * level as f32 - here[3] / STEP as f32);
            // Thermals and rotors belong to the simulated air.
            if from < 1e-5 {
                continue;
            }
            let over = 2.0 * APART as f32;
            let wind = |axis: usize| {
                let usual = air[2 * level + 2].wind[axis] - air[2 * level - 2].wind[axis];
                (usual as f32 + above[axis] - below[axis]) / over
            };
            // Layers that waves pull apart are less stable, and turn over where they are steepest.
            let stable = from * (1.0 - (above[3] - below[3]) / over);
            let change = wind(0).powi(2) + wind(1).powi(2);
            // As fast as eddies of that size take energy from the wind and from the weight of the air (Lilly 1962).
            *rough = (EDDY * EDDY).cbrt() * (change - stable / BREAKS).max(0.0).sqrt();
        }
    });
    rough
}

/// One wave: horizontal numbers `k` and `l`, 1/m, over hills of height `hills`. For each level kept, up and
/// displacement, then east and north, each pair as the real and imaginary part of a sum, so that one
/// transform gives two fields.
fn solve(air: &[Upstream], k: f64, l: f64, hills: Complex, loss: f64) -> Vec<[Complex; 2]> {
    let size = k.hypot(l);
    let crossing = |j: usize| (air[j].wind[0] * k + air[j].wind[1] * l) / size;
    if size == 0.0 || (0..=LEVELS).any(|j| crossing(j).abs() < 0.5) || crossing(0).abs() < CROSSING / 2.0 {
        return Vec::new();
    }
    let oblique = ((crossing(0).abs() - CROSSING / 2.0) / (CROSSING / 2.0)).min(1.0);
    let short = (-(size * SHORTEST / TAU).powi(4)).exp();
    let strength = oblique * oblique * (3.0 - 2.0 * oblique) * short;
    // The wind across the waves, seen by air that slowly loses the memory of them.
    let wind = |j: usize| complex(crossing(j), -loss / size);
    let square = |j: usize| {
        let w = wind(j).inverse();
        let bend = if j == 0 || j > LEVELS {
            0.0
        } else {
            (crossing(j + 1) - 2.0 * crossing(j) + crossing(j - 1)) / (STEP * STEP)
        };
        // Air expands as it rises, which matters little.
        (w * w).times(air[j].stability) - w.times(bend) - complex(size * size + 2.5e-9, 0.0)
    };
    // From the top down: each level is the one below times a ratio.
    let mut ratios = vec![Complex::default(); LEVELS + 2];
    let up = square(LEVELS).root();
    ratios[LEVELS + 1] = complex(-up.im * STEP, up.re * STEP).exp();
    for j in (1..=LEVELS).rev() {
        ratios[j] = (complex(2.0, 0.0) - square(j).times(STEP * STEP) - ratios[j + 1]).inverse();
    }
    let mut rise = Vec::with_capacity(2 * KEPT + 2);
    // At the ground, air follows the slopes.
    rise.push(complex(0.0, size * crossing(0)) * hills.times(strength));
    for j in 1..2 * KEPT + 2 {
        rise.push(rise[j - 1] * ratios[j]);
    }
    let heavy = |j: usize| (air[j].density / air[0].density).sqrt();
    (0..KEPT)
        .map(|level| {
            let j = 2 * level;
            let w = rise[j].times(1.0 / heavy(j));
            let displaced = w * (complex(0.0, size) * wind(j)).inverse();
            // What rises must have come from the sides.
            let below = j.max(1) - 1;
            let gap = (j + 1 - below) as f64 * STEP;
            let grows = (rise[j + 1].times(heavy(j + 1)) - rise[below].times(heavy(below)))
                .times(1.0 / (gap * heavy(j) * heavy(j)));
            let along = complex(0.0, 1.0) * grows.times(1.0 / size);
            let (east, north) = (along.times(k / size), along.times(l / size));
            let both = |a: Complex, b: Complex| a + complex(0.0, 1.0) * b;
            [both(w, displaced), both(east, north)]
        })
        .collect()
}

/// Mean height of the ground in each cell, from south to north and from west to east.
fn survey(tiles: &Tileset, place: Geodetic) -> Vec<f64> {
    /// Points in each cell, along each side.
    const POINTS: usize = 3;
    let around = EQUATOR * place.lat.cos();
    let zoom = (around * POINTS as f64 / (WIDTH * 128.0)).log2().floor().clamp(0.0, 12.0) as u32;
    let (x, y) = geo::square(place.lat, place.lon);
    let cell = WIDTH / around;
    let side = (N * POINTS) as f64;
    let at = |a: usize| (a as f64 + 0.5 - side / 2.0) * cell / POINTS as f64;
    let count = (1u64 << zoom) as f64;
    let range = |middle: f64| {
        let (a, b) = (middle + at(0), middle + at(N * POINTS - 1));
        ((a * count) as u32, (b * count) as u32)
    };
    let ((x0, x1), (y0, y1)) = (range(x), range(y));
    let wide = (x1 - x0 + 1) as usize;
    let reliefs: Vec<_> = (y0..=y1)
        .flat_map(|b| (x0..=x1).map(move |a| (a, b)))
        .collect::<Vec<_>>()
        .into_par_iter()
        .map(|(a, b)| {
            let id = TileId::new(zoom, a, b);
            tiles.height_range(id).and_then(|_| tiles.read(id).ok()).map(|t| t.relief)
        })
        .collect();
    let height = |x: f64, y: f64| {
        let (a, b) = (x * count, y * count);
        let which = (b as u32 - y0) as usize * wide + (a as u32 - x0) as usize;
        // Where nothing is known, the sea.
        reliefs[which].as_ref().map_or(0.0, |r| r.sample(a.fract(), b.fract()))
    };
    (0..N * N)
        .into_par_iter()
        .map(|c| {
            let sum: f64 = (0..POINTS * POINTS)
                .map(|p| {
                    let (i, j) = (c % N * POINTS + p % POINTS, c / N * POINTS + p / POINTS);
                    height(x + at(i), y - at(j))
                })
                .sum();
            sum / (POINTS * POINTS) as f64
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Value at a cell and a level, without any limit.
    fn value(waves: &Waves, i: usize, level: usize) -> [f32; 4] {
        waves.values[level * N * N + N * N / 2 + i]
    }

    fn ridge(height: f64, half_width: f64, at: usize) -> Vec<f64> {
        (0..N * N)
            .map(|c| {
                let x = ((c % N) as f64 - at as f64) * WIDTH;
                height * half_width * half_width / (x * x + half_width * half_width)
            })
            .collect()
    }

    /// Queney's solution (1948), which holds for a very wide ridge under the same wind and stability at all heights.
    #[test]
    fn wide_ridge_makes_the_waves_of_theory() {
        let (u, n, h, a) = (10.0, 0.01, 100.0, 14_000.0);
        let air = |_| Upstream { wind: [u, 0.0], stability: n * n, density: 1.2 };
        // Filters that belong to real mountains hardly touch such long waves.
        let waves = Waves::over(&ridge(h, a, N / 2), air, 2e-6);
        let (mut worst, mut largest) = (0.0f64, 0.0f64);
        for level in [2, 5, 10, 15, 20] {
            for i in N / 2 - 30..N / 2 + 30 {
                let (x, z) = ((i as f64 - N as f64 / 2.0) * WIDTH, level as f64 * APART);
                let (sin, cos) = (n / u * z).sin_cos();
                let r = x * x + a * a;
                // Slope of the displacement, times the wind.
                let up = u * h * a * (-sin / r - 2.0 * x * (a * cos - x * sin) / (r * r));
                worst = worst.max((value(&waves, i, level)[2] as f64 - up).abs());
                largest = largest.max(up.abs());
            }
        }
        println!("largest climb {largest:.3} m/s, worst difference {worst:.3}");
        assert!(worst < 0.12 * largest);
    }

    /// Scorer (1949): stable air under less stable air holds waves of one length, that fits their heights.
    #[test]
    fn trapped_waves_have_the_length_of_theory() {
        let (u, low, high, depth) = (20.0, 0.016f64, 0.006f64, 3000.0);
        let air = move |z: f64| {
            let n = if z < depth { low } else { high };
            Upstream { wind: [u, 0.0], stability: n * n, density: 1.2 }
        };
        let expected = {
            // m1 / tan(m1 depth) = -m2, with m1 inside the lower layer and m2 the decay above.
            let gap = |k: f64| {
                let m1 = ((low / u).powi(2) - k * k).sqrt();
                let m2 = (k * k - (high / u).powi(2)).sqrt();
                m1 / (m1 * depth).tan() + m2
            };
            let (mut a, mut b) = (high / u * 1.001, low / u * 0.999);
            // The largest root: the function falls through zero only once here.
            for _ in 0..60 {
                let middle = (a + b) / 2.0;
                if gap(middle) > 0.0 { b = middle } else { a = middle }
            }
            TAU / a
        };
        let waves = Waves::over(&ridge(300.0, 1500.0, 60), air, 1e-4);
        // Count where the air starts to rise, between 25 and 110 km behind the ridge, at 1600 m.
        let up = |i: usize| value(&waves, i, 8)[2] as f64;
        let mut starts = Vec::new();
        for i in 60 + 33..60 + 146 {
            if up(i) < 0.0 && up(i + 1) >= 0.0 {
                starts.push(i as f64 + up(i) / (up(i) - up(i + 1)));
            }
        }
        let found = (starts.last().unwrap() - starts[0]) * WIDTH / (starts.len() - 1) as f64;
        println!("{} waves of {found:.0} m, theory {expected:.0} m", starts.len() - 1);
        assert!(starts.len() > 4 && (found / expected - 1.0).abs() < 0.03);
    }

    /// Clouds mark the crests: the air in them came from below, and stops climbing about there.
    #[test]
    fn smooth_clouds_stand_in_the_crests() {
        let weather = Weather {
            wind_from: 270.0,
            wind_speed: 16.0,
            wind_aloft: 26.0,
            mixed_to: 1300.0,
            moist_at: 4000.0,
            ..Weather::default()
        };
        let sounding = weather.sounding();
        let waves = Waves::over(&ridge(700.0, 3000.0, 80), |z| weather.upstream(&sounding, z), LOSS);
        let clouds = WaveClouds::new(&waves, &weather, &sounding).expect("no cloud");
        let mut sums = [0.0f64; 3];
        for (c, column) in clouds.columns.iter().enumerate().filter(|(_, column)| column[1] > 0.0) {
            let place = (
                clouds.corner.0 + ((c % clouds.side) as f64 + 0.5) * clouds.cell,
                clouds.corner.1 + ((c / clouds.side) as f64 + 0.5) * clouds.cell,
            );
            let moves = waves.at(place, column[0] as f64);
            assert!(moves[3] > 0.0);
            sums = [sums[0] + 1.0, sums[1] + moves[3] as f64, sums[2] + moves[2] as f64];
        }
        let strongest = waves.values.iter().map(|v| v[2]).fold(0.0, f32::max);
        let (above, climbs) = (sums[1] / sums[0], sums[2] / sums[0]);
        println!(
            "{:.1}% covered from {:.0} to {:.0} m, air {above:.0} m above its height climbs at {climbs:+.2} m/s, elsewhere up to {strongest:.1}",
            100.0 * sums[0] / clouds.columns.len() as f64,
            clouds.low,
            clouds.high
        );
        assert!((clouds.low..clouds.high).contains(&4300.0) && above > 100.0);
        assert!(climbs.abs() < 0.2 * strongest as f64);
    }

    /// Under an even wind, waves turn over when the mountain is higher than 0.85 times the wind divided by the
    /// frequency of the air (Miles and Huppert 1969). Linear theory, which does not steepen them, needs more.
    #[test]
    fn waves_break_behind_high_mountains_only() {
        let (u, n) = (10.0, 0.01);
        let air = |_| Upstream { wind: [u, 0.0], stability: n * n, density: 1.2 };
        let roughest = |steepness: f64| {
            let waves = Waves::over(&ridge(steepness * u / n, 10_000.0, N / 2), air, 2e-5);
            let rough = waves.rough.iter().copied().fold(0.0, f32::max);
            println!("height {steepness} times wind over frequency: up to {rough:.2} m^(2/3)/s");
            rough
        };
        assert_eq!(roughest(0.8), 0.0);
        assert!((0.1..0.6).contains(&roughest(2.0)));
    }

    /// Air is neither made nor lost.
    #[test]
    fn what_rises_comes_from_the_sides() {
        let air = |z: f64| Upstream { wind: [15.0 + z / 500.0, 0.0], stability: 1.4e-4, density: 1.2 };
        let waves = Waves::over(&ridge(200.0, 3000.0, N / 2), air, LOSS);
        let (mut worst, mut largest) = (0.0f64, 0.0f64);
        for level in 3..40 {
            for i in N / 2 - 40..N / 2 + 40 {
                let across =
                    (value(&waves, i + 1, level)[0] - value(&waves, i - 1, level)[0]) as f64 / (2.0 * WIDTH);
                let rises =
                    (value(&waves, i, level + 1)[2] - value(&waves, i, level - 1)[2]) as f64 / (2.0 * APART);
                worst = worst.max((across + rises).abs());
                largest = largest.max(rises.abs());
            }
        }
        println!("largest {largest:.2e}, worst {worst:.2e}");
        assert!(worst < 0.15 * largest);
    }
}
