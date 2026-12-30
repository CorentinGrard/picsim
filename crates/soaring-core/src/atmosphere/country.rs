//! The air over the whole country around: sea breezes, winds of valleys and slopes, and air that differs from place to
//! place.
//!
//! The detailed simulation is ten kilometres wide: too small for a sea breeze, which needs a coast and a hundred
//! kilometres. So the same equations are solved once more over 256 km, in cells of 2 km, as weather services do. It
//! starts at sunrise with air that is the same everywhere, and the sun, the relief and the sea do the rest. The detailed
//! simulation then follows what this one says of the place where it is.
//!
//! Thermals don't fit in such cells: `Mixing` stands for them. Around the sides, the air is held to that of the weather,
//! which may be another one on each side: see `elsewhere.rs`.

use super::clouds::{ABSORBS, opens, passes, stops};
use super::course::Course;
use super::elsewhere::{self, Elsewhere};
use super::flow::{Background, Flow, Ground, HEAT_CAPACITY, REFERENCE};
use super::fronts;
use super::grid::{FINE, Grid, Openings};
use super::layers::{self, Moist, SLOTS};
use super::mixing::Mixing;
use super::rain::{Rain, liquid};
use super::region::{Region, Square, sunlight};
use super::sheets::{self, Sheet};
use super::surface::{Cover, clear_sky, sun};
use super::weather::Weather;
use crate::geo::{self, Geodetic};
use crate::tileset::Tileset;
use rayon::prelude::*;
use std::io::Write;
use std::sync::Arc;

/// Cells along each side, and their width, metres.
pub const CELLS: usize = 128;
pub const WIDTH: f64 = 2000.0;
/// Levels that the heights below make.
const LEVELS: usize = 64;
/// Thickness of the lowest cells, up to which height they are that thin, and top of the highest ones, metres.
const THIN: (f32, f32, f32) = (80.0, 1600.0, 15_000.0);
/// Above this height, waves are absorbed instead of bouncing back, metres, and how fast at the top, 1/s.
const CALMED: (f32, f32) = (11_000.0, 0.01);
/// Part of the square, along each side, where the air is held to the weather, and how fast at the very side, 1/s.
const RIM: f32 = 0.12;
const HELD: f32 = 1.0 / 300.0;
/// Air that leaves is held less, down to this part, and air that comes in at so many m/s fully.
const LEAVING: (f32, f32) = (0.1, 3.0);
/// If wind asks for steps shorter than this, seconds, it makes no sense: 500 m/s across a cell.
const SHORTEST: f32 = 4.0;
/// Seconds between two looks at the sun and the clouds.
const SUN_MOVES: f64 = 120.0;
/// Infrared that the top of a thick cloud loses to a clear sky, W/m² (Stevens and others 2005, Mon. Wea. Rev. 133).
const COOLS: f32 = 70.0;
/// Rain that wets leaves and the first millimetres of soil so much that they evaporate all they can, kg/m². Estimated.
const WET: f32 = 5.0;
/// Hours before the flight for which the cells have their full detail.
const FINE_HOURS: f64 = 2.0;
/// The air is followed from sunrise, but for no more than so many hours before the flight.
const LONGEST: f64 = 14.0;
/// Cells that the glider may stray from the middle before the country moves with it.
const STRAYED: i64 = 12;
/// Seconds in which the air of a sheet of low cloud gets most of the water that it lacks. Estimated: fast enough to stand
/// against thermals, which bring drier air, and against the averages that `Elsewhere` holds.
const SPREADS: f32 = 900.0;
/// Coldest that nights make the lowest air, compared with that of the flight, K. The lowest is so many metres below the
/// airfield, or at sea level: that is where the coast near LFNL lies.
const COLDEST: f64 = 12.0;
const LOWEST: f64 = 180.0;
/// The land gives no more than so many times the heat that warms such cold air to that of the flight. What is more leaves the
/// chosen layer at its top and its sides. Dry land under a high sun would give more, but then the chosen day would be
/// a hotter one, with higher thermals. Estimated: just above what the calm evening at LFNL needs.
const ROOM: f64 = 2.4;

/// What the sun gives to the air over land from sunrise to the flight. The weather is that of the flight, so that much
/// is taken away from the morning air.
#[derive(Clone, Copy, Debug, Default)]
struct Morning {
    /// Hour of the start, UTC.
    from: f64,
    /// By how much the lowest air is colder, K, and drier, kg per kg.
    colder: f64,
    drier: f64,
    /// Heights above sea level of that air, and of where it is as during the flight, metres.
    low: f64,
    top: f64,
    /// Part of what the sun could give that land gives until the flight.
    gives: f64,
}

/// The country, its air, and the time.
pub struct Country {
    flow: Flow,
    mixing: Mixing,
    rain: Rain,
    /// Water that rain has left on leaves and on the soil, kg/m².
    wet: Vec<f32>,
    /// How fast clouds lose their heat to the sky, K/s.
    cools: Vec<f32>,
    /// Where the air far above the thermals is moister than around, and has more cloud.
    moist: Arc<Moist>,
    covers: Vec<Cover>,
    /// Water in the soil of each column, from 0 to 1, without that of the rain.
    soils: Vec<f32>,
    square: Square,
    /// The weather of the flight, and what is known of the whole day.
    course: Course,
    day: Course,
    morning: Morning,
    /// Hour, UTC, at which `flow.time` was zero.
    began: f64,
    sunned: f64,
    /// Heat that land has received since sunrise, as a part of what it has at the start of the flight.
    warmed: f64,
    /// How fast the air of each column is held to the weather, 1/s, and which way is inwards.
    held: Vec<(f32, [f32; 2])>,
    /// The air of the weather, for the present time.
    around: Background,
    /// How the weather differs from place to place, if it does, and when that was looked at, seconds.
    elsewhere: Option<Elsewhere>,
    looked: f64,
    /// The sheet of low cloud that the weather has above each column, and when that was looked at, seconds.
    sheets: Vec<Sheet>,
    spread: f64,
    /// Whether the simulation has failed: its winds make no sense any more.
    lost: bool,
}

/// The ground of a country.
#[derive(Clone)]
pub struct Land {
    pub square: Square,
    /// Width of a cell, metres.
    pub width: f64,
    /// Heights, as `Openings::new` wants them.
    pub relief: Vec<f32>,
    pub covers: Vec<Cover>,
}

impl Land {
    /// Flat land north of a straight coast that runs through a place, and the sea south of it.
    pub fn coast(place: Geodetic, cells: usize) -> Self {
        let square = Square::centred(place, cells, WIDTH);
        let sea = |c: usize| square.column(c)[1] - square.corner[1] < cells as i64 / 2;
        // Water and grass, as in the maps of the land.
        let covers = (0..cells * cells).map(|c| Cover::of(if sea(c) { 80 } else { 30 })).collect();
        Self { square, width: WIDTH, relief: vec![0.0; (cells * FINE).pow(2)], covers }
    }

    /// The ground of a square.
    pub fn of(region: &mut Region) -> Self {
        let (relief, covers) = region.survey();
        Self { square: region.square(), width: region.width(), relief, covers }
    }
}

/// Water in the soil of each column of a square.
fn soils(course: &Course, square: &Square) -> Vec<f32> {
    let at = |c: usize| {
        let (x, y) = square.on_map(c);
        course.soil(geo::from_square(x, y)) as f32
    };
    (0..square.n * square.n).into_par_iter().map(at).collect()
}

impl Country {
    /// The air at sunrise, before the flight that `course` begins.
    pub fn new(land: Land, course: Course) -> Self {
        let Land { square, width, relief, covers } = land;
        let (n, middle, day) = (square.n, square.middle(), course.since_morning());
        let grid = Grid::new(n, width as f32, Grid::levels(0.0, THIN.0, THIN.1, THIN.2));
        assert_eq!(grid.nz, LEVELS);
        let open = Openings::new(&grid, &relief);
        let start = course.start();
        let morning = Morning::before(start, day.start().hour, &covers, middle);
        let warmed = if morning.from < start.hour { 0.0 } else { 1.0 };
        let mut around = day.at(morning.from).background(&grid, middle.0);
        let top = grid.faces[grid.nz];
        around.sponge = grid
            .centres
            .iter()
            .map(|z| CALMED.1 * ((z - CALMED.0) / (top - CALMED.0)).clamp(0.0, 1.0).powi(2))
            .collect();
        let mut first = around.clone();
        for (k, z) in grid.centres.iter().enumerate() {
            let [colder, drier] = morning.lacks(*z as f64, warmed);
            first.t[k] -= colder as f32;
            first.q[k] = (first.q[k] - drier as f32).max(0.2 * first.q[k]);
        }
        let ground = Ground::even(&grid, 0.0, 0.05);
        let mut flow = Flow::new(grid, open, first, ground);
        flow.widen();
        for (roughness, cover) in flow.ground.roughness.iter_mut().zip(&covers) {
            *roughness = cover.roughness;
        }
        let (mixing, rain) = (Mixing::new(n * n, flow.grid.nz), Rain::new(&flow));
        let began = morning.from;
        let held = holds(&square);
        let elsewhere =
            Elsewhere::new(&day, morning.from, &square, &flow.grid, &day.at(morning.from), &around);
        if let Some(elsewhere) = &elsewhere {
            elsewhere.add(&mut flow.now, flow.grid.nz);
            flow.settle();
            flow.time = 0.0;
        }
        let mut country = Self {
            flow,
            mixing,
            rain,
            wet: vec![0.0; n * n],
            cools: vec![0.0; n * n * LEVELS],
            moist: Arc::default(),
            covers,
            soils: soils(&course, &square),
            square,
            course,
            day,
            morning,
            began,
            sunned: f64::MIN,
            warmed,
            held,
            around,
            elsewhere,
            looked: 0.0,
            sheets: vec![Sheet::default(); n * n],
            spread: 0.0,
            lost: false,
        };
        country.spread_sheets(f32::INFINITY);
        country.bring_rain();
        country
    }

    /// The country around a place, with its air at an hour, and its ground. It first runs on cells twice as wide, to save
    /// time. Nothing if `tell`, which hears how much is done, returns false, or if the simulation fails.
    pub fn at(
        tiles: Arc<Tileset>,
        place: Geodetic,
        course: &Course,
        hour: f64,
        mut tell: impl FnMut(f32) -> bool,
    ) -> Option<(Self, Region)> {
        let mut region = Region::new(tiles, place, CELLS, WIDTH);
        let mut coarse = Self::new(Land::of(&mut region.coarser()), course.clone());
        // A coarse hour costs about a quarter of a fine one.
        const CHEAPER: f64 = 0.25;
        let (from, fine) = (coarse.hour(), (hour - FINE_HOURS).max(coarse.hour()));
        let whole = (fine - from) * CHEAPER + hour - fine;
        while coarse.hour() < fine {
            coarse.step();
            if coarse.lost || !tell(((coarse.hour() - from) * CHEAPER / whole) as f32) {
                return None;
            }
        }
        let mut air = coarse.refined(Land::of(&mut region));
        while air.hour() < hour {
            air.step();
            if air.lost || !tell((((fine - from) * CHEAPER + air.hour() - fine) / whole) as f32) {
                return None;
            }
        }
        Some((air, region))
    }

    /// Bytes that `save` writes.
    pub const SAVED: usize = {
        let columns = CELLS * CELLS;
        24 + 4 * columns * (6 + 7 * LEVELS)
    };

    /// Writes the state of the air.
    pub fn save(&self, file: &mut impl Write) -> std::io::Result<()> {
        file.write_all(&self.flow.time.to_le_bytes())?;
        for corner in self.square.corner {
            file.write_all(&corner.to_le_bytes())?;
        }
        let now = &self.flow.now;
        let rain = &self.rain;
        for field in [
            &self.mixing.top,
            &self.mixing.thermals,
            &self.wet,
            rain.reaches.as_flattened(),
            &rain.flashes,
            &now.u,
            &now.v,
            &now.w,
            &now.t,
            &now.q,
            &rain.falls,
            &rain.hail,
        ] {
            let bytes: Vec<u8> = field.iter().flat_map(|v| v.to_le_bytes()).collect();
            file.write_all(&bytes)?;
        }
        Ok(())
    }

    /// What `save` wrote, once a flight around `place` is about to start.
    pub fn load(
        tiles: Arc<Tileset>,
        place: Geodetic,
        course: &Course,
        bytes: &[u8],
    ) -> Option<(Self, Region)> {
        if bytes.len() != Self::SAVED {
            return None;
        }
        let (head, fields) = bytes.split_at(24);
        let word = |i: usize| <[u8; 8]>::try_from(&head[i * 8..i * 8 + 8]).unwrap();
        let mut region = Region::new(tiles, place, CELLS, WIDTH);
        region.corner = [1, 2].map(|i| i64::from_le_bytes(word(i)));
        let mut air = Self::new(Land::of(&mut region), course.clone());
        let now = &mut air.flow.now;
        let mut values = fields.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b));
        let rain = &mut air.rain;
        for field in [
            &mut air.mixing.top[..],
            &mut air.mixing.thermals,
            &mut air.wet,
            rain.reaches.as_flattened_mut(),
            &mut rain.flashes,
            &mut now.u,
            &mut now.v,
            &mut now.w,
            &mut now.t,
            &mut now.q,
            &mut rain.falls,
            &mut rain.hail,
        ] {
            field.iter_mut().zip(&mut values).for_each(|(value, saved)| *value = saved);
        }
        air.rain.read();
        air.flow.time = f64::from_le_bytes(word(0));
        air.around = air.day.at(air.hour()).background(&air.flow.grid, air.square.middle().0);
        air.look_around();
        air.spread_sheets(0.0);
        air.bring_rain();
        air.flow.settle();
        Some((air, region))
    }

    /// Moves the country under `place` if that has strayed from the middle. The air that comes in on one side is that of
    /// the weather, as at the sides.
    pub fn follow(&mut self, region: &mut Region, place: Geodetic) {
        if !region.follow(place, STRAYED) {
            return;
        }
        let Land { square, width, relief, covers } = Land::of(region);
        let before = std::mem::replace(&mut self.square, square);
        let grid = Grid::new(square.n, width as f32, self.flow.grid.faces.clone());
        self.flow.reshape(width as f32, Openings::new(&grid, &relief));
        (self.covers, self.held) = (covers, vec![(f32::INFINITY, [0.0; 2]); square.n * square.n]);
        for (c, held) in self.held.iter_mut().enumerate() {
            if before.column(c) == square.column(c) {
                held.0 = 0.0;
            } else {
                self.rain.clear(c);
                self.wet[c] = 0.0;
            }
        }
        self.look_around();
        self.hold(1.0);
        self.held = holds(&square);
        self.spread_sheets(0.0);
        self.bring_rain();
        self.soils = soils(&self.course, &square);
        for (roughness, cover) in self.flow.ground.roughness.iter_mut().zip(&self.covers) {
            *roughness = cover.roughness;
        }
        self.flow.settle();
        self.sunned = f64::MIN;
    }

    /// The weather goes on like this from now on.
    pub fn goes_on(&mut self, course: &Course) {
        (self.course, self.day) = (course.clone(), course.since_morning());
    }

    /// The same air with cells half as wide.
    fn refined(self, land: Land) -> Self {
        let mut fine = Self::new(land, self.course);
        let ground = std::mem::replace(&mut fine.flow.ground, Ground::even(&fine.flow.grid, 0.0, 0.05));
        let (grid, background) = (fine.flow.grid.clone(), self.flow.background.clone());
        let open = std::mem::replace(&mut fine.flow.open, Openings::none());
        fine.flow = self.flow.refined(grid, open, background, ground);
        fine.flow.widen();
        (fine.around, fine.warmed) = (self.around, self.warmed);
        fine.look_around();
        fine.spread_sheets(0.0);
        fine.bring_rain();
        fine
    }

    /// Sees how the weather differs from place to place now.
    fn look_around(&mut self) {
        let hour = self.hour();
        let home = self.day.at(hour);
        self.elsewhere = Elsewhere::new(&self.day, hour, &self.square, &self.flow.grid, &home, &self.around);
        self.looked = self.flow.time;
    }

    /// Hour of the day, UTC.
    pub fn hour(&self) -> f64 {
        self.began + self.flow.time / 3600.0
    }

    pub fn square(&self) -> &Square {
        &self.square
    }

    pub fn flow(&self) -> &Flow {
        &self.flow
    }

    /// Direction of the sun above its middle: east, north, up.
    pub fn sun(&self) -> [f64; 3] {
        let (lat, lon) = self.square.middle();
        sun(self.course.start().day, self.hour(), lat, lon)
    }

    /// Speed of the wind of the weather at a height above the sea, metres, m/s.
    pub fn wind_around(&self, z: f32) -> f32 {
        let k = self.flow.grid.centres.partition_point(|c| *c < z).min(self.flow.grid.nz - 1);
        self.around.u[k].hypot(self.around.v[k])
    }

    pub fn rain(&self) -> &Rain {
        &self.rain
    }

    pub fn mixing(&self) -> &Mixing {
        &self.mixing
    }

    pub fn covers(&self) -> &[Cover] {
        &self.covers
    }

    /// The sheet of low cloud that the weather has above each column.
    pub fn sheets(&self) -> &[Sheet] {
        &self.sheets
    }

    /// Looks where the weather has sheets of low cloud now, `dt` seconds after the last time, and gives their air the water
    /// that it lacks. Left alone, the sun would soon find a thin place, warm the ground, and thermals would open the rest.
    fn spread_sheets(&mut self, dt: f32) {
        self.spread = self.flow.time;
        let weather = self.day.at(self.hour());
        let Self { flow, around, elsewhere, sheets: all, .. } = self;
        let Flow { now, vapour, open, grid, .. } = flow;
        let nz = grid.nz;
        let (usual, station) = (weather.low as f32, weather.station as f32);
        let (part, real) = ((dt / SPREADS).min(1.0), weather.profile.is_some());
        let columns =
            (now.q.par_chunks_mut(nz), now.t.par_chunks_mut(nz), &mut *all).into_par_iter().enumerate();
        let broken = columns.map_init(
            || (vec![[0.0; 4]; nz], vec![0.0; nz]),
            |(more, drops), (c, (q, t, sheet))| {
                let cover = elsewhere.as_ref().map_or(usual, |elsewhere| elsewhere.ground(c)[0]);
                let cover = if real { sheets::without_cumulus(cover) } else { cover };
                if let Some(elsewhere) = &*elsewhere {
                    elsewhere.above(c, more);
                }
                let full = |k: usize| (around.q[k] + more[k][3]) / vapour.holds(k, around.t[k] + more[k][2]);
                *sheet = Sheet::new(cover, grid, [station, open.height[c]], full);
                if !sheet.is_any() {
                    return true;
                }
                vapour.cloud(t, q, drops);
                let mut broken = true;
                for k in (open.first[c] as usize..nz).filter(|k| sheet.has(*k)) {
                    let warm = t[k] + vapour.warms(k) * drops[k];
                    let wanted = sheet.air(vapour, k, grid.centres[k], warm);
                    if q[k] < wanted[1] {
                        t[k] += (wanted[0] - t[k]) * part;
                        q[k] += (wanted[1] - q[k]) * part;
                    }
                    broken &= q[k] <= vapour.holds(k, t[k]);
                }
                broken
            },
        );
        let broken: Vec<bool> = broken.collect();
        sheets::count_gaps(all, &broken, self.square.n);
    }

    /// Looks where the clouds of a front give steady rain now, and how much.
    fn bring_rain(&mut self) {
        let hour = self.hour();
        let (usual, layers) = (self.day.at(hour).rain, self.day.layers(hour));
        let (elsewhere, square) = (&self.elsewhere, &self.square);
        let comes = (0..square.n * square.n).into_par_iter().map(|c| {
            let mean = elsewhere.as_ref().map_or(usual, |elsewhere| elsewhere.ground(c)[1] as f64);
            fronts::rain(mean, &layers, square.on_map(c)) as f32 / 3600.0
        });
        let comes: Vec<f32> = comes.collect();
        self.rain.comes = if comes.iter().any(|r| *r > 0.0) { comes } else { Vec::new() };
        self.rain.within = fronts::within(&layers, &self.flow.grid.faces);
    }

    /// How wet the rain has left leaves and the first of the soil above each column, from 0 to 1.
    pub fn wetness(&self, c: usize) -> f32 {
        (self.wet[c] / WET).min(1.0)
    }

    /// Advances by one time step and returns its length in seconds.
    pub fn step(&mut self) -> f32 {
        self.shine();
        let dt = self.flow.step();
        if let Some(elsewhere) = &self.elsewhere {
            elsewhere.turn(&mut self.flow.now, self.flow.grid.nz, self.flow.background.coriolis, dt);
        }
        self.flow.now.t.par_iter_mut().zip(&self.cools).for_each(|(t, cools)| *t -= dt * cools);
        self.mixing.mix(&mut self.flow, dt);
        self.rain.step(&mut self.flow, dt);
        for ((wet, falls), dries) in
            self.wet.iter_mut().zip(&self.rain.reaches).zip(&self.flow.ground.moisture)
        {
            *wet = (*wet + dt * (falls[0] - dries.max(0.0))).clamp(0.0, 2.0 * WET);
        }
        self.change();
        self.hold(dt);
        let since = self.flow.time - self.spread;
        if since >= elsewhere::EVERY {
            self.spread_sheets(since as f32);
            self.bring_rain();
        }
        self.lost |= dt.is_nan() || dt < SHORTEST;
        dt
    }

    /// Whether the simulation has failed.
    pub fn is_lost(&self) -> bool {
        self.lost
    }

    /// The sun and the clouds decide what the ground gives to the air.
    fn shine(&mut self) {
        let time = self.flow.time;
        if time - self.sunned < SUN_MOVES {
            return;
        }
        self.sunned = time;
        let (weather, middle, sun) = (self.day.at(self.hour()), self.square.middle(), self.sun());
        let (direct, sky) = sunlight(&self.flow.grid, &self.flow.open, sun);
        self.moist = Arc::new(self.moisture());
        let above = self.day.layers(self.hour()).over([self.moist.clone(), self.moist.clone()], 1.0);
        let (square, width) = (self.square, self.flow.grid.dx as f64);
        // Means over a few places of each cell.
        let bright = |c: usize, z: f32| {
            const EACH: usize = 2;
            if !above.is_any() {
                return 1.0;
            }
            let [x, y] = square.place(c);
            let light = |i: usize| {
                let off = [i % EACH, i / EACH].map(|a| (a as f64 + 0.5) / EACH as f64 - 0.5);
                let there = (x + off[0] / square.around as f64, 1.0 - y - off[1] / square.around as f64);
                above.sunlight(there, z as f64, sun, width / EACH as f64)[0]
            };
            (0..EACH * EACH).map(light).sum::<f32>() / (EACH * EACH) as f32
        };
        let (flow, covers, soils, wet, sheets) =
            (&self.flow, &self.covers, &self.soils, &self.wet, &self.sheets);
        let nz = flow.grid.nz;
        let given: Vec<[f32; 2]> = self
            .cools
            .par_chunks_mut(nz)
            .enumerate()
            .map_init(
                || vec![0.0; nz],
                |drops, (c, cools)| {
                    let of = |field: &Vec<f32>| field[c * nz..(c + 1) * nz].to_vec();
                    flow.vapour.cloud(&of(&flow.now.t), &of(&flow.now.q), drops);
                    let depth: f32 = (0..nz)
                        .filter(|k| drops[*k] > 0.0)
                        .map(|k| {
                            stops(drops[k] * flow.grid.rho[k], liquid(flow.vapour.kelvin(k)))
                                * flow.grid.dz[k]
                        })
                        .sum();
                    // Partly the same clouds, if whole cells of this air are full of them: they count once.
                    let bright = bright(c, flow.open.height[c]);
                    let light = (direct[c] + sky) * sheets[c].light(depth, passes).min(bright);
                    // What the sky takes from a cloud: most from its top.
                    let (mut above, mut left) = (0.0, 1.0);
                    for k in (0..nz).rev() {
                        above += drops[k].max(0.0) * flow.grid.rho[k] * flow.grid.dz[k];
                        let passes = (-ABSORBS * above).exp();
                        cools[k] = COOLS * (left - passes) * flow.grid.thin[k] / HEAT_CAPACITY;
                        left = passes;
                    }
                    let soil = soaked(soils[c], (wet[c] / WET).min(1.0));
                    let open = sheets[c].light(depth, opens);
                    flow.given(c, &covers[c], [light, open], soil, weather.sea as f32)
                },
            )
            .collect();
        let before = if self.hour() < self.course.start().hour { self.morning.gives as f32 } else { 1.0 };
        for (c, [heat, water]) in given.into_iter().enumerate() {
            let part = before + (1.0 - before) * self.covers[c].water;
            self.flow.ground.heat[c] = part * heat;
            self.flow.ground.moisture[c] = part * water;
        }
        self.warmed = self.morning.warmed(self.course.start(), &self.covers, middle, self.hour());
    }

    /// How much more of the sky the layers of cloud far above cover in each column than in the weather around.
    fn moisture(&self) -> Moist {
        let above = self.day.layers(self.hour());
        let (square, flow) = (&self.square, &self.flow);
        let (n, nz, g) = (square.n, flow.grid.nz, &flow.grid);
        if !above.is_any() {
            return Moist::default();
        }
        // The levels of each layer, at least the one in its middle.
        let levels: [_; SLOTS] = std::array::from_fn(|s| {
            let (base, top) = layers::extent(s, &above.layers[s]);
            let [from, to] = [base, top].map(|z| g.centres.partition_point(|c| (*c as f64) < z));
            let middle = g.faces.partition_point(|z| (*z as f64) < 0.5 * (base + top)).clamp(1, nz) - 1;
            if from < to { from..to } else { middle..middle + 1 }
        });
        let own: Vec<[f32; SLOTS]> = (0..n * n)
            .into_par_iter()
            .map(|c| {
                let c = square.index([c % n, c / n]);
                std::array::from_fn(|s| {
                    if above.layers[s].cover <= 0.0 {
                        return 0.0;
                    }
                    let full = |k: usize| flow.vapour.full(k, flow.now.t[c * nz + k], flow.now.q[c * nz + k]);
                    let many = levels[s].len() as f64;
                    let mean = levels[s].clone().map(full).sum::<f64>() / many;
                    layers::covered(mean, layers::extent(s, &above.layers[s])) as f32
                })
            })
            .collect();
        if self.elsewhere.is_none() {
            return Moist::from(square.around as f64, square.corner, n, &own);
        }
        // What the air of the flight's own weather would make in the same way.
        let usual: [f32; SLOTS] = std::array::from_fn(|s| {
            let full = |k: usize| flow.vapour.full(k, self.around.t[k], self.around.q[k]);
            let mean = levels[s].clone().map(full).sum::<f64>() / levels[s].len() as f64;
            layers::covered(mean, layers::extent(s, &above.layers[s])) as f32
        });
        Moist::besides(square.around as f64, square.corner, n, &own, usual)
    }

    /// How much more of the sky the layers of cloud far above cover in each column than in the weather around.
    pub fn moist(&self) -> Arc<Moist> {
        self.moist.clone()
    }

    /// The weather goes on far around, and the pressure that drives the wind with it.
    fn change(&mut self) {
        // After the last hour that is known, a front may still be on its way over the country.
        if self.day.later().is_empty() && !self.day.differs() {
            return;
        }
        let weather = self.day.at(self.hour());
        let next = weather.background(&self.flow.grid, self.square.middle().0);
        // Lower down, the ground of the country warms the air already.
        let ground = weather.potential_on_ground() as f32;
        let above: Vec<f32> = next.t.iter().map(|t| (t - ground - 0.5).clamp(0.0, 1.0)).collect();
        let nz = self.flow.grid.nz;
        let b = &mut self.flow.background;
        let old = [&self.around.u, &self.around.v, &self.around.t, &self.around.q];
        let gains: Vec<Vec<f32>> = [&next.u, &next.v, &next.t, &next.q]
            .iter()
            .zip(old)
            .map(|(next, old)| next.iter().zip(old).map(|(next, old)| next - old).collect())
            .collect();
        for (field, gain) in [&mut b.u, &mut b.v, &mut b.t, &mut b.q].into_iter().zip(&gains) {
            field.iter_mut().zip(gain).for_each(|(value, gain)| *value += gain);
        }
        let now = &mut self.flow.now;
        for (i, (field, gain)) in
            [&mut now.u, &mut now.v, &mut now.t, &mut now.q].into_iter().zip(&gains).enumerate()
        {
            let gain: Vec<f32> =
                gain.iter().zip(&above).map(|(g, above)| if i < 2 { *g } else { g * above }).collect();
            if gain.iter().any(|g| *g != 0.0) {
                field.par_chunks_mut(nz).for_each(|column| {
                    column.iter_mut().zip(&gain).for_each(|(value, gain)| *value += gain);
                });
            }
        }
        (self.around.u, self.around.v, self.around.t, self.around.q) = (next.u, next.v, next.t, next.q);
        let since = self.flow.time - self.looked;
        if since < elsewhere::EVERY {
            return;
        }
        if let Some(before) = self.elsewhere.take() {
            self.look_around();
            if let Some(elsewhere) = &self.elsewhere {
                let first = &self.flow.open.first;
                elsewhere.goes_on(&before, &mut self.flow.now, &self.around, &above, first, since as f32);
            }
        }
    }

    /// Holds the air near the sides to that of the weather: warmed by the day over land, and not over the sea.
    fn hold(&mut self, dt: f32) {
        let Self { flow, around, held, covers, morning, warmed, elsewhere, sheets, .. } = self;
        let nz = flow.grid.nz;
        let lacks = |warmed: f64| -> Vec<[f32; 2]> {
            flow.grid.centres.iter().map(|z| morning.lacks(*z as f64, warmed).map(|v| v as f32)).collect()
        };
        let (land, sea) = (lacks(*warmed), lacks(0.0));
        let Flow { now, vapour, grid, .. } = flow;
        (
            now.u.par_chunks_mut(nz),
            now.v.par_chunks_mut(nz),
            now.w.par_chunks_mut(nz),
            now.t.par_chunks_mut(nz),
            now.q.par_chunks_mut(nz),
        )
            .into_par_iter()
            .enumerate()
            .filter(|(c, _)| held[*c].0 > 0.0)
            .for_each_init(
                || vec![[0.0; 4]; nz],
                |more, (c, (u, v, w, t, q))| {
                    let (rate, inwards) = held[c];
                    let wet = covers[c].water;
                    if let Some(elsewhere) = &*elsewhere {
                        elsewhere.above(c, more);
                    }
                    for k in 0..nz {
                        let more = more[k];
                        let wanted = [&around.u, &around.v, &around.t, &around.q];
                        let wanted: [f32; 4] = std::array::from_fn(|i| wanted[i][k] + more[i]);
                        let comes = (wanted[0] * inwards[0] + wanted[1] * inwards[1]) / LEAVING.1;
                        let r = dt * rate * (0.5 + 0.5 * comes).clamp(LEAVING.0, 1.0);
                        let r = if r.is_finite() { r / (1.0 + r) } else { 1.0 };
                        let lack = [0, 1].map(|i| land[k][i] + (sea[k][i] - land[k][i]) * wet);
                        u[k] += (wanted[0] - u[k]) * r;
                        v[k] += (wanted[1] - v[k]) * r;
                        w[k] -= w[k] * r;
                        let mut air = [wanted[2] - lack[0], (wanted[3] - lack[1]).max(0.2 * wanted[3])];
                        if sheets[c].has(k) {
                            let sheet = sheets[c].air(vapour, k, grid.centres[k], air[0]);
                            air = if sheet[1] > air[1] { sheet } else { air };
                        }
                        t[k] += (air[0] - t[k]) * r;
                        q[k] += (air[1] - q[k]) * r;
                    }
                },
            );
    }
}

/// Water that soil gives to the air as if it held it, from 0 to 1, if rain has left it so wet.
pub(super) fn soaked(soil: f32, wet: f32) -> f32 {
    soil + (1.0 - soil) * wet
}

/// How fast the air of each column is held to the weather, 1/s, and which way is inwards from the nearest side.
fn holds(square: &Square) -> Vec<(f32, [f32; 2])> {
    let n = square.n as i64;
    let of = |c: usize| {
        let [i, j] = [0, 1].map(|a| square.column(c)[a] - square.corner[a]);
        let sides = [(i, [1.0, 0.0]), (n - 1 - i, [-1.0, 0.0]), (j, [0.0, 1.0]), (n - 1 - j, [0.0, -1.0])];
        let (cells, inwards) = sides.into_iter().min_by_key(|(cells, _)| *cells).unwrap();
        let side = (cells as f32 + 0.5) / n as f32;
        (HELD * (1.0 - side / RIM).max(0.0).powi(2), inwards)
    };
    (0..square.n * square.n).map(of).collect()
}

impl Morning {
    /// The morning of a day whose weather is that of the flight at `start.hour`. It is known from the hour `known` on.
    fn before(start: &Weather, known: f64, covers: &[Cover], middle: (f64, f64)) -> Self {
        let up = |hour: f64| sun(start.day, hour, middle.0, middle.1)[2];
        // Back to sunrise, or from the darkest hour if the flight is at night.
        let mut from = start.hour;
        while from > start.hour - LONGEST && (up(from) > 0.0 || from > start.hour - 2.0) {
            from -= 0.25;
        }
        let low = (start.station - LOWEST).max(0.0);
        let whole = Self { from, low, top: start.mixed_to.max(low + 300.0), gives: 1.0, ..Self::default() };
        if known < from + 1.0 && known < start.hour {
            // The air of that hour is already right.
            return whole;
        }
        let [heat, water] = whole.given(start, covers, middle, start.hour);
        // That warms a layer up to the inversion, the lowest air most.
        let depth = (start.mixed_to - start.station).max(300.0);
        let mass = 1.1 * depth * depth / (2.0 * (whole.top - low));
        let colder = heat / HEAT_CAPACITY as f64 / mass;
        let gives = (ROOM * COLDEST / colder.max(1.0)).min(1.0);
        Self { colder: colder.clamp(0.0, COLDEST), drier: (gives * water / mass).max(0.0), gives, ..whole }
    }

    /// Heat, J/m², and water, kg/m², that land gives to the air until an hour, on average.
    fn given(&self, start: &Weather, covers: &[Cover], middle: (f64, f64), until: f64) -> [f64; 2] {
        const EVERY: f64 = 0.25;
        let land = Cover::mean(covers);
        let bright = (1.0 - start.dims()) * sheets::usual_light(start);
        let mut sum = [0.0; 2];
        let mut hour = self.from + EVERY / 2.0;
        while hour < until {
            let up = sun(start.day, hour, middle.0, middle.1)[2];
            let (direct, sky) = clear_sky(up);
            let light = (direct * up.max(0.0) + sky) * bright;
            let given = land.gives(light as f32, 1.0, start.soil as f32, start.temperature as f32);
            for (sum, given) in sum.iter_mut().zip(given) {
                *sum += given.max(0.0) as f64 * EVERY * 3600.0;
            }
            hour += EVERY;
        }
        sum
    }

    /// Part of the heat of the morning that land has given at an hour. No more is counted once the flight has begun.
    fn warmed(&self, start: &Weather, covers: &[Cover], middle: (f64, f64), hour: f64) -> f64 {
        if hour >= start.hour || self.colder <= 0.0 {
            return 1.0;
        }
        let all = self.given(start, covers, middle, start.hour)[0];
        (self.given(start, covers, middle, hour)[0] / all.max(1.0)).clamp(0.0, 1.0)
    }

    /// By how much air at a height above sea level is colder, K, and drier, kg per kg, than that of the flight.
    fn lacks(&self, z: f64, warmed: f64) -> [f64; 2] {
        let part = (1.0 - (z - self.low).max(0.0) / (self.top - self.low)).max(0.0) * (1.0 - warmed);
        [self.colder * part, self.drier * part]
    }
}

impl Country {
    /// Air of a column, counted in memory, at a height above sea level: wind east, north and up, m/s, potential
    /// temperature, K, water, kg per kg.
    pub fn look(&self, c: usize, z: f32) -> [f32; 5] {
        let (g, now) = (&self.flow.grid, &self.flow.now);
        let (n, nz) = (g.n, g.nz);
        let next = g.centres.partition_point(|c| *c <= z).clamp(1, nz - 1);
        let part = ((z - g.centres[next - 1]) / (g.centres[next] - g.centres[next - 1])).clamp(0.0, 1.0);
        let at =
            |field: &[f32], c: usize| field[c * nz + next - 1] * (1.0 - part) + field[c * nz + next] * part;
        let (i, j) = (c % n, c / n);
        let (east, north) = (j * n + (i + 1) % n, (j + 1) % n * n + i);
        [
            0.5 * (at(&now.u, c) + at(&now.u, east)),
            0.5 * (at(&now.v, c) + at(&now.v, north)),
            at(&now.w, c),
            at(&now.t, c) + REFERENCE,
            at(&now.q, c),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Thermals that were not saved once turned cumulus into closed layers until the next step.
    #[test]
    fn saved_air_is_whole() {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let place = Geodetic::from_degrees(43.4, 4.0, 0.0);
        let course = Course::from(Weather { hour: 13.0, ..Weather::default() });
        let mut region = Region::new(nowhere.clone(), place, CELLS, WIDTH);
        let mut air = Country::new(Land::of(&mut region), course.clone());
        air.flow.time = 12.0 * 3600.0;
        for _ in 0..5 {
            air.step();
        }
        assert!(air.mixing.thermals.iter().any(|w| *w > 0.5));
        let mut kept = Vec::new();
        air.save(&mut kept).unwrap();
        assert_eq!(kept.len(), Country::SAVED);
        let (again, _) = Country::load(nowhere, place, &course, &kept).expect("it can be read");
        assert!(again.mixing.thermals == air.mixing.thermals && again.mixing.top == air.mixing.top);
        // The air settles for a few seconds.
        let off = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(off(&again.flow.now.t, &air.flow.now.t) < 0.05);
        assert!(off(&again.flow.now.q, &air.flow.now.q) < 5e-5);
        assert!(again.wet == air.wet && again.rain.falls == air.rain.falls);
    }

    /// A chosen day has the same morning on high land as near the sea, and dry land under a high sun doesn't make a calm
    /// evening hot.
    #[test]
    fn mornings_suit_the_land_and_the_day() {
        let evening = |station: f64| Weather {
            hour: 18.0,
            temperature: 23.0,
            dew_point: 13.0,
            mixed_to: 820.0 + station,
            station,
            soil: 0.43,
            ..Weather::default()
        };
        let covers = [30, 20, 40].map(Cover::of);
        let lfnl = (43.8f64.to_radians(), 3.78f64.to_radians());
        let morning =
            |start: &Weather, middle: (f64, f64)| Morning::before(start, start.hour, &covers, middle);
        let (low, high) = (morning(&evening(180.0), lfnl), morning(&evening(1280.0), lfnl));
        assert!(low.gives == 1.0 && high.gives == 1.0);
        for above in [0.0, 300.0, 600.0, 1000.0] {
            let [here, there] = [low.lacks(180.0 + above, 0.0), high.lacks(1280.0 + above, 0.0)];
            println!("{above} m above the airfield, the morning lacks {here:?} and {there:?}");
            assert!((here[0] - there[0]).abs() < 0.01 && (here[1] - there[1]).abs() < 1e-5);
        }
        assert!((9.0..12.0).contains(&high.lacks(1280.0, 0.0)[0]));
        // The Kalahari in December.
        let dry = Weather { day: 350.0, hour: 16.5, temperature: 16.0, soil: 0.09, ..evening(1264.0) };
        let there = (-23.87f64.to_radians(), 17.98f64.to_radians());
        let gives = morning(&dry, there).gives;
        println!("it gives {gives:.2} of what the sun could");
        assert!((0.4..0.9).contains(&gives));
        // At noon, the air has room for all of it.
        let noon = Weather { hour: 11.5, mixed_to: 3000.0, ..dry };
        assert!(morning(&noon, there).gives == 1.0);
    }

    /// A sheet of low cloud holds as much water as real ones, takes most of the heat of the sun, and stays.
    #[test]
    #[ignore = "slow"]
    fn a_grey_day_is_cool() {
        let place = Geodetic::from_degrees(47.0, 3.0, 0.0);
        let day = |low: f64| {
            let start = Weather {
                hour: 10.0,
                temperature: 13.0,
                dew_point: 6.0,
                mixed_to: 1500.0,
                low,
                ..Weather::default()
            };
            let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
            let mut region = Region::new(nowhere, place, 32, WIDTH);
            let mut country = Country::new(Land::of(&mut region), Course::from(start));
            while country.hour() < 13.0 {
                country.step();
            }
            assert!(!country.is_lost());
            country
        };
        let [blue, grey] = [0.0, 0.9].map(day);
        // Away from the sides.
        let inside: Vec<usize> =
            (0..32 * 32).filter(|c| [c % 32, c / 32].iter().all(|i| (8..24).contains(i))).collect();
        let mean =
            |of: &dyn Fn(usize) -> f32| inside.iter().map(|c| of(*c)).sum::<f32>() / inside.len() as f32;
        let heat = |of: &Country| mean(&|c| of.flow.ground.heat[c]);
        let nz = grey.flow.grid.nz;
        let water = |c: usize| {
            let mut drops = vec![0.0; nz];
            let of = |field: &Vec<f32>| field[c * nz..(c + 1) * nz].to_vec();
            grey.flow.vapour.cloud(&of(&grey.flow.now.t), &of(&grey.flow.now.q), &mut drops);
            let low = (0..nz).filter(|k| sheets::is_low(grey.flow.grid.centres[*k] as f64));
            low.map(|k| 1000.0 * drops[k].max(0.0) * grey.flow.grid.rho[k] * grey.flow.grid.dz[k])
                .sum::<f32>()
        };
        let water = mean(&water);
        println!(
            "{:.0} W/m² below blue sky, {:.0} below {water:.0} g/m² of droplets",
            heat(&blue),
            heat(&grey)
        );
        assert!(blue.sheets().iter().all(|s| !s.is_any()) && grey.sheets().iter().all(|s| s.cover == 0.9));
        assert!((50.0..250.0).contains(&water));
        assert!((0.2..0.7).contains(&(heat(&grey) / heat(&blue))));
    }

    /// In moist air, most of it reaches the ground, unevenly. In dry air, most of weak rain dries up on its way, and cools
    /// that air. There is hardly any lightning.
    #[test]
    #[ignore = "slow"]
    fn the_rain_of_a_front_wets_the_ground() {
        const N: usize = 32;
        let place = Geodetic::from_degrees(47.0, 3.0, 0.0);
        let day = |rain: f64, dew_point: f64| {
            let start = Weather {
                hour: 10.0,
                temperature: 20.0,
                dew_point,
                mixed_to: 1500.0,
                middle: 1.0,
                rain,
                ..Weather::default()
            };
            let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
            let mut region = Region::new(nowhere, place, N, WIDTH);
            let mut country = Country::new(Land::of(&mut region), Course::from(start));
            let km2 = (WIDTH / N as f64 / 1000.0).powi(2) as f32;
            // What condenses and what reaches the ground, mm, once the first drops have arrived.
            let (mut comes, mut falls, mut flashes) = (0.0, vec![0.0; N * N], 0.0);
            while country.hour() < 13.0 {
                let dt = country.step();
                flashes += dt * country.rain.flashes.iter().sum::<f32>() * km2;
                if country.hour() > 11.0 {
                    comes += dt * country.rain.comes.iter().sum::<f32>() / (N * N) as f32;
                    let reaches = country.rain.reaches.iter().map(|r| r[0]);
                    falls.iter_mut().zip(reaches).for_each(|(sum, r)| *sum += dt * r);
                }
            }
            assert!(!country.is_lost());
            (country, comes, falls, flashes)
        };
        let warmth = |of: &Country| {
            (0..N * N).map(|c| of.flow.now.t[c * of.flow.grid.nz]).sum::<f32>() / (N * N) as f32
        };
        let left = [16.0, 6.0].map(|dew_point| {
            let (before, none, ..) = day(0.0, dew_point);
            let (after, comes, falls, flashes) = day(1.5, dew_point);
            let mean = falls.iter().sum::<f32>() / falls.len() as f32;
            let most = falls.iter().copied().fold(0.0, f32::max);
            let cooler = warmth(&before) - warmth(&after);
            println!("dew point {dew_point} °C: {comes:.2} mm condense, {mean:.2} reach the ground, {most:.1} at most, {cooler:.1} K cooler, {flashes:.1} flashes");
            assert!(none == 0.0 && flashes < 5.0);
            assert!(comes > 0.5 && most > 2.0 * mean, "none falls, or everywhere the same");
            assert!(cooler > 0.3 && (0..N * N).any(|c| after.wetness(c) > 0.9));
            mean / comes
        });
        assert!((0.5..1.0).contains(&left[0]) && left[1] < 0.7 * left[0], "{left:.2?} is left of the rain");
    }

    /// The wind freshens and turns from the west: first there, later in the east.
    #[test]
    #[ignore = "slow"]
    fn a_front_crosses_the_country() {
        let place = Geodetic::from_degrees(47.0, 3.0, 0.0);
        let start = Weather {
            hour: 7.0,
            wind_from: 200.0,
            wind_speed: 5.0,
            wind_aloft: 12.0,
            temperature: 22.0,
            ..Weather::default()
        };
        let later =
            Weather { hour: 10.0, wind_from: 290.0, wind_speed: 12.0, wind_aloft: 20.0, ..start.clone() };
        let course = Course::new(start, [later]).coming_to(place);
        let nowhere = Arc::new(Tileset::from_index(std::path::PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let mut country = Country::new(Land::of(&mut Region::new(nowhere, place, 64, WIDTH)), course.clone());
        let (mut off, mut apart, mut count) = (0.0, 0.0, 0.0);
        while country.hour() < 11.0 {
            country.step();
            assert!(!country.is_lost());
            if country.hour() < 8.0 {
                continue;
            }
            // 40 km west and east of the middle.
            let [west, east] = [12, 52].map(|i| {
                let c = country.square().index([i, 32]);
                let (x, y) = country.square().on_map(c);
                let [u, v, ..] = country.look(c, 4000.0);
                (
                    [u, v].map(|w| w as f64),
                    course.over(crate::geo::from_square(x, y), country.hour()).wind(4000.0),
                )
            });
            let far = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
            off += far(west.0, west.1) + far(east.0, east.1);
            apart += far(west.1, east.1) * 2.0;
            count += 2.0;
        }
        println!("off by {:.2} m/s, with {:.2} m/s between the sides", off / count, apart / count);
        assert!(apart / count > 3.0 && off < 0.4 * apart);
    }
}
