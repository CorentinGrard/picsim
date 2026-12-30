//! Rain, snow and hail in air whose cells are kilometres wide: how they grow in clouds, fall, melt and evaporate.
//!
//! Method of Khairoutdinov and Randall (2003, J. Atmos. Sci. 60): one number for all that falls. The temperature tells how
//! much of it is rain, snow or soft hail (graupel). Cloud droplets join into drops, drops collect more droplets as they
//! fall, and they evaporate in the dry air below, which gets colder and sinks: that makes the gusts under a storm. Speeds
//! and sizes are those of Lin, Farley and Orville (1983, J. Climate Appl. Meteor. 22).
//!
//! That method has no large hail. Here, soft hail that a strong updraught holds up in supercooled cloud becomes hail, which
//! falls fast enough to reach the ground before it has melted. How fast it does is estimated.

use super::flow::{Flow, HEAT_CAPACITY, REFERENCE};
use super::vapour::{ICE_HEAT, LATENT_HEAT, saturation, saturation_over_ice};
use rayon::prelude::*;
use std::f32::consts::PI;
use std::ops::Range;

/// Something that falls: weight of a cubic metre of it, kg, how many small ones there are, 1/m⁴, and its speed: `a` times
/// the diameter to the power `b`.
struct Kind {
    dense: f32,
    many: f32,
    a: f32,
    b: f32,
}

const RAIN: Kind = Kind { dense: 1000.0, many: 8e6, a: 842.0, b: 0.8 };
const SNOW: Kind = Kind { dense: 100.0, many: 3e6, a: 4.84, b: 0.25 };
const GRAUPEL: Kind = Kind { dense: 400.0, many: 4e6, a: 94.5, b: 0.5 };
/// Temperatures at which everything is ice and everything is water, K: for cloud, for what falls, and for how much of the
/// ice that falls is graupel rather than snow.
const CLOUD: (f32, f32) = (253.16, 273.16);
const FALLS: (f32, f32) = (268.16, 283.16);
const ROUND: (f32, f32) = (223.16, 283.16);
/// Droplets, and ice crystals, that a cloud keeps, kg per kg, and how fast the rest joins into drops and flakes, 1/s.
const KEPT: (f32, f32) = (1e-3, 1e-4);
const JOINS: f32 = 1e-3;
/// Part of the ice crystals on its way that falling ice collects. It collects all droplets.
const STICKS: f32 = 0.1;
/// Conductivity of air for heat, W/m/K, for vapour, m²/s, and its viscosity, m²/s, at 0 °C.
const CONDUCTS: f32 = 2.4e-2;
const SPREADS: f32 = 2.21e-5;
const VISCOUS: f32 = 1.717e-5;
const VAPOUR_GAS: f32 = 461.0;
/// Hail forms where air rises faster than so many m/s, fully with so many more, between these temperatures, K, out of
/// graupel within so many seconds.
const HAIL: (f32, f32) = (15.0, 20.0);
const HAIL_COLD: (f32, f32) = (243.0, 268.0);
const HAIL_TAKES: f32 = 1200.0;
/// Speed of hail of 1 to 2 cm near the ground, m/s, and how it melts: K times seconds until little is left (after
/// Rasmussen and Heymsfield 1987, J. Atmos. Sci. 44: such hail loses half its mass on the last 3 km).
const HAIL_FALLS: f32 = 14.0;
const HAIL_MELTS: f32 = 5000.0;
/// Air that rises more slowly than the first of these, m/s, makes no lightning, and faster than the second all that its
/// graupel tells. There is hardly any where air rises by less than 6 to 7 m/s (Zipser and Lutz 1994, Mon. Wea. Rev. 122),
/// and cells of 2 km are wider than what rises in them.
const WAKES: (f32, f32) = (4.0, 7.0);
/// Droplets in a cubic metre of cloud, and how unequal they are: the logarithm of the geometric deviation of their sizes.
/// Fogs over land have 50 to 200 in a cubic centimetre.
const DROPLETS: f32 = 1e8;
const UNEQUAL: f32 = 0.4;
/// Speed at which a droplet falls, over the square of its radius, 1/m/s (Stokes).
const SINKS: f32 = 1.19e8;
/// Less than this is nothing, kg per kg.
const NOTHING: f32 = 1e-7;

/// Mean speed at which the droplets of a cloud settle, for so many kg/m³ of them, m/s: about 2 cm/s in a dense fog.
fn settles(dense: f32) -> f32 {
    let radius = (3.0 * dense / (4.0 * PI * 1000.0 * DROPLETS)).cbrt();
    SINKS * radius * radius * (5.0 * UNEQUAL * UNEQUAL).exp()
}

fn part(kelvin: f32, (ice, water): (f32, f32)) -> f32 {
    ((kelvin - ice) / (water - ice)).clamp(0.0, 1.0)
}

/// Part of a cloud that is water, not ice, at a temperature in K.
pub fn liquid(kelvin: f32) -> f32 {
    part(kelvin, CLOUD)
}

/// The function Γ, by Stirling's formula, good to a thousandth from 1 on.
fn gamma(x: f32) -> f32 {
    let y = x + 3.0;
    let far = (2.0 * PI / y).sqrt() * (y / std::f32::consts::E).powf(y) * (1.0 + 1.0 / (12.0 * y));
    far / (x * (x + 1.0) * (x + 2.0))
}

impl Kind {
    /// How much cloud a kg per kg of it collects each second, to the power `(3 + b) / 4`.
    fn collects(&self, rho: f32) -> f32 {
        let size = PI * self.dense * self.many / rho;
        0.25 * PI * self.many * self.a * gamma(3.0 + self.b) * thinner(rho) / size.powf((3.0 + self.b) / 4.0)
    }

    /// Mean speed at which so much of it falls, m/s.
    fn speed(&self, rho: f32, water: f32) -> f32 {
        let size = (rho * water.max(0.0) / (PI * self.dense * self.many)).powf(self.b / 4.0);
        self.a * gamma(4.0 + self.b) / 6.0 * size * thinner(rho)
    }

    /// How fast it grows in moist air or shrinks in dry air, 1/s, for relative humidity minus one: to be multiplied by the
    /// square root of its amount, and by its power `(5 + b) / 8`.
    fn dries(&self, rho: f32, kelvin: f32, pressure: f32, ice: bool) -> [f32; 2] {
        let warmer = 393.0 / (kelvin + 120.0) * (kelvin / 273.0).powf(1.5);
        let spreads = SPREADS * (kelvin / 273.0).powf(1.94) * 1e5 / pressure;
        let heat = if ice { LATENT_HEAT + ICE_HEAT } else { LATENT_HEAT };
        let most = if ice { saturation_over_ice } else { saturation }(kelvin as f64, pressure as f64) as f32;
        // Pressure of vapour, Pa.
        let holds = most * pressure / (0.622 + 0.378 * most);
        let hinders = (heat / (kelvin * VAPOUR_GAS) - 1.0) * heat / (CONDUCTS * warmer * kelvin)
            + VAPOUR_GAS * kelvin / (spreads * holds);
        let [still, blown] =
            if ice { [0.65 * 4.0, 0.49 * 4.0] } else { [0.78 * 2.0 * PI, 0.31 * 2.0 * PI * 0.89] };
        let size = PI * self.dense * self.many;
        let power = (5.0 + self.b) / 8.0;
        [
            still * self.many / size.sqrt() / hinders / rho.sqrt(),
            blown * self.many * gamma((5.0 + self.b) / 2.0) * (self.a / (VISCOUS * warmer)).sqrt()
                / size.powf(power)
                / hinders
                * rho.powf((1.0 + self.b) / 8.0)
                * thinner(rho).sqrt(),
        ]
    }
}

/// Things fall faster where the air is thinner than at the ground.
fn thinner(rho: f32) -> f32 {
    (1.29 / rho).sqrt()
}

/// What each kind needs to know at a level.
struct Level {
    collects: [f32; 3],
    dries: [[f32; 2]; 3],
    /// Part of what falls that is ice in the usual air of that level. Heat is counted with it, so that none is made.
    ice: f32,
    /// Potential temperature gained when a kg per kg of vapour becomes something that falls, and of water ice, K.
    warms: f32,
    freezes: f32,
}

/// All that falls over the country.
pub struct Rain {
    /// Rain, snow and graupel, kg per kg, and hail.
    pub falls: Vec<f32>,
    pub hail: Vec<f32>,
    /// What reaches the ground, kg/m² each second (mm of water): all of it, and what of it is hail.
    pub reaches: Vec<[f32; 2]>,
    /// Water that has fallen so far, kg/m².
    pub fallen: Vec<f32>,
    /// Lightning, flashes per km² and second.
    pub flashes: Vec<f32>,
    /// Water that condenses in the cloud of a front above each column, kg/m² each second, and the levels of that cloud (see
    /// `fronts.rs`). Empty if it doesn't anywhere.
    pub comes: Vec<f32>,
    pub within: Range<usize>,
    levels: Vec<Level>,
    /// Whether there is anything at all.
    some: bool,
}

const KINDS: [Kind; 3] = [RAIN, SNOW, GRAUPEL];

impl Rain {
    pub fn new(flow: &Flow) -> Self {
        let (g, v) = (&flow.grid, &flow.vapour);
        let levels = (0..g.nz)
            .map(|k| {
                let kelvin = v.kelvin(k);
                let ice = 1.0 - part(kelvin, FALLS);
                Level {
                    collects: KINDS.map(|kind| kind.collects(g.rho[k])),
                    dries: [0, 1, 2].map(|i| KINDS[i].dries(g.rho[k], kelvin, v.pressure[k], i > 0)),
                    ice,
                    warms: (LATENT_HEAT + ICE_HEAT * ice) / (HEAT_CAPACITY * v.exner[k]),
                    freezes: ICE_HEAT / (HEAT_CAPACITY * v.exner[k]),
                }
            })
            .collect();
        let (cells, columns) = (g.cells(), g.n * g.n);
        Self {
            falls: vec![0.0; cells],
            hail: vec![0.0; cells],
            reaches: vec![[0.0; 2]; columns],
            fallen: vec![0.0; columns],
            flashes: vec![0.0; columns],
            comes: Vec::new(),
            within: 0..0,
            levels,
            some: false,
        }
    }

    /// Whether anything falls anywhere.
    pub fn is_any(&self) -> bool {
        self.some
    }

    /// Makes, moves and drops what falls for `dt` seconds, and tells the air its weight.
    pub fn step(&mut self, flow: &mut Flow, dt: f32) {
        let (n, nz) = (flow.grid.n, flow.grid.nz);
        if self.some {
            for field in [&mut self.falls, &mut self.hail] {
                *field = carried(flow, field, dt);
            }
        }
        let Flow { now, grid, open, vapour, .. } = &mut *flow;
        let (w, levels, comes, within) = (&now.w, &self.levels, &self.comes, &self.within);
        // Heat of what comes to a level from another one and freezes or melts there.
        let turns =
            |to: usize, from: usize| levels[to].freezes * (levels[to].ice - levels[from].ice) * grid.thin[to];
        let some = (
            now.t.par_chunks_mut(nz),
            now.q.par_chunks_mut(nz),
            self.falls.par_chunks_mut(nz),
            self.hail.par_chunks_mut(nz),
            &mut self.reaches,
            &mut self.fallen,
            &mut self.flashes,
        )
            .into_par_iter()
            .enumerate()
            .map_init(
                || vec![0.0f32; nz],
                |drops, (c, (t, q, falls, hail, reaches, fallen, flashes))| {
                    vapour.cloud(t, q, drops);
                    let first = (open.first[c] as usize).min(nz - 1);
                    // The temperature that a cloud would have without its droplets is only constant while the pressure
                    // hardly changes. Over the ten kilometres of a storm, it would make the cloud 8 K too warm.
                    for k in first + 1..nz {
                        let up = dt * w[c * nz + k] * grid.rhof[k];
                        let (to, from) = if up > 0.0 { (k, k - 1) } else { (k - 1, k) };
                        if drops[from] > 0.0 {
                            let more =
                                vapour.heat(from) * (1.0 / vapour.exner[to] - 1.0 / vapour.exner[from]);
                            t[to] -= up.abs() * drops[from] * more * grid.thin[to];
                        }
                    }
                    // Droplets settle too, slowly: that is what keeps fog thin.
                    let mut from_above = 0.0;
                    for k in (first..nz).rev() {
                        let dense = drops[k].max(0.0) * grid.rho[k] * liquid(vapour.kelvin(k));
                        if dense <= 0.0 && from_above <= 0.0 {
                            continue;
                        }
                        let down = settles(dense) / grid.dz[k];
                        let leaves = dense * grid.dz[k] * down / (1.0 + dt * down);
                        let more = dt * (from_above - leaves) * grid.thin[k];
                        q[k] += more;
                        t[k] -= vapour.heat(k) / vapour.exner[k] * more;
                        from_above = leaves;
                    }
                    let any = |of: &[f32]| of.iter().any(|v| *v > NOTHING);
                    (*reaches, *flashes) = ([0.0; 2], 0.0);
                    let comes = comes.get(c).copied().unwrap_or(0.0);
                    if comes > 0.0 {
                        // The heat that this sets free is what the slow rise of the air uses up.
                        let high: f32 = grid.dz[within.clone()].iter().sum();
                        for k in within.clone().skip_while(|k| *k < first) {
                            falls[k] += dt * comes / (high * grid.rho[k]);
                        }
                    }
                    if !any(falls) && !any(hail) && !drops.iter().any(|d| *d > KEPT.1) {
                        falls.fill(0.0);
                        hail.fill(0.0);
                        return false;
                    }
                    for k in first..nz {
                        let kelvin = vapour.exner[k] * (REFERENCE + t[k]) + vapour.heat(k) * drops[k];
                        let rises = 0.5 * (w[c * nz + k] + if k + 1 < nz { w[c * nz + k + 1] } else { 0.0 });
                        let l = &levels[k];
                        let gained = l.exchange(
                            vapour.pressure[k],
                            kelvin,
                            rises,
                            dt,
                            [q[k], drops[k]],
                            [&mut falls[k], &mut hail[k]],
                        );
                        q[k] -= gained;
                        t[k] += l.warms * gained;
                        if (kelvin - 258.15).abs() < 0.5 * grid.dz[k] * 0.0065 {
                            // McCaul and others (2009, Wea. Forecasting 24): 0.042 flashes each 5 min on a km² for
                            // each m/s of air that rises with each g/kg of graupel where it is -15 °C.
                            let graupel = 1e3
                                * (falls[k] * (1.0 - part(kelvin, FALLS)) * part(kelvin, ROUND) + hail[k]);
                            let wakes = ((rises - WAKES.0) / (WAKES.1 - WAKES.0)).clamp(0.0, 1.0);
                            *flashes = 0.042 / 300.0 * rises.max(0.0) * graupel * wakes;
                        }
                    }
                    // The wind has carried some of it to colder or warmer levels.
                    for k in first + 1..nz {
                        let up = dt * w[c * nz + k] * grid.rhof[k];
                        let (to, from) = if up > 0.0 { (k, k - 1) } else { (k - 1, k) };
                        t[to] += up.abs() * (falls[from] + hail[from]) * turns(to, from);
                    }
                    // Everything falls, from the top down, in one step that stays stable however long it is.
                    let mut from_above = [0.0f32; 2];
                    for k in (first..nz).rev() {
                        let rho = grid.rho[k];
                        let kelvin = vapour.exner[k] * (REFERENCE + t[k]) + vapour.heat(k) * drops[k];
                        let speeds = [speed(rho, falls[k], kelvin), HAIL_FALLS * thinner(rho)];
                        if k + 1 < nz {
                            t[k] += dt * (from_above[0] + from_above[1]) * turns(k, k + 1);
                        }
                        for (i, field) in [&mut *falls, &mut *hail].into_iter().enumerate() {
                            let there = field[k] + dt * from_above[i] * grid.thin[k];
                            field[k] = there / (1.0 + dt * speeds[i] / grid.dz[k]);
                            from_above[i] = field[k] * rho * speeds[i];
                        }
                    }
                    *reaches = [from_above[0] + from_above[1], from_above[1]];
                    *fallen += dt * reaches[0];
                    true
                },
            )
            .reduce(|| false, |a, b| a | b);
        self.some = some;
        flow.weight.clear();
        if some {
            flow.weight.extend(self.falls.iter().zip(&self.hail).map(|(a, b)| a + b));
        }
        debug_assert!(n * n * nz == self.falls.len());
    }

    /// Other air has come to a column: nothing falls through it yet.
    pub fn clear(&mut self, column: usize) {
        let nz = self.levels.len();
        for field in [&mut self.falls, &mut self.hail] {
            field[column * nz..(column + 1) * nz].fill(0.0);
        }
        (self.reaches[column], self.fallen[column], self.flashes[column]) = ([0.0; 2], 0.0, 0.0);
    }

    /// What falls has been read from the disk.
    pub fn read(&mut self) {
        self.some = self.falls.iter().chain(&self.hail).any(|v| *v > NOTHING);
    }
}

/// Speed at which rain, snow and graupel fall together, m/s.
fn speed(rho: f32, falls: f32, kelvin: f32) -> f32 {
    if falls < NOTHING {
        return 0.0;
    }
    let (water, round) = (part(kelvin, FALLS), part(kelvin, ROUND));
    let parts = [water, (1.0 - water) * (1.0 - round), (1.0 - water) * round];
    KINDS.iter().zip(parts).filter(|(_, p)| *p > 1e-3).map(|(kind, p)| p * kind.speed(rho, falls * p)).sum()
}

/// Light that rain, snow, graupel and hail stop per metre, for so much of them, kg per kg. For rain, that is what Atlas
/// measured (1953, J. Meteor. 10): one sees 1 km far in 50 mm/h.
pub fn hides(rho: f32, kelvin: f32, falls: f32, hail: f32) -> f32 {
    let (water, round) = (part(kelvin, FALLS), part(kelvin, ROUND));
    let parts = [water, (1.0 - water) * (1.0 - round), (1.0 - water) * round];
    let of = |kind: &Kind, part: f32| {
        let dense = rho * falls * part;
        // Twice the cross-section of all of them.
        if dense < NOTHING { 0.0 } else { PI * kind.many / (PI * kind.dense * kind.many / dense).powf(0.75) }
    };
    // Hail of 1.5 cm hides little for its weight.
    KINDS.iter().zip(parts).map(|(kind, part)| of(kind, part)).sum::<f32>()
        + 1.5 * rho * hail / (900.0 * 0.0075)
}

/// Drops, and hail or soft hail, in each kg of air out of what falls there. Snow is neither.
pub fn drops(kelvin: f32, falls: f32, hail: f32) -> [f32; 2] {
    let (water, round) = (part(kelvin, FALLS), part(kelvin, ROUND));
    [falls * water, falls * (1.0 - water) * round + hail]
}

impl Level {
    /// Exchanges water between a cloud, or the air, and what falls through it. Gives how much more falls, kg per kg.
    fn exchange(
        &self,
        pressure: f32,
        kelvin: f32,
        rises: f32,
        dt: f32,
        [water, cloud]: [f32; 2],
        [falls, hail]: [&mut f32; 2],
    ) -> f32 {
        let (wet, round) = (part(kelvin, FALLS), part(kelvin, ROUND));
        let parts = [wet, (1.0 - wet) * (1.0 - round), (1.0 - wet) * round];
        let mut gained = 0.0;
        if cloud > 0.0 {
            let liquid = liquid(kelvin);
            let (droplets, crystals) = (cloud * liquid, cloud * (1.0 - liquid));
            let collects = |i: usize| {
                let here = *falls * parts[i];
                if here < NOTHING { 0.0 } else { self.collects[i] * here.powf((3.0 + KINDS[i].b) / 4.0) }
            };
            let ice = collects(1) + collects(2);
            // Few stones, but fast ones: estimated.
            let hits = 0.5 * *hail;
            let colder = (0.025 * (kelvin - 273.15)).exp();
            let (all, some) = (collects(0) + ice + hits, STICKS * colder * ice);
            let joins = [(droplets, KEPT.0, JOINS, all), (crystals, KEPT.1, JOINS * colder, some)];
            for (there, kept, joins, collected) in joins {
                let joins = if there > kept { joins } else { 0.0 };
                let left = (there + dt * joins * kept) / (1.0 + dt * (collected + joins));
                gained += there - left;
            }
            gained = gained.clamp(0.0, cloud);
            let stones = if all > 0.0 { gained * hits / all } else { 0.0 };
            *hail += stones;
            *falls += gained - stones;
            // Graupel that stays up in supercooled cloud becomes hail.
            let cold = part(kelvin, (HAIL_COLD.0, HAIL_COLD.0 + 5.0))
                * (1.0 - part(kelvin, (HAIL_COLD.1, HAIL_COLD.1 + 3.0)));
            let strong = ((rises - HAIL.0) / HAIL.1).clamp(0.0, 1.0);
            let grows = *falls * parts[2] * (dt / HAIL_TAKES * cold * strong).min(1.0);
            *falls -= grows;
            *hail += grows;
        } else if *falls > NOTHING {
            let holds = saturation(kelvin as f64, pressure as f64) as f32;
            let holds_ice = if kelvin < 273.16 {
                saturation_over_ice(kelvin as f64, pressure as f64) as f32
            } else {
                holds
            };
            for i in 0..3 {
                let here = *falls * parts[i];
                if here < NOTHING {
                    continue;
                }
                let dry = water / if i == 0 { holds } else { holds_ice } - 1.0;
                let [still, blown] = self.dries[i];
                gained += dt * dry * (still * here.sqrt() + blown * here.powf((5.0 + KINDS[i].b) / 8.0));
            }
            gained = gained.clamp(-0.5 * *falls, 0.0);
            *falls += gained;
        }
        if kelvin > 273.15 && *hail > 0.0 {
            // Melted hail is rain.
            let melts = *hail * (dt * (kelvin - 273.15) / HAIL_MELTS).min(1.0);
            *hail -= melts;
            *falls += melts;
        }
        gained
    }
}

/// What the wind makes of something it carries, after `dt` seconds. Slopes are limited (van Leer 1974), so that nothing
/// becomes negative or larger than around.
fn carried(flow: &Flow, field: &[f32], dt: f32) -> Vec<f32> {
    let (g, open, now) = (&flow.grid, &flow.open, &flow.now);
    let (n, nz) = (g.n, g.nz);
    let slope = |a: f32, b: f32| if a * b > 0.0 { a * b / (a + b) } else { 0.0 };
    // Between the second and the third of four values, which move at `speed` towards the last.
    let through = |v: [f32; 4], speed: f32| {
        if speed > 0.0 {
            speed * (v[1] + slope(v[1] - v[0], v[2] - v[1]))
        } else {
            speed * (v[2] - slope(v[2] - v[1], v[3] - v[2]))
        }
    };
    let column = |of: &'_ [f32], i: usize, j: usize| -> std::ops::Range<usize> {
        let c = (j % n) * n + i % n;
        debug_assert!(of.len() >= (c + 1) * nz);
        c * nz..(c + 1) * nz
    };
    let mut out = vec![0.0f32; field.len()];
    out.par_chunks_mut(nz).enumerate().for_each(|(c, out)| {
        let (i, j) = (c % n + n, c / n + n);
        let of = |di: isize, dj: isize| {
            &field[column(field, (i as isize + di) as usize, (j as isize + dj) as usize)]
        };
        let line = [of(-2, 0), of(-1, 0), of(0, 0), of(1, 0), of(2, 0)];
        let across = [of(0, -2), of(0, -1), of(0, 0), of(0, 1), of(0, 2)];
        if line.iter().chain(&across).all(|column| column.iter().all(|v| *v == 0.0)) {
            return;
        }
        let own = c * nz..(c + 1) * nz;
        let (east, north) = (column(field, i + 1, j), column(field, i, j + 1));
        let side = |field: &'_ [f32], open: &'_ [f32], at: &std::ops::Range<usize>, k: usize| {
            field[at.start + k] * open[at.start + k]
        };
        let here = line[2];
        for k in open.first[c] as usize..nz {
            let four = |line: &[&[f32]; 5], from: usize| std::array::from_fn(|a| line[from + a][k]);
            let [west, east] = [(&own, 0), (&east, 1)]
                .map(|(at, from)| (side(&now.u, &open.west, at, k), four(&line, from)));
            let [south, north] = [(&own, 0), (&north, 1)]
                .map(|(at, from)| (side(&now.v, &open.south, at, k), four(&across, from)));
            let up = |k: usize| {
                if k == 0 || k >= nz {
                    return (0.0, 0.0);
                }
                let speed = now.w[c * nz + k] * open.bottom[c * nz + k] * g.rhof[k];
                let v = [here[k.saturating_sub(2)], here[k - 1], here[k], here[(k + 1).min(nz - 1)]];
                (speed, through(v, speed))
            };
            let (below, above) = (up(k), up(k + 1));
            let passes = |(speed, v): ([f32; 1], [f32; 4])| through(v, speed[0]);
            let sides = [(east, 1.0), (west, -1.0), (north, 1.0), (south, -1.0)];
            let mut leaves = 0.0;
            for ((speed, v), sign) in sides {
                // Without what the wind itself leaves behind between two corrections of the pressure.
                leaves += sign * (passes(([speed], v)) - speed * here[k]) / g.dx;
            }
            leaves += ((above.1 - above.0 * here[k]) - (below.1 - below.0 * here[k])) * g.thin[k];
            let volume = open.volume[c * nz + k].max(0.1);
            out[k] = (here[k] - dt * leaves / volume).max(0.0);
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::super::flow::{Background, GRAVITY, Ground};
    use super::super::grid::{Grid, Openings};
    use super::*;

    /// The air that Weisman and Klemp (1982, Mon. Wea. Rev. 110) used to study storms, over flat ground: temperature, minus
    /// `REFERENCE`, and water at each level, for so much water in the lowest air.
    fn unstable(grid: &Grid, wettest: f32) -> [Vec<f32>; 2] {
        let t: Vec<f32> = grid
            .centres
            .iter()
            .map(|z| {
                let up = z / 12_000.0;
                if up < 1.0 {
                    43.0 * up.powf(1.25)
                } else {
                    343.0 * (GRAVITY / HEAT_CAPACITY / 213.0 * (z - 12_000.0)).exp() - 300.0
                }
            })
            .collect();
        let holds = super::super::vapour::Vapour::new(grid, &t, &vec![0.01; grid.nz], 1e5);
        let q = (0..grid.nz)
            .map(|k| {
                let humidity = 1.0 - 0.75 * (grid.centres[k] / 12_000.0).min(1.0).powf(1.25);
                (humidity * holds.holds(k, t[k])).min(wettest)
            })
            .collect();
        [t, q]
    }

    /// Such air with a warm bubble in it, on `n` cells of 2 km each way.
    fn bubble(n: usize, wettest: f32) -> (Flow, Rain) {
        let grid = Grid::new(n, 2000.0, Grid::levels(0.0, 80.0, 1600.0, 17_000.0));
        let nz = grid.nz;
        let [t, q] = unstable(&grid, wettest);
        let sponge =
            grid.centres.iter().map(|z| 0.01 * ((z - 13_000.0) / 4000.0).clamp(0.0, 1.0).powi(2)).collect();
        let still = vec![0.0; nz];
        let around =
            Background { u: still.clone(), v: still, t, q, pressure: 1e5, coriolis: 0.0, sponge, slow: None };
        let open = Openings::new(&grid, &vec![0.0; (n * super::super::grid::FINE).pow(2)]);
        let ground = Ground::even(&grid, 0.0, 0.05);
        let mut flow = Flow::new(grid, open, around, ground);
        flow.widen();
        let middle = n as f32 / 2.0;
        for c in 0..n * n {
            let off = [c % n, c / n].map(|i| (i as f32 + 0.5 - middle) * 2000.0 / 10_000.0);
            for k in 0..nz {
                let up = (flow.grid.centres[k] - 1400.0) / 1400.0;
                let far = (off[0].powi(2) + off[1].powi(2) + up * up).sqrt();
                if far < 1.0 {
                    flow.now.t[c * nz + k] += 2.0 * (PI / 2.0 * far).cos().powi(2);
                }
            }
        }
        let rain = Rain::new(&flow);
        (flow, rain)
    }

    #[test]
    fn droplets_settle_as_slowly_as_in_real_fog() {
        // 0.05 to 0.3 g/m³ are usual in fog. Its droplets fall 0.5 to 3 cm in a second.
        let speeds = [5e-5, 3e-4].map(settles);
        assert!((0.005..0.01).contains(&speeds[0]) && (0.015..0.03).contains(&speeds[1]), "{speeds:?}");
    }

    #[test]
    fn drops_fall_as_fast_as_measured() {
        assert!(
            (gamma(4.0) - 6.0).abs() < 0.01
                && (gamma(1.0) - 1.0).abs() < 0.002
                && (gamma(4.8) - 17.84).abs() < 0.03
        );
        // A gram of rain in a kg of air falls at about 5 m/s, snow at about 1.
        println!("{:.1} {:.1} {:.1}", RAIN.speed(1.2, 1e-3), SNOW.speed(1.0, 1e-3), GRAUPEL.speed(0.8, 1e-3));
        assert!((RAIN.speed(1.2, 1e-3) - 5.4).abs() < 0.5);
        // 2.25 g of rain in a cubic metre make 50 mm/h (Marshall and Palmer 1948), in which one sees 1 km far.
        let hides = hides(1.2, 290.0, 2.25e-3 / 1.2, 0.0);
        assert!((3.912 / hides / 1000.0 - 1.0).abs() < 0.1, "{hides}");
        assert!((0.7..1.5).contains(&SNOW.speed(1.0, 1e-3)));
        assert!((3.0..7.0).contains(&GRAUPEL.speed(0.8, 1e-3)));
    }

    /// The energy of this air allows 72 m/s, with ice. Real updraughts usually reach about half of that, and more in
    /// well-organised storms (US National Weather Service). The other limits are wide ones around usual storms.
    #[test]
    #[ignore = "slow"]
    fn a_storm_grows_rains_and_blows() {
        let (mut flow, mut rain) = bubble(40, 0.014);
        let (n, nz) = (flow.grid.n, flow.grid.nz);
        let mass = |field: &[f32], flow: &Flow| -> f64 {
            field.iter().enumerate().map(|(i, v)| (v / flow.grid.thin[i % nz]) as f64).sum::<f64>()
        };
        let most = |of: &[f32]| of.iter().copied().fold(0.0, f32::max);
        let water = mass(&flow.now.q, &flow);
        let around = flow.background.t[0];
        let (mut up, mut colder, mut wind, mut hardest, mut hail, mut flashes) =
            (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        while flow.time < 5400.0 {
            let dt = flow.step();
            rain.step(&mut flow, dt);
            up = up.max(most(&flow.now.w));
            for c in 0..n * n {
                colder = colder.max(around - flow.now.t[c * nz]);
                wind = wind.max(flow.now.u[c * nz].hypot(flow.now.v[c * nz]));
                hardest = hardest.max(3600.0 * rain.reaches[c][0]);
            }
            hail = hail.max(1e3 * most(&rain.hail));
            flashes = flashes.max(60.0 * 4.0 * rain.flashes.iter().sum::<f32>());
        }
        let fallen = rain.fallen.iter().map(|f| *f as f64).sum::<f64>();
        let falls = mass(&rain.falls, &flow) + mass(&rain.hail, &flow);
        let gained = (mass(&flow.now.q, &flow) + falls + fallen) / water - 1.0;
        println!(
            "up {up:.0} m/s, {colder:.1} K colder, wind {wind:.0} m/s, rain {hardest:.0} mm/h and {:.0} mm, hail {hail:.1} g/kg, {flashes:.0} flashes a minute, water {:+.3} %",
            most(&rain.fallen),
            100.0 * gained
        );
        assert!((0.35 * 72.0..0.7 * 72.0).contains(&up));
        assert!((2.0..10.0).contains(&colder) && (8.0..25.0).contains(&wind));
        assert!((40.0..250.0).contains(&hardest) && (0.5..8.0).contains(&hail));
        assert!((5.0..150.0).contains(&flashes));
        // No water comes from nowhere.
        assert!(gained.abs() < 0.003);
    }

    /// Without enough water in the air, the same bubble makes a small cloud at most.
    #[test]
    fn dry_air_makes_no_storm() {
        let (mut flow, mut rain) = bubble(20, 0.007);
        while flow.time < 2700.0 {
            let dt = flow.step();
            rain.step(&mut flow, dt);
        }
        let fallen = rain.fallen.iter().copied().fold(0.0, f32::max);
        println!("{fallen:.2} mm at most");
        assert!(fallen < 0.5);
    }
}
