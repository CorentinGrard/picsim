//! Runs the simulation in the background, a little ahead of the glider, and tells the wind anywhere near it.
//!
//! The simulated square follows the glider. For whoever looks around far from it, a copy goes there and tells the wind,
//! while the clouds and the clock stay those of the glider.

use super::clouds::{Clouds, EXTINCTION, Layer, Picture, depth_of, opens, passes};
use super::country::{self, soaked};
use super::course::{Course, Soundings};
use super::flow::{Flow, GRAVITY, Ground, REFERENCE, alone};
use super::fog::Foggy;
use super::grid::{Grid, Openings};
use super::gusts::Gusts;
use super::layers::{ICE, Layers};
use super::local::{Around, Sky, Uneven};
use super::rain::liquid;
use super::region::{Region, Square, sunlight};
use super::shelter::{self, Shelters};
use super::storms::Stormy;
use super::surface::{Cover, sun};
use super::swell::{Forecast, Swell};
use super::wave::Waves;
pub use super::weather::Weather;
use crate::air::{Air, Water};
use crate::geo::{self, Frame, Geodetic};
use crate::tileset::Tileset;
use glam::DVec3;
use rayon::prelude::*;
use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

/// Size of the simulated square and of its cells.
#[derive(Clone, Debug)]
pub struct Detail {
    /// Cells along each side. Must be a multiple of 8.
    pub cells: usize,
    /// Width of a cell, metres.
    pub width: f64,
    /// Thickness of a cell in the lowest kilometres, metres.
    pub thickness: f64,
    /// Processor threads used while flying.
    pub threads: usize,
    /// Where to keep prepared air. Nothing is kept without it.
    pub saved: Option<PathBuf>,
    /// Whether the weather differs from place to place, as the air of the whole country makes it.
    pub local: bool,
}

impl Default for Detail {
    fn default() -> Self {
        Self { cells: 256, width: 40.0, thickness: 30.0, threads: 4, saved: None, local: true }
    }
}

/// The simulated air above a square of the world.
pub struct Atmosphere {
    pub region: Region,
    pub flow: Flow,
    /// What it is like now in the square, and far around.
    pub weather: Arc<Weather>,
    far: Weather,
    /// The country, if its air differs from place to place, and how the wind does so inside the square.
    around: Option<Around>,
    uneven: Option<Uneven>,
    /// Seconds since `differ` last looked.
    unseen: f32,
    /// How it goes on, if it changes, and the waves to come.
    course: Option<(Course, Forecast)>,
    covers: Vec<Cover>,
    /// Hour, UTC, at which `flow.time` was zero.
    began: f64,
    /// When the sunshine under a clear sky was last worked out, and the shadows of clouds.
    sunned: f64,
    shaded: f64,
    /// Whether the ground has not been warmed yet: it then takes its temperature at once.
    fresh: bool,
    /// Sunlight on the ground straight from the sun and from the sky, W/m², without clouds.
    light: (Vec<f32>, f32),
    /// Where to look for clouds.
    layer: Layer,
    /// Height above sea level up to which all levels are equally thin, metres.
    even: f64,
    guide: Guide,
}

/// Mountain waves need far more room than the simulated square. So above the thermals, the air is pulled
/// towards the waves worked out for the whole region: the usual way to run a detailed model inside a wide
/// one (nudging). Below, only the pressure and the air pushed down or up tell the thermals about them.
struct Guide {
    waves: Arc<Swell>,
    /// First level that is pulled anywhere.
    from: usize,
    /// How fast each level is pulled, 1/s, where the ground is low enough, and how fast at least, to calm the top.
    rate: Vec<f32>,
    calm: Vec<f32>,
    /// Movement in the waves (see `Waves::at`) for each column, from level `from` up, and where that column was.
    moves: Vec<[f32; 4]>,
    placed: Vec<[i64; 2]>,
    /// The next columns to look up again when the waves change.
    turn: usize,
    /// Usual temperature and water every 10 m from sea level, to know those of displaced air.
    usual: Vec<[f32; 2]>,
}

/// Steps in which all columns are looked up again when the waves change: a minute or so, while they take ten.
const TURNS: usize = 16;
/// How long the averages of the simulated air take to follow those of a real day, seconds: long enough for thermals to
/// make the air their own way, and short enough for a front to pass (Heinze and others 2017, Atmos. Chem. Phys. 17).
const DRAWN: f32 = 6.0 * 3600.0;
/// The same when the country tells what the air is like here: for what the air that thermals mix has in common, and for
/// the rest. Thermals turn it over in a quarter of an hour, and decide themselves how it is shared out.
const DRAWN_HERE: (f32, f32) = (1200.0, 7200.0);
/// How long the low wind takes to follow that of the country from one side of the square to the other, seconds, and in how
/// many parts each way. Thermals are left alone inside a part. That is only done as far as the wind differs more than so
/// much, m/s, as at the front of a sea breeze.
const LED: f32 = 600.0;
const PARTS: usize = 4;
const DIFFERS: f32 = 1.5;
/// How long warmth and water take to differ from one side of the square to the other as they do in the country, seconds.
/// That is short, because the wind and the weight of cool air work against it all the time. See `differ`.
const DIFFER: f32 = 60.0;
/// Seconds between two looks at them.
const DIFFER_EVERY: f32 = 15.0;
/// Thermals may be that much lower elsewhere than where the flight starts, as a part of their height.
const LOWER: f64 = 0.5;
/// Pull towards the waves above the thermals, 1/s: twice as fast as the wind crosses them, or they would be weaker.
const PULL: f32 = 0.02;
/// How far above the inversion, and above the ground, it starts, and over how much it grows, metres.
const FREE: (f32, f32, f32) = (300.0, 500.0, 400.0);

impl Guide {
    /// Thermals never reach lower than `lowest`, metres above the sea.
    fn new(region: &Region, flow: &Flow, weather: &Weather, lowest: f64, waves: Arc<Swell>) -> Self {
        let g = &flow.grid;
        let calm = flow.background.sponge.clone();
        let rate = Self::rates(g, &calm, lowest);
        let from = rate.iter().position(|r| *r > 0.0).unwrap_or(g.nz);
        let rate = Self::rates(g, &calm, weather.mixed_to.max(lowest));
        let columns = region.n * region.n;
        let moves = vec![[0.0; 4]; columns * (g.nz - from)];
        let placed = vec![[i64::MIN; 2]; columns];
        let mut guide = Self { waves, from, rate, calm, moves, placed, turn: 0, usual: Self::usual(flow) };
        guide.follow(region, flow);
        guide
    }

    /// How fast each level is pulled if thermals reach a height, metres above the sea.
    fn rates(grid: &Grid, calm: &[f32], thermals: f64) -> Vec<f32> {
        let start = thermals as f32 + FREE.0;
        let ramp = |z: f32| ((z - start) / FREE.2).clamp(0.0, 1.0);
        grid.centres.iter().zip(calm).map(|(z, calm)| PULL * ramp(*z) + calm).collect()
    }

    /// What it knows of the air around (see `usual`).
    fn usual(flow: &Flow) -> Vec<[f32; 2]> {
        let (g, b) = (&flow.grid, &flow.background);
        (0..(g.faces[g.nz] / 10.0) as usize + 200)
            .map(|i| {
                let z = i as f32 * 10.0;
                let k = g.centres.partition_point(|c| *c <= z).clamp(1, g.nz - 1) - 1;
                let part = ((z - g.centres[k]) / (g.centres[k + 1] - g.centres[k])).max(0.0);
                [&b.t, &b.q].map(|of| of[k] + (of[k + 1] - of[k]) * part)
            })
            .collect()
    }

    /// The air around has changed, and with it the height that thermals reach.
    fn adapt(&mut self, flow: &Flow, weather: &Weather) {
        self.usual = Self::usual(flow);
        self.rate = Self::rates(&flow.grid, &self.calm, weather.mixed_to);
        // Lower levels have no waves to follow.
        self.rate[..self.from].fill(0.0);
    }

    /// Forgets where the next columns were, so that `follow` finds the waves that they have now.
    fn look_again(&mut self) {
        let turn = self.turn;
        self.turn = (turn + 1) % TURNS;
        self.placed.iter_mut().skip(turn).step_by(TURNS).for_each(|p| *p = [i64::MIN; 2]);
    }

    /// Looks up the waves for columns that are somewhere else than before.
    fn follow(&mut self, region: &Region, flow: &Flow) {
        let (g, from, waves, time) = (&flow.grid, self.from, &self.waves, flow.time);
        let levels = g.nz - from;
        if levels == 0 {
            return;
        }
        let around = region.around() as f64;
        self.moves.par_chunks_mut(levels).zip(&mut self.placed).enumerate().for_each(|(c, (moves, was))| {
            let now = region.column(c);
            if *was == now {
                return;
            }
            *was = now;
            let place = ((now[0] as f64 + 0.5) / around, 1.0 - (now[1] as f64 + 0.5) / around);
            for (k, value) in moves.iter_mut().enumerate() {
                let level = from + k;
                *value = waves.at(place, g.centres[level] as f64, time);
                value[2] = waves.at(place, g.faces[level] as f64, time)[2];
            }
        });
    }

    fn pull(&self, region: &Region, flow: &mut Flow, dt: f32) {
        let nz = flow.grid.nz;
        let (from, levels) = (self.from, nz - self.from);
        if levels == 0 {
            return;
        }
        let Flow { now, background: b, open, grid, .. } = flow;
        let fields = (
            now.u.par_chunks_mut(nz),
            now.v.par_chunks_mut(nz),
            now.w.par_chunks_mut(nz),
            now.t.par_chunks_mut(nz),
            now.q.par_chunks_mut(nz),
        );
        let (moves, height, centres) = (&self.moves, &open.height, &grid.centres);
        let usual = |z: f32| self.usual[((z / 10.0).max(0.0) as usize).min(self.usual.len() - 1)];
        fields.into_par_iter().enumerate().for_each(|(c, (u, v, w, t, q))| {
            // The waves fade where opposite sides of the square meet.
            let part = region.inside(c);
            let ground = height[c] + FREE.1;
            for (k, [east, north, up, above]) in moves[c * levels..][..levels].iter().enumerate() {
                let k = from + k;
                let free = ((centres[k] - ground) / FREE.2).clamp(0.0, 1.0);
                let r = dt * self.rate[k] * free;
                let r = r / (1.0 + r);
                // Air that rose keeps its temperature and its water, which are those of lower down.
                let [warm, water] = usual(centres[k] - part * above);
                u[k] += (b.u[k] + part * east - u[k]) * r;
                v[k] += (b.v[k] + part * north - v[k]) * r;
                w[k] += (part * up - w[k]) * r;
                t[k] += (warm - t[k]) * r;
                q[k] += (water - q[k]) * r;
            }
        });
    }
}

/// Clouds may form that much lower than expected over cool or moist ground, metres, and than in most of the country.
const CLOUDS_LOWER: f64 = 500.0;
const CLOUDS_THERE: f64 = 100.0;
/// Hours for which the simulated air is ready to show the clouds of changing weather.
const CLOUDS_AHEAD: f64 = 4.0;
/// Seconds between two looks at the sun and at the shadows of clouds.
const SUN_MOVES: f64 = 120.0;
const SHADOWS_MOVE: f64 = 15.0;
/// How long the surface takes to follow the sunlight, seconds. Estimated: leaves and the first
/// millimetres of soil take one to a few minutes.
const GROUND_DELAY: f64 = 120.0;

impl Atmosphere {
    pub fn new(region: Region, weather: Weather, thickness: f64, began: f64) -> Self {
        let (lat, lon) = region.middle();
        let waves = Waves::new(region.tiles(), &weather, Geodetic { lat, lon, height: 0.0 });
        let waves = Arc::new(Swell::steady(Arc::new(waves)));
        Self::within(region, weather, thickness, (began, 0.0), waves, None)
    }

    /// The same when the waves are known, inside a country or not. `weather` is that far around. `clock` holds the hour,
    /// UTC, when the clock of the air was zero, and what it says, seconds.
    pub(super) fn within(
        region: Region,
        far: Weather,
        thickness: f64,
        clock: (f64, f64),
        waves: Arc<Swell>,
        around: Option<Around>,
    ) -> Self {
        Self::below(None, region, far, thickness, clock, waves, around)
    }

    /// The same, but the levels are as thin as `thickness` up to the height `even`, metres, if it is given.
    fn below(
        even: Option<f64>,
        mut region: Region,
        far: Weather,
        thickness: f64,
        clock: (f64, f64),
        waves: Arc<Swell>,
        around: Option<Around>,
    ) -> Self {
        let hour = clock.0 + clock.1 / 3600.0;
        let (relief, covers) = region.survey();
        let highest = relief.iter().copied().fold(0.0, f32::max) as f64;
        let (lat, lon) = region.middle();
        let middle = Geodetic { lat, lon, height: 0.0 };
        let weather = around.as_ref().map_or_else(|| far.clone(), |around| around.weather(middle, hour));
        // The air is ready for wherever the glider goes.
        let elsewhere = around.as_ref().map(|around| around.extent(hour));
        let top = elsewhere.map_or(weather.mixed_to, |(_, top)| top.max(weather.mixed_to));
        let even = even.unwrap_or(highest.max(top) + 400.0);
        let levels = Grid::levels(0.0, thickness as f32, even as f32, even as f32 + 2200.0);
        let grid = Grid::new(region.n, region.width() as f32, levels);
        let open = Openings::new(&grid, &relief);
        let background = weather.background(&grid, region.middle().0);
        let ground = Ground::even(&grid, 0.0, 0.05);
        let mut flow = Flow::new(grid, open, background, ground);
        // Something uneven, from which thermals can grow.
        let nz = flow.grid.nz;
        for c in 0..region.n * region.n {
            let first = flow.open.first[c] as usize;
            for k in first..(first + 6).min(nz) {
                flow.now.t[c * nz + k] += ((c * 7919 + k * 104_729) % 1009) as f32 / 1009.0 * 0.2 - 0.1;
            }
        }
        let g = &flow.grid;
        let base = elsewhere.map_or(f64::MAX, |(base, _)| base.min(1e5) + CLOUDS_LOWER - CLOUDS_THERE);
        let lowest = weather.condensation().min(base) - CLOUDS_LOWER;
        let from = g.faces.partition_point(|&z| (z as f64) < lowest).min(nz - 8);
        let to = g.faces.partition_point(|&z| (z as f64) < even).min(nz);
        let layer = Layer { from: from.min(to - 8), to };
        let lowest = if around.is_some() { LOWER * weather.mixed_to } else { weather.mixed_to };
        let guide = Guide::new(&region, &flow, &weather, lowest, waves);
        // The guide now does the work of the sponge, which would flatten the waves.
        flow.background.sponge.fill(0.0);
        let mut air = Self {
            region,
            flow,
            weather: Arc::new(weather),
            far,
            around,
            uneven: None,
            unseen: 0.0,
            course: None,
            covers,
            began: clock.0,
            sunned: f64::MIN,
            shaded: f64::MIN,
            fresh: true,
            light: (Vec::new(), 0.0),
            layer,
            even,
            guide,
        };
        air.flow.time = clock.1;
        air.uneven = air.unevenness();
        air.superpose(None);
        air.shine();
        air
    }

    /// The same air on a finer grid. `region` must be the one this one was made coarser from.
    fn refined(mut self, region: Region, thickness: f64) -> Self {
        let waves = self.guide.waves.clone();
        let clock = (self.began, self.flow.time);
        let mut fine = Self::within(region, self.far.clone(), thickness, clock, waves, self.around.take());
        let ground = Ground::even(&fine.flow.grid, 0.0, 0.05);
        let open = Openings::new(&fine.flow.grid, &fine.region.survey().0);
        let (grid, background) = (fine.flow.grid.clone(), fine.flow.background.clone());
        fine.flow = self.flow.refined(grid, open, background, ground);
        (fine.sunned, fine.fresh) = (f64::MIN, true);
        fine.shine();
        fine
    }

    /// Hour of the day, UTC.
    pub fn hour(&self) -> f64 {
        self.began + self.flow.time / 3600.0
    }

    /// Direction of the sun: east, north, up.
    pub fn sun(&self) -> [f64; 3] {
        let (lat, lon) = self.region.middle();
        sun(self.weather.day, self.hour(), lat, lon)
    }

    /// The clouds at this instant.
    pub fn clouds(&self) -> Clouds {
        Clouds::new(&self.flow, &self.region, self.layer, self.sun())
    }

    /// Heat and water that the ground gives to the air, under the present sun and clouds.
    fn shine(&mut self) {
        let time = self.flow.time;
        if time - self.sunned >= SUN_MOVES {
            self.sunned = time;
            self.shaded = f64::MIN;
            self.light = sunlight(&self.flow.grid, &self.flow.open, self.sun());
            for (roughness, cover) in self.flow.ground.roughness.iter_mut().zip(&self.covers) {
                *roughness = cover.roughness;
            }
        }
        if time - self.shaded < SHADOWS_MOVE {
            return;
        }
        self.shaded = time;
        let mut shade = self.clouds().shade;
        if let Some(storms) = self.storms() {
            let (square, hour) = (self.region.square(), self.hour());
            let dims = |(c, shade): (usize, &mut f32)| *shade *= storms.sunlight(square.on_map(c), hour);
            shade.par_iter_mut().enumerate().for_each(dims);
        }
        if let Some(fog) = self.fog() {
            let (square, hour, open, sun) = (self.region.square(), self.hour(), &self.flow.open, self.sun());
            // Partly the same clouds as those above: they count once.
            let dims = |(c, shade): (usize, &mut f32)| {
                *shade = shade.min(passes(fog.towards_sun(square.on_map(c), open.height[c], hour, sun)))
            };
            shade.par_iter_mut().enumerate().for_each(dims);
        }
        let above = self.layers();
        let bright: Vec<f32> = if above.is_any() {
            let (square, sun, height) = (self.region.square(), self.sun(), &self.flow.open.height);
            let fine = self.region.width();
            let light = |c: usize| above.sunlight(square.on_map(c), height[c] as f64, sun, fine)[0];
            (0..shade.len()).into_par_iter().map(light).collect()
        } else {
            vec![1.0; shade.len()]
        };
        let (soil, sea) = (self.weather.soil as f32, self.weather.sea as f32);
        let mut soils = vec![soil; shade.len()];
        if let Some(wet) = self.around.as_ref().and_then(|around| around.wet(self.hour())) {
            let square = self.region.square();
            soils
                .par_iter_mut()
                .enumerate()
                .for_each(|(c, soil)| *soil = soaked(*soil, wet(square.on_map(c))));
        }
        let (direct, sky) = &self.light;
        let part = if self.fresh { 1.0 } else { 1.0 - (-SHADOWS_MOVE / GROUND_DELAY).exp() as f32 };
        self.fresh = false;
        let flow = &mut self.flow;
        for c in 0..shade.len() {
            // Clouds also brighten the sky around them, which is left out.
            let light = (direct[c] + sky) * shade[c] * bright[c];
            let open = opens(depth_of(shade[c]));
            let given = flow.given(c, &self.covers[c], [light, open], soils[c], sea);
            for (now, given) in
                [&mut flow.ground.heat[c], &mut flow.ground.moisture[c]].into_iter().zip(given)
            {
                *now += (given - *now) * part;
            }
        }
        let columns = flow.ground.heat.len() as f32;
        let mean = flow.ground.heat.iter().sum::<f32>() / columns;
        let ground = flow.open.height.iter().sum::<f32>() / columns;
        let top = self.weather.mixed_to.min(self.weather.condensation()) as f32;
        let depth = (top - ground).max(200.0);
        flow.gusts = (GRAVITY / REFERENCE * (mean / 1200.0).max(0.0) * depth).cbrt();
    }

    /// The layers of cloud far above the thermals.
    pub fn layers(&self) -> Layers {
        match (&self.around, &self.course) {
            (Some(around), _) => around.layers(self.hour()),
            (None, Some((course, _))) => course.layers(self.hour()),
            (None, None) => Course::from(self.far.clone()).layers(self.hour()),
        }
    }

    /// Showers and storms of the country, if there are any.
    pub fn storms(&self) -> Option<Stormy> {
        self.around.as_ref()?.storms(self.hour())
    }

    /// Fog and low cloud of the country, if there are any.
    pub fn fog(&self) -> Option<Foggy> {
        self.around.as_ref()?.fog(self.hour())
    }

    /// Where cumulus stand over the country, if the weather differs from place to place.
    pub fn sky(&self) -> Option<Sky> {
        self.around.as_ref().map(|around| around.sky(self.hour()))
    }

    /// Strength of thermals to expect, m/s (Deardorff's convective velocity scale).
    pub fn convective_velocity(&self) -> f32 {
        self.flow.gusts
    }

    /// Writes the state of the air, so that the same day can start without a warm-up.
    fn save(&self, path: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(path.parent().unwrap())?;
        let part = path.with_extension("part");
        let mut file = Summed { to: BufWriter::new(File::create(&part)?), sum: DefaultHasher::new() };
        file.write_all(&self.flow.time.to_le_bytes())?;
        for corner in self.region.corner {
            file.write_all(&corner.to_le_bytes())?;
        }
        // Worked out again, it would be another one: the country has changed since the levels were made.
        file.write_all(&self.even.to_le_bytes())?;
        let now = &self.flow.now;
        let mut bytes = Vec::new();
        for field in [&now.u, &now.v, &now.w, &now.t, &now.q] {
            for values in field.chunks(1 << 16) {
                bytes.clear();
                bytes.extend(values.iter().flat_map(|v| v.to_le_bytes()));
                file.write_all(&bytes)?;
            }
        }
        if let Some(around) = &self.around {
            around.save(&mut file)?;
        }
        let Summed { mut to, sum } = file;
        to.write_all(&sum.finish().to_le_bytes())?;
        to.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        std::fs::rename(part, path)
    }

    /// Air that was saved, for a flight that starts at `place` with this weather.
    fn load(
        path: &Path,
        mut region: Region,
        course: &Course,
        detail: &Detail,
        place: Geodetic,
    ) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        // One wrong number would spread through the whole air.
        let (bytes, last) = bytes.split_last_chunk()?;
        let mut sum = DefaultHasher::new();
        sum.write(bytes);
        if sum.finish() != u64::from_le_bytes(*last) {
            return None;
        }
        let word = |i: usize| Some(<[u8; 8]>::try_from(bytes.get(i * 8..i * 8 + 8)?).unwrap());
        let time = f64::from_le_bytes(word(0)?);
        region.corner = [i64::from_le_bytes(word(1)?), i64::from_le_bytes(word(2)?)];
        let even = f64::from_le_bytes(word(3)?);
        // The country comes last.
        let country = if detail.local { Around::SAVED } else { 0 };
        let (own, country) = bytes.split_at(bytes.len().checked_sub(country)?);
        let mut around = None;
        if detail.local {
            around = Some(Around::load(region.tiles().clone(), place, course, country)?);
        }
        let (lat, lon) = region.middle();
        let middle = Geodetic { lat, lon, height: 0.0 };
        let waves = Swell::steady(Arc::new(Waves::new(region.tiles(), course.start(), middle)));
        let clock = (began(course.start().hour), time);
        let far = course.start().clone();
        let mut air = Self::below(Some(even), region, far, detail.thickness, clock, Arc::new(waves), around);
        let (cells, fields) = (air.flow.grid.cells(), own.get(32..)?);
        if fields.len() != cells * 20 {
            return None;
        }
        let now = &mut air.flow.now;
        for (field, bytes) in [&mut now.u, &mut now.v, &mut now.w, &mut now.t, &mut now.q]
            .into_iter()
            .zip(fields.chunks(cells * 4))
        {
            for (value, b) in field.iter_mut().zip(bytes.as_chunks().0) {
                *value = f32::from_le_bytes(*b);
            }
        }
        (air.sunned, air.fresh) = (f64::MIN, true);
        air.shine();
        air.flow.settle();
        Some(air)
    }

    pub fn step(&mut self, place: Geodetic) -> f32 {
        let before = self.region.square();
        if self.region.follow(place, 4) {
            self.arrive(before);
            let (relief, covers) = self.region.survey();
            self.covers = covers;
            let mut grid = self.flow.grid.clone();
            grid.dx = self.region.width() as f32;
            self.flow.reshape(grid.dx, Openings::new(&grid, &relief));
            self.sunned = f64::MIN;
            if self.guide.waves.far_from(place) {
                let swell = match &mut self.course {
                    Some((_, forecast)) => forecast.elsewhere(place, self.flow.time),
                    None => Swell::steady(Arc::new(Waves::new(self.region.tiles(), &self.far, place))),
                };
                self.guide.waves = Arc::new(swell);
                self.guide.placed.fill([i64::MIN; 2]);
            }
            self.guide.follow(&self.region, &self.flow);
        }
        self.shine();
        let dt = self.flow.step();
        alone(&self.flow.single.clone(), || {
            self.change(dt);
            self.guide.pull(&self.region, &mut self.flow, dt);
            self.lead(dt);
            self.differ(dt);
        });
        dt
    }

    /// A copy of this air that can go and see what the wind is like elsewhere (see `scout`). Its cells are twice as wide
    /// and as thick: it takes an eighth of the memory, and `Patch::wide` shows no finer ones.
    fn coarser(&self) -> Self {
        let (thickness, waves) = (2.0 * self.flow.grid.dz[0] as f64, self.guide.waves.clone());
        let (clock, around) = ((self.began, self.flow.time), self.around.as_ref().map(Around::seen));
        let mut coarse =
            Self::within(self.region.coarser(), self.far.clone(), thickness, clock, waves, around);
        let ground = Ground::even(&coarse.flow.grid, 0.0, 0.05);
        let open = Openings::new(&coarse.flow.grid, &coarse.region.survey().0);
        let (grid, background) = (coarse.flow.grid.clone(), coarse.flow.background.clone());
        coarse.flow = self.flow.coarser(grid, open, background, ground);
        (coarse.sunned, coarse.fresh) = (f64::MIN, true);
        coarse.shine();
        coarse
    }

    /// Goes to `place` and lets the air there get used to the ground, at the present time of `air`: its own time does
    /// not pass.
    fn scout(&mut self, air: &Self, place: Geodetic) {
        self.flow.time = air.flow.time;
        self.far = air.far.clone();
        self.around = air.around.as_ref().map(Around::seen);
        self.flow.single = None;
        self.step(place);
        self.flow.time = air.flow.time;
    }

    /// Middle of the square, at sea level.
    fn middle(&self) -> Geodetic {
        let (lat, lon) = self.region.middle();
        Geodetic { lat, lon, height: 0.0 }
    }

    /// How the low air of the country differs inside the square.
    fn unevenness(&self) -> Option<Uneven> {
        let reach = self.region.width() * self.region.n as f64 / 2.0;
        let heights = &self.flow.grid.centres;
        self.around.as_ref().map(|around| around.uneven(self.middle(), self.hour(), reach, heights))
    }

    /// The square has come from `before`: its air becomes that of the place where it is now. What thermals and waves
    /// have added to it stays.
    fn arrive(&mut self, before: Square) {
        let Some(around) = &self.around else { return };
        let weather = around.weather(self.middle(), self.hour());
        let next = weather.background(&self.flow.grid, self.region.middle().0);
        let old = self.uneven.take().map(|uneven| (uneven, before));
        self.uneven = self.unevenness();
        let Flow { now, background: b, grid, .. } = &mut self.flow;
        let of = |field: &mut [f32], next: &[f32], old: &[f32]| {
            field.par_chunks_mut(grid.nz).for_each(|column| {
                for ((value, next), old) in column.iter_mut().zip(next).zip(old) {
                    *value += next - old;
                }
            });
        };
        of(&mut now.u, &next.u, &b.u);
        of(&mut now.v, &next.v, &b.v);
        of(&mut now.t, &next.t, &b.t);
        of(&mut now.q, &next.q, &b.q);
        (b.u, b.v, b.t, b.q) = (next.u, next.v, next.t, next.q);
        self.superpose(old);
        self.weather = Arc::new(weather);
        self.guide.adapt(&self.flow, &self.weather);
    }

    /// Adds to the air how it differs from place to place, instead of how it did where the square was before.
    fn superpose(&mut self, before: Option<(Uneven, Square)>) {
        let Some(uneven) = &self.uneven else { return };
        let (square, nz) = (self.region.square(), self.flow.grid.nz);
        let now = &mut self.flow.now;
        let fields = (
            now.u.par_chunks_mut(nz),
            now.v.par_chunks_mut(nz),
            now.t.par_chunks_mut(nz),
            now.q.par_chunks_mut(nz),
        );
        fields.into_par_iter().enumerate().for_each(|(c, (u, v, t, q))| {
            let mut add = |uneven: &Uneven, square: &Square, sign: f32| {
                for (air, part) in uneven.near(square.place(c)) {
                    let part = part * square.inside(c) * sign;
                    for (i, field) in [&mut *u, &mut *v, &mut *t, &mut *q].into_iter().enumerate() {
                        field.iter_mut().zip(air).for_each(|(value, air)| *value += air[i] * part);
                    }
                }
            };
            add(uneven, &square, 1.0);
            if let Some((uneven, square)) = &before {
                add(uneven, square, -1.0);
            }
        });
    }

    /// Leaves to the country how warm and how moist the low air is from one side of the square to the other. Differences
    /// that thermals make grow wider for hours, until they fill the square: clouds would then stand in one band, and again
    /// in each square beside it. Smaller ones are left alone. Weather models keep to what is around them in the same way
    /// (von Storch and others 2000, Mon. Wea. Rev. 128).
    fn differ(&mut self, dt: f32) {
        self.unseen += dt;
        let Some(uneven) = self.uneven.as_ref().filter(|_| self.unseen >= DIFFER_EVERY) else { return };
        let dt = std::mem::take(&mut self.unseen);
        let (square, n, nz) = (self.region.square(), self.region.n, self.flow.grid.nz);
        let Flow { now, open, grid, .. } = &mut self.flow;
        let levels =
            grid.centres.partition_point(|z| (*z as f64) < self.weather.mixed_to).max(uneven.mixed).min(nz);
        // The widest waves that fit into the square: along it, across it, and both ways at once.
        const WAVES: usize = 8;
        let turn = std::f32::consts::TAU / n as f32;
        let waves = |c: usize| -> [f32; WAVES] {
            let (i, j) = (c % n, c / n);
            let [a, b, c, d] = [i, j, i + j, i + n - j].map(|at| (at as f32 * turn).sin_cos());
            [a.0, a.1, b.0, b.1, c.0, c.1, d.0, d.1]
        };
        // What each level lacks, in warmth and in water: the number of places, sums of the waves, of their squares and of
        // what is missing, and that times the waves. Every other column each way tells enough.
        #[derive(Clone, Copy, Default)]
        struct Sums {
            count: f64,
            waves: [f64; WAVES],
            squares: [f64; WAVES],
            lacks: [f64; 2],
            both: [[f64; WAVES]; 2],
        }
        let none = || vec![Sums::default(); levels];
        let sums = (0..n * n / 4)
            .into_par_iter()
            .fold(none, |mut sums, a| {
                let c = a / (n / 2) * 2 * n + a % (n / 2) * 2;
                let (waves, inside, near) = (waves(c), square.inside(c), uneven.near(square.place(c)));
                for k in open.first[c] as usize..levels {
                    let wanted =
                        |i: usize| near.iter().map(|(air, part)| air[k][i] * part).sum::<f32>() * inside;
                    let lacks = [wanted(2) - now.t[c * nz + k], wanted(3) - now.q[c * nz + k]];
                    let sum = &mut sums[k];
                    sum.count += 1.0;
                    for (m, wave) in waves.iter().enumerate() {
                        sum.waves[m] += *wave as f64;
                        sum.squares[m] += (wave * wave) as f64;
                        (0..2).for_each(|f| sum.both[f][m] += (lacks[f] * wave) as f64);
                    }
                    (0..2).for_each(|f| sum.lacks[f] += lacks[f] as f64);
                }
                sums
            })
            .reduce(none, |mut a, b| {
                for (a, b) in a.iter_mut().zip(b) {
                    a.count += b.count;
                    for m in 0..WAVES {
                        a.waves[m] += b.waves[m];
                        a.squares[m] += b.squares[m];
                        (0..2).for_each(|f| a.both[f][m] += b.both[f][m]);
                    }
                    (0..2).for_each(|f| a.lacks[f] += b.lacks[f]);
                }
                a
            });
        // How much of each wave to add, and what keeps the average of the level.
        let part = (dt / (DIFFER + dt)) as f64;
        let gains: Vec<[([f32; WAVES], f32); 2]> = sums
            .iter()
            .map(|s| {
                [0, 1].map(|f| {
                    let count = s.count.max(1.0);
                    let gain: [f64; WAVES] = std::array::from_fn(|m| {
                        let varies = s.squares[m] - s.waves[m] * s.waves[m] / count;
                        part * (s.both[f][m] - s.lacks[f] * s.waves[m] / count) / varies.max(0.1 * count)
                    });
                    let mean = (0..WAVES).map(|m| gain[m] * s.waves[m] / count).sum::<f64>();
                    (gain.map(|g| g as f32), mean as f32)
                })
            })
            .collect();
        (now.t.par_chunks_mut(nz), now.q.par_chunks_mut(nz)).into_par_iter().enumerate().for_each(
            |(c, (t, q))| {
                let waves = waves(c);
                for (k, gains) in gains.iter().enumerate() {
                    let more = |(gain, mean): &([f32; WAVES], f32)| {
                        gain.iter().zip(&waves).map(|(gain, wave)| gain * wave).sum::<f32>() - mean
                    };
                    t[k] += more(&gains[0]);
                    q[k] += more(&gains[1]);
                }
            },
        );
    }

    /// Leads the low wind to that of the country in each part of the square, compared with the average.
    fn lead(&mut self, dt: f32) {
        let Some(uneven) = &self.uneven else { return };
        let rate = dt / LED / (1.0 + (DIFFERS / uneven.most.max(1e-3)).powi(2));
        // A twentieth of the full rate hardly shows.
        if rate < 0.05 * dt / LED {
            return;
        }
        let (square, nz, n) = (self.region.square(), self.flow.grid.nz, self.region.n);
        let wide = n / PARTS;
        let now = &mut self.flow.now;
        let (u, v) = (&now.u, &now.v);
        // What is missing in each part: the wind of the country there less that of the simulated air.
        let mut lacks: Vec<Vec<[f32; 2]>> = (0..PARTS * PARTS)
            .into_par_iter()
            .map(|p| {
                let mut lack = vec![[0.0f32; 2]; nz];
                for j in 0..wide {
                    for i in 0..wide {
                        let c = (p / PARTS * wide + j) * n + p % PARTS * wide + i;
                        for ((lack, u), v) in lack.iter_mut().zip(&u[c * nz..]).zip(&v[c * nz..]) {
                            lack[0] -= u;
                            lack[1] -= v;
                        }
                        // The country is smooth: every fourth column tells enough.
                        if i % 4 == 2 && j % 4 == 2 {
                            for (wind, part) in uneven.near(square.place(c)) {
                                let part = 16.0 * part * square.inside(c);
                                for (lack, wind) in lack.iter_mut().zip(wind) {
                                    (0..2).for_each(|a| lack[a] += wind[a] * part);
                                }
                            }
                        }
                    }
                }
                lack.iter_mut().for_each(|l| *l = l.map(|l| l / (wide * wide) as f32));
                lack
            })
            .collect();
        for k in 0..nz {
            let mean = [0, 1].map(|a| lacks.iter().map(|l| l[k][a]).sum::<f32>() / (PARTS * PARTS) as f32);
            // Above the thermals, the waves lead.
            let own = if self.guide.rate[k] > 0.0 { 0.0 } else { rate };
            lacks.iter_mut().for_each(|l| (0..2).for_each(|a| l[k][a] = (l[k][a] - mean[a]) * own));
        }
        (now.u.par_chunks_mut(nz), now.v.par_chunks_mut(nz)).into_par_iter().enumerate().for_each(
            |(c, (u, v))| {
                let split = |at: usize| {
                    let at = (at as f32 + 0.5) / wide as f32 + PARTS as f32 - 0.5;
                    (at as usize, at.fract())
                };
                let ((i, fx), (j, fy)) = (split(c % n), split(c / n));
                for (di, dj, part) in [
                    (0, 0, (1.0 - fx) * (1.0 - fy)),
                    (1, 0, fx * (1.0 - fy)),
                    (0, 1, (1.0 - fx) * fy),
                    (1, 1, fx * fy),
                ] {
                    let lack = &lacks[(j + dj) % PARTS * PARTS + (i + di) % PARTS];
                    for ((u, v), lack) in u.iter_mut().zip(v.iter_mut()).zip(lack) {
                        *u += lack[0] * part;
                        *v += lack[1] * part;
                    }
                }
            },
        );
    }

    /// Lets the weather change from now on. Clouds must not have been shown yet.
    pub fn goes_on(&mut self, course: Course) {
        if let Some(around) = &mut self.around {
            around.goes_on(&course);
        }
        if course.later().is_empty() {
            return;
        }
        // Clouds may form lower later. At night they would touch the ground, but by then thermals make none.
        let soon = course.later().iter().filter(|w| w.hour <= self.hour() + CLOUDS_AHEAD);
        let lowest = soon.map(Weather::condensation).fold(f64::MAX, f64::min) - CLOUDS_LOWER;
        let from = self.flow.grid.faces.partition_point(|&z| (z as f64) < lowest);
        self.layer.from = self.layer.from.min(from);
        let place = self.middle();
        let now = self.guide.waves.last();
        let (forecast, swell) = Forecast::new(
            course.clone(),
            self.began,
            self.region.tiles().clone(),
            place,
            now,
            self.flow.time,
        );
        self.guide.waves = Arc::new(swell);
        self.course = Some((course, forecast));
    }

    /// The weather changes far around, as it did in the last `dt` seconds, and the simulated air follows.
    fn change(&mut self, dt: f32) {
        let (hour, middle) = (self.hour(), self.middle());
        if self.course.is_none() && self.around.is_none() {
            return;
        }
        if let Some((course, _)) = &self.course {
            self.far = course.over((middle.lat, middle.lon), hour);
        }
        let weather = match &mut self.around {
            Some(around) => {
                around.advance(hour, middle);
                around.weather(middle, hour)
            }
            None => self.far.clone(),
        };
        let next = weather.background(&self.flow.grid, middle.lat);
        // The air that thermals reach is warmed from below, by the simulated ground. The service's own warming would
        // come on top of it.
        let ground = weather.potential_on_ground() as f32;
        let above: Vec<f32> = next.t.iter().map(|t| (t - ground - 0.5).clamp(0.0, 1.0)).collect();
        let (together, rest) = match &weather.profile {
            _ if self.around.is_some() => DRAWN_HERE,
            Some(_) => (DRAWN, DRAWN),
            None => (f32::INFINITY, f32::INFINITY),
        };
        self.flow.carry(next, &above, dt / rest, dt / together);
        self.weather = Arc::new(weather);
        self.guide.adapt(&self.flow, &self.weather);
        self.uneven = self.unevenness();
        let Some((_, forecast)) = &mut self.course else { return };
        if let Some(swell) = forecast.next(&self.guide.waves, self.flow.time) {
            if swell.stays() {
                self.guide.placed.fill([i64::MIN; 2]);
            }
            self.guide.waves = Arc::new(swell);
        }
        if !self.guide.waves.stays() {
            self.guide.look_again();
        }
        self.guide.follow(&self.region, &self.flow);
    }
}

/// Cells along the side of the part handed to the glider.
const SIDE: usize = 48;
/// The same for the larger part that shows the wind, where a cell stands for `MERGED` ones each way.
const WIDE: usize = 76;
const MERGED: usize = 2;

/// The wind around the glider at one instant.
pub struct Patch {
    pub time: f64,
    /// Cells along each side.
    pub(super) side: usize,
    pub(super) corner: [i64; 2],
    /// Cells around the earth, and the width of one, metres.
    pub(super) around: f64,
    pub(super) width: f32,
    /// Simulated cells in each of them, each way.
    merged: usize,
    centres: Vec<f32>,
    faces: Vec<f32>,
    /// East, north, up, and the cube root of the dissipation.
    values: Vec<[f32; 4]>,
    /// Droplets of cloud that are water, not ice, kg/m³. Negative in clear air: how much it lacks for the first ones.
    /// Only close to the glider.
    droplets: Vec<f32>,
    height: Vec<f32>,
    roughness: Vec<f32>,
    weather: Arc<Weather>,
    waves: Arc<Swell>,
    pub(super) storms: Option<Stormy>,
    pub(super) fog: Option<Foggy>,
    pub(super) layers: Layers,
    /// Part of the lower ones that is still liquid.
    droplets_above: [f64; ICE],
    /// Hour, UTC, at that instant.
    pub(super) hour: f64,
}

/// The scheme itself also wears eddies out. Measured in `examples/convection.rs`: the model sees 0.3
/// where aircraft found about 0.5 (Kaimal and others 1976, Caughey and Palmer 1979).
const HIDDEN_DISSIPATION: f32 = 1.6;

impl Patch {
    pub fn new(air: &Atmosphere, place: Geodetic) -> Self {
        Self::cut(air, place, SIDE, 1)
    }

    /// A larger and coarser part, to look at the wind from afar. A cell stands for `merged` ones each way.
    pub fn wide(air: &Atmosphere, place: Geodetic, merged: usize) -> Self {
        Self::cut(air, place, WIDE.min(air.region.n / merged), merged)
    }

    /// `side` cells each way, each of them the average of `merged` ones each way.
    fn cut(air: &Atmosphere, place: Geodetic, side: usize, merged: usize) -> Self {
        let (flow, region) = (&air.flow, &air.region);
        let (n, nz) = (region.n, flow.grid.nz);
        let corner = region.cells(place).map(|c| (c / merged as f64).round() as i64 - side as i64 / 2);
        let layers = air.layers();
        let sounding = air.weather.sounding();
        let droplets_above = std::array::from_fn(|slot| {
            let layer = &layers.layers[slot];
            liquid(sounding.at(0.5 * (layer.base + layer.top)).1 as f32) as f64
        });
        let mut patch = Self {
            time: flow.time,
            side,
            corner,
            around: region.around() as f64 / merged as f64,
            width: flow.grid.dx * merged as f32,
            merged,
            centres: flow.grid.centres.clone(),
            faces: flow.grid.faces[..nz].to_vec(),
            values: Vec::with_capacity(side * side * nz),
            droplets: Vec::new(),
            height: Vec::with_capacity(side * side),
            roughness: Vec::with_capacity(side * side),
            weather: air.weather.clone(),
            waves: air.guide.waves.clone(),
            storms: air.storms(),
            layers,
            droplets_above,
            fog: air.fog(),
            hour: air.hour(),
        };
        let wrap = |a: i64| a.rem_euclid(n as i64) as usize;
        let m = merged as i64;
        for j in 0..side as i64 {
            for i in 0..side as i64 {
                let column =
                    |x: i64, y: i64| wrap((corner[1] + j) * m + y) * n + wrap((corner[0] + i) * m + x);
                let mean = |of: &dyn Fn(usize) -> f32| {
                    (0..m * m).map(|a| of(column(a % m, a / m))).sum::<f32>() / (m * m) as f32
                };
                patch.height.push(mean(&|c| flow.open.height[c]));
                patch.roughness.push(mean(&|c| flow.ground.roughness[c]));
                for k in 0..nz {
                    // Winds are known on the west and south faces of cells.
                    let u = (0..m).map(|y| flow.now.u[column(0, y) * nz + k]).sum::<f32>() / m as f32;
                    let v = (0..m).map(|x| flow.now.v[column(x, 0) * nz + k]).sum::<f32>() / m as f32;
                    let w = mean(&|c| flow.now.w[c * nz + k]);
                    let fading = mean(&|c| (HIDDEN_DISSIPATION * flow.dissipation(c, k)).cbrt());
                    patch.values.push([u, v, w, fading]);
                }
            }
        }
        if merged == 1 {
            patch.droplets = vec![0.0; side * side * nz];
            for (own, droplets) in patch.droplets.chunks_exact_mut(nz).enumerate() {
                let (i, j) = ((own % side) as i64, (own / side) as i64);
                let c = (wrap(corner[1] + j) * n + wrap(corner[0] + i)) * nz;
                flow.vapour.excess(&flow.now.t[c..c + nz], &flow.now.q[c..c + nz], droplets);
                for (k, water) in droplets.iter_mut().enumerate() {
                    let kelvin = flow.vapour.exner[k] * (REFERENCE + flow.now.t[c + k])
                        + flow.vapour.heat(k) * water.max(0.0);
                    *water *= flow.grid.rho[k] * if *water > 0.0 { liquid(kelvin) } else { 1.0 };
                }
            }
        }
        patch
    }

    /// Whether the wind is known at a place and as far as a wing reaches from it.
    fn surrounds(&self, place: Geodetic) -> bool {
        let (x, y) = geo::square(place.lat, place.lon);
        let cells = [x, 1.0 - y].map(|a| a * self.around);
        let last = self.side as f64 - 2.0;
        (0..2).all(|a| (1.0..last).contains(&(cells[a] - self.corner[a] as f64)))
    }

    /// Middle of the patch, at sea level.
    pub fn frame(&self) -> Frame {
        let [x, y] = self.corner.map(|c| (c as f64 + self.side as f64 / 2.0) / self.around);
        let (lat, lon) = geo::from_square(x, 1.0 - y);
        Frame::at(Geodetic { lat, lon, height: 0.0 })
    }

    /// Wind and gust strength at a position in cells of the whole earth and a height, metres, then the
    /// height above the ground. `lower` is how far the true ground is below the smooth one kept here.
    fn at(&self, cells: [f64; 2], z: f32, lower: f32) -> [f32; 5] {
        let (nz, side) = (self.centres.len(), self.side);
        let x = (cells[0] - self.corner[0] as f64) as f32;
        let y = (cells[1] - self.corner[1] as f64) as f32;
        let split = |a: f32| {
            let a = a.clamp(0.0, side as f32 - 1.001);
            (a as usize, a - a.floor())
        };
        let level = |of: &[f32], z: f32| {
            let k = of.partition_point(|&f| f <= z).clamp(1, nz - 1) - 1;
            (k, ((z - of[k]) / (of[k + 1] - of[k])).clamp(0.0, 1.0))
        };
        let blend = |(i, fx): (usize, f32), (j, fy): (usize, f32), (k, fz): (usize, f32), which: usize| {
            let column = |i: usize, j: usize| {
                let a = (j * side + i) * nz + k;
                self.values[a][which] * (1.0 - fz) + self.values[a + 1][which] * fz
            };
            (column(i, j) * (1.0 - fx) + column(i + 1, j) * fx) * (1.0 - fy)
                + (column(i, j + 1) * (1.0 - fx) + column(i + 1, j + 1) * fx) * fy
        };
        let flat = |of: &[f32], (i, fx): (usize, f32), (j, fy): (usize, f32)| {
            (of[j * side + i] * (1.0 - fx) + of[j * side + i + 1] * fx) * (1.0 - fy)
                + (of[(j + 1) * side + i] * (1.0 - fx) + of[(j + 1) * side + i + 1] * fx) * fy
        };
        // Close to the ground, what matters is the height above it.
        let here = flat(&self.height, split(x - 0.5), split(y - 0.5));
        let z = z + lower * (1.0 - (z + lower - here) / 100.0).clamp(0.0, 1.0);
        // West faces are half a cell west of the centres, and so on.
        let (on_face, on_centre) = ((split(x), split(y)), (split(x - 0.5), split(y - 0.5)));
        let (faces, centres) = (level(&self.faces, z), level(&self.centres, z));
        let mut wind = [
            blend(on_face.0, on_centre.1, centres, 0),
            blend(on_centre.0, on_face.1, centres, 1),
            blend(on_centre.0, on_centre.1, faces, 2),
            blend(on_centre.0, on_centre.1, centres, 3),
        ];
        // Below the first cells, the wind fades towards the ground as the logarithm of height.
        let above = z - flat(&self.height, on_centre.0, on_centre.1);
        let known = self.centres[1] - self.centres[0];
        if above < known {
            let rough = flat(&self.roughness, on_centre.0, on_centre.1).max(1e-4);
            let part = ((above.max(rough) / rough).ln() / (known / rough).ln()).clamp(0.0, 1.0);
            wind[0] *= part;
            wind[1] *= part;
            wind[2] *= (above / known).clamp(0.0, 1.0);
        }
        let [east, north, up, fading] = wind;
        [east, north, up, fading, above]
    }

    /// Completes the simulated wind, `low`, with that of the waves above it at a `time`, and the `usual` one, towards
    /// the east and the north. Same numbers as `at`.
    fn with_waves(
        &self,
        cells: [f64; 2],
        z: f64,
        time: f64,
        usual: impl FnOnce() -> [f64; 2],
        low: impl FnOnce() -> [f32; 5],
    ) -> [f32; 5] {
        let top = *self.centres.last().unwrap() as f64;
        // Above the simulated air, only the waves are left.
        let above = ((z - (top - HANDED_OVER.0)) / HANDED_OVER.1).clamp(0.0, 1.0) as f32;
        let mut wind = [0.0f32; 5];
        if above < 1.0 {
            wind = low().map(|w| w * (1.0 - above));
        }
        if above > 0.0 {
            let place = (cells[0] / self.around, 1.0 - cells[1] / self.around);
            let moves = self.waves.at(place, z, time);
            let usual = usual();
            wind[0] += (usual[0] as f32 + moves[0]) * above;
            wind[1] += (usual[1] as f32 + moves[1]) * above;
            wind[2] += moves[2] * above;
            wind[4] = (z - self.ground(cells)) as f32;
        }
        wind
    }

    /// Wind towards east, north and up at a position in cells of the whole earth and a height, without gusts.
    pub(super) fn wind(&self, cells: [f64; 2], z: f32) -> [f32; 3] {
        let (high, usual) = (z as f64, || self.weather.wind(z as f64));
        let [east, north, up, ..] = self.with_waves(cells, high, self.time, usual, || self.at(cells, z, 0.0));
        let more = self.stormy(cells, z, z - self.ground(cells) as f32, self.hour);
        [east + more[0], north + more[1], up + more[2]]
    }

    /// What storms add to the wind (see `Stormy::wind`) at a position in cells of the whole earth and a height, so many
    /// metres `above` the ground.
    fn stormy(&self, cells: [f64; 2], z: f32, above: f32, hour: f64) -> [f32; 4] {
        let Some(storms) = &self.storms else { return [0.0; 4] };
        let place = (cells[0] / self.around, 1.0 - cells[1] / self.around);
        // The wind fades towards the ground as the logarithm of height, below the middle of the lowest cells of the
        // country.
        const LOW: f32 = 40.0;
        const ROUGH: f32 = 0.1;
        let part = ((above.max(ROUGH) / ROUGH).ln() / (LOW / ROUGH).ln()).min(1.0);
        let [east, north, up, rough] = storms.wind(place, z, hour);
        [east * part, north * part, up * (above / (2.0 * LOW)).clamp(0.0, 1.0), rough]
    }

    /// What falls through the air, and droplets of cloud, at a position in cells of the whole earth and a height.
    fn water(&self, cells: [f64; 2], z: f32, hour: f64) -> Water {
        let (nz, side) = (self.centres.len(), self.side);
        let [i, j] =
            [0, 1].map(|a| (cells[a] - self.corner[a] as f64).clamp(0.0, side as f64 - 1.0) as usize);
        let k = self.faces.partition_point(|f| *f <= z).max(1) - 1;
        let inside = z < 2.0 * self.centres[nz - 1] - self.faces[nz - 1];
        let near = self.droplets.get((j * side + i) * nz + k).copied().unwrap_or(0.0);
        let own = if inside { near.max(0.0) } else { 0.0 };
        let place = (cells[0] / self.around, 1.0 - cells[1] / self.around);
        let [rain, hail, cloud] =
            self.storms.as_ref().map_or([0.0; 3], |storms| storms.water(place, z, hour)).map(|w| w as f64);
        let fog = self.fog.as_ref().map_or(0.0, |fog| fog.look(place, z, hour).stops / EXTINCTION);
        let far_above = |slot: usize| self.droplets_above[slot] * self.layers.stops(slot, place, z as f64);
        let layers = (0..ICE).map(far_above).sum::<f64>() / EXTINCTION as f64;
        let cloud = cloud.max(own.max(fog) as f64).max(layers);
        Water { rain, hail, cloud, lack: if cloud > 0.0 { 0.0 } else { (-near).max(0.0) as f64 } }
    }

    /// The height closest to that of `place` where a flight can begin in clear air: below it if that leaves `least` metres
    /// above the ground, else above it. The same height if there are clouds everywhere.
    pub fn clear_height(&self, place: Geodetic, least: f64) -> f64 {
        /// Clear air on all sides, metres, and below and above.
        const SIDES: f64 = 500.0;
        const ENDS: (f64, f64) = (100.0, 200.0);
        const STEP: f64 = 50.0;
        const HIGHER: f64 = 2000.0;
        let (x, y) = geo::square(place.lat, place.lon);
        let cells = [x, 1.0 - y].map(|a| a * self.around);
        let clear = |z: f64| {
            let levels = (0..).map(|i| z - ENDS.0 + i as f64 * STEP).take_while(|h| *h <= z + ENDS.1);
            levels.into_iter().all(|h| {
                (0..25).all(|a| {
                    let at = [a % 5, a / 5].map(|a| (a as f64 / 2.0 - 1.0) * SIDES / self.width as f64);
                    self.water([cells[0] + at[0], cells[1] + at[1]], h as f32, self.hour).cloud <= 0.0
                })
            })
        };
        let lowest = self.ground(cells) + least;
        let down = (0..).map(|i| place.height - i as f64 * STEP).take_while(|z| *z >= lowest);
        let up = (1..).map(|i| place.height + i as f64 * STEP).take_while(|z| *z <= place.height + HIGHER);
        down.chain(up).find(|z| clear(*z)).unwrap_or(place.height)
    }

    /// Height of the ground as the simulation knows it, above sea level.
    pub(super) fn ground(&self, cells: [f64; 2]) -> f64 {
        let last = self.side as f32 - 1.5;
        let at = |axis: usize| ((cells[axis] - self.corner[axis] as f64) as f32).clamp(0.5, last);
        let (x, y) = (at(0) - 0.5, at(1) - 0.5);
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let of = |i: usize, j: usize| self.height[j * self.side + i];
        let (south, north) =
            (of(i, j) * (1.0 - fx) + of(i + 1, j) * fx, of(i, j + 1) * (1.0 - fx) + of(i + 1, j + 1) * fx);
        (south * (1.0 - fy) + north * fy) as f64
    }
}

/// The scheme blurs eddies shorter than about seven cells (Skamarock 2004).
const EDDIES: f32 = 7.0;
/// Length of the strongest rising eddies near the ground, for each metre of height (Kaimal and others
/// 1976).
const TALLEST: f32 = 5.9;

/// Size of the largest eddies behind trees and buildings, metres, and how strong `Gusts` makes them in each direction
/// for ε = 1, m/s: the square root of two thirds of the energy of its waves.
const SHAKEN: f64 = 60.0;
const SHAKEN_STRENGTH: f32 = 2.11;

/// Turns patches into wind, with the small gusts added.
pub struct Wind {
    gusts: Gusts,
    /// Those from trees and buildings, which are no larger than `SHAKEN`.
    shaken: Gusts,
    /// Width of a cell when the flight started. Constant, or the gusts would jump.
    width: f64,
    /// Speed at which gusts drift, eastwards and northwards, m/s, since when, and how far they had come then, metres.
    drift: [f64; 2],
    since: f64,
    gone: [f64; 2],
    soundings: Soundings,
    /// Hour, UTC, when the clock of the air was zero.
    began: f64,
}

/// Hour, UTC, at which the warm-up starts for a flight that starts at `hour`.
fn began(hour: f64) -> f64 {
    hour - (WARM_UP.0 + WARM_UP.1) / 60.0
}

/// Speed at which clouds and gusts drift, eastwards and northwards, m/s.
fn drift(weather: &Weather) -> [f64; 2] {
    let (sin, cos) = weather.wind_from.to_radians().sin_cos();
    [-weather.wind_speed * sin, -weather.wind_speed * cos]
}

impl Wind {
    /// The flight starts at `home`. `width` is the width of a cell, metres.
    pub fn new(course: &Course, home: Geodetic, width: f64) -> Self {
        Self {
            gusts: Gusts::new(EDDIES as f64 * width),
            shaken: Gusts::new(SHAKEN),
            width,
            drift: drift(course.start()),
            since: 0.0,
            gone: [0.0; 2],
            soundings: course.soundings((home.lat, home.lon)),
            began: began(course.start().hour),
        }
    }

    /// How far gusts have drifted at `time`, metres.
    fn gone(&self, time: f64) -> [f64; 2] {
        [0, 1].map(|a| self.gone[a] + self.drift[a] * (time - self.since))
    }

    /// From `time` on, they drift with the wind of `weather`. They go on from where they are, or gusts would jump.
    fn turn(&mut self, time: f64, weather: &Weather) {
        let drift = drift(weather);
        if drift != self.drift {
            (self.gone, self.since, self.drift) = (self.gone(time), time, drift);
        }
    }

    /// The wind around `place` at `time`, which should lie between the times of the two patches.
    /// `ground` is the height of the ground there, if it is known better than by the simulation.
    pub fn near(
        &self,
        patches: [Arc<Patch>; 2],
        time: f64,
        place: Geodetic,
        ground: Option<f64>,
    ) -> Nearby<'_> {
        let length = (patches[1].time - patches[0].time).max(1e-3);
        let around = patches[1].around;
        let (x, y) = geo::square(place.lat, place.lon);
        let cells = [x * around, (1.0 - y) * around];
        Nearby {
            wind: self,
            frame: Frame::at(place),
            lower: ground.map_or(0.0, |ground| (patches[1].ground(cells) - ground) as f32),
            cells,
            height: place.height,
            width: patches[1].width as f64,
            time,
            hour: self.began + time / 3600.0,
            pressed: self.soundings.pressed(place, self.began + time / 3600.0),
            gone: self.gone(time),
            breaking: patches[1].waves.roughness((x, y), place.height, time),
            part: ((time - patches[0].time) / length).clamp(0.0, 1.0) as f32,
            patches,
            shelter: None,
        }
    }
}

/// How far below the top of the simulated air the waves alone take over, and over how much, metres.
const HANDED_OVER: (f64, f64) = (1900.0, 600.0);

/// The wind around one place at one time, ready to be asked at many points.
pub struct Nearby<'a> {
    wind: &'a Wind,
    frame: Frame,
    cells: [f64; 2],
    height: f64,
    /// How far the true ground is below that of the simulation, metres.
    lower: f32,
    width: f64,
    /// Seconds of the simulated air, and the hour, UTC.
    time: f64,
    hour: f64,
    /// See `Soundings::pressed`.
    pressed: f64,
    /// How far gusts have drifted, metres.
    gone: [f64; 2],
    /// How rough breaking waves make the air here (see `Waves::roughness`).
    breaking: f32,
    patches: [Arc<Patch>; 2],
    part: f32,
    /// What woods and buildings do to it close to the ground, and the wind above them, m/s.
    shelter: Option<(shelter::Now, f32)>,
}

impl Nearby<'_> {
    /// Simulated wind some metres above the ground there: towards east and north, m/s.
    fn above(&self, ground: f64, metres: f64) -> [f32; 2] {
        let [east, north, ..] = self.patches[1].at(self.cells, (ground + metres) as f32 + self.lower, 0.0);
        [east, north]
    }
}

impl Air for Nearby<'_> {
    fn velocity(&self, position: DVec3) -> DVec3 {
        let l = self.frame.to_local(position);
        let cells = [self.cells[0] + l.x / self.width, self.cells[1] - l.z / self.width];
        let z = self.height + l.y;
        let usual = || {
            let [a, b] = self.patches.each_ref().map(|p| p.weather.wind(z));
            [0, 1].map(|i| a[i] + (b[i] - a[i]) * self.part as f64)
        };
        let mut wind = self.patches[1].with_waves(cells, z, self.time, usual, || {
            let [a, b] = self.patches.each_ref().map(|p| p.at(cells, z as f32, self.lower));
            std::array::from_fn(|i| a[i] * (1.0 - self.part) + b[i] * self.part)
        });
        let storm = self.patches[1].stormy(cells, z as f32, wind[4], self.hour);
        (0..3).for_each(|i| wind[i] += storm[i]);
        let rough = wind[3].max(self.breaking).max(storm[3]);
        let steady = self.wind.width * self.patches[1].merged as f64;
        let adrift = [cells[0] * steady - self.gone[0], cells[1] * steady - self.gone[1], z];
        let small = self.wind.gusts.at(adrift);
        // An eddy cannot go through the ground, so large ones hardly move up and down close to it. In
        // Kolmogorov's spectrum, speeds follow the cube root of size.
        let room = (TALLEST * wind[4] / (EDDIES * self.wind.width as f32)).clamp(0.0, 1.0).cbrt();
        let mut more = [0.0; 3];
        if let Some((shelter, high)) = &self.shelter
            && (wind[4] as f64) < shelter::highest()
        {
            let [part, rise, shake] = shelter.at(position, wind[4] as f64);
            wind[0] *= part;
            wind[1] *= part;
            wind[2] += rise * high;
            if shake > 0.0 {
                more = self.wind.shaken.at(adrift).map(|v| v * shake * high / SHAKEN_STRENGTH);
                more[2] *= (TALLEST * wind[4] / SHAKEN as f32).clamp(0.0, 1.0).cbrt();
            }
        }
        let [east, north, up] = [(0, 1.0), (1, 1.0), (2, room)]
            .map(|(i, part)| (wind[i] + rough * small[i] * part + more[i]) as f64);
        self.frame.axes * DVec3::new(east, up, -north)
    }

    fn state(&self, height: f64) -> (f64, f64) {
        let (pressure, kelvin) = self.wind.soundings.at(self.hour, height);
        (pressure * self.pressed, kelvin)
    }

    fn water(&self, position: DVec3) -> Water {
        let l = self.frame.to_local(position);
        let cells = [self.cells[0] + l.x / self.width, self.cells[1] - l.z / self.width];
        self.patches[1].water(cells, (self.height + l.y) as f32, self.hour)
    }
}

struct Shared {
    state: Mutex<State>,
    news: Condvar,
}

struct State {
    /// How far the glider is, in simulated seconds, and where the square should be: around the glider, or around
    /// whoever looks at the world without it.
    wanted: f64,
    place: Geodetic,
    glider: Geodetic,
    patches: [Option<Arc<Patch>>; 2],
    /// Clouds at the same instants.
    pictures: [Option<Arc<Picture>>; 2],
    /// Those that come after, once they are ready.
    coming: Option<Arc<Picture>>,
    /// Where cumulus stand over the country, if that is known.
    sky: Option<Arc<Sky>>,
    /// The larger part that shows the wind, if somebody looks, and the place it was cut around.
    wide: Option<(Geodetic, Arc<Patch>)>,
    looking: bool,
    progress: f32,
    convection: f32,
    stop: bool,
}

impl State {
    /// Whether the larger part is of any use: to somebody who looks at the wind, or away from the glider, where
    /// nothing else tells it.
    fn needs_wide(&self) -> bool {
        self.looking || self.place != self.glider
    }

    /// The larger part, unless the glider has started again elsewhere since. In a flight it only goes a few
    /// hundred metres before the next one.
    fn wide(&self) -> Option<&Arc<Patch>> {
        let (around, patch) = self.wide.as_ref()?;
        (around.to_ecef().distance(self.place.to_ecef()) < ELSEWHERE).then_some(patch)
    }
}

/// Air that keeps itself simulated around the glider.
pub struct LiveAir {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    course: Course,
    wind: Wind,
    clock: f64,
    shelters: Shelters,
}

/// Minutes simulated before the flight, once the air has been stirred (see `STIRRED`): on cells twice as wide as in
/// flight, then in full detail. Thermals turn the air over in about ten minutes. Twice as long changes the lift, the width
/// of thermals and the cumulus by less than what differs from one hour to the next.
const WARM_UP: (f64, f64) = (20.0, 2.5);
/// How far the glider has to move from where the wind was cut for it to be of no use, metres. A quarter of its width.
const ELSEWHERE: f64 = 1500.0;
/// Change it when saved air is no longer valid, because the physics or the file has changed.
const SAVED_VERSION: u32 = 24;
/// Seconds between two looks at the cumulus of the whole country.
const SKY_CHANGES: f64 = 30.0;
/// While time passes, as in a replay, seconds between two looks at the wind around whoever watches far from the glider.
const SCOUTS: f64 = 15.0;
/// Prepared skies kept on disk, about 160 MB each.
const SAVED_SKIES: usize = 6;

impl LiveAir {
    /// `weather` is that of the whole flight, or a `Course` that it takes.
    pub fn start(tiles: Arc<Tileset>, weather: impl Into<Course>, detail: Detail, place: Geodetic) -> Self {
        let course = weather.into();
        let state = State {
            wanted: 0.0,
            place,
            glider: place,
            patches: [None, None],
            pictures: [None, None],
            coming: None,
            sky: None,
            wide: None,
            looking: false,
            progress: 0.0,
            convection: 0.0,
            stop: false,
        };
        let shared = Arc::new(Shared { state: Mutex::new(state), news: Condvar::new() });
        let shelters = Shelters::new(tiles.clone());
        let region = Region::new(tiles, place, detail.cells, detail.width);
        let wind = Wind::new(&course, place, region.width());
        let (work, goes_on) = (shared.clone(), course.clone());
        let thread = std::thread::Builder::new()
            .name("air".into())
            .spawn(move || run(&work, region, goes_on, &detail, place))
            .expect("cannot start a thread");
        Self { shared, thread: Some(thread), course, wind, clock: 0.0, shelters }
    }

    /// Part of the warm-up already done, 1 when the glider can fly.
    pub fn progress(&self) -> f32 {
        self.shared.state.lock().unwrap().progress
    }

    pub fn is_ready(&self) -> bool {
        self.shared.state.lock().unwrap().patches[1].is_some()
    }

    /// Hour of the day, UTC, and strength of the thermals to expect, m/s.
    pub fn conditions(&self) -> (f64, f32) {
        let state = self.shared.state.lock().unwrap();
        let ready = state.patches[1].is_some();
        let hour = if ready { self.wind.began + self.clock / 3600.0 } else { self.course.start().hour };
        (hour, state.convection)
    }

    /// Time of the air around the glider, seconds, and the clouds just before and after it.
    pub fn clouds(&self) -> (f64, [Option<Arc<Picture>>; 2]) {
        (self.clock, self.shared.state.lock().unwrap().pictures.clone())
    }

    /// The clouds that `clouds` will soon return, once they are ready, to prepare drawing them.
    pub fn coming_clouds(&self) -> Option<Arc<Picture>> {
        self.shared.state.lock().unwrap().coming.clone()
    }

    /// Where cumulus stand over the country, if the weather differs from place to place.
    pub fn sky(&self) -> Option<Arc<Sky>> {
        self.shared.state.lock().unwrap().sky.clone()
    }

    /// Fog and low cloud of the country, if there are any, and the hour, UTC.
    pub fn fog(&self) -> Option<(Foggy, f64)> {
        let (patch, _) = self.patch()?;
        Some((patch.fog.clone()?, self.wind.began + self.clock / 3600.0))
    }

    /// The layers of cloud far above the thermals, now.
    pub fn layers(&self) -> Option<Layers> {
        let (patch, _) = self.patch()?;
        // Those of the patch are a few seconds old: only how the country differs changes so slowly.
        Some(self.course.layers(self.wind.began + self.clock / 3600.0).like(&patch.layers))
    }

    /// Showers and storms of the country, if there are any, and the hour, UTC.
    pub fn storms(&self) -> Option<(Stormy, f64)> {
        let (patch, _) = self.patch()?;
        Some((patch.storms.clone()?, self.wind.began + self.clock / 3600.0))
    }

    /// The mountain waves, once the air is ready, and how far they are from the first ones to the second.
    pub fn waves(&self) -> Option<(Arc<Swell>, f32)> {
        self.patch().map(|(patch, _)| (patch.waves.clone(), patch.waves.part(self.clock)))
    }

    /// Pressure and temperature all along the flight.
    pub fn soundings(&self) -> Soundings {
        self.wind.soundings.clone()
    }

    /// The weather of the whole flight.
    pub fn course(&self) -> &Course {
        &self.course
    }

    /// Speed at which clouds drift, eastwards and northwards, m/s.
    pub fn drift(&self) -> [f64; 2] {
        self.wind.drift
    }

    /// How far they have drifted, metres.
    pub fn gone(&self) -> [f64; 2] {
        self.wind.gone(self.clock)
    }

    /// The latest wind around the glider, and the height of the glider.
    pub fn patch(&self) -> Option<(Arc<Patch>, f32)> {
        let state = self.shared.state.lock().unwrap();
        state.patches[1].clone().map(|p| (p, state.glider.height as f32))
    }

    /// Where somebody looks from: the glider, or wherever they watch without it.
    pub fn place(&self) -> Geodetic {
        self.shared.state.lock().unwrap().place
    }

    /// Where the glider is, and the simulated square around it.
    pub fn glider(&self) -> Geodetic {
        self.shared.state.lock().unwrap().glider
    }

    /// The wind for a few kilometres around, for `Threads`. It costs a little, so it is only kept while
    /// somebody is `looking`, and comes a moment after they start.
    pub fn wide(&self, looking: bool) -> Option<Arc<Patch>> {
        let mut state = self.shared.state.lock().unwrap();
        if state.looking != looking {
            state.looking = looking;
            state.wide = None;
            self.shared.news.notify_all();
        }
        state.wide().cloned()
    }

    /// Wind at a place, as a glider would feel it there: east, north and up, m/s. `ground` is the height of the ground
    /// below. Known within about 900 m of the glider, or a few kilometres of whoever watches without it.
    pub fn wind_at(&self, place: Geodetic, ground: f64) -> Option<[f64; 3]> {
        let patches = {
            let state = self.shared.state.lock().unwrap();
            let known = |p: &&Arc<Patch>| p.surrounds(place);
            if let [Some(a), Some(b)] = [0, 1].map(|i| state.patches[i].as_ref().filter(known)) {
                [a.clone(), b.clone()]
            } else {
                let wide = state.wide().filter(known)?;
                [wide.clone(), wide.clone()]
            }
        };
        let near = self.sheltered(self.wind.near(patches, self.clock, place, Some(ground)), ground);
        let wind = near.frame.axes.transpose() * near.velocity(near.frame.origin);
        Some([wind.x, -wind.z, wind.y])
    }

    /// Adds what woods and buildings do close to the ground.
    fn sheltered<'a>(&self, mut near: Nearby<'a>, ground: f64) -> Nearby<'a> {
        let high = near.above(ground, shelter::highest());
        near.shelter = self.shelters.now().map(|now| (now, high[0].hypot(high[1])));
        near
    }

    /// Somebody looks from `place`, while the glider is at `glider` without needing the air. So many seconds pass, or
    /// none at all: wherever they go, and however fast, the time of the air does not.
    pub fn watch(&mut self, seconds: f64, place: Geodetic, glider: Geodetic) {
        {
            let mut state = self.shared.state.lock().unwrap();
            let [Some(a), Some(b)] = &state.patches else { return };
            self.clock = (self.clock + seconds).max(a.time).min(b.time);
            self.wind.turn(self.clock, &b.weather);
            (state.wanted, state.place, state.glider) = (self.clock, place, glider);
        }
        self.shared.news.notify_all();
    }

    /// Whether the glider can fly on from `place`: false for the seconds that the air takes to come around it when it is
    /// suddenly somewhere else. Call it again meanwhile, which hurries the air.
    pub fn surrounds(&mut self, place: Geodetic) -> bool {
        {
            let mut state = self.shared.state.lock().unwrap();
            let [Some(a), Some(b)] = &state.patches else { return false };
            if a.surrounds(place) && b.surrounds(place) {
                return true;
            }
            self.clock = b.time;
            (state.wanted, state.place, state.glider) = (self.clock, place, place);
        }
        self.shared.news.notify_all();
        false
    }

    /// Lets time pass and returns the wind around `place`, or nothing during the warm-up.
    ///
    /// `ground` is the height of the ground there, if known. If the computer cannot keep up, the air
    /// slows down and the glider flies on.
    pub fn advance(&mut self, seconds: f64, place: Geodetic, ground: Option<f64>) -> Option<Nearby<'_>> {
        let patches = {
            let mut state = self.shared.state.lock().unwrap();
            let [Some(a), Some(b)] = &state.patches else {
                // A glider that already flies in still air: the first wind must be around it.
                (state.place, state.glider) = (place, place);
                return None;
            };
            let patches = [a.clone(), b.clone()];
            self.clock = (self.clock + seconds).max(a.time).min(b.time);
            self.wind.turn(self.clock, &b.weather);
            (state.wanted, state.place, state.glider) = (self.clock, place, place);
            patches
        };
        self.shared.news.notify_all();
        let mut near = self.wind.near(patches, self.clock, place, ground);
        if let Some(ground) = ground {
            // The wind that reaches the obstacles.
            let low = near.above(ground, 30.0);
            self.shelters.follow(place, [low[0] as f64, low[1] as f64], seconds);
            near = self.sheltered(near, ground);
        }
        Some(near)
    }
}

impl Drop for LiveAir {
    fn drop(&mut self) {
        self.shared.state.lock().unwrap().stop = true;
        self.shared.news.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn pool(threads: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(|i| format!("air {i}"))
        .build()
        .expect("cannot start threads")
}

/// The file where this air is kept, if it is. It is other air once more of the country is known.
fn kept_as(region: &Region, course: &Course, detail: &Detail) -> Option<PathBuf> {
    let folder = detail.saved.as_ref()?;
    let mut hash = DefaultHasher::new();
    let size = (detail.cells, detail.width, detail.thickness);
    let (weather, corner, local) = (course.signature(), region.corner, detail.local);
    let (lat, lon) = region.middle();
    let half = country::CELLS as f64 * country::WIDTH / 2.0;
    let land = region.tiles().signature(Geodetic { lat, lon, height: 0.0 }, half);
    format!("{SAVED_VERSION} {WARM_UP:?} {weather} {size:?} {corner:?} {local} {land}").hash(&mut hash);
    Some(folder.join(format!("{:016x}.air", hash.finish())))
}

/// Whether this air has been prepared before, so that it is ready in a moment.
pub fn is_kept(tiles: Arc<Tileset>, course: &Course, detail: &Detail, place: Geodetic) -> bool {
    let region = Region::new(tiles, place, detail.cells, detail.width);
    kept_as(&region, course, detail).is_some_and(|path| path.exists())
}

/// Prepares the air of the country, then warms that of the square up on a coarse grid, then on the full one. Stops early
/// if `tell` returns false.
pub fn prepare(
    region: Region,
    course: impl Into<Course>,
    detail: &Detail,
    place: Geodetic,
    mut tell: impl FnMut(f32) -> bool,
) -> Option<Atmosphere> {
    let course = course.into();
    let weather = course.start();
    let (rough, full) = (WARM_UP.0 * 60.0, WARM_UP.1 * 60.0);
    let began = began(weather.hour);
    let saved = kept_as(&region, &course, detail);
    if let Some(path) = saved.as_ref().filter(|p| p.exists()) {
        let same = region.like();
        if let Some(air) = Atmosphere::load(path, same, &course, detail, place) {
            return Some(air);
        }
    }
    let mut around = None;
    let first = if detail.local { COUNTRY } else { 0.0 };
    if detail.local {
        let mut goes_on = true;
        let tell = |done| {
            goes_on = tell(done * COUNTRY);
            goes_on
        };
        // Should the country fail in some strange weather, the weather is the same everywhere.
        around = Around::new(region.tiles().clone(), place, &course, began, tell);
        if !goes_on {
            return None;
        }
    }
    let saved = saved.filter(|_| around.is_some() == detail.local);
    let mut tell = |done: f32| tell(first + done * (1.0 - first));
    let rough_region = region.coarser();
    let (lat, lon) = rough_region.middle();
    let waves = Waves::new(region.tiles(), weather, Geodetic { lat, lon, height: 0.0 });
    let waves = Arc::new(Swell::steady(Arc::new(waves)));
    let thickness = 2.0 * detail.thickness;
    let coarsest = 4.0 * detail.width <= STIRS.0 && detail.cells / 4 >= STIRS.1;
    let stirred = stirred(weather, if coarsest { 4.0 } else { 2.0 } * detail.width, (lat, lon), began);
    // Coarse minutes cost far less than full ones: these are the parts that were measured.
    let cheaper = if coarsest { 100.0 } else { 16.0 };
    let costs = [stirred / cheaper, rough / 16.0, full];
    let whole: f64 = costs.iter().sum();
    let (first, thick) =
        if coarsest { (rough_region.coarser(), 2.0 * thickness) } else { (rough_region.like(), thickness) };
    let mut air = Atmosphere::within(first, weather.clone(), thick, (began, -stirred), waves, around);
    while air.flow.time < 0.0 {
        air.step(place);
        if !tell(((stirred + air.flow.time) / cheaper / whole) as f32) {
            return None;
        }
    }
    if coarsest {
        air = air.refined(rough_region, thickness);
    }
    while air.flow.time < rough {
        air.step(place);
        if !tell(((costs[0] + air.flow.time / 16.0) / whole) as f32) {
            return None;
        }
    }
    let mut air = air.refined(region, detail.thickness);
    while air.flow.time < rough + full {
        air.step(place);
        if !tell(((costs[0] + costs[1] + air.flow.time - rough) / whole) as f32) {
            return None;
        }
    }
    if let Some(path) = saved {
        // Only saves time later: a full disk must not stop the flight.
        let _ = air.save(&path).and_then(|()| tidy(path.parent().unwrap()));
    }
    Some(air)
}

/// Before the warm-up, thermals stir the air for so many minutes, on cells four times as wide as in flight, or twice if
/// those are too wide. The views of the country begin later: until then, the first one counts. Without that, the air is
/// too even, since it takes hours before some places are drier than others (de Roode and others 2004, J. Atmos. Sci. 61).
/// Without thermals, less is enough for the wind to find its way around the hills.
const STIRRED: (f64, f64) = (20.0, 140.0);
/// The widest cells that still show thermals, metres, the fewest along a side, and how high the sun must stand to make any
/// worth the time, as its sine.
const STIRS: (f64, usize, f64) = (200.0, 32, 0.2);

/// Seconds for which the air is stirred before the warm-up, which starts at the hour `began`, UTC, on cells of a `width`.
fn stirred(weather: &Weather, width: f64, (lat, lon): (f64, f64), began: f64) -> f64 {
    if width > STIRS.0 {
        return 60.0 * STIRRED.0;
    }
    let high = |minutes: &f64| sun(weather.day, began - minutes / 60.0, lat, lon)[2] > STIRS.2;
    let steps = (1..=(STIRRED.1 / 10.0) as usize).map(|i| i as f64 * 10.0);
    60.0 * steps.take_while(high).last().unwrap_or(0.0).max(STIRRED.0)
}

/// Part of the time that the air of the country takes to prepare.
const COUNTRY: f32 = 0.35;

/// Deletes the oldest prepared skies.
fn tidy(folder: &Path) -> std::io::Result<()> {
    let mut files: Vec<_> = std::fs::read_dir(folder)?
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "air"))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    files.sort();
    for (_, path) in files.iter().rev().skip(SAVED_SKIES) {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

/// Adds up what is written, to tell later whether it is still the same.
struct Summed<W> {
    to: W,
    sum: DefaultHasher,
}

impl<W: Write> Write for Summed<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let written = self.to.write(bytes)?;
        self.sum.write(&bytes[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.to.flush()
    }
}

/// Air that has been replaced.
#[derive(Default)]
struct Old {
    patches: Vec<Arc<Patch>>,
    pictures: Vec<Arc<Picture>>,
    skies: Vec<Arc<Sky>>,
}

impl Old {
    /// Gives back what nobody else uses any more.
    fn clear(&mut self) {
        self.patches.retain(|p| Arc::strong_count(p) > 1);
        self.pictures.retain(|p| Arc::strong_count(p) > 1);
        self.skies.retain(|s| Arc::strong_count(s) > 1);
    }
}

fn run(shared: &Shared, region: Region, course: Course, detail: &Detail, place: Geodetic) {
    let all = std::thread::available_parallelism().map_or(4, |n| n.get());
    let tell = |done: f32| {
        let mut state = shared.state.lock().unwrap();
        state.progress = done.min(0.99);
        !state.stop
    };
    let air = pool(all.saturating_sub(2).max(1)).install(|| {
        let mut air = prepare(region, course.clone(), detail, place, tell)?;
        air.goes_on(course);
        Some(air)
    });
    let Some(mut air) = air else { return };
    let single = Arc::new(pool(1));
    let pool = pool(detail.threads.clamp(1, all));
    let mut place = place;
    // Around the glider, unless it hangs somewhere outside the square.
    let near = |air: &Atmosphere, place, glider| {
        let known = air.region.holds(glider, SIDE as i64 / 2);
        Arc::new(Patch::new(air, if known { glider } else { place }))
    };
    let picture = |air: &Atmosphere| air.clouds().picture().map(Arc::new);
    // It may have flown somewhere else meanwhile.
    let glider = shared.state.lock().unwrap().glider;
    if air.region.holds(glider, SIDE as i64 / 2) {
        place = glider;
    }
    let mut last = (Arc::new(Patch::new(&air, place)), pool.install(|| picture(&air)));
    shared.state.lock().unwrap().wanted = last.0.time;
    let mut seen = f64::MIN;
    // The copy that goes where somebody looks from, if that is far away, and when it last went, in seconds of the air.
    let mut scout: Option<Atmosphere> = None;
    let mut scouted = f64::MIN;
    // What is no longer in use. To give megabytes back takes milliseconds: nobody must wait for that, neither because the
    // state is locked nor because they are the last to use them.
    let mut old = Old::default();
    loop {
        old.clear();
        let began = Instant::now();
        let clouds = pool.install(|| {
            air.step(place);
            picture(&air)
        });
        let look = |air: &Atmosphere, place, merged| {
            let half = (WIDE.min(air.region.n / merged) * merged / 2) as i64;
            // A square that small has no more to show.
            let known = air.region.holds(place, half.min(air.region.n as i64 / 2 - 8));
            known.then(|| (place, Arc::new(Patch::wide(air, place, merged))))
        };
        // The glider has moved during the step.
        let (glider, looking) = {
            let state = shared.state.lock().unwrap();
            (state.glider, state.needs_wide().then_some(state.place))
        };
        let next = (near(&air, place, glider), clouds);
        let sky = (air.flow.time - seen >= SKY_CHANGES).then(|| air.sky().map(Arc::new));
        let wide = looking.and_then(|place| look(&air, place, MERGED));
        if looking.is_none() || wide.is_some() {
            // Whoever looked elsewhere is back.
            scout = None;
        }
        let mut state = shared.state.lock().unwrap();
        state.coming = next.1.clone();
        if let Some(sky) = sky {
            old.skies.extend(std::mem::replace(&mut state.sky, sky));
            seen = air.flow.time;
        }
        if state.needs_wide()
            && let Some(wide) = wide
        {
            old.patches.extend(state.wide.replace(wide).map(|(_, wide)| wide));
        } else if scout.is_some() && air.flow.time - scouted > SCOUTS {
            state.wide = None;
        }
        let done = Instant::now();
        // Hand it over once the glider has used up the one before.
        while state.patches[1].as_ref().is_some_and(|b| state.wanted < b.time) && !state.stop {
            if state.needs_wide() && state.wide().is_none() {
                let place = state.place;
                drop(state);
                let mut wide = look(&air, place, MERGED);
                if wide.is_some() {
                    scout = None;
                } else {
                    let scout = scout.get_or_insert_with(|| pool.install(|| air.coarser()));
                    scouted = air.flow.time;
                    pool.install(|| scout.scout(&air, place));
                    wide = look(scout, place, 1);
                }
                state = shared.state.lock().unwrap();
                state.wide = wide.filter(|_| state.needs_wide());
                continue;
            }
            state = shared.news.wait(state).unwrap();
        }
        if state.stop {
            return;
        }
        // One thread alone needs longer. If there is not enough time to spare, all of them help with everything.
        let least = if air.flow.single.is_some() { 0.05 } else { 0.5 };
        let spare = done.elapsed() > (done - began).mul_f64(least);
        air.flow.single = spare.then(|| single.clone());
        old.patches.extend(state.patches.iter_mut().filter_map(Option::take));
        old.pictures.extend(state.pictures.iter_mut().filter_map(Option::take));
        state.patches = [Some(last.0), Some(next.0.clone())];
        state.pictures = [last.1, next.1.clone()];
        state.progress = 1.0;
        state.convection = air.convective_velocity();
        place = state.glider;
        last = next;
    }
}

#[cfg(test)]
mod tests {
    use super::super::clouds::{DRIEST, WETTEST};
    use super::*;

    /// Air under the waves of a ridge upwind, over flat grass. Returns the pressure of the waves on the low air
    /// compared with the friction of the wind, and how much its slowest part is slowed: 1 stops it.
    fn under_waves(ridge: f64) -> [f64; 2] {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let place = Geodetic::from_degrees(44.0, 3.8, 0.0);
        let weather = Weather {
            day: 75.0,
            wind_from: 270.0,
            wind_speed: 11.0,
            wind_aloft: 25.0,
            mixed_to: 900.0,
            inversion: 5.0,
            temperature: 12.0,
            dew_point: 0.0,
            station: 0.0,
            ..Weather::default()
        };
        let waves = Arc::new(Waves::behind_a_ridge(&weather, place, ridge));
        let region = Region::new(nowhere, place, 96, 100.0);
        // In the evening, without thermals.
        let mut air =
            Atmosphere::within(region, weather, 60.0, (16.5, 0.0), Arc::new(Swell::steady(waves)), None);
        let (n, nz) = (air.region.n, air.flow.grid.nz);
        let half = air.flow.grid.centres.partition_point(|z| *z < 450.0);
        // Along the wind, averaged across it: the lowest wind, and that of the middle of the mixed air.
        let mut winds = vec![[0.0f64; 2]; n];
        let mut samples = 0.0;
        while air.flow.time < 1500.0 {
            air.step(place);
            if air.flow.time > 900.0 {
                samples += n as f64;
                for c in 0..n * n {
                    let wind = &mut winds[c % n];
                    wind[0] += air.flow.now.u[c * nz] as f64;
                    wind[1] += air.flow.now.u[c * nz + half] as f64;
                }
            }
        }
        let [low, middle] = [0, 1].map(|which| {
            let of = || winds.iter().map(|w| w[which] / samples);
            [of().fold(f64::MAX, f64::min), of().sum::<f64>() / n as f64, of().fold(f64::MIN, f64::max)]
        });
        // The logarithm that holds over even ground.
        let (roughness, z) = (air.flow.ground.roughness[0] as f64, air.flow.grid.centres[0] as f64);
        let friction = 0.4 * low[1] / (z / roughness).ln();
        // Bernoulli's law. The pressure hardly changes with height in the mixed air.
        let pressure = middle[1] * (middle[2] - middle[0]) / 2.0;
        let (ratio, slowed) = (pressure / friction.powi(2), 1.0 - low[0] / low[1]);
        println!(
            "ridge of {ridge} m: pressure {pressure:.0} m²/s², friction velocity {friction:.2} m/s, ratio {ratio:.0}, slowed {slowed:.2}"
        );
        [ratio, slowed]
    }

    /// Vosper, Sheridan and Brown (2006, Q. J. R. Meteorol. Soc. 132) found that the wind turns back under the
    /// crests when this ratio passes 130 to 160 in their simulations, and 220 in theory, for waves 200,000 times
    /// longer than the roughness. Theirs is the wind at 10 m, here 30 m, which needs a little more.
    #[test]
    #[ignore = "slow"]
    fn rotors_form_under_strong_waves_only() {
        let [[weak, slowed], [strong, turned]] = [1000.0, 1500.0].map(under_waves);
        assert!(slowed < 1.0 && turned > 1.0);
        let critical = weak + (1.0 - slowed) / (turned - slowed) * (strong - weak);
        println!("the wind turns back from a ratio of {critical:.0}");
        assert!((130.0..300.0).contains(&critical));
    }

    /// While flying, one thread alone does what reads the whole air, if there is time. The same must come out.
    #[test]
    fn one_thread_makes_the_same_air() {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let place = Geodetic::from_degrees(44.0, 3.8, 0.0);
        let weather = Weather { station: 0.0, wind_aloft: 20.0, ..Weather::default() };
        let waves = Arc::new(Swell::steady(Arc::new(Waves::behind_a_ridge(&weather, place, 600.0))));
        let make = |single| {
            let region = Region::new(nowhere.clone(), place, 64, 100.0);
            let mut air = Atmosphere::within(region, weather.clone(), 75.0, (12.0, 0.0), waves.clone(), None);
            air.goes_on(weather.clone().into());
            air.flow.single = single;
            air
        };
        let (mut air, mut other) = (make(None), make(Some(Arc::new(pool(1)))));
        for _ in 0..10 {
            assert_eq!(air.step(place), other.step(place));
        }
        let (a, b) = (&air.flow.now, &other.flow.now);
        assert!(a.w.iter().any(|w| w.abs() > 0.01));
        assert!(a.u == b.u && a.v == b.v && a.w == b.w && a.t == b.t && a.q == b.q);
    }

    /// Whoever looks around far away sees the same thermals, on wider cells.
    #[test]
    #[ignore = "slow"]
    fn the_copy_that_goes_elsewhere_blows_alike() {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let place = Geodetic::from_degrees(44.0, 3.8, 0.0);
        let weather = Weather { station: 0.0, ..Weather::default() };
        let mut air = Atmosphere::new(Region::new(nowhere, place, 128, 80.0), weather, 60.0, 12.0);
        while air.flow.time < 1500.0 {
            air.step(place);
        }
        let own = Patch::wide(&air, place, MERGED);
        let mut copy = air.coarser();
        // How alike two parts are that hold the same cells: 1 if in all, 0 if in nothing. On levels of thermals.
        let alike = |other: &Patch, of: usize| {
            assert!(other.corner == own.corner && other.width == own.width && other.side == own.side);
            let level = |p: &Patch, z: f32| p.centres.partition_point(|c| *c < z);
            let (mut both, mut mine, mut its) = (0.0f64, 0.0f64, 0.0f64);
            for z in [400.0, 700.0] {
                let (k, l) = (level(&own, z), level(other, z));
                let columns =
                    own.values.chunks(own.centres.len()).zip(other.values.chunks(other.centres.len()));
                for (a, b) in columns {
                    let (a, b) = (a[k][of] as f64, b[l][of] as f64);
                    (both, mine, its) = (both + a * b, mine + a * a, its + b * b);
                }
            }
            assert!((its / mine).sqrt() > 0.6 && (its / mine).sqrt() < 1.4, "{}", (its / mine).sqrt());
            both / (mine * its).sqrt()
        };
        let lift = alike(&Patch::wide(&copy, place, 1), 2);
        assert!(lift > 0.85, "at first: {lift}");
        copy.scout(&air, place);
        assert!(copy.flow.time == air.flow.time);
        let lift = alike(&Patch::wide(&copy, place, 1), 2);
        assert!(lift > 0.75, "after a step: {lift}");
        // Some kilometres away and back, over the sea everywhere: thermals are some steps older, and as strong.
        for east in [0.04, 0.08, 0.04, 0.0] {
            copy.scout(&air, Geodetic::from_degrees(44.0, 3.8 + east, 0.0));
        }
        let lift = alike(&Patch::wide(&copy, place, 1), 2);
        assert!(lift > 0.2, "after a trip: {lift}");
    }

    /// The levels were made when the air of the country was another one, so that they cannot be worked out again.
    #[test]
    fn kept_air_comes_back_the_same() {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let place = Geodetic::from_degrees(44.0, 3.8, 0.0);
        let weather = Weather { station: 0.0, ..Weather::default() };
        let detail = Detail { cells: 64, width: 100.0, thickness: 75.0, local: false, ..Detail::default() };
        let region = || Region::new(nowhere.clone(), place, detail.cells, detail.width);
        let waves = Arc::new(Swell::steady(Arc::new(Waves::new(&nowhere, &weather, place))));
        let clock = (began(weather.hour), 0.0);
        let path = std::env::temp_dir().join(format!("picsim-kept-{}.air", std::process::id()));
        for even in [1500.0, 3700.0] {
            let levels = Some(even);
            let mut air = Atmosphere::below(
                levels,
                region(),
                weather.clone(),
                detail.thickness,
                clock,
                waves.clone(),
                None,
            );
            for _ in 0..5 {
                air.step(place);
            }
            air.save(&path).unwrap();
            let load = || Atmosphere::load(&path, region(), &weather.clone().into(), &detail, place);
            let again = load().expect("the air was kept for nothing");
            // Cut short, or with a single wrong bit, it is of no use.
            let whole = std::fs::read(&path).unwrap();
            let mut wrong = whole.clone();
            wrong[whole.len() / 3] ^= 64;
            for damaged in [&wrong, &whole[..whole.len() / 2], &whole[..5], &[]] {
                std::fs::write(&path, damaged).unwrap();
                assert!(load().is_none(), "{} bytes of damaged air were used", damaged.len());
            }
            std::fs::remove_file(&path).unwrap();
            assert_eq!(air.flow.grid.faces, again.flow.grid.faces);
            // Three seconds pass until its pressure has found its balance.
            assert_eq!(again.flow.time, air.flow.time + 3.0);
            let other =
                |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            let (warmth, lift) =
                (other(&air.flow.now.t, &again.flow.now.t), other(&air.flow.now.w, &again.flow.now.w));
            println!("up to {even} m: {warmth:.3} K and {lift:.3} m/s from what was kept");
            assert!(warmth < 0.2 && lift < 0.2);
        }
    }

    /// Thermals were expected to end lower: the levels are thicker where the top of the cloud is.
    #[test]
    fn a_cumulus_that_shoots_up_is_not_cut() {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let place = Geodetic::from_degrees(44.0, 3.8, 0.0);
        let weather = Weather { station: 0.0, ..Weather::default() };
        let waves = Arc::new(Swell::steady(Arc::new(Waves::new(&nowhere, &weather, place))));
        let of = |even: f64| {
            let region = Region::new(nowhere.clone(), place, 64, 100.0);
            let clock = (began(weather.hour), 0.0);
            let mut air =
                Atmosphere::below(Some(even), region, weather.clone(), 50.0, clock, waves.clone(), None);
            let (n, nz) = (air.region.n, air.flow.grid.nz);
            for c in (0..n * n).filter(|c| (c % n).abs_diff(n / 2) < 6 && (c / n).abs_diff(n / 2) < 6) {
                for k in (0..nz).filter(|k| (1300.0..2500.0).contains(&air.flow.grid.centres[*k])) {
                    let a = c * nz + k;
                    air.flow.now.q[a] = air.flow.vapour.holds(k, air.flow.now.t[a]) + 1e-3;
                }
            }
            let clouds = air.clouds();
            let middle = n / 2 * n + n / 2;
            let water = (0..clouds.levels).map(|k| clouds.water[k * n * n + middle].max(0.0)).sum::<f32>();
            let picture = clouds.picture().expect("there is a cloud");
            // Dry above, so that its edges fade.
            let last = &picture.cells[(picture.levels - 1) * n * n..picture.levels * n * n];
            assert!(last.iter().all(|cell| (cell[0] as f32) < 255.0 * DRIEST / (DRIEST + WETTEST)));
            (clouds.extent().unwrap().1, water * clouds.thickness)
        };
        let [(low, less), (high, more)] = [1500.0, 3700.0].map(of);
        println!("up to {low:.0} m with {less:.3} kg/m² of droplets, or up to {high:.0} m with {more:.3}");
        assert!((2450.0..2650.0).contains(&high) && (low - high).abs() < 160.0);
        assert!((less / more - 1.0).abs() < 0.1);
    }

    #[test]
    fn the_wind_to_look_at_follows_a_glider_that_starts_elsewhere() {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let place = |north: f64| Geodetic::from_degrees(43.8 + north, 3.8, 500.0);
        let detail =
            Detail { cells: 32, width: 120.0, thickness: 90.0, threads: 2, saved: None, local: false };
        let mut air = LiveAir::start(nowhere, Weather::default(), detail, place(0.0));
        while !air.is_ready() {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        // Whatever the air is doing at that moment.
        for i in 0..60 {
            let there = place(0.03 * (i % 2) as f64);
            while !air.surrounds(there) {
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
            air.advance(1.0, there, None).expect("ready");
            let asked = std::time::Instant::now();
            for _ in 0..4 {
                let patch = loop {
                    if let Some(patch) = air.wide(true) {
                        break patch;
                    }
                    assert!(asked.elapsed().as_secs() < 10, "no wind to show");
                    std::thread::sleep(std::time::Duration::from_micros(200));
                };
                let south = (1.0 - crate::geo::square(there.lat, there.lon).1) * patch.around;
                let middle = patch.corner[1] as f64 + patch.side as f64 / 2.0;
                assert!((south - middle).abs() * (patch.width as f64) < 200.0, "the wind of another place");
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
        }
    }

    /// A glider that flies low over a row of trees meets less wind behind it than in front, and more shaking.
    #[test]
    fn trees_shelter_a_glider_that_flies_low() {
        let (tiles, folder, row) = super::super::shelter::row_of_trees("glider");
        let detail =
            Detail { cells: 32, width: 120.0, thickness: 90.0, threads: 2, saved: None, local: false };
        let weather = Weather { wind_from: 270.0, wind_speed: 10.0, wind_aloft: 10.0, ..Weather::default() };
        let place = Geodetic { height: 60.0, ..row };
        let mut air = LiveAir::start(Arc::new(tiles), weather, detail, place);
        let asked = std::time::Instant::now();
        let frame = Frame::at(row);
        let mut winds = [vec![], vec![], vec![]];
        while winds[0].len() < 200 {
            assert!(asked.elapsed().as_secs() < 60, "waited too long");
            std::thread::sleep(std::time::Duration::from_millis(5));
            if !air.is_ready() {
                continue;
            }
            let Some(near) = air.advance(0.05, place, Some(0.0)) else { continue };
            if !near.shelter.as_ref().is_some_and(|(now, _)| now.at(row.to_ecef(), 5.0)[0] < 0.9) {
                continue;
            }
            let places = [(-60.0, 6.0), (60.0, 6.0), (60.0, 200.0)];
            for (winds, (east, up)) in winds.iter_mut().zip(places) {
                let wind = near.velocity(frame.to_ecef(DVec3::new(east, up, 0.0)));
                winds.push(frame.axes.transpose() * wind);
            }
            // A windsock there shows the same.
            let sock = Geodetic::from_ecef(frame.to_ecef(DVec3::new(60.0, 6.0, 0.0)));
            let [east, north, up] = air.wind_at(sock, 0.0).expect("near the glider");
            assert!((DVec3::new(east, up, -north) - winds[1].last().unwrap()).length() < 0.05);
        }
        let [before, behind, above] = winds.map(|w| w.iter().map(|w| w.x).sum::<f64>() / w.len() as f64);
        println!("{before:.1} m/s before the trees, {behind:.1} behind them, {above:.1} well above");
        assert!(behind < 0.75 * before && above > before);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_the_sun_stirs_the_air() {
        let day = |hour: f64| stirred(&Weather::default(), 160.0, (0.764, 0.066), began(hour)) / 60.0;
        // At noon, before that, and at sunrise.
        let minutes = [12.5, 8.0, 5.0].map(day);
        println!("{minutes:?} minutes");
        let (least, most) = STIRRED;
        assert!(minutes[0] == most && (30.0..most).contains(&minutes[1]) && minutes[2] == least);
        // Cells of 360 m would show no thermals.
        assert_eq!(stirred(&Weather::default(), 360.0, (0.764, 0.066), 12.0), 60.0 * least);
    }

    /// A glider that climbs through a layer of cloud gathers ice there, and not below or above it.
    #[test]
    fn layers_far_above_have_droplets() {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let weather = Weather { middle: 1.0, ..Weather::default() };
        let layers = Course::from(weather.clone()).layers(weather.hour).layers;
        let layer = layers.into_iter().find(|l| l.cover > 0.0).unwrap();
        assert!(layer.cover > 0.9 && layer.top - layer.base > 1000.0, "{layer:?}");
        let place = |height: f64| Geodetic::from_degrees(43.8, 3.8, height);
        let detail =
            Detail { cells: 32, width: 120.0, thickness: 90.0, threads: 2, saved: None, local: false };
        let mut air = LiveAir::start(nowhere, weather, detail, place(500.0));
        let asked = std::time::Instant::now();
        while !air.is_ready() {
            assert!(asked.elapsed().as_secs() < 120, "waited too long");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let mut cloud = |height: f64| {
            let near = air.advance(0.0, place(height), Some(0.0)).expect("the air is ready");
            1000.0 * near.water(place(height).to_ecef()).cloud
        };
        let found = [layer.base - 200.0, 0.5 * (layer.base + layer.top), layer.top + 200.0].map(&mut cloud);
        println!("{found:.3?} g/m³ below, inside and above");
        assert!(found[0] == 0.0 && (0.01..0.3).contains(&found[1]) && found[2] == 0.0, "{found:?}");
    }

    /// Somebody leaves the glider hanging and looks around far away, then comes back.
    #[test]
    fn the_wind_is_known_wherever_somebody_looks_while_time_stands_still() {
        let nowhere = Arc::new(Tileset::from_index(PathBuf::new(), b"SSI1\0\0\0\0").unwrap());
        let place = |north: f64| Geodetic::from_degrees(43.8 + north, 3.8, 500.0);
        let detail =
            Detail { cells: 64, width: 120.0, thickness: 90.0, threads: 2, saved: None, local: false };
        let mut air = LiveAir::start(nowhere, Weather::default(), detail, place(0.0));
        let wait = |done: &mut dyn FnMut() -> bool| {
            let asked = std::time::Instant::now();
            while !done() {
                assert!(asked.elapsed().as_secs() < 120, "waited too long");
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
        };
        wait(&mut || air.is_ready());
        let glider = place(0.0);
        assert!(air.surrounds(glider));
        // Until the air is ahead of the glider again.
        wait(&mut || air.patch().is_some_and(|(patch, _)| patch.time > air.clouds().0));
        air.advance(0.02, glider, None).expect("ready");
        // Far away, the threads and the windsocks have wind, but neither the clock nor the clouds move, however far and fast
        // somebody goes.
        let (time, clouds) = air.clouds();
        for there in [place(0.2), place(0.4), place(0.401), place(-0.8)] {
            wait(&mut || {
                air.watch(0.0, there, glider);
                air.wind_at(there, 0.0).is_some() && air.wide(true).is_some_and(|w| w.surrounds(there))
            });
            assert!(air.place() == there && air.glider() == glider);
        }
        for i in 0..400 {
            air.watch(0.0, place(0.01 * i as f64), glider);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let (after, same) = air.clouds();
        assert!(after == time, "{} s have passed", after - time);
        let alike = |i: usize| match (&clouds[i], &same[i]) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        assert!(alike(0) && alike(1), "other clouds");
        // The glider flies on at once.
        assert!(air.surrounds(glider));
        // In a replay, time passes, but no faster because somebody looks from far away.
        for i in 0..200 {
            air.watch(0.02, place(0.2 + 0.01 * i as f64), glider);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let passed = air.clouds().0 - time;
        assert!(passed <= 200.0 * 0.02 + 1e-6, "{passed} s have passed");
        // Nobody looks at the threads any more, but there may still be windsocks.
        air.wide(false);
        wait(&mut || {
            air.watch(0.02, place(0.4), glider);
            air.wind_at(place(0.4), 0.0).is_some()
        });
        assert!(air.surrounds(glider));
        assert!(air.advance(0.02, glider, None).is_some() && air.place() == glider);
        // Close by, it is the same.
        for _ in 0..40 {
            air.watch(0.1, place(0.01), glider);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(air.surrounds(glider));
        // A glider that is suddenly somewhere else has to wait for the air.
        assert!(!air.surrounds(place(0.2)));
        wait(&mut || air.surrounds(place(0.2)));
    }
}
