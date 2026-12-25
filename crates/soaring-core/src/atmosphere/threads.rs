//! Threads that the wind pulls along, so that it can be seen.
//!
//! Each one is the way that a speck of air has just gone. They are only for the eyes: nothing depends on them.

use super::live::{Patch, Weather};
use crate::geo::{self, Frame, Geodetic};
use std::f32::consts::TAU;

/// Points kept behind the moving end of each thread, and time between two of them, seconds on the screen.
pub const POINTS: usize = 40;
pub const APART: f32 = 0.3;
/// How much faster than the air threads flow. At its true speed, wind a kilometre away hardly seems to move.
pub const FASTER: f32 = 3.0;

/// How long a thread lives, seconds, and how long it takes to appear and to vanish.
const LIFE: (f32, f32) = (10.0, 24.0);
const FADE: f32 = 2.5;
/// Part of the threads that show the wind close to the ground, and how high these go, metres.
const LOW: f32 = 0.35;
const LOW_HEIGHT: f32 = 120.0;
/// How far above the glider, or at least above the ground, the others go, metres.
const ABOVE: f32 = 500.0;
const HIGHEST: f32 = 1000.0;
/// Threads never touch the ground, or they would stop there.
const CLEAR: f32 = 6.0;
/// The wind is looked up for one thread in so many at each step, and followed smoothly in between.
const TURNS: usize = 4;
/// Distance after which coordinates start from a new place, so that they stay precise, metres.
const FAR: f64 = 6000.0;

#[derive(Clone, Copy, Default)]
struct Head {
    /// East and north of the origin, and height above sea level, metres.
    at: [f32; 3],
    wind: [f32; 3],
    age: f32,
    life: f32,
}

pub struct Threads {
    heads: Vec<Head>,
    /// `POINTS` for each thread: east, height, south, and how fast the air rises there, m/s.
    trails: Vec<[f32; 4]>,
    /// Which of the points is the latest, and how long ago it was made.
    latest: usize,
    since: f32,
    /// Where coordinates start, in cells of the last patch.
    origin: Option<[f64; 2]>,
    around: f64,
    turn: usize,
    dice: u64,
    /// Whether `trails` has changed since the last call to `trails`.
    fresh: bool,
}

impl Threads {
    pub fn new(count: usize) -> Self {
        Self {
            heads: vec![Head::default(); count],
            trails: vec![[0.0; 4]; count * POINTS],
            latest: 0,
            since: 0.0,
            origin: None,
            around: 1.0,
            turn: 0,
            dice: 1,
            fresh: true,
        }
    }

    /// Between 0 and 1.
    fn chance(&mut self) -> f32 {
        // SplitMix64, by Sebastiano Vigna, public domain.
        self.dice = self.dice.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.dice;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Lets the wind around the glider at `place` pull the threads for some seconds on the screen.
    pub fn advance(&mut self, patch: &Patch, weather: &Weather, place: Geodetic, seconds: f32) {
        let (x, y) = geo::square(place.lat, place.lon);
        let glider = [x * patch.around, (1.0 - y) * patch.around];
        let width = patch.width as f64;
        let known = (self.around == patch.around).then_some(self.origin).flatten();
        let origin = match known {
            Some(old) => {
                // On the true shape of the earth, which the cells only follow within two thousandths: the
                // threads would jump.
                let off = frame(old, patch.around).to_local(frame(glider, patch.around).origin);
                if off.x.hypot(off.z) > FAR {
                    self.move_origin(off.x as f32, off.z as f32, glider)
                } else {
                    old
                }
            }
            None => {
                self.heads.fill(Head::default());
                glider
            }
        };
        (self.origin, self.around) = (Some(origin), patch.around);
        let middle = [0, 1].map(|a| ((glider[a] - origin[a]) * width) as f32);
        let around = Surroundings { patch, weather, origin, middle, height: place.height as f32 };

        self.since += seconds;
        let push = self.since >= APART;
        if push {
            self.since = (self.since - APART).min(APART);
            self.latest = (self.latest + 1) % POINTS;
            self.fresh = true;
        }
        self.turn = (self.turn + 1) % TURNS;
        for i in 0..self.heads.len() {
            let mut head = self.heads[i];
            head.age += seconds;
            if head.age >= head.life || !around.holds(head.at) {
                self.heads[i] = self.lay(i, &around);
                continue;
            }
            if i % TURNS == self.turn {
                head.wind = around.wind(head.at);
            }
            head.at = around.moved(head.at, head.wind, seconds * FASTER);
            if push {
                self.trails[i * POINTS + self.latest] = point(&head);
            }
            self.heads[i] = head;
        }
    }

    /// Starts a thread somewhere else, whole at once.
    fn lay(&mut self, i: usize, around: &Surroundings) -> Head {
        let reach = around.reach();
        // Closer together near the glider.
        let (far, way) = (reach * self.chance().powf(0.65), TAU * self.chance());
        let mut at = [around.middle[0] + far * way.cos(), around.middle[1] + far * way.sin(), 0.0];
        let ground = around.ground(at);
        let (low, up) = (self.chance() < LOW, self.chance());
        at[2] = ground
            + CLEAR
            + if low { LOW_HEIGHT * up * up } else { HIGHEST.max(around.height + ABOVE - ground) * up };
        let life = LIFE.0 + (LIFE.1 - LIFE.0) * self.chance();
        // At first, they must not all vanish together.
        let age = if self.heads[i].life == 0.0 { life * self.chance() } else { 0.0 };
        let mut head = Head { at, wind: around.wind(at), age, life };
        for step in 1..=POINTS {
            self.trails[i * POINTS + (self.latest + step) % POINTS] = point(&head);
            if step < POINTS && around.holds(head.at) {
                head.at = around.moved(head.at, head.wind, APART * FASTER);
                head.wind = around.wind(head.at);
            }
        }
        head.at = around.moved(head.at, head.wind, self.since * FASTER);
        self.fresh = true;
        head
    }

    /// `east` and `south` are where the new origin is.
    fn move_origin(&mut self, east: f32, south: f32, to: [f64; 2]) -> [f64; 2] {
        for head in &mut self.heads {
            head.at[0] -= east;
            head.at[1] += south;
        }
        for p in &mut self.trails {
            p[0] -= east;
            p[2] -= south;
        }
        self.fresh = true;
        to
    }

    /// Where coordinates start, at sea level.
    pub fn frame(&self) -> Option<Frame> {
        Some(frame(self.origin?, self.around))
    }

    /// For each thread, where its moving end is, as in `trails`, then how clearly it shows, from 0 to 1.
    pub fn heads(&self) -> impl Iterator<Item = [f32; 8]> {
        self.heads.iter().map(|head| {
            let [east, height, south, rise] = point(head);
            let shown = (head.age / FADE).min((head.life - head.age) / FADE).clamp(0.0, 1.0);
            [east, height, south, rise, shown, 0.0, 0.0, 0.0]
        })
    }

    /// The points behind each moving end, if they have changed since the last call. See `latest`.
    pub fn trails(&mut self) -> Option<&[[f32; 4]]> {
        std::mem::take(&mut self.fresh).then_some(&self.trails)
    }

    /// Which point of each thread is the latest, and the time since it was made compared with `APART`. Those
    /// before it are older, and the oldest follow the latest, because the points go round.
    pub fn latest(&self) -> (usize, f32) {
        (self.latest, (self.since / APART).min(1.0))
    }
}

/// The frame at a position in cells, of which there are so many around the earth.
fn frame(cells: [f64; 2], around: f64) -> Frame {
    let (lat, lon) = geo::from_square(cells[0] / around, 1.0 - cells[1] / around);
    Frame::at(Geodetic { lat, lon, height: 0.0 })
}

fn point(head: &Head) -> [f32; 4] {
    [head.at[0], head.at[2], -head.at[1], head.wind[2]]
}

/// What threads need to know to move.
struct Surroundings<'a> {
    patch: &'a Patch,
    weather: &'a Weather,
    origin: [f64; 2],
    /// The glider, east and north of the origin, and its height, metres.
    middle: [f32; 2],
    height: f32,
}

impl Surroundings<'_> {
    fn cells(&self, at: [f32; 3]) -> [f64; 2] {
        [0, 1].map(|a| self.origin[a] + at[a] as f64 / self.patch.width as f64)
    }

    /// How far from the glider the wind is known, metres.
    fn reach(&self) -> f32 {
        let corner = self.patch.corner;
        let middle = self.cells([self.middle[0], self.middle[1], 0.0]);
        let inside = |a: usize| {
            let from = middle[a] - corner[a] as f64;
            from.min(self.patch.side as f64 - from)
        };
        ((inside(0).min(inside(1)) - 2.0) as f32 * self.patch.width).max(200.0)
    }

    fn holds(&self, at: [f32; 3]) -> bool {
        let cells = self.cells(at);
        let last = self.patch.side as f64 - 1.5;
        (0..2).all(|a| (1.0..last).contains(&(cells[a] - self.patch.corner[a] as f64)))
    }

    fn ground(&self, at: [f32; 3]) -> f32 {
        self.patch.ground(self.cells(at)) as f32
    }

    fn wind(&self, at: [f32; 3]) -> [f32; 3] {
        self.patch.wind(self.weather, self.cells(at), at[2])
    }

    fn moved(&self, at: [f32; 3], wind: [f32; 3], seconds: f32) -> [f32; 3] {
        let mut to: [f32; 3] = std::array::from_fn(|a| at[a] + wind[a] * seconds);
        to[2] = to[2].max(self.ground(to) + CLEAR);
        to
    }
}
