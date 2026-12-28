//! Sheets of low cloud: stratus and stratocumulus.
//!
//! On a grey day, a sheet of cloud a few hundred metres thick lies over whole regions. The country makes some by itself
//! where moist air cools or comes from the sea, but not those that the weather brings from far away. How much of the sky
//! they cover is told by the weather service, or chosen. Where they are at which height follows from the air: they are in
//! the moistest of the low air.

use super::clouds::passes;
use super::grid::Grid;
use super::vapour::Vapour;
use super::weather::Weather;

/// Sheets are looked for up to here, metres above the sea: other layers begin there, see `layers.rs`.
const HIGHEST: f32 = 2500.0;
/// Air closer to the ground than this, metres, must be moister than all other air by so much for the sheet to be fog.
const FOG: (f32, f32) = (300.0, 0.05);
/// How thick a sheet is that covers nothing and one that covers everything, metres. Estimated: most stratocumulus is 200 to
/// 500 m thick, and a half of it more than 420 m at middle latitudes (Wood 2012, Mon. Wea. Rev. 140, section 1).
const THICK: (f32, f32) = (150.0, 550.0);
/// Droplets in a sheet that covers everything, as a part of the vapour that its air can hold: that much on average, none at
/// its lower side and twice as much at its top, as in air that rises through it (Wood 2012, section 3b). Chosen so that it
/// holds 50 to 200 g of them above each square metre, as real ones do (section 5 there).
const DROPLETS: f32 = 0.03;
/// How many times a usual sheet stops light: droplets of 0.01 mm, 100 g of them above each square metre.
const DEPTH: f32 = 15.0;
/// Sheets that cover less of the sky are none.
const LEAST: f32 = 0.1;
/// Thermals make cumulus, which weather services count as low clouds too. So sheets are only what is told if that is more
/// than the second of these, and nothing if it is less than the first.
const CUMULUS: (f32, f32) = (0.4, 0.6);
/// Moisture of the moistest low air, and how much of the sky low clouds then cover. Means over 3,600 hours at 25 places
/// around LFNL on six days of 2025, from Open-Meteo.
const COVERS: [(f64, f64); 9] = [
    (0.55, 0.03),
    (0.65, 0.08),
    (0.75, 0.12),
    (0.825, 0.21),
    (0.875, 0.26),
    (0.92, 0.41),
    (0.955, 0.59),
    (0.98, 0.69),
    (1.0, 0.9),
];

/// The sheet above one column.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sheet {
    /// How much of the sky it covers, from 0 to 1.
    pub cover: f32,
    /// The same above those columns around that hold some of it. Thermals open others: these gaps count too.
    pub left: f32,
    /// Its lowest level, and the one after its highest.
    from: u32,
    to: u32,
    /// Height of its lower side above the sea, and its thickness, metres.
    base: f32,
    thick: f32,
}

impl Sheet {
    /// The sheet that covers so much of the sky, in air that is so `full` of water at each level. `station` is the height
    /// above the sea of the land around, metres, and `ground` that of the place itself: sheets lie on hills that reach them.
    pub fn new(cover: f32, grid: &Grid, [station, ground]: [f32; 2], full: impl Fn(usize) -> f32) -> Self {
        let first = grid.centres.partition_point(|z| *z < station.max(ground));
        let last = grid.centres.partition_point(|z| *z < HIGHEST);
        if cover < LEAST || first >= last {
            return Self::default();
        }
        let counts = |k: usize| full(k) - if grid.centres[k] < station + FOG.0 { FOG.1 } else { 0.0 };
        let moistest = (first..last).max_by(|a, b| counts(*a).total_cmp(&counts(*b))).unwrap_or(first);
        let thick = THICK.0 + (THICK.1 - THICK.0) * cover;
        // It grows into the moister air of the two sides.
        let (mut from, mut to) = (moistest, moistest + 1);
        while grid.faces[to] - grid.faces[from] < thick && (from > first || to < last) {
            if to == last || (from > first && full(from - 1) >= full(to)) { from -= 1 } else { to += 1 }
        }
        let base = grid.faces[from];
        Self { cover, left: cover, from: from as u32, to: to as u32, base, thick: grid.faces[to] - base }
    }

    pub fn is_any(&self) -> bool {
        self.cover > 0.0
    }

    pub fn has(&self, k: usize) -> bool {
        (self.from as usize..self.to as usize).contains(&k)
    }

    /// Its air at a level `k` as high as `z`, metres, if that is as warm as `warm` tells, droplets included: potential
    /// temperature before condensation, minus `REFERENCE`, and all water, kg per kg. Where there are gaps, these are means.
    /// Adding water alone would heat the air by what condenses, and make thermals below the greyest sky.
    pub fn air(&self, vapour: &Vapour, k: usize, z: f32, warm: f32) -> [f32; 2] {
        let holds = vapour.holds(k, warm);
        let drops = 2.0 * DROPLETS * self.cover * holds * ((z - self.base) / self.thick).clamp(0.0, 1.0);
        [warm - vapour.warms(k) * drops, holds + drops]
    }

    /// Part of the light that is left below, on average, if `passes` tells it for a depth without gaps and there is this
    /// much of it altogether.
    pub fn light(&self, depth: f32, passes: impl Fn(f32) -> f32) -> f32 {
        if self.is_any() { 1.0 - self.left + self.left * passes(depth / self.left) } else { passes(depth) }
    }
}

/// Works out what is `left` of the sheets above a square of `n` columns each way, of which some are `open`.
pub fn count_gaps(sheets: &mut [Sheet], open: &[bool], n: usize) {
    /// Columns on each side that are looked at.
    const AROUND: usize = 3;
    let range = |i: usize| i.saturating_sub(AROUND)..(i + AROUND + 1).min(n);
    let left = |c: usize| {
        let near = range(c / n).flat_map(|j| range(c % n).map(move |i| j * n + i));
        let (mut many, mut closed) = (0, 0);
        for c in near.filter(|c| sheets[*c].is_any()) {
            many += 1;
            closed += !open[c] as usize;
        }
        (sheets[c].cover * many as f32 / closed.max(1) as f32).min(1.0)
    };
    let left: Vec<f32> = (0..sheets.len()).map(|c| if sheets[c].is_any() { left(c) } else { 0.0 }).collect();
    sheets.iter_mut().zip(left).for_each(|(sheet, left)| sheet.left = left);
}

/// Part of the sunlight that usual sheets leave in some weather, on average.
pub fn usual_light(weather: &Weather) -> f64 {
    let low = weather.low as f32;
    let cover = if weather.profile.is_some() { without_cumulus(low) } else { low };
    (1.0 - cover * (1.0 - passes(DEPTH))) as f64
}

/// How much of the sky sheets cover if low clouds of all kinds cover so much of it.
pub fn without_cumulus(low: f32) -> f32 {
    low * ((low - CUMULUS.0) / (CUMULUS.1 - CUMULUS.0)).clamp(0.0, 1.0)
}

/// How much of the sky low clouds of all kinds cover, on average, if the moistest of the low air is so full of water.
pub fn usual_cover(full: f64) -> f64 {
    let next = COVERS.partition_point(|c| c.0 <= full).clamp(1, COVERS.len() - 1);
    let (a, b) = (COVERS[next - 1], COVERS[next]);
    (a.1 + (b.1 - a.1) * (full - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// Whether air at this height above the sea, metres, may have such sheets.
pub fn is_low(z: f64) -> bool {
    z < HIGHEST as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_is_in_the_moistest_air() {
        let grid = Grid::new(1, 2000.0, Grid::levels(0.0, 80.0, 1600.0, 15_000.0));
        // Moist up to an inversion at 1,400 m, dry above.
        let full = |k: usize| if grid.centres[k] < 1400.0 { 0.5 + grid.centres[k] / 3000.0 } else { 0.3 };
        let sheet = Sheet::new(1.0, &grid, [100.0; 2], full);
        let inside: Vec<f32> = (0..grid.nz).filter(|k| sheet.has(*k)).map(|k| grid.centres[k]).collect();
        let (low, high) = (inside[0], inside[inside.len() - 1]);
        assert!((1300.0..1400.0).contains(&high) && (750.0..950.0).contains(&low), "{low} to {high} m");
        assert!(!Sheet::new(0.05, &grid, [100.0; 2], full).is_any());
        // It lies on a hill as high as its lower side, and a mountain has its own.
        let on = |ground: f32| Sheet::new(1.0, &grid, [100.0, ground], full);
        assert!(!on(100.0).has(5) && on(1000.0).has(grid.centres.partition_point(|z| *z < 1000.0)));
        assert!(on(1600.0).is_any() && !on(2600.0).is_any());
        // Moist air at the ground is fog only if all other air is much drier.
        let ground = |more: f32| move |k: usize| if k < 3 { 0.9 + more } else { full(k).min(0.9) };
        assert!(!Sheet::new(1.0, &grid, [0.0; 2], ground(0.03)).has(0));
        assert!(Sheet::new(1.0, &grid, [0.0; 2], ground(0.10)).has(0));
    }

    #[test]
    fn gaps_count_once() {
        let sheet = Sheet { cover: 0.6, left: 0.6, ..Sheet::default() };
        let mut sheets = vec![sheet; 400];
        let open: Vec<bool> = (0..400).map(|c| c % 4 == 0).collect();
        count_gaps(&mut sheets, &open, 20);
        let all: f32 = sheets.iter().zip(&open).map(|(s, open)| if *open { 0.0 } else { s.left }).sum();
        assert!((all / 400.0 - 0.6).abs() < 0.03, "{}", all / 400.0);
        count_gaps(&mut sheets, &[true; 400], 20);
        assert!(sheets.iter().all(|s| s.left == 1.0));
    }

    #[test]
    fn cumulus_are_no_sheet() {
        assert_eq!(without_cumulus(0.3), 0.0);
        assert_eq!(without_cumulus(0.9), 0.9);
        assert!(usual_cover(0.3) < 0.03 && usual_cover(0.8) < 0.2 && usual_cover(1.0) > 0.89);
    }
}
