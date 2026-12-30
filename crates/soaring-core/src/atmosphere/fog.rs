//! Fog and low cloud of the country, for a glider in them and for the eyes.
//!
//! `Country` makes them where the air near the ground is moist and cools, or where moist air comes from the sea. Unlike
//! cumulus, they cover all of its cells of 2 km, so each column has one layer: its lower side, its top, and how much
//! light it stops. Around it, air that is almost full of water makes a mist.
//!
//! They are known every five minutes, and change steadily in between.

use super::clouds::{passes, stops};
use super::country::Country;
use super::layers::{LOW as SHEET, LUMPED, Layers, TURNS, lumps, stretch};
use super::rain::liquid;
use crate::geo;
use rayon::prelude::*;
use std::sync::Arc;

/// Thermals below this speed leave a layer of cloud whole, m/s, and faster ones break it into cumulus. Between the two,
/// it thins out. Simulated days are far from both: 0.8 at most under fog, 1.2 or more under cumulus.
const WHOLE: f32 = 0.8;
const BROKEN: f32 = 1.4;
/// How whole such thermals leave a layer of cloud, from 0 to 1.
pub(super) fn whole(thermals: f32) -> f32 {
    ((BROKEN - thermals) / (BROKEN - WHOLE)).clamp(0.0, 1.0)
}

/// Heights above the ground below which such clouds are low, metres.
const LOW: f32 = 2500.0;
/// Thickness up to which clouds near the ground are a layer, and from which on they are towers that thermals or storms have
/// built, metres. Layers of simulated days with fog or low cloud from the sea are up to some 800 m thick, clouds around
/// storms 1,000 m and more. Sheets that the weather has may be thicker.
const FLAT: (f32, f32) = (1000.0, 1500.0);
/// How high above the lowest land around the lower side of a cloud is, metres, for it to be fog or a layer that lies on the
/// land, and from which on it is one of those that the air makes at the top of thermals. The layers of simulated days with
/// fog or low cloud from the sea begin 100 to 250 m above the ground, and their patches go on over hundreds of kilometres.
/// Clouds at the top of thermals begin above 1,000 m, in patches of some kilometres. These are lumps with gaps between them,
/// not sheets: the more, the stronger the thermals are and the less cloud there is around. On a mountain they touch the
/// ground and are no fog for all that, so its own height doesn't count.
const LIFTED: (f32, f32) = (250.0, 600.0);
/// Cells each way in which one looks for others of them, and for the lowest land: from a ridge down to the valley.
const AROUND: usize = 3;
/// Where they would cover less of the sky than this, there are cumulus instead, and the more above it, the more lumps: both
/// in the same place would stick out of each other. Estimated.
const FEWEST: f32 = 0.4;
/// Part of a cloud from which on a storm has all of it. A dense cloud hides as much with a quarter of its droplets.
const TAKEN: f32 = 0.25;
/// Droplets that make a cloud, kg per kg.
const CLOUD: f32 = 1e-6;
/// Droplets that a metre of rising air makes, kg/m³ (usual for low clouds: 2 g/m³ in a kilometre).
const GROWS: f32 = 2e-6;
/// Light stopped per metre by the particles of haze in dry air, and how full of water it must be to swell them. They grow
/// as Hänel found (1976, Adv. Geophys. 19), but for the last part, which is estimated.
const HAZE: f32 = 1e-4;
const SWELLS: f32 = 0.9;
const FULL: f32 = 0.99;
const SWELLING: f32 = 0.6;
/// Where fog lies on the ground, its lower side is so low that no valley is left out, metres.
const UNDER: f32 = -500.0;
/// Shapes of the gaps in a sheet that are averaged, as parts of the picture they are made from.
const FINE: f32 = 0.004;
/// By how much its lower side is higher and its top lower at the side of a gap, and in the thinnest of its lumps, as parts of
/// its thickness: together, all of it. By eye, but for this: the thickness of real sheets over the sea differs mostly by their
/// lower side (Wood 2012, section 2). `fog_torn` in fog_map.gdshaderinc does the same.
const THINNER: [f32; 2] = [0.2, 0.4];
const RELIEF: [f32; 2] = [0.25, 0.15];
/// Cells that a layer is continued into the hills around, for its top to end at their sides.
const INTO_HILLS: usize = 5;

/// The layer of a column.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bank {
    /// Lower side and top above the sea, metres.
    pub base: f32,
    pub top: f32,
    /// Light stopped per metre, on average over its height.
    pub stops: f32,
    /// How much of the sky it covers: there are gaps if that is less than 1.
    pub cover: f32,
}

/// Cloud or mist of a column near the ground, before one knows what it is part of.
#[derive(Clone, Copy, Default)]
struct Near {
    /// Lower side and top above the sea, metres. The lower side is the ground if it touches it.
    base: f32,
    top: f32,
    stops: f32,
    on_ground: bool,
    /// Without any droplets.
    mist: bool,
    /// How whole the thermals leave it.
    whole: f32,
    /// How much of the sky it covers if it is a sheet that the weather has.
    sheet: Option<f32>,
    /// The part of it that belongs to no storm.
    left: f32,
}

/// What fog does at one place.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// Light stopped per metre.
    pub stops: f32,
    /// Part of the sunlight that is left.
    pub light: f32,
}

/// The low layers of the country at one instant.
pub struct Fog {
    /// Hour of the day, UTC.
    pub hour: f64,
    /// Cells around the earth, the south-west one, and how many there are each way.
    around: f64,
    pub corner: [i64; 2],
    pub n: usize,
    /// Row by row from the south-west. Empty if there are none.
    pub banks: Vec<Bank>,
}

impl Bank {
    fn mix(&self, other: &Self, part: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        Self {
            base: mix(self.base, other.base),
            top: mix(self.top, other.top),
            stops: mix(self.stops, other.stops),
            cover: mix(self.cover, other.cover),
        }
    }

    /// Light stopped above a height, straight up.
    pub fn above(&self, z: f32) -> f32 {
        self.stops * (self.top - self.base.max(z)).max(0.0)
    }
}

/// How much more light the haze stops in air that holds a part `full` of the water that it could.
fn mist(full: f32) -> f32 {
    let grown = |full: f32| ((1.0 - full) / (1.0 - SWELLS)).powf(-SWELLING);
    HAZE * (grown(full.clamp(SWELLS, FULL)) - 1.0)
}

impl Fog {
    /// The low layers of the country now. `storms` says how much of the low clouds of each column is part of a storm, from
    /// the south-west: see `Storms::own`. Those are not layers.
    pub fn of(country: &Country, storms: &[f32]) -> Self {
        let (flow, square) = (country.flow(), country.square());
        let (g, n, nz) = (&flow.grid, square.n, flow.grid.nz);
        let mut fog = Self {
            hour: country.hour(),
            around: square.around as f64,
            corner: square.corner,
            n,
            banks: vec![],
        };
        let ground: Vec<f32> = (0..n * n).map(|c| flow.open.height[square.index([c % n, c / n])]).collect();
        let near: Vec<Near> = (0..n * n)
            .into_par_iter()
            .map_init(
                || vec![0.0; nz],
                |drops, c| {
                    // At the sides, the picture ends.
                    if [c % n, c / n].iter().any(|a| *a == 0 || *a == n - 1) {
                        return Default::default();
                    }
                    let ground = ground[c];
                    let left = (1.0 - storms.get(c).copied().unwrap_or(0.0) / TAKEN).max(0.0);
                    let c = square.index([c % n, c / n]);
                    let (t, q) = (&flow.now.t[c * nz..(c + 1) * nz], &flow.now.q[c * nz..(c + 1) * nz]);
                    let first = flow.open.first[c] as usize;
                    let last = (first..nz).find(|k| g.faces[*k] > ground + LOW).unwrap_or(nz);
                    if first + 1 >= last {
                        return Default::default();
                    }
                    flow.vapour.cloud(t, q, drops);
                    let whole = whole(country.mixing().thermals[c]);
                    let Some(low) = (first..last).find(|k| drops[*k] > CLOUD) else {
                        let full = |k: usize| q[k] / flow.vapour.holds(k, t[k]);
                        let moist = (first..last).take_while(|k| full(*k) > SWELLS).last();
                        return moist.map_or(Near::default(), |k| Near {
                            base: ground,
                            top: g.faces[k + 1],
                            stops: mist(full(first)) * whole,
                            on_ground: true,
                            mist: true,
                            whole,
                            sheet: None,
                            left: 1.0,
                        });
                    };
                    let high = (low..nz).find(|k| drops[*k] <= CLOUD).unwrap_or(nz) - 1;
                    // The lowest and highest cells are partly filled: the more droplets, the more.
                    let filled = |k: usize| {
                        (drops[k] * g.rho[k] / (GROWS * g.dz[k])).min(1.0) * (g.faces[k + 1] - g.faces[k])
                    };
                    let on_ground = low == first;
                    let base = if on_ground { ground } else { g.faces[low + 1] - filled(low) };
                    let top = (g.faces[high] + filled(high)).max(base + 20.0);
                    let dense = |k: usize| stops(drops[k] * g.rho[k], liquid(flow.vapour.kelvin(k)));
                    let depth: f32 = (low..=high).map(|k| dense(k) * g.dz[k]).sum();
                    let most = (low..=high).map(dense).fold(0.0, f32::max);
                    let stops = (depth / (top - base)).min(most);
                    let sheet = country.sheets()[c];
                    let its = (low..=high).any(|k| sheet.has(k));
                    let sheet = its.then(|| sheet.left.min(LUMPED));
                    Near { base, top, stops, on_ground, mist: false, whole, sheet, left }
                },
            )
            .collect();
        let banks = layers(&near, &ground, n);
        if banks.iter().any(|b| b.stops > 0.0) {
            fog.banks = into_hills(banks, &ground, n);
        }
        fog
    }

    pub fn is_any(&self) -> bool {
        !self.banks.is_empty()
    }

    /// The layer at a place (see `geo::square`), from those of the nearest columns.
    fn at(&self, (x, y): (f64, f64)) -> Bank {
        let cells =
            [x * self.around - self.corner[0] as f64, (1.0 - y) * self.around - self.corner[1] as f64];
        let [x, y] = cells.map(|a| a - 0.5);
        let inside = 0.0..self.n as f64 - 1.0;
        if !self.is_any() || !inside.contains(&x) || !inside.contains(&y) {
            return Bank::default();
        }
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract() as f32, y.fract() as f32);
        let of = |i: usize, j: usize| &self.banks[j * self.n + i];
        of(i, j).mix(of(i + 1, j), fx).mix(&of(i, j + 1).mix(of(i + 1, j + 1), fx), fy)
    }
}

/// The columns around one, itself included.
fn around(c: usize, n: usize) -> impl Iterator<Item = usize> {
    let [i, j] = [c % n, c / n].map(|a| a.saturating_sub(AROUND)..(a + AROUND + 1).min(n));
    j.flat_map(move |j| i.clone().map(move |i| j * n + i))
}

/// Tells fog and layers that lie on the land from clouds at the top of thermals, by what each column is part of.
fn layers(near: &[Near], ground: &[f32], n: usize) -> Vec<Bank> {
    let mut banks: Vec<(Bank, f32)> = near
        .par_iter()
        .enumerate()
        .map(|(c, own)| {
            if own.stops <= 0.0 {
                return Default::default();
            }
            // How low the same cloud or mist reaches around, and the land.
            let same = |o: &&Near| {
                o.stops > 0.0 && o.left >= 1.0 && o.mist == own.mist && o.base < own.top && o.top > own.base
            };
            let base = around(c, n).map(|c| &near[c]).filter(same).map(|o| o.base).fold(own.base, f32::min);
            let land = around(c, n).map(|c| ground[c]).fold(ground[c], f32::min);
            let over = ((base - land - LIFTED.0) / (LIFTED.1 - LIFTED.0)).clamp(0.0, 1.0);
            let under = match own.on_ground {
                true if over > 0.0 => base,
                true => UNDER,
                false => own.base,
            };
            let bank = Bank { base: under, top: own.top, stops: own.stops, cover: 1.0 };
            if own.mist {
                return (bank, 0.0);
            }
            // Thermals don't break a sheet that the weather has, as they do with others.
            if let Some(cover) = own.sheet {
                return (Bank { stops: own.left * own.stops / cover, cover, ..bank }, 0.0);
            }
            // They open gaps in clouds that they have made, and thin out fog.
            let thinner = own.whole + (1.0 - own.whole) * over;
            let flat = ((FLAT.1 - (own.top - own.base)) / (FLAT.1 - FLAT.0)).clamp(0.0, 1.0);
            let stops = own.left * own.stops * thinner * flat;
            (Bank { stops, cover: 1.0 + (own.whole - 1.0) * over, ..bank }, over)
        })
        .collect();
    let there: Vec<bool> = banks.iter().map(|(b, _)| b.stops > 0.0 && b.cover > 0.0).collect();
    let lifted = banks.par_iter_mut().enumerate().filter(|(_, (_, lifted))| *lifted > 0.0);
    lifted.for_each(|(c, (bank, lifted))| {
        let (all, with) = (around(c, n).count() as f32, around(c, n).filter(|c| there[*c]).count() as f32);
        let cover = bank.cover * (1.0 + (with / all - 1.0) * *lifted);
        let lumps = ((cover - FEWEST) / (1.0 - FEWEST)).clamp(0.0, LUMPED);
        bank.cover = cover + (lumps - cover) * *lifted;
        if bank.cover < 0.01 {
            bank.stops = 0.0;
        }
    });
    banks.into_iter().map(|(bank, _)| bank).collect()
}

/// Continues layers beside them, without any droplets, or with them where the ground is higher than their top. So the
/// top of a layer stays level up to its end, and meets the sides of hills.
fn into_hills(mut banks: Vec<Bank>, ground: &[f32], n: usize) -> Vec<Bank> {
    let mut known: Vec<bool> = banks.iter().map(|b| b.stops > 0.0).collect();
    for _ in 0..INTO_HILLS {
        let more: Vec<(usize, Bank)> = (0..n * n)
            .into_par_iter()
            .filter(|c| !known[*c] && (1..n - 1).contains(&(c % n)) && (1..n - 1).contains(&(c / n)))
            .filter_map(|c| {
                let beside = [c - 1, c + 1, c - n, c + n].into_iter().filter(|c| known[*c]);
                let (mut sum, mut many) = (Bank::default(), 0.0);
                for b in beside.map(|c| banks[c]) {
                    sum.base += b.base;
                    sum.top += b.top;
                    sum.stops += b.stops;
                    sum.cover += b.cover;
                    many += 1.0;
                }
                if many == 0.0 {
                    return None;
                }
                let mean = Bank {
                    base: sum.base / many,
                    top: sum.top / many,
                    stops: sum.stops / many,
                    cover: sum.cover / many,
                };
                // Inside the hill, nobody sees it.
                Some((c, if ground[c] > mean.top { mean } else { Bank { stops: 0.0, ..mean } }))
            })
            .collect();
        for (c, bank) in more {
            (banks[c], known[c]) = (bank, true);
        }
    }
    banks
}

/// Fog at two times, to know it at any time between, and how far the wind has carried the gaps in it at both.
#[derive(Clone)]
pub struct Foggy {
    pub fogs: [Arc<Fog>; 2],
    pub carried: [Layers; 2],
}

impl Foggy {
    pub fn is_any(&self) -> bool {
        self.fogs.iter().any(|f| f.is_any())
    }

    /// How far the second time is, from 0 to 1.
    fn part(&self, hour: f64) -> f32 {
        let [a, b] = &self.fogs;
        if b.hour > a.hour { ((hour - a.hour) / (b.hour - a.hour)).clamp(0.0, 1.0) as f32 } else { 1.0 }
    }

    /// One layer from those of two times: where there was none before, it grows in place.
    fn between(a: Bank, b: Bank, part: f32) -> Bank {
        match (a == Bank::default(), b == Bank::default()) {
            (true, false) => Bank { stops: b.stops * part, ..b },
            (false, true) => Bank { stops: a.stops * (1.0 - part), ..a },
            _ => a.mix(&b, part),
        }
    }

    /// The layer at a place (see `geo::square`).
    pub fn at(&self, place: (f64, f64), hour: f64) -> Bank {
        let [a, b] = &self.fogs;
        Self::between(a.at(place), b.at(place), self.part(hour))
    }

    /// Where a place is on the picture of the shapes, from which the gaps are made. See `Layers::at`.
    pub fn on_picture(&self, place: (f64, f64), hour: f64) -> [f64; 2] {
        let ([a, b], part) = (self.carried.each_ref().map(|c| c.at(SHEET, place)), self.part(hour) as f64);
        [0, 1].map(|i| a[i] + (b[i] - a[i]) * part)
    }

    /// The layer at a place, or the gap in it.
    pub fn torn(&self, place: (f64, f64), hour: f64) -> Bank {
        let bank = self.at(place, hour);
        if bank.stops <= 0.0 || bank.cover > LUMPED {
            return bank;
        }
        let at = self.on_picture(place, hour).map(|a| a.rem_euclid(TURNS) as f32);
        let ([dense, thick], whole) = (lumps(at, bank.cover, FINE), bank.top - bank.base);
        Bank {
            base: bank.base + (THINNER[0] * (1.0 - dense) + RELIEF[0] * (1.0 - thick)) * whole,
            top: bank.top - (THINNER[1] * (1.0 - dense) + RELIEF[1] * (1.0 - thick)) * whole,
            stops: bank.stops * dense,
            ..bank
        }
    }

    /// How many times it stops the light that would come from straight above, on the way from the sun to a place and a height
    /// above the sea, metres. `sun` points towards it: east, north, up.
    pub fn towards_sun(&self, place: (f64, f64), z: f32, hour: f64, sun: [f64; 3]) -> f32 {
        let bank = self.at(place, hour);
        if bank.stops <= 0.0 || bank.cover > LUMPED {
            return bank.above(z);
        }
        // Where the light comes through its middle.
        let over = (0.5 * (bank.base.max(z) + bank.top) - z).max(0.0) as f64;
        let far = over / sun[2].max(0.1) * stretch(place.1) / geo::EQUATOR;
        self.torn((place.0 + sun[0] * far, place.1 - sun[1] * far), hour).above(z)
    }

    /// What it does at a place and a height above the sea, metres.
    pub fn look(&self, place: (f64, f64), z: f32, hour: f64) -> Seen {
        let bank = self.torn(place, hour);
        // As soft as clouds are.
        let inside = ((z - bank.base) / 20.0).min((bank.top - z) / 20.0).clamp(0.0, 1.0);
        Seen { stops: bank.stops * inside, light: passes(bank.above(z)) }
    }

    /// All layers at an hour, in the columns of the second time, row by row from the south-west.
    pub fn all(&self, hour: f64) -> Vec<Bank> {
        let [a, b] = &self.fogs;
        let (n, part) = (b.n as i64, self.part(hour));
        let of = |fog: &Fog, at: [i64; 2]| {
            let [i, j] = [0, 1].map(|x| at[x] - fog.corner[x]);
            let inside = fog.is_any() && (0..n).contains(&i) && (0..n).contains(&j);
            if inside { fog.banks[(j * n + i) as usize] } else { Bank::default() }
        };
        (0..n * n)
            .map(|c| {
                let at = [c % n + b.corner[0], c / n + b.corner[1]];
                Self::between(of(a, at), of(b, at), part)
            })
            .collect()
    }

    /// Where a place (see `geo::square`) is in what `all` gives, in cells, and the width of all of it, metres, at a
    /// latitude in radians.
    pub fn cells_at(&self, (x, y): (f64, f64), lat: f64) -> ([f64; 2], f64) {
        let b = &self.fogs[1];
        let cells = [x * b.around - b.corner[0] as f64, (1.0 - y) * b.around - b.corner[1] as f64];
        (cells, b.n as f64 / b.around * geo::EQUATOR * lat.cos())
    }
}

#[cfg(test)]
mod tests {
    use super::super::course::Course;
    use super::super::weather::Weather;
    use super::*;

    fn fog(hour: f64, corner: i64, of: impl Fn(usize, usize) -> Bank) -> Arc<Fog> {
        let n = 12;
        let banks = (0..n * n).map(|c| of(c % n, c / n)).collect();
        Arc::new(Fog { hour, around: 1e4, corner: [corner, 5000], n, banks })
    }

    /// In a wind from the west.
    fn foggy(fogs: [Arc<Fog>; 2]) -> Foggy {
        let course = Course::from(Weather {
            wind_from: 270.0,
            wind_speed: 10.0,
            wind_aloft: 10.0,
            ..Weather::default()
        });
        let carried = fogs.each_ref().map(|f| course.layers(f.hour));
        Foggy { fogs, carried }
    }

    #[test]
    fn gaps_go_with_the_wind() {
        let bank = Bank { base: 800.0, top: 1200.0, stops: 0.02, cover: 0.6 };
        let foggy = foggy([fog(8.0, 0, |_, _| bank), fog(8.1, 0, |_, _| bank)]);
        let place = |cells: f64| (cells / 1e4, 1.0 - 5006.5 / 1e4);
        let light = |cells: f64, hour: f64| foggy.look(place(cells), 0.0, hour).light;
        let all: Vec<f32> = (0..200).map(|i| light(2.0 + i as f64 * 0.04, 8.02)).collect();
        let open = all.iter().filter(|l| **l > 0.9).count() as f32 / 200.0;
        assert!((0.1..0.8).contains(&open) && all.iter().any(|l| *l < 0.7), "open over {open}");
        // 1,800 m further three minutes later, on a map where a cell is as wide as 4,007 m on the equator.
        let cells = 1800.0 / (geo::EQUATOR / 1e4 * geo::from_square(0.0, 1.0 - 5006.5 / 1e4).0.cos());
        for i in 0..100 {
            let from = 2.0 + i as f64 * 0.06;
            assert!((light(from, 8.02) - light(from + cells, 8.07)).abs() < 0.05, "at {from}");
        }
    }

    #[test]
    fn it_changes_steadily_and_stays_in_place_when_the_country_moves() {
        let bank = |i: usize| Bank { base: UNDER, top: 300.0 + 10.0 * i as f32, stops: 0.02, cover: 1.0 };
        // The same fog, in a country that has moved two cells eastwards.
        let foggy = foggy([fog(8.0, 3000, |i, _| bank(i)), fog(8.1, 3002, |i, _| bank(i + 2))]);
        let place = (3006.5 / 1e4, 1.0 - 5006.5 / 1e4);
        for hour in [8.0, 8.03, 8.1] {
            let there = foggy.at(place, hour);
            assert!((there.top - 360.0).abs() < 0.1, "{there:?}");
        }
        let all = foggy.all(8.05);
        assert!((all[6 * 12 + 4].top - 360.0).abs() < 0.1);
        // Dim below its top, clear above it.
        let (below, over) = (foggy.look(place, 100.0, 8.05), foggy.look(place, 500.0, 8.05));
        assert!(below.stops > 0.019 && below.light < 0.8, "{below:?}");
        assert!(over.stops == 0.0 && over.light == 1.0, "{over:?}");
    }

    #[test]
    fn it_grows_in_place() {
        let bank = Bank { base: 400.0, top: 600.0, stops: 0.02, cover: 1.0 };
        let foggy = foggy([fog(8.0, 0, |_, _| Bank::default()), fog(8.1, 0, |_, _| bank)]);
        let there = foggy.at((6.5 / 1e4, 1.0 - 5006.5 / 1e4), 8.05);
        assert!((there.top, there.base) == (600.0, 400.0) && (there.stops - 0.01).abs() < 1e-4, "{there:?}");
    }

    #[test]
    fn hills_stand_out_of_it() {
        let n = 12;
        let mut banks = vec![Bank::default(); n * n];
        let mut ground = vec![100.0; n * n];
        let bank = Bank { base: UNDER, top: 300.0, stops: 0.02, cover: 1.0 };
        banks[5 * n + 5] = bank;
        ground[5 * n + 6] = 700.0;
        let banks = into_hills(banks, &ground, n);
        assert_eq!(banks[5 * n + 6], bank);
        assert_eq!(banks[5 * n + 4], Bank { stops: 0.0, ..bank });
    }

    /// A ridge 2,000 m above a valley, and what is in the columns whose ground is between two heights.
    fn ridge(between: [f32; 2], near: impl Fn(f32) -> Near) -> (Vec<Bank>, Vec<f32>) {
        let n: usize = 15;
        let ground: Vec<f32> =
            (0..n * n).map(|c| 3300.0 - 400.0 * (c % n).abs_diff(7).min(5) as f32).collect();
        let of = |g: &f32| if (between[0]..=between[1]).contains(g) { near(*g) } else { Near::default() };
        (layers(&ground.iter().map(of).collect::<Vec<_>>(), &ground, n), ground)
    }

    #[test]
    fn cumulus_on_a_mountain_are_no_fog() {
        let cloud = |whole: f32| {
            move |ground: f32| Near {
                base: ground.max(2700.0),
                top: 3500.0,
                stops: 0.03,
                on_ground: ground >= 2700.0,
                whole,
                left: 1.0,
                ..Near::default()
            }
        };
        // Those of thermals are left to the thermals.
        let (banks, _) = ridge([2000.0, 4000.0], cloud(0.0));
        assert!(banks.iter().all(|b| b.stops == 0.0));
        // Others are a layer, and don't reach down into the valley where they touch the ridge.
        let (banks, ground) = ridge([0.0, 4000.0], cloud(1.0));
        assert!(banks.iter().all(|b| b.stops > 0.0 && b.base == 2700.0));
        assert!(ground.iter().any(|g| *g > 3000.0));
    }

    #[test]
    fn fog_in_a_valley_lies_on_its_slopes() {
        let fog = |ground: f32| Near {
            base: ground,
            top: 2200.0,
            stops: 0.03,
            on_ground: true,
            whole: 1.0,
            left: 1.0,
            ..Near::default()
        };
        let (banks, ground) = ridge([0.0, 2199.0], fog);
        for (bank, ground) in banks.iter().zip(ground) {
            let there = Bank { base: UNDER, top: 2200.0, stops: 0.03, cover: 1.0 };
            assert_eq!(*bank, if ground < 2200.0 { there } else { Bank::default() });
        }
    }

    #[test]
    fn mist_thickens_as_the_air_fills_with_water() {
        assert_eq!(mist(0.5), 0.0);
        // In a haze where one sees 39 km far, a little less than 10 km are left: weather services speak of mist.
        let far = 3.912 / (HAZE + mist(0.99));
        assert!((5_000.0..12_000.0).contains(&far), "{far}");
    }
}
