//! How woods and buildings disturb the wind close to the ground.
//!
//! The simulated air has cells of tens of metres: it knows that woods slow it down, but no hedge, clearing or
//! house. Around a glider that comes low, this works out the wind of the lowest 120 m again on a grid of 5 m,
//! through every tree and building of the map. The flow is followed from one slice across the wind to the next: what
//! stands in it brakes it, eddies bring down fresh wind from above, and air that slows down is pushed up. Those
//! eddies are born where the wind changes quickly with height, such as above the lee of a row of trees, drift with
//! it and die out (the usual one-equation model: Prandtl's mixing length, and their energy).
//!
//! Only the difference with the surroundings is kept, because the simulated air already holds the rest.
//!
//! Left out: the pressure, so that the wind feels an obstacle only when it reaches it, and doesn't turn back right
//! behind it; and the warmth of the ground, which on a sunny day blurs shelters sooner.

use crate::geo::{Frame, Geodetic};
use crate::scenery::{SCENERY_ZOOM, Scenery};
use crate::tileset::Tileset;
use crate::{geo, geo::TileId};
use glam::DVec3;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

/// Cells along the wind, across it and upwards, and the width of one, metres.
const LONG: usize = 240;
const WIDE: usize = 120;
const TALL: usize = 21;
const STEP: f64 = 5.0;
/// The place asked for is this far down the wind from where the grid begins, metres. Woods further up the wind are
/// those of the first slice.
const BEFORE: f64 = 700.0;
/// Thickness of the lowest cells, and how much thicker each one is than the one below.
const LOWEST: f64 = 1.0;
const GROWS: f64 = 1.15;
/// Drag coefficient times the area of leaves and branches in each cubic metre, 1/m: 0.2 (Katul and others 2004), and
/// one square metre. A row 8 m deep then holds back the wind as a fence with 55% of holes.
const LEAVES: f64 = 0.2;
/// The same for walls, which let nothing through: estimated, so that hardly any wind is left behind a house.
const WALLS: f64 = 0.5;
/// Roughness of the ground between them, metres: grass and bushes.
const GROUND: f64 = 0.04;
/// Von Kármán's constant, and the longest mixing length, metres (Blackadar 1962).
const KARMAN: f64 = 0.4;
const LONGEST: f64 = 30.0;
/// Eddies in the lee of something are no larger than it allows, over about this many times its height. Chosen to
/// shelter as far as measured (see the test).
const LEE: f64 = 10.0;
/// Energy of eddies near even ground, compared with the square of the friction velocity: 1 / 0.3, as usual.
const ENERGY: f64 = 3.33;
/// What the simulated air resolves, metres: averages are taken over it.
const SURROUNDINGS: f64 = 224.0;
/// Pressure spreads the push of an obstacle over about this distance along the wind, metres.
const SPREAD: f64 = 30.0;

/// What stands in one cell: part of it covered by trees and by buildings, and their mean height, metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stand {
    trees: f32,
    tree_height: f32,
    walls: f32,
    wall_height: f32,
}

/// Heights of the bottom of each cell, and of the top of the last.
fn faces() -> [f64; TALL + 1] {
    std::array::from_fn(|k| LOWEST * (GROWS.powi(k as i32) - 1.0) / (GROWS - 1.0))
}

/// The wind through what stands there, compared with that at the top: along the wind, upwards, and the energy of
/// eddies. `stands` holds rows across the wind, each `wide` long, one after the other down the wind.
fn flow(stands: &[Stand], wide: usize) -> Vec<[f32; 3]> {
    let z = faces();
    let middle: [f64; TALL] = std::array::from_fn(|k| (z[k] + z[k + 1]) / 2.0);
    let thick: [f64; TALL] = std::array::from_fn(|k| z[k + 1] - z[k]);
    let top = (z[TALL] / GROUND).ln();
    let friction = KARMAN / top;
    let start: [f64; TALL] = std::array::from_fn(|k| (middle[k] / GROUND).ln().max(0.1) / top);
    // Rows of levels.
    let mut u: Vec<f64> = (0..wide * TALL).map(|a| start[a % TALL]).collect();
    let mut e = vec![ENERGY * friction * friction; wide * TALL];
    let mut result = Vec::with_capacity(stands.len() * TALL);
    let mix = 1.0 / ENERGY.sqrt();
    let fade = ENERGY.powf(-1.5);
    let mut mixing = vec![0.0; wide * TALL];
    let mut lines = Lines::new(wide.max(TALL));
    let first_ground = (middle[0] / GROUND).ln();
    // Height of what stands up the wind, metres, and which part of the wind it has stopped.
    let mut lees = vec![[0.0f64; 2]; wide];
    for stand in stands.chunks_exact(wide) {
        let before = u.clone();
        for (j, here) in stand.iter().enumerate() {
            let row = j * TALL..(j + 1) * TALL;
            let (u, e, mixing) = (&mut u[row.clone()], &mut e[row.clone()], &mut mixing[row]);
            let [tall, stopped] = &mut lees[j];
            let left = |drag: f64| (-2.0 * drag * STEP).exp();
            *stopped *= (-STEP / (LEE * tall.max(1.0))).exp();
            for (drag, height) in [
                (LEAVES * here.trees as f64, here.tree_height),
                (WALLS * here.walls as f64, here.wall_height),
            ] {
                if drag > 0.0 {
                    let more = 1.0 - left(drag);
                    *tall += (height as f64 - *tall) * more.max(1.0 - *stopped);
                    *stopped += (1.0 - *stopped) * more;
                }
            }
            // Height of the canopy that eddies feel.
            let canopy = *tall * *stopped;
            let length = |z: f64| {
                let free = KARMAN * (z - 0.7 * canopy).max(z.min(0.3 * canopy));
                free / (1.0 + free / LONGEST)
            };
            let drag = |k: usize| {
                let part = |height: f32| ((height as f64 - z[k]) / thick[k]).clamp(0.0, 1.0);
                LEAVES * here.trees as f64 * part(here.tree_height)
                    + WALLS * here.walls as f64 * part(here.wall_height)
            };
            for k in 0..TALL {
                mixing[k] = mix * length(middle[k]) * e[k].sqrt();
            }
            let between = |k: usize| (mixing[k] + mixing[k + 1]) / 2.0 / (middle[k + 1] - middle[k]);
            // The wind.
            let stress = (KARMAN / first_ground).powi(2);
            for k in 0..TALL {
                let speed = u[k].max(0.03);
                let mut own = speed / STEP + drag(k) * speed;
                let mut known = speed / STEP * u[k];
                let (mut below, mut above) = (0.0, 0.0);
                if k == 0 {
                    own += stress * speed / thick[0];
                } else {
                    below = between(k - 1) / thick[k];
                }
                if k + 1 < TALL {
                    above = between(k) / thick[k];
                } else {
                    let up = mixing[k] / (z[TALL] - middle[k]) / thick[k];
                    own += up;
                    known += up;
                }
                lines.set(k, -below, own + below + above, -above, known);
            }
            lines.solve(TALL, |k, value| u[k] = value.max(0.0));
            // Their eddies.
            for k in 0..TALL {
                let speed = u[k].max(0.03);
                let slope = match k {
                    0 => (u[1] - u[0]) / (middle[1] - middle[0]),
                    _ if k + 1 == TALL => (1.0 - u[k - 1]) / (z[TALL] - middle[k - 1]),
                    _ => (u[k + 1] - u[k - 1]) / (middle[k + 1] - middle[k - 1]),
                };
                // Close to even ground, the wind follows the logarithm of height, not a straight line.
                let slope = if k == 0 { u[0] / (middle[0] * first_ground) } else { slope };
                let born = mixing[k] * slope * slope;
                // Leaves also break up eddies: the drag that a change of the wind meets, in all directions.
                let dies = fade * e[k].sqrt() / length(middle[k]) + 8.0 / 3.0 * drag(k) * u[k];
                let below = if k > 0 { between(k - 1) / thick[k] } else { 0.0 };
                let above = if k + 1 < TALL { between(k) / thick[k] } else { 0.0 };
                let own = speed / STEP + dies + below + above;
                lines.set(k, -below, own, -above, speed / STEP * e[k] + born);
            }
            lines.solve(TALL, |k, value| e[k] = value.max(1e-6));
        }
        // Eddies also mix sideways.
        for field in [&mut u, &mut e] {
            for k in 0..TALL {
                for j in 0..wide {
                    let at = |j: usize| j * TALL + k;
                    let to = |other: usize| (mixing[at(j)] + mixing[at(other)]) / 2.0 / (STEP * STEP);
                    let speed = before[at(j)].max(0.03) / STEP;
                    let left = if j > 0 { to(j - 1) } else { 0.0 };
                    let right = if j + 1 < wide { to(j + 1) } else { 0.0 };
                    lines.set(j, -left, speed + left + right, -right, speed * field[at(j)]);
                }
                lines.solve(wide, |j, value| field[j * TALL + k] = value);
            }
        }
        for j in 0..wide {
            let mut up = 0.0;
            for (k, thick) in thick.iter().enumerate() {
                let a = j * TALL + k;
                // Air that slows down has to go somewhere.
                let more = -(u[a] - before[a]) / STEP * thick;
                result.push([u[a] as f32, (up + more / 2.0) as f32, e[a] as f32]);
                up += more;
            }
        }
    }
    result
}

/// Solves equations that tie each unknown to the ones before and after it (Thomas).
struct Lines {
    after: Vec<f64>,
    known: Vec<f64>,
}

impl Lines {
    fn new(most: usize) -> Self {
        Self { after: vec![0.0; most], known: vec![0.0; most] }
    }

    fn set(&mut self, i: usize, before: f64, own: f64, after: f64, known: f64) {
        let (last_after, last_known) =
            if i > 0 { (self.after[i - 1], self.known[i - 1]) } else { (0.0, 0.0) };
        let own = own - before * last_after;
        self.after[i] = after / own;
        self.known[i] = (known - before * last_known) / own;
    }

    fn solve(&self, count: usize, mut give: impl FnMut(usize, f64)) {
        let mut value = 0.0;
        for i in (0..count).rev() {
            value = self.known[i] - self.after[i] * value;
            give(i, value);
        }
    }
}

/// Mean over `reach` cells each way of a field of `count` values `apart` from each other, `lines` times.
fn average(field: &mut [f32], count: usize, apart: usize, reach: usize, start: impl Iterator<Item = usize>) {
    let mut sums = vec![0.0f64; count + 1];
    for from in start {
        for i in 0..count {
            sums[i + 1] = sums[i] + field[from + i * apart] as f64;
        }
        for i in 0..count {
            let (low, high) = (i.saturating_sub(reach), (i + reach + 1).min(count));
            field[from + i * apart] = ((sums[high] - sums[low]) / (high - low) as f64) as f32;
        }
    }
}

/// The disturbed wind around one place, for one direction of the wind.
pub struct Shelter {
    /// The place, and where the wind goes: east and south.
    frame: Frame,
    along: [f64; 2],
    /// For each cell, how the wind compares with that of its surroundings; how fast the air goes up, and how strong its
    /// eddies are in each direction, both compared with the wind 120 m above the ground.
    values: Vec<[f32; 3]>,
}

/// Height up to which this knows anything, metres.
pub fn highest() -> f64 {
    faces()[TALL]
}

impl Shelter {
    /// `wind` blows towards the east and the north.
    pub fn new(tiles: &Tileset, known: &mut Known, place: Geodetic, wind: [f64; 2]) -> Self {
        let speed = wind[0].hypot(wind[1]).max(1e-6);
        let along = [wind[0] / speed, -wind[1] / speed];
        let stands = known.stands(tiles, place, along);
        Self { frame: Frame::at(place), along, values: compare(&flow(&stands, WIDE)) }
    }

    /// How far it is from the middle to a place, metres, along the ground.
    pub fn away(&self, place: Geodetic) -> f64 {
        let l = self.frame.to_local(Geodetic { height: 0.0, ..place }.to_ecef());
        l.x.hypot(l.z)
    }

    /// Cosine of the angle between its wind and another, towards the east and the north.
    pub fn like(&self, wind: [f64; 2]) -> f64 {
        (wind[0] * self.along[0] - wind[1] * self.along[1]) / wind[0].hypot(wind[1]).max(1e-6)
    }

    /// See `values`, at an earth-centred position and a height above the ground.
    pub fn at(&self, position: DVec3, above: f64) -> [f32; 3] {
        const NONE: [f32; 3] = [1.0, 0.0, 0.0];
        let l = self.frame.to_local(position);
        let x = (l.x * self.along[0] + l.z * self.along[1] + BEFORE) / STEP - 0.5;
        let y = (l.z * self.along[0] - l.x * self.along[1]) / STEP + WIDE as f64 / 2.0 - 0.5;
        // From the thickness of the cells: number of the cell whose middle is that high.
        let k = ((above.max(0.0) / LOWEST * (GROWS - 1.0) + 1.0).ln() / GROWS.ln() - 0.5).max(0.0);
        let far = [x, y, k].map(f64::floor);
        let inside = far[0] >= 0.0 && far[1] >= 0.0 && x < LONG as f64 - 1.0 && y < WIDE as f64 - 1.0;
        if !inside || k >= TALL as f64 - 1.0 {
            return NONE;
        }
        let (i, j, k0) = (far[0] as usize, far[1] as usize, far[2] as usize);
        let part = [x - far[0], y - far[1], k - far[2]].map(|p| p as f32);
        let mut sum = [0.0f32; 3];
        for corner in 0..8usize {
            let bit = |a: usize| corner >> a & 1;
            let weight: f32 = (0..3).map(|a| if bit(a) == 1 { part[a] } else { 1.0 - part[a] }).product();
            let value = &self.values[((i + bit(0)) * WIDE + j + bit(1)) * TALL + k0 + bit(2)];
            for (s, v) in sum.iter_mut().zip(value) {
                *s += weight * v;
            }
        }
        // Fades out towards the sides of the grid.
        let margin = x.min(LONG as f64 - 1.0 - x).min(y).min(WIDE as f64 - 1.0 - y);
        let shown = (margin * STEP / 50.0).min(1.0) as f32;
        std::array::from_fn(|a| NONE[a] + (sum[a] - NONE[a]) * shown)
    }
}

/// Keeps what differs from the mean over the surroundings.
fn compare(flow: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let reach = (SURROUNDINGS / STEP / 2.0) as usize;
    let field = |of: usize| flow.iter().map(|v| v[of]).collect::<Vec<f32>>();
    let across = || (0..LONG).flat_map(|i| (0..TALL).map(move |k| i * WIDE * TALL + k));
    let along = || 0..WIDE * TALL;
    let mean = |mut f: Vec<f32>| {
        average(&mut f, WIDE, TALL, reach, across());
        average(&mut f, LONG, WIDE * TALL, reach, along());
        f
    };
    let mut up = field(1);
    average(&mut up, LONG, WIDE * TALL, (SPREAD / STEP / 2.0) as usize, along());
    let means = [mean(field(0)), mean(up.clone()), mean(field(2))];
    let one = |a: usize| {
        let more = (flow[a][2] - means[2][a]).max(0.0);
        [flow[a][0] / means[0][a].max(0.02), up[a] - means[1][a], (2.0 / 3.0 * more).sqrt()]
    };
    (0..flow.len()).map(one).collect()
}

/// Works out shelters in the background, one after the other, wherever the glider comes low.
pub struct Shelters {
    shared: Arc<(Mutex<Orders>, Condvar)>,
    thread: Option<JoinHandle<()>>,
    /// The last two, and how much the second one has taken over, from 0 to 1.
    pair: [Option<Arc<Shelter>>; 2],
    part: f32,
}

#[derive(Default)]
struct Orders {
    wanted: Option<(Geodetic, [f64; 2])>,
    ready: Option<Arc<Shelter>>,
    busy: bool,
    stop: bool,
}

impl Shelters {
    /// A new one is needed after this distance, metres, or this turn of the wind, as a cosine: 10 degrees.
    const FAR: f64 = 100.0;
    const TURNED: f64 = 0.985;
    /// Below this wind, m/s, nothing is worth working out.
    const CALM: f64 = 1.0;
    /// Seconds that a new one takes to replace the one before.
    const CHANGE: f32 = 1.0;

    pub fn new(tiles: Arc<Tileset>) -> Self {
        let shared = Arc::new((Mutex::new(Orders::default()), Condvar::new()));
        let work = shared.clone();
        let run = move || {
            let mut known = Known::default();
            let (orders, news) = &*work;
            loop {
                let mut now = orders.lock().unwrap();
                now.busy = false;
                let (place, wind) = loop {
                    if now.stop {
                        return;
                    }
                    match now.wanted.take() {
                        Some(wanted) => break wanted,
                        None => now = news.wait(now).unwrap(),
                    }
                };
                now.busy = true;
                drop(now);
                let shelter = Arc::new(Shelter::new(&tiles, &mut known, place, wind));
                orders.lock().unwrap().ready = Some(shelter);
            }
        };
        let thread = std::thread::Builder::new().name("shelter".into()).spawn(run);
        Self { shared, thread: thread.ok(), pair: [None, None], part: 1.0 }
    }

    /// Follows a glider close to the ground, in this `wind` towards the east and the north a little higher.
    pub fn follow(&mut self, place: Geodetic, wind: [f64; 2], seconds: f64) {
        self.part = (self.part + seconds as f32 / Self::CHANGE).min(1.0);
        if wind[0].hypot(wind[1]) < Self::CALM {
            return;
        }
        let fits = |s: &Shelter| s.away(place) < Self::FAR && s.like(wind) > Self::TURNED;
        let mut orders = self.shared.0.lock().unwrap();
        if self.part == 1.0
            && let Some(new) = orders.ready.take()
        {
            self.pair = [self.pair[1].take(), Some(new)];
            self.part = 0.0;
        }
        if !orders.busy && orders.ready.is_none() && !self.pair[1].as_deref().is_some_and(fits) {
            orders.wanted = Some((place, wind));
            self.shared.1.notify_all();
        }
    }

    /// See `Shelter::at`, or nothing where nothing is known.
    pub fn now(&self) -> Option<Now> {
        let [before, after] = &self.pair;
        (before.is_some() || after.is_some())
            .then(|| Now { pair: [before.clone(), after.clone()], part: self.part })
    }
}

impl Drop for Shelters {
    fn drop(&mut self) {
        self.shared.0.lock().unwrap().stop = true;
        self.shared.1.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// One shelter that takes over from another.
#[derive(Clone)]
pub struct Now {
    pair: [Option<Arc<Shelter>>; 2],
    part: f32,
}

impl Now {
    pub fn at(&self, position: DVec3, above: f64) -> [f32; 3] {
        let [a, b] =
            self.pair.each_ref().map(|s| s.as_ref().map_or([1.0, 0.0, 0.0], |s| s.at(position, above)));
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * self.part)
    }
}

/// Files of trees and buildings already read.
#[derive(Default)]
pub struct Known {
    tiles: HashMap<TileId, Scenery>,
}

impl Known {
    /// What stands on the grid whose wind goes `along`, east and south, through `place`.
    fn stands(&mut self, tiles: &Tileset, place: Geodetic, along: [f64; 2]) -> Vec<Stand> {
        /// Files to keep: about four grids.
        const MOST: usize = 120;
        let n = (1u64 << SCENERY_ZOOM) as f64;
        let metres = geo::EQUATOR * place.lat.cos() / n;
        let (x, y) = geo::square(place.lat, place.lon);
        let (x, y) = (x * n, y * n);
        let reach = [BEFORE.max(LONG as f64 * STEP - BEFORE), WIDE as f64 * STEP / 2.0];
        let around = reach[0].hypot(reach[1]) / metres;
        if self.tiles.len() > MOST {
            self.tiles.clear();
        }
        let mut grid = vec![[0.0f32; 4]; LONG * WIDE];
        for ty in (y - around) as u32..=(y + around) as u32 {
            for tx in (x - around) as u32..=(x + around) as u32 {
                let id = TileId::new(SCENERY_ZOOM, tx, ty);
                // Cells down the wind and across it.
                let cell = |at: [f32; 2]| {
                    let east = (at[0] as f64 + tx as f64 - x) * metres;
                    let south = (at[1] as f64 + ty as f64 - y) * metres;
                    let down = east * along[0] + south * along[1] + BEFORE;
                    let across = south * along[0] - east * along[1] + WIDE as f64 * STEP / 2.0;
                    [down / STEP, across / STEP]
                };
                let corners = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]].map(cell);
                let ends = |a: usize| {
                    corners.iter().fold((f64::MAX, f64::MIN), |(l, h), c| (l.min(c[a]), h.max(c[a])))
                };
                let ((west, east), (north, south)) = (ends(0), ends(1));
                if east < -2.0 || south < -2.0 || west > LONG as f64 + 2.0 || north > WIDE as f64 + 2.0 {
                    continue;
                }
                let scenery =
                    self.tiles.entry(id).or_insert_with(|| tiles.read_scenery(id).unwrap_or_default());
                let mut add = |middle: [f64; 2], half: [f64; 2], height: f32, of: usize| {
                    // As a square of the same area, shared out between the cells below it.
                    let range = |a: usize, most: usize| {
                        let low = (middle[a] - half[a]).floor().max(0.0) as usize;
                        low..((middle[a] + half[a]).ceil().max(0.0) as usize).min(most)
                    };
                    let part = |a: usize, i: usize| {
                        let i = i as f64;
                        ((middle[a] + half[a]).min(i + 1.0) - (middle[a] - half[a]).max(i)).max(0.0) as f32
                    };
                    for i in range(0, LONG) {
                        for j in range(1, WIDE) {
                            let covered = part(0, i) * part(1, j);
                            let g = &mut grid[i * WIDE + j];
                            g[of] += covered;
                            g[of + 1] += covered * height;
                        }
                    }
                };
                for t in &scenery.trees {
                    let half = t.radius as f64 * 0.886 / STEP;
                    add(cell(t.at), [half; 2], t.height, 0);
                }
                for b in &scenery.buildings {
                    let around = b.corners.iter().map(|c| cell(*c));
                    let zero = ([f64::MAX; 2], [f64::MIN; 2]);
                    let (low, high) = around.fold(zero, |(l, h), c| {
                        ([l[0].min(c[0]), l[1].min(c[1])], [h[0].max(c[0]), h[1].max(c[1])])
                    });
                    // The box around it, made smaller to have the same area.
                    let size = [high[0] - low[0], high[1] - low[1]];
                    let corner = |i: usize| cell(b.corners[i % b.corners.len()]);
                    let area = (0..b.corners.len())
                        .map(|i| (corner(i), corner(i + 1)))
                        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
                        .sum::<f64>()
                        .abs()
                        / 2.0;
                    let less = (area / (size[0] * size[1]).max(1e-9)).min(1.0).sqrt();
                    let middle = [0, 1].map(|a| (low[a] + high[a]) / 2.0);
                    add(middle, size.map(|s| s / 2.0 * less), (b.eaves + b.ridge) / 2.0, 2);
                }
            }
        }
        let stand = |g: &[f32; 4]| Stand {
            trees: g[0].min(1.0),
            tree_height: g[1] / g[0].max(1e-6),
            walls: g[2].min(1.0),
            wall_height: g[3] / g[2].max(1e-6),
        };
        grid.iter().map(stand).collect()
    }
}

/// Flat land with a row of trees 12 m tall from north to south, in files as the tools write them: the land, its folder,
/// to delete at the end, and the middle of the row.
#[cfg(test)]
pub(super) fn row_of_trees(name: &str) -> (Tileset, std::path::PathBuf, Geodetic) {
    let place = Geodetic::from_degrees(43.8, 3.78, 0.0);
    let id = TileId::containing(SCENERY_ZOOM, place.lat, place.lon);
    let folder = std::env::temp_dir().join(format!("soaring-{name}-{}", std::process::id()));
    let file = folder.join(format!("scenery/{}/{}/{}.scenery", id.z, id.x, id.y));
    let mut bytes = b"SSO1".to_vec();
    bytes.extend([200u32, 0, 0, 0].map(u32::to_le_bytes).concat());
    for i in 0..200u32 {
        bytes.extend([32768u16, (i * 327) as u16].map(u16::to_le_bytes).concat());
        // 12 m tall, 4 m to each side, and some colour.
        bytes.extend([48, 40, 0, 0]);
    }
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, bytes).unwrap();
    let tiles = Tileset::from_index(folder.clone(), b"SSI1\0\0\0\0").unwrap();
    let (lat, lon) = id.point(0.5, 0.5);
    (tiles, folder, Geodetic { lat, lon, height: 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wind compared with that before the first row, at some distances behind it and a height, metres.
    fn behind(stands: &[Stand], row: usize, height: f64) -> impl Fn(f64) -> f64 {
        let flow = flow(stands, 1);
        let z = faces();
        let k = z.iter().position(|f| *f > height).unwrap() - 1;
        move |away: f64| {
            let at = (row as f64 + away / STEP).round() as usize;
            (flow[at * TALL + k][0] / flow[(row - 4) * TALL + k][0]) as f64
        }
    }

    /// What farmers have measured behind rows of trees: J. R. Brandle and S. Finch, "How windbreaks work", University of
    /// Nebraska, EC91-1763. Part of the open wind at 5, 10, 15, 20 and 30 times the height of the trees.
    #[test]
    fn rows_of_trees_shelter_as_measured() {
        let height = 10.0f64;
        let rows = [
            ("25-35% dense", 0.7, [0.50, 0.65, 0.80, 0.85, 1.00]),
            ("40-60% dense", 0.5, [0.30, 0.50, 0.60, 0.75, 0.95]),
            ("60-80% dense", 0.3, [0.25, 0.35, 0.65, 0.85, 0.95]),
        ];
        for (name, holes, measured) in rows {
            // Pressure lost through a screen with such holes, compared with that of the wind (Hoerner 1965).
            let resistance: f64 = 0.5 * (1.5 / holes - 1.0f64).powi(2);
            let mut stands = vec![Stand::default(); 200];
            for s in &mut stands[60..62] {
                (s.trees, s.tree_height) = ((resistance / (2.0 * STEP * LEAVES)) as f32, height as f32);
            }
            let wind = behind(&stands, 60, 0.25 * height);
            let found = [5.0, 10.0, 15.0, 20.0, 30.0].map(|away| wind(away * height));
            let far: f64 = found.iter().zip(measured).map(|(f, m)| (f - m).abs()).sum::<f64>() / 5.0;
            println!("{name}: {found:.2?}, measured {measured:.2?}, {far:.2} apart");
            assert!(far < 0.08);
        }
    }

    /// Without anything on it, the ground keeps its logarithm, and nothing is disturbed.
    #[test]
    fn open_ground_changes_nothing() {
        let flow = flow(&vec![Stand::default(); LONG * WIDE], WIDE);
        let (first, last) = (&flow[..TALL], &flow[flow.len() - TALL..]);
        for (a, b) in first.iter().zip(last) {
            assert!((a[0] / b[0] - 1.0).abs() < 0.10, "{a:?} became {b:?}");
        }
        for v in compare(&flow) {
            assert!((v[0] - 1.0).abs() < 0.04 && v[1].abs() < 0.01 && v[2] < 0.03, "{v:?}");
        }
    }

    /// Over a wide wood, the wind follows a logarithm that starts at about two thirds of its height, with a
    /// roughness of about a tenth of it (Kaimal and Finnigan 1994), and hardly blows among the trunks.
    #[test]
    fn a_wood_lifts_the_wind() {
        let tall = 12.0;
        let wood = Stand { trees: 1.0, tree_height: tall as f32, ..Default::default() };
        let flow = flow(&vec![wood; 800], 1);
        let z = faces();
        let last = &flow[flow.len() - TALL..];
        let at = |height: f64| {
            let k = (0..TALL).find(|k| (z[*k] + z[k + 1]) / 2.0 > height).unwrap();
            ((z[k] + z[k + 1]) / 2.0, last[k][0] as f64)
        };
        let ((a, slow), (b, fast)) = (at(1.4 * tall), at(3.0 * tall));
        let lifted = |z: f64| (z - 0.67 * tall).ln();
        // Where the logarithm through both reaches zero.
        let rough = (lifted(a) - slow * (lifted(b) - lifted(a)) / (fast - slow)).exp();
        println!(
            "roughness {:.3} of the height, {:.3} of the wind near the ground",
            rough / tall,
            last[1][0]
        );
        assert!((0.04..0.2).contains(&(rough / tall)) && last[1][0] < 0.08);
    }

    /// A row of trees from north to south, in a file as the tools write them, shelters what lies down the wind.
    #[test]
    fn the_lee_is_where_the_wind_goes() {
        let (tiles, folder, row) = row_of_trees("lee");
        let frame = Frame::at(row);
        let mut shelters = Shelters::new(Arc::new(tiles));
        for (wind, side) in [([8.0, 1.0], 1.0), ([-8.0, 1.0], -1.0)] {
            // The glider comes from elsewhere each time.
            let mut turns = 0;
            while !shelters.pair[1].as_ref().is_some_and(|s| s.like(wind) > 0.99) || shelters.part < 1.0 {
                shelters.follow(row, wind, 0.2);
                std::thread::sleep(std::time::Duration::from_millis(2));
                turns += 1;
                assert!(turns < 5000, "never ready");
            }
            let now = shelters.now().unwrap();
            let part = |east: f64| now.at(frame.to_ecef(DVec3::new(east, 0.0, 0.0)), 4.0)[0];
            println!(
                "wind {wind:?}: {:.2} in the lee, {:.2} before the trees",
                part(40.0 * side),
                part(-40.0 * side)
            );
            assert!(part(40.0 * side) < 0.6 && part(-40.0 * side) > 1.0);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
