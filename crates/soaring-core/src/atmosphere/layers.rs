//! Layers of cloud far above the thermals: altocumulus, altostratus and cirrus.
//!
//! Where they are, how thick, and how much of the sky they cover follows from how moist the air is at each height. The
//! rule was found by comparing the air of a weather service with what the radars and lidars of Cloudnet saw above five
//! stations, in 12,748 hours of the summer of 2025 (question 44 of docs/open-questions.md): what counts is how full of
//! water the air is compared with ice, at all heights alike.
//!
//! The country carries that moisture in cells of 2 km. What is finer is made up: puffs, fibres and holes come from a
//! picture that the wind carries along. Whoever needs to know where they are asks here, so the sun of the simulated
//! ground and that of the pictures go behind the same clouds.

use super::clouds::passes;
use super::weather::Weather;
use crate::geo::EQUATOR;
use rayon::prelude::*;
use std::f64::consts::PI;
use std::sync::{Arc, LazyLock};

/// How many layers there may be, one in each of these ranges of height, metres above the sea.
pub const SLOTS: usize = 4;
const RANGES: [(f64, f64); SLOTS] =
    [(2500.0, 4500.0), (4500.0, 6500.0), (6500.0, 9000.0), (9000.0, 12_500.0)];
/// The place of the sheets of low cloud (see `sheets.rs`) among what the wind carries: after these layers.
pub const LOW: usize = SLOTS;
pub(super) const CARRIED: usize = SLOTS + 1;
/// The first range whose clouds are fibres of falling ice. Lower ones are puffs of droplets, as down to -25 °C or so.
pub const ICE: usize = 2;
/// Cumulus rise a little above the thermals: other clouds are only looked for so much higher, metres.
const ABOVE_THERMALS: f64 = 500.0;
/// Part of the sky that clouds cover at one height where the air is full of water compared with ice, and how fast that
/// falls when it is not. Measured, see above.
const FULL_COVERS: f64 = 0.62;
const FALLS: f64 = 5.0;
/// Clouds so far above each other are where they are by chance, metres. Measured in the same way.
const APART: f64 = 1000.0;
/// Heights are looked at in such steps, metres.
const STEP: f64 = 100.0;
/// A layer ends where so much less of the sky is covered than in its middle.
const ENDS: f64 = 0.5;
/// Part of the light turned aside by a cloud that leaves its way so much that it no longer seems to come from the sun.
/// Estimated. The same number stands in clouds.gdshader.
const STRAIGHT: f32 = 0.6;
/// Part of its thickness over which a layer gets as dense as it is in its middle. Estimated.
const EDGE: f64 = 0.1;
/// Less than this part of the sky does not show.
pub const LEAST: f64 = 0.03;

/// Part of the sky that clouds cover at one height, for air that holds this part of the water it could hold beside ice.
pub fn cover(full: f64) -> f64 {
    FULL_COVERS * full.clamp(0.0, 1.0).powf(FALLS)
}

/// The same for all heights of a layer, given as the sum of what `adds` says of each.
fn altogether(most: f64, sum: f64) -> f64 {
    most.max(1.0 - (-sum).exp())
}

/// What a step so high, metres, adds, if clouds cover this part of the sky there.
fn adds(cover: f64, high: f64) -> f64 {
    -(1.0 - cover).ln() * high / APART
}

/// How thick a layer usually is that covers such a part of the sky, metres, and how full of water its air must be,
/// compared with ice. The thickness is estimated: from small fields to the clouds ahead of a front.
pub(super) fn wanted(cover: f64) -> (f64, f64) {
    let cover = cover.clamp(0.0, 1.0);
    let thick = 400.0 + 3600.0 * cover * cover;
    let each = if thick > APART { 1.0 - (1.0 - cover.min(0.999)).powf(APART / thick) } else { cover };
    (thick, (each / FULL_COVERS).powf(1.0 / FALLS).min(1.0))
}

/// One layer of cloud.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Layer {
    /// Lower side and top, metres above the sea.
    pub base: f64,
    pub top: f64,
    /// Part of the sky that it covers, from 0 to 1.
    pub cover: f64,
}

impl Layer {
    /// Where it is drawn, metres above the sea: seen from below, most of what shows is its lower part.
    pub fn height(&self) -> f64 {
        self.base + 0.25 * (self.top - self.base)
    }

    /// How it looks from a height: where the part above the eye and the part below it are drawn, metres above the sea, and
    /// how much of the layer each is. So one can fly through it, and never meets a flat sheet.
    pub fn around(&self, z: f64) -> [(f64, f64); 2] {
        let below = ((z - self.base) / (self.top - self.base).max(1.0)).clamp(0.0, 1.0);
        let above = self.height() + below * (self.top - self.height());
        let under = self.base + below * (self.height() - self.base);
        [(above, 1.0 - below), (under, below)]
    }

    /// How many times light is stopped on the way straight through its thickest parts. Estimated: common values are 5
    /// to 30 for clouds of droplets, and 0.3 to 3 for those of ice.
    pub fn depth(&self, slot: usize) -> f64 {
        let km = (self.top - self.base) / 1000.0;
        if slot < ICE { 4.0 + 8.0 * km } else { 0.4 + 0.5 * km }
    }

    /// The layer when a part of the change from this one to `other` is done, from 0 to 1. One that comes or goes stays
    /// where it is.
    pub(super) fn towards(&self, other: &Self, part: f64) -> Self {
        let [a, b] = if self.cover <= 0.0 {
            [other; 2]
        } else if other.cover <= 0.0 {
            [self; 2]
        } else {
            [self, other]
        };
        let mix = |a: f64, b: f64| a + (b - a) * part;
        Self { base: mix(a.base, b.base), top: mix(a.top, b.top), cover: mix(self.cover, other.cover) }
    }
}

impl Weather {
    /// The layers of cloud far above the thermals, one for each range of height. Those without any cover nothing.
    pub fn layers(&self) -> [Layer; SLOTS] {
        let mut layers = [Layer::default(); SLOTS];
        let from = RANGES[0].0.max(self.mixed_to + ABOVE_THERMALS);
        let mut covers = self.covers(from, RANGES[SLOTS - 1].1, STEP);
        // From the one that covers most to the least.
        for _ in 0..2 * SLOTS {
            let Some(middle) = (0..covers.len()).max_by(|a, b| covers[*a].total_cmp(&covers[*b])) else {
                break;
            };
            let most = covers[middle];
            if most < LEAST / 2.0 {
                break;
            }
            let (mut low, mut high) = (middle, middle);
            while low > 0 && covers[low - 1] >= ENDS * most {
                low -= 1;
            }
            while high + 1 < covers.len() && covers[high + 1] >= ENDS * most {
                high += 1;
            }
            let sum = covers[low..=high].iter().map(|c| adds(*c, STEP)).sum();
            let [base, top] = [low as f64 - 0.5, high as f64 + 0.5].map(|i| from + i * STEP);
            let found = Layer { base, top, cover: altogether(most, sum) };
            let at = 0.5 * (base + top);
            let slot = RANGES.iter().position(|r| at < r.1).unwrap_or(SLOTS - 1);
            if found.cover > layers[slot].cover.max(LEAST) {
                layers[slot] = found;
            }
            // Its fringes are no layers of their own.
            while low > 0 && covers[low - 1] <= covers[low] {
                low -= 1;
            }
            while high + 1 < covers.len() && covers[high + 1] <= covers[high] {
                high += 1;
            }
            covers[low..=high].fill(0.0);
        }
        layers
    }

    /// Part of the sunlight that these layers keep from the ground, on average, from 0 to 1.
    pub fn dims(&self) -> f64 {
        let layers = self.layers();
        1.0 - (0..SLOTS).map(|s| usual_light(s, &layers[s]) as f64).product::<f64>()
    }
}

/// Part of the sunlight that a layer lets through, on average.
fn usual_light(slot: usize, layer: &Layer) -> f32 {
    on_average(slot, layer, passes)
}

/// The average of what is left of the light, if `of` tells it for how many times a cloud stops it. 1 without the layer.
fn on_average(slot: usize, layer: &Layer, of: impl Fn(f32) -> f32) -> f32 {
    const PLACES: usize = 40;
    if layer.cover < LEAST {
        return 1.0;
    }
    let light = |i: usize| {
        let at = [i % PLACES, i / PLACES].map(|a| (a as f32 + 0.5) / PLACES as f32 * TURNS as f32);
        of(dense(slot, at, layer.cover as f32, 0.01) * layer.depth(slot) as f32)
    };
    (0..PLACES * PLACES).map(light).sum::<f32>() / (PLACES * PLACES) as f32
}

/// The layers at an instant, and where their shapes are.
#[derive(Clone, Debug)]
pub struct Layers {
    pub layers: [Layer; SLOTS],
    /// Along the wind of the start, for each: the shapes are drawn out that way. If they turned with the wind, everything
    /// far away would slide.
    along: [[f64; 2]; CARRIED],
    /// How far the wind has carried them since midnight, metres towards the east and the north.
    pub(super) gone: [[f64; 2]; CARRIED],
    /// How the country differs from the weather, at two times, and how far it is from the first to the second.
    moist: Option<([Arc<Moist>; 2], f32)>,
}

/// Metres that the picture covers across the wind, for each layer, and how many times more along it. All differ, so that no
/// layer has the holes of another one.
const WIDE: [(f64, f64); CARRIED] =
    [(26_000.0, 1.0), (33_000.0, 1.0), (37_000.0, 2.7), (45_000.0, 3.2), (29_000.0, 1.0)];

impl Layers {
    /// Those of a course at an hour, UTC.
    pub(super) fn new(layers: [Layer; SLOTS], along: [[f64; 2]; CARRIED], gone: [[f64; 2]; CARRIED]) -> Self {
        Self { layers, along, gone, moist: None }
    }

    /// The same where the country is moister or drier.
    pub fn over(self, moist: [Arc<Moist>; 2], part: f32) -> Self {
        Self { moist: Some((moist, part)), ..self }
    }

    /// The same where the country is moister or drier, as `other` knows it.
    pub fn like(self, other: &Self) -> Self {
        Self { moist: other.moist.clone(), ..self }
    }

    pub fn is_any(&self) -> bool {
        self.layers.iter().any(|l| l.cover > 0.0)
    }

    /// Where a place (see `geo::square`) is on the picture of the shapes of a layer. The picture goes round after 1, and what
    /// is made from it after `TURNS`.
    pub fn at(&self, slot: usize, (x, y): (f64, f64)) -> [f64; 2] {
        let ((wide, long), along, gone) = (WIDE[slot], self.along[slot], self.gone[slot]);
        // Metres on a map that keeps angles, where a metre of the world is longer far from the equator.
        let stretch = stretch(y);
        let [east, north] = [x * EQUATOR - gone[0] * stretch, (1.0 - y) * EQUATOR - gone[1] * stretch];
        [
            (east * along[0] + north * along[1]) / (wide * long) + 0.37 * slot as f64,
            (north * along[0] - east * along[1]) / wide + 0.61 * slot as f64,
        ]
    }

    /// Part of the sky that a layer covers around a place, from 0 to 1.
    pub fn cover(&self, slot: usize, place: (f64, f64)) -> f64 {
        let usual = self.layers[slot].cover;
        let Some(([a, b], part)) = &self.moist else { return usual };
        let more = a.look(place)[slot] * (1.0 - part) + b.look(place)[slot] * part;
        (usual + more as f64).clamp(0.0, 1.0)
    }

    /// How much light a layer stops at a place at a height, 1/m: 0 outside of it and in its gaps.
    pub fn stops(&self, slot: usize, place: (f64, f64), z: f64) -> f64 {
        let layer = &self.layers[slot];
        let thick = (layer.top - layer.base).max(1.0);
        // It gets denser from its edges inwards.
        let inside = ((z - layer.base).min(layer.top - z) / (EDGE * thick)).clamp(0.0, 1.0);
        let cover = self.cover(slot, place);
        if inside <= 0.0 || cover < LEAST {
            return 0.0;
        }
        let at = self.at(slot, place).map(|a| a.rem_euclid(TURNS) as f32);
        dense(slot, at, cover as f32, (100.0 / WIDE[slot].0) as f32) as f64 * layer.depth(slot) / thick
            * inside
    }

    /// Part of the sunlight that a layer lets through, on average: all of it, and what still comes straight from the sun,
    /// whose height has this sine.
    pub fn usual_light(&self, slot: usize, sun_up: f64) -> [f32; 2] {
        let layer = &self.layers[slot];
        let straight = |depth: f32| (-STRAIGHT * depth / sun_up.max(0.1) as f32).exp();
        [usual_light(slot, layer), on_average(slot, layer, straight)]
    }

    /// How the country differs from the weather, if it does.
    pub fn map(&self) -> Option<&Moist> {
        self.moist.as_ref().map(|([_, last], _)| &**last).filter(|m| !m.cells.is_empty())
    }

    /// Part of the sunlight that they let through to a height above the sea, metres: all of it, and what still comes
    /// straight from the sun. `sun` points towards it: east, north, up. Shapes smaller than `fine`, metres, are averaged.
    pub fn sunlight(&self, place: (f64, f64), z: f64, sun: [f64; 3], fine: f64) -> [f32; 2] {
        let mut left = [1.0; 2];
        for (slot, layer) in self.layers.iter().enumerate() {
            let (height, part) = layer.around(z)[0];
            let above = height - z;
            if part <= 0.0 || (layer.cover <= 0.0 && self.moist.is_none()) {
                continue;
            }
            // Where the light comes through, on a flat earth: less than 10 km wrong with the sun 6° high.
            let far = above / sun[2].max(0.1) * stretch(place.1) / EQUATOR;
            let there = (place.0 + sun[0] * far, place.1 - sun[1] * far);
            let cover = self.cover(slot, there);
            if cover < LEAST {
                continue;
            }
            let at = self.at(slot, there).map(|a| a.rem_euclid(TURNS) as f32);
            let depth = dense(slot, at, cover as f32, (fine / WIDE[slot].0) as f32)
                * (layer.depth(slot) * part) as f32;
            left[0] *= passes(depth);
            left[1] *= (-STRAIGHT * depth / sun[2].max(0.1) as f32).exp();
        }
        left
    }
}

/// How much longer a metre is on the map of `geo::square` than at the equator, at a place on it.
pub(super) fn stretch(y: f64) -> f64 {
    (PI * (1.0 - 2.0 * y)).cosh()
}

/// By how much more, or less, of the sky the layers cover in each column of the country than in the weather around.
#[derive(Clone, Debug, Default)]
pub struct Moist {
    /// Cells around the earth, the south-west one, and how many there are each way.
    pub around: f64,
    pub corner: [i64; 2],
    pub n: usize,
    /// Row by row from the south-west. Empty if it is the same everywhere.
    pub cells: Vec<[f32; SLOTS]>,
}

impl Moist {
    /// At a place (see `geo::square`), between the cells around it. Outside, it is as at the nearest side.
    pub fn look(&self, (x, y): (f64, f64)) -> [f32; SLOTS] {
        let at = [x * self.around - self.corner[0] as f64, (1.0 - y) * self.around - self.corner[1] as f64];
        let [x, y] = at.map(|a| a - 0.5);
        if self.cells.is_empty() {
            return [0.0; SLOTS];
        }
        let [x, y] = [x, y].map(|a| a.clamp(0.0, self.n as f64 - 1.001));
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract() as f32, y.fract() as f32);
        let of = |i: usize, j: usize| self.cells[j * self.n + i];
        let (a, b, c, d) = (of(i, j), of(i + 1, j), of(i, j + 1), of(i + 1, j + 1));
        std::array::from_fn(|s| {
            (a[s] * (1.0 - fx) + b[s] * fx) * (1.0 - fy) + (c[s] * (1.0 - fx) + d[s] * fx) * fy
        })
    }

    /// From how much of the sky each column covers by itself, row by row from the south-west: what it has more than most,
    /// less and less towards the sides, where the air is that of the weather.
    pub(super) fn from(around: f64, corner: [i64; 2], n: usize, own: &[[f32; SLOTS]]) -> Self {
        const RIM: f32 = 0.15;
        let usual: [f32; SLOTS] = std::array::from_fn(|s| {
            let mut all: Vec<f32> = own.iter().map(|c| c[s]).collect();
            let middle = all.len() / 2;
            *all.select_nth_unstable_by(middle, f32::total_cmp).1
        });
        let cells = own.iter().enumerate().map(|(c, own)| {
            let side = [c % n, c / n].map(|a| a.min(n - 1 - a) as f32 / (RIM * n as f32));
            let inside = side[0].min(side[1]).min(1.0);
            std::array::from_fn(|s| (own[s] - usual[s]) * inside)
        });
        Self::of(around, corner, n, cells.collect())
    }

    /// From the same, what each column has more than the `usual` weather, also at the sides: it is another one there.
    pub(super) fn besides(
        around: f64,
        corner: [i64; 2],
        n: usize,
        own: &[[f32; SLOTS]],
        usual: [f32; SLOTS],
    ) -> Self {
        Self::of(
            around,
            corner,
            n,
            own.iter().map(|own| std::array::from_fn(|s| own[s] - usual[s])).collect(),
        )
    }

    fn of(around: f64, corner: [i64; 2], n: usize, cells: Vec<[f32; SLOTS]>) -> Self {
        let any = cells.as_flattened().iter().any(|c| c.abs() > 0.005);
        Self { around, corner, n, cells: if any { cells } else { Vec::new() } }
    }
}

/// Between which heights the moisture of a slot is looked at, metres: those of its layer, or the middle of its range.
pub(super) fn extent(slot: usize, layer: &Layer) -> (f64, f64) {
    if layer.cover > 0.0 {
        return (layer.base, layer.top);
    }
    let middle = 0.5 * (RANGES[slot].0 + RANGES[slot].1);
    (middle - 250.0, middle + 250.0)
}

/// Part of the sky that a layer between two heights, metres, covers, whose air is so `full` of water compared with ice.
pub(super) fn covered(full: f64, (base, top): (f64, f64)) -> f64 {
    let each = cover(full);
    altogether(each, adds(each, top - base))
}

/// About the middle of the air where weather moves, metres.
pub(super) const MIDDLE: f64 = 5000.0;

/// Middle of the range of a slot, metres, or of the heights where sheets of low cloud are. The wind there carries its
/// shapes.
pub(super) fn middle(slot: usize) -> f64 {
    RANGES.get(slot).map_or(1300.0, |(from, to)| 0.5 * (from + to))
}

// The made-up shapes

/// Points along the side of the picture.
pub const SIDE: usize = 256;

/// The picture that all shapes are drawn from. In it, every number from 0 to 1 is as common as any other. Red: which places
/// get clouds of ice first; green: the same for those of droplets; blue: puffs; alpha: fibres.
pub struct Shapes {
    /// The picture, then the same half as large, down to a single point.
    levels: Vec<Vec<[f32; 4]>>,
}

static SHAPES: LazyLock<Shapes> = LazyLock::new(Shapes::new);

/// The picture for the graphics card, four bytes for each point.
pub fn picture() -> Vec<u8> {
    SHAPES.levels[0].iter().flatten().map(|v| (v * 255.0).round() as u8).collect()
}

/// A number from 0 to 1 that seems to be chance, always the same for the same place and seed.
fn chance(x: i64, y: i64, seed: u64) -> f64 {
    let mut a =
        (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    a ^= seed.wrapping_mul(0x1656_67B1_9E37_79F9);
    // The end of splitmix64 (Steele and others 2014).
    a = (a ^ (a >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    a = (a ^ (a >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (a ^ (a >> 31)) as f64 / u64::MAX as f64
}

/// Smooth noise with so many bumps along the side of the picture (Perlin 2002, ACM Trans. Graph. 21). It goes round.
pub(super) fn noise(at: [f64; 2], many: i64, seed: u64) -> f64 {
    let [x, y] = at.map(|a| a * many as f64);
    let (i, j) = (x.floor(), y.floor());
    let (fx, fy) = (x - i, y - j);
    let corner = |di: i64, dj: i64| {
        let turn =
            2.0 * PI * chance((i as i64 + di).rem_euclid(many), (j as i64 + dj).rem_euclid(many), seed);
        turn.cos() * (fx - di as f64) + turn.sin() * (fy - dj as f64)
    };
    let ease = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(fx), ease(fy));
    let row = |dj: i64| corner(0, dj) * (1.0 - u) + corner(1, dj) * u;
    row(0) * (1.0 - v) + row(1) * v
}

/// How far a place is from the middle of the nearest of so many times so many cells of uneven shapes, in cells.
fn from_middle(at: [f64; 2], many: i64, seed: u64) -> f64 {
    let [x, y] = at.map(|a| a * many as f64);
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    let mut nearest = f64::MAX;
    for (di, dj) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))) {
        let cell = [(i + di).rem_euclid(many), (j + dj).rem_euclid(many)];
        let [a, b] = [0, 1].map(|k| 0.1 + 0.8 * chance(cell[0], cell[1], seed + k));
        nearest = nearest.min((x - (i + di) as f64 - a).hypot(y - (j + dj) as f64 - b));
    }
    nearest
}

impl Shapes {
    fn new() -> Self {
        // The widest bumps along the side, how far places are pushed aside, and in how many sizes. Fibres have fewer, to
        // be smooth.
        let rough = |at: [f64; 2], many: i64, aside: f64, sizes: u32, seed: u64| {
            let at = [0, 1].map(|k| at[k as usize] + aside * noise(at, many, seed + 100 + k));
            (0..sizes).map(|s| noise(at, many << s, seed + s as u64) * 0.5f64.powi(s as i32)).sum::<f64>()
        };
        let kinds: [Box<dyn Fn([f64; 2]) -> f64>; 4] = [
            Box::new(move |at| rough(at, 3, 0.22, 5, 3)),
            Box::new(move |at| rough(at, 4, 0.12, 5, 5)),
            Box::new(|at| {
                let at = [0, 1].map(|k| at[k as usize] + 0.03 * noise(at, 9, 70 + k));
                -from_middle(at, 18, 7)
            }),
            Box::new(move |at| rough(at, 8, 0.0, 3, 9)),
        ];
        let mut first = vec![[0.0f32; 4]; SIDE * SIDE];
        for (k, kind) in kinds.iter().enumerate() {
            let of = |c: usize| kind([c % SIDE, c / SIDE].map(|a| (a as f64 + 0.5) / SIDE as f64));
            let mut order: Vec<(f64, usize)> = (0..SIDE * SIDE).map(|c| (of(c), c)).collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (rank, (_, c)) in order.iter().enumerate() {
                first[*c][k] = (rank as f32 + 0.5) / (SIDE * SIDE) as f32;
            }
        }
        let mut levels = vec![first];
        while levels.last().unwrap().len() > 1 {
            let last = levels.last().unwrap();
            let side = last.len().isqrt();
            let half = |c: usize| {
                let (i, j) = (2 * (c % (side / 2)), 2 * (c / (side / 2)));
                let of = |i: usize, j: usize| last[j * side + i];
                let four = [of(i, j), of(i + 1, j), of(i, j + 1), of(i + 1, j + 1)];
                std::array::from_fn(|k| four.iter().map(|v| v[k]).sum::<f32>() / 4.0)
            };
            levels.push((0..last.len() / 4).map(half).collect());
        }
        Self { levels }
    }

    /// The picture at a place, between its points, where things smaller than `fine` are averaged. Made so many `times`
    /// smaller.
    fn look(&self, at: [f32; 2], times: [f32; 2], fine: f32) -> [f32; 4] {
        let detail = (fine * times[0].max(times[1]) * SIDE as f32).max(1.0).log2().min(8.0);
        let (level, part) = (detail as usize, detail.fract());
        let at = [at[0] * times[0], at[1] * times[1]];
        let a = self.point(level, at);
        if part < 0.02 {
            return a;
        }
        let b = self.point((level + 1).min(self.levels.len() - 1), at);
        std::array::from_fn(|k| a[k] + (b[k] - a[k]) * part)
    }

    fn point(&self, level: usize, at: [f32; 2]) -> [f32; 4] {
        let (points, side) = (&self.levels[level], SIDE >> level);
        let [x, y] = at.map(|a| (a - a.floor()) * side as f32 + side as f32 - 0.5);
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let of = |i: usize, j: usize| points[j % side * side + i % side];
        let (a, b, c, d) = (of(i, j), of(i + 1, j), of(i, j + 1), of(i + 1, j + 1));
        std::array::from_fn(|k| {
            (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy
        })
    }
}

/// After so many pictures, everything comes back.
pub const TURNS: f64 = 5.0;

/// The same shapes would stand in rows, one picture after the other. So places are pushed aside, less in one picture than in
/// the next, and there are more clouds in some than in others.
fn strewn(at: [f32; 2], cover: f32) -> ([f32; 2], f32) {
    let (at, more) = moved(at);
    (at, cover + more * cover.min(1.0 - cover))
}

/// Where a place is moved to, and how much more cloud there is, from -0.5 to 0.5.
fn moved(at: [f32; 2]) -> ([f32; 2], f32) {
    const ASIDE: f32 = 0.6;
    let whole = at.map(|a| a / TURNS as f32);
    let [a, b] = [3, 4].map(|level| SHAPES.point(level, whole));
    let [east, north, more] = [0, 1, 3].map(|k| 0.5 * (a[k] + b[k]) - 0.5);
    ([at[0] + ASIDE * east, at[1] + ASIDE * north], more)
}

/// How dense a layer is at a place on the picture, from 0 to 1, if it covers such a part of the sky. The same is worked out
/// in clouds.gdshader: change both.
pub fn dense(slot: usize, at: [f32; 2], cover: f32, fine: f32) -> f32 {
    let (at, cover) = strewn(at, cover);
    if slot < ICE { puffs(at, cover, fine) } else { fibres(at, cover, fine) }
}

fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}

fn step(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn puffs(at: [f32; 2], cover: f32, fine: f32) -> f32 {
    let look = |at: [f32; 2], times: f32| SHAPES.look(at, [times; 2], fine);
    let seen = look(at, 1.0);
    let field = step(0.0, 0.5, seen[1] - mix(0.66, -0.3, cover));
    if field <= 0.0 {
        return 0.0;
    }
    // Neither in straight rows nor all of the same size.
    let there = [at[0] + 0.02 * (seen[0] - 0.5), at[1] + 0.02 * (seen[1] - 0.5)];
    let round = mix(look(there, 7.0)[2], look(there, 4.0)[2], step(0.35, 0.65, seen[0]));
    let rough = look(there, 23.0);
    let puff = 0.44 * round + 0.26 * look([there[1], there[0]], 9.0)[1] + 0.17 * rough[0] + 0.13 * rough[1];
    let least = 1.0 - field * mix(0.8, 1.3, cover * cover);
    step(0.0, 0.75, puff - least)
}

/// How dense a sheet of low cloud is at a place on the picture, from 0 to 1, if it covers such a part of the sky: lumps one
/// or two kilometres wide, with gaps between them, or a whole sheet with holes. Then how thick it is there, from 0 to 1: the
/// thin places are near the gaps, or where gaps would come. The same is worked out in fog_map.gdshaderinc: change both.
pub fn lumps(at: [f32; 2], cover: f32, fine: f32) -> [f32; 2] {
    /// How soft the sides of lumps are.
    const SOFT: f32 = 0.24;
    /// How ragged their outline is where they are few, and in a closed sheet. By eye: with 0.07 everywhere, few of them looked
    /// like pebbles from above, and with 0.18, closed sheets looked like torn paper.
    const RAGGED: [f32; 2] = [0.3, 0.06];
    if cover > LUMPED {
        return [1.0; 2];
    }
    let [most, more] = lumpy(at, fine);
    let cover = cover + more * cover.min(1.0 - cover);
    let ragged = mix(RAGGED[0], RAGGED[1], step(0.3, 0.9, cover));
    let field = most + 0.035 + ragged * (SHAPES.look(at, [17.0; 2], fine)[0] - 0.5);
    // The sum of two numbers that are each as often low as high.
    let least = if cover < 0.5 { 1.0 - (0.5 * cover).sqrt() } else { (0.5 * (1.0 - cover)).sqrt() };
    let lower = least - SOFT * (0.1 + 0.9 * cover.powi(12));
    [step(lower, lower + SOFT, field), step(0.2, 0.8, field)]
}

/// Fog that covers more than this has no lumps, and sheets of the weather never cover more: grey skies have lumps too.
pub const LUMPED: f32 = 0.98;

/// What makes such lumps, but for their smallest shapes, and how much more cloud there is: see `moved`.
fn lumpy(at: [f32; 2], fine: f32) -> [f32; 2] {
    let (at, more) = moved(at);
    let seen = SHAPES.look(at, [1.0; 2], fine);
    [0.4 * (seen[1] + seen[2]) + 0.13 * SHAPES.look(at, [5.0; 2], fine)[0], more]
}

/// Points along the side of the picture of lumps, which goes `TURNS` times as far as that of the shapes.
pub const LUMPS_SIDE: usize = 2048;

/// `lumpy` for each point, row by row, for the graphics card: working it out there would take five looks each time.
pub fn picture_of_lumps() -> Vec<[f32; 2]> {
    let point = |i: usize| {
        let at = [i % LUMPS_SIDE, i / LUMPS_SIDE];
        lumpy(at.map(|a| (a as f32 + 0.5) / LUMPS_SIDE as f32 * TURNS as f32), 0.0)
    };
    (0..LUMPS_SIDE * LUMPS_SIDE).into_par_iter().map(point).collect()
}

/// How far fibres are pushed aside: they bend where the wind changes on their way down.
fn pushed(at: [f32; 2]) -> f32 {
    let of = |times: f32| {
        // Smooth enough never to fold over.
        let [a, b] = [3, 4].map(|level| SHAPES.point(level, [at[0] * times, at[1] * times.min(2.0)])[1]);
        0.5 * (a + b) - 0.5
    };
    0.12 * of(1.0) + 0.03 * of(3.0)
}

fn fibres(at: [f32; 2], cover: f32, fine: f32) -> f32 {
    let seen = SHAPES.look(at, [1.0; 2], fine);
    let there = [at[0], at[1] + pushed(at)];
    let fibre =
        0.6 * SHAPES.look(there, [2.0, 4.0], fine)[3] + 0.4 * SHAPES.look(there, [4.0, 15.0], fine)[3];
    let veiled = step(0.0, 0.8, seen[0] + 0.25 * (fibre - 0.5) - mix(0.75, -0.35, cover));
    // Some places are smooth veils, others mostly gaps between fibres.
    let [a, b] = [3, 4].map(|level| SHAPES.point(level, [at[0] * 3.0, at[1] * 2.0])[1]);
    let smooth = step(0.35, 0.9, veiled + 0.6 * (0.5 * (a + b) - 0.5));
    veiled * mix(step(0.3, 0.95, fibre), 0.45 + 0.4 * fibre, smooth)
}

#[cfg(test)]
mod tests {
    use super::super::course::Course;
    use super::super::real_day::{Level, Profile};
    use super::*;

    /// Air at rest whose moisture is told at some heights.
    fn air(moist: &[(f64, f64)]) -> Weather {
        let usual = Weather::default();
        let sounding = usual.sounding();
        let level = |&(height, full): &(f64, f64)| {
            let (pressure, kelvin) = sounding.at(height);
            let over = super::super::vapour::saturation_over_ice(kelvin, pressure)
                / super::super::vapour::saturation(kelvin, pressure);
            let humidity = if kelvin < 273.15 { full * over } else { full };
            Level { height, wind: [10.0, 0.0], potential: usual.potential(height), humidity }
        };
        Weather { profile: Some(Profile(moist.iter().map(level).collect())), ..usual }
    }

    #[test]
    fn layers_are_where_the_air_is_moist() {
        let day = air(&[
            (200.0, 0.6),
            (4800.0, 0.2),
            (5200.0, 0.9),
            (5800.0, 0.9),
            (6200.0, 0.2),
            (9500.0, 0.2),
            (10_000.0, 0.8),
            (10_500.0, 0.2),
        ]);
        let layers = day.layers();
        println!("{layers:.2?}");
        assert!(layers[0].cover == 0.0 && layers[2].cover == 0.0);
        assert!((5000.0..5300.0).contains(&layers[1].base) && (5700.0..6000.0).contains(&layers[1].top));
        // What the stations saw in such air at one height: 37%, and 20%.
        assert!((0.3..0.45).contains(&layers[1].cover) && (0.15..0.25).contains(&layers[3].cover));
        // Dry air has none.
        assert!(air(&[(200.0, 0.4), (12_000.0, 0.3)]).layers().iter().all(|l| l.cover == 0.0));
    }

    #[test]
    fn the_chosen_cover_is_what_comes_out() {
        for cover in [0.1, 0.2, 0.3, 0.5, 0.8, 1.0] {
            let day = Weather { middle: cover, high: cover, ..Weather::default() };
            let layers = day.layers();
            let found = layers.map(|l| l.cover);
            println!("{cover}: {found:.2?}, dims {:.2}", day.dims());
            let of = |slots: [usize; 2]| slots.map(|s| found[s]).into_iter().fold(0.0, f64::max);
            for found in [of([0, 1]), of([2, 3])] {
                assert!((found - cover).abs() < 0.05 + 0.1 * cover, "{found}");
            }
            assert_eq!(found.iter().filter(|c| **c > 0.0).count(), 2);
        }
    }

    /// Thinner clouds than that would escape eyes and lidars: they stop less than a tenth of the light.
    const SHOWS: f32 = 0.05;

    /// Some cloud shows on as much of the sky as is said, and the more there is, the darker it gets.
    #[test]
    fn shapes_cover_what_they_should() {
        for slot in [0, ICE] {
            let mut last = 0.0;
            for cover in [0.1, 0.3, 0.5, 0.7, 0.9, 1.0] {
                let all = (0..400 * 400).map(|i| [i % 400, i / 400].map(|a| (a as f32 + 0.5) / 80.0));
                let dense: Vec<f32> = all.map(|at| dense(slot, at, cover, 0.0)).collect();
                let shows = dense.iter().filter(|d| **d > SHOWS).count() as f32 / dense.len() as f32;
                let mean = dense.iter().sum::<f32>() / dense.len() as f32;
                println!("{slot}: {cover} covers {shows:.2}, {mean:.2} on average");
                assert!((shows - cover).abs() < 0.08 && mean > last);
                last = mean;
            }
        }
    }

    /// The same for sheets of low cloud.
    #[test]
    fn lumps_cover_what_they_should() {
        let mut ok = true;
        for cover in [0.1, 0.3, 0.5, 0.7, 0.9, 1.0] {
            let all = (0..400 * 400).map(|i| [i % 400, i / 400].map(|a| (a as f32 + 0.5) / 80.0));
            let dense: Vec<f32> = all.map(|at| lumps(at, cover, 0.0)[0]).collect();
            let shows = dense.iter().filter(|d| **d > SHOWS).count() as f32 / dense.len() as f32;
            let mean = dense.iter().sum::<f32>() / dense.len() as f32;
            println!("{cover} covers {shows:.2}, {mean:.2} on average");
            ok &= (shows - cover).abs() < 0.08 && mean > 0.1 * cover;
        }
        assert!(ok);
    }

    /// The shade of a patch lasts as long as real patches take to pass: 14 minutes in the middle case, and between 5 and 40
    /// for the middle half (question 44).
    #[test]
    fn patches_pass_like_real_ones() {
        let day = Weather { middle: 0.3, high: 0.4, wind_speed: 6.0, wind_aloft: 12.0, ..Weather::default() };
        let course = Course::from(day);
        // Looked at as the real ones were: holes of less than 5 minutes don't end a patch, and those of less than 2 don't
        // count.
        const STEPS: usize = 6;
        let mut passing = Vec::new();
        for place in 0..100 {
            let place = (0.51 + 1e-4 * place as f64, 0.36 + 3e-5 * place as f64);
            let (mut from, mut last) = (None, 0);
            for step in 0..9 * 60 * STEPS {
                let layers = course.layers(9.0 + step as f64 / (60 * STEPS) as f64);
                let there = (0..SLOTS).any(|s| {
                    let at = layers.at(s, place).map(|a| a.rem_euclid(TURNS) as f32);
                    layers.layers[s].cover > 0.0 && dense(s, at, layers.layers[s].cover as f32, 0.0) > SHOWS
                });
                if there {
                    from = from.or(Some(step));
                    last = step;
                } else if let Some(began) = from.filter(|_| step - last >= 5 * STEPS) {
                    passing.push((last + 1 - began) / STEPS);
                    from = None;
                }
            }
        }
        passing.retain(|p| *p >= 2);
        passing.sort_unstable();
        let of = |part: f64| passing[(part * passing.len() as f64) as usize];
        let found = [0.25, 0.5, 0.75].map(of);
        println!("{found:?} minutes, {} patches", passing.len());
        assert!((4..14).contains(&found[0]) && (10..30).contains(&found[1]) && (28..70).contains(&found[2]));
    }

    /// A glider climbs through a closed layer: the light grows without a jump, and what is drawn stays away from the eye.
    #[test]
    fn one_can_fly_through() {
        let layers = Course::from(Weather { middle: 1.0, ..Weather::default() }).layers(12.0);
        let slot = layers.layers.iter().position(|l| l.cover > 0.0).unwrap();
        let (layer, place, sun) = (layers.layers[slot], (0.51, 0.36), [0.0, 0.0, 1.0]);
        let from = layers.sunlight(place, 0.0, sun, 100.0);
        let (mut before, mut stopped) = (from, 0.0);
        let mut z = layer.base - 500.0;
        while z < layer.top + 500.0 {
            let now = layers.sunlight(place, z, sun, 100.0);
            assert!((0..2).all(|i| (now[i] - before[i]).abs() < 0.05), "from {before:?} to {now:?} at {z} m");
            let [(above, more), (under, less)] = layer.around(z);
            assert!(above >= z || more == 0.0 && z >= layer.top, "drawn at {above} m, seen from {z} m");
            assert!(under <= z || less == 0.0 && z <= layer.base, "drawn at {under} m, seen from {z} m");
            assert!((more + less - 1.0).abs() < 1e-9);
            stopped += layers.stops(slot, place, z) * 5.0;
            (before, z) = (now, z + 5.0);
        }
        assert!(from[0] < 0.5 && before == [1.0; 2]);
        // What the mist stops on the way is what the whole layer does there, but for its edges.
        let whole = layer.depth(slot);
        assert!(stopped > 0.3 * whole && stopped < whole, "{stopped} of {whole}");
    }

    #[test]
    fn the_sun_comes_through_from_its_side() {
        let layers = Course::from(Weather { middle: 0.4, ..Weather::default() }).layers(12.0);
        let slot = layers.layers.iter().position(|l| l.cover > 0.0).unwrap();
        let place = (0.51, 0.36);
        let light = |sun| layers.sunlight(place, 0.0, sun, 0.0)[0];
        // With the sun due south at 45°, what is right above a place as far south as the layer is high.
        let up = layers.sunlight(
            (place.0, place.1 + layers.layers[slot].height() * stretch(place.1) / EQUATOR),
            0.0,
            [0.0, 0.0, 1.0],
            0.0,
        )[0];
        let half = 0.5f64.sqrt();
        assert!((light([0.0, -half, half]) - up).abs() < 0.01);
        // Above it, the sun always shines.
        assert_eq!(layers.sunlight(place, 9000.0, [0.0, 0.0, 1.0], 0.0), [1.0; 2]);
    }
}
