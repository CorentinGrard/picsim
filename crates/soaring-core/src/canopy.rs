//! Woods seen from afar: one uneven surface over all their crowns, rather than a ball for each.
//!
//! From the air, the crowns of a closed wood touch, and nobody sees the ground or the trunks between them. The surface
//! goes over the trees that the survey found, so its heights and its bumps are theirs.

use crate::models::Plot;
use crate::scenery::Tree;

/// Heights known along one side of a tile, 1.7 m apart in France. The last ones are the first of the next tile.
pub const POINTS: usize = 257;
/// Points between two corners of the surface that is drawn.
const STEP: usize = 2;
/// Trees this far outside a tile, as a part of it, still count: 30 m.
pub const MARGIN: f32 = 0.07;
/// Side of the squares in which crowns are counted, as a part of a tile, and how many of them are looked at around a
/// tree on each side: 35 m in all.
const SQUARES: usize = 64;
const AROUND: isize = 2;
/// Part of the ground there that crowns must cover for a wood to be closed. Estimated.
const CLOSED: f32 = 0.6;
/// Crowns that touch meet at this part of their height, and spread a little further than the survey gives them, so
/// that no gap is left. Estimated.
const MEET: f32 = 0.6;
const SPREAD: f32 = 1.2;
/// Boughs make a crown uneven, by this part of its height. Estimated.
const UNEVEN: f32 = 0.11;

#[derive(Default)]
pub struct Canopy {
    /// Above the ground, metres: `POINTS` rows from the north. 0 outside closed woods.
    pub heights: Vec<f32>,
    /// The surface, in the frame of the tile.
    pub positions: Vec<[f32; 3]>,
    /// Of the ground below it.
    pub normals: Vec<[f32; 3]>,
    /// Parts of the tile, to the east and to the south.
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// Which of the trees stand in a closed wood. Those outside the tile help to decide about its own. `width` is that of
/// the tile, metres.
pub fn closed(trees: &[Tree], width: f32) -> Vec<bool> {
    let margin = (MARGIN * SQUARES as f32).ceil() as isize + AROUND;
    let side = SQUARES + 2 * margin as usize;
    let square = |part: f32| (part * SQUARES as f32).floor() as isize + margin;
    let index = |x: isize, y: isize| {
        let inside = |v: isize| v >= 0 && v < side as isize;
        (inside(x) && inside(y)).then(|| y as usize * side + x as usize)
    };
    let one = (width / SQUARES as f32).powi(2);
    let mut covered = vec![0.0f32; side * side];
    for tree in trees {
        if let Some(i) = index(square(tree.at[0]), square(tree.at[1])) {
            covered[i] += std::f32::consts::PI * tree.radius * tree.radius / one;
        }
    }
    let count = (2 * AROUND + 1).pow(2) as f32;
    trees
        .iter()
        .map(|tree| {
            let (x, y) = (square(tree.at[0]), square(tree.at[1]));
            let around = (-AROUND..=AROUND).flat_map(|j| (-AROUND..=AROUND).map(move |i| (i, j)));
            let sum: f32 = around.filter_map(|(i, j)| index(x + i, y + j)).map(|i| covered[i]).sum();
            sum / count > CLOSED
        })
        .collect()
}

/// A number from -1 to 1 that is always the same for a point of the whole country, smooth over `size` points.
fn uneven(x: i64, y: i64, size: i64) -> f32 {
    let corner = |x: i64, y: i64| {
        let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        (h ^ (h >> 13)) as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let (cx, cy) = (x.div_euclid(size), y.div_euclid(size));
    let smooth = |v: i64| {
        let t = v.rem_euclid(size) as f32 / size as f32;
        t * t * (3.0 - 2.0 * t)
    };
    let (tx, ty) = (smooth(x), smooth(y));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let north = mix(corner(cx, cy), corner(cx + 1, cy), tx);
    mix(north, mix(corner(cx, cy + 1), corner(cx + 1, cy + 1), tx), ty)
}

impl Canopy {
    /// Over `trees`, all of closed woods, in the tile that is `tile` from the north-west corner of the map, or up to
    /// `MARGIN` outside it.
    pub fn new(trees: &[Tree], plot: &Plot, tile: [u32; 2]) -> Self {
        let last = (POINTS - 1) as f32;
        let metre = last / plot.width() as f32;
        let mut heights = vec![0.0f32; POINTS * POINTS];
        for tree in trees {
            let reach = tree.radius * SPREAD * metre;
            let (x, y) = (tree.at[0] * last, tree.at[1] * last);
            let range = |v: f32| {
                let (from, to) = ((v - reach).ceil().max(0.0), (v + reach).floor().min(last));
                from as usize..(to + 1.0).max(0.0) as usize
            };
            for j in range(y) {
                for i in range(x) {
                    let off = ((i as f32 - x).powi(2) + (j as f32 - y).powi(2)) / (reach * reach);
                    let height = tree.height * (MEET + (1.0 - MEET) * (1.0 - off).max(0.0).sqrt());
                    let here = &mut heights[j * POINTS + i];
                    *here = here.max(height);
                }
            }
        }
        let whole = (POINTS - 1) as i64;
        let from = tile.map(|t| t as i64 * whole);
        for (n, height) in heights.iter_mut().enumerate().filter(|(_, h)| **h > 0.0) {
            let (x, y) = (from[0] + (n % POINTS) as i64, from[1] + (n / POINTS) as i64);
            *height *= 1.0 + UNEVEN * (uneven(x, y, 2) + 0.6 * uneven(x, y, 5));
        }
        let mut canopy = Self { heights, ..Self::default() };
        canopy.cover(plot);
        canopy
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Makes the surface, only where there is some wood.
    fn cover(&mut self, plot: &Plot) {
        const SIDE: usize = (POINTS - 1) / STEP;
        let height = |i: usize, j: usize| self.heights[j * STEP * POINTS + i * STEP];
        let mut corners = vec![u32::MAX; (SIDE + 1) * (SIDE + 1)];
        for j in 0..SIDE {
            for i in 0..SIDE {
                let square = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)];
                if square.iter().all(|&(i, j)| height(i, j) <= 0.0) {
                    continue;
                }
                let [a, b, c, d] = square.map(|(i, j)| {
                    let corner = &mut corners[j * (SIDE + 1) + i];
                    if *corner == u32::MAX {
                        *corner = self.positions.len() as u32;
                        let at = [i as f32 / SIDE as f32, j as f32 / SIDE as f32];
                        self.positions.push(plot.place(at, height(i, j) as f64).as_vec3().to_array());
                        self.normals.push(plot.normal(at));
                        self.uvs.push(at);
                    }
                    *corner
                });
                // Clockwise from above, split along the shorter way over the crowns.
                let (up, down) = (height(i, j) + height(i + 1, j + 1), height(i + 1, j) + height(i, j + 1));
                self.indices.extend(if up > down { [a, b, d, a, d, c] } else { [a, b, c, b, d, c] });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::TileId;
    use crate::scenery::Leaves;
    use crate::tileset::Relief;

    const HERE: [u32; 2] = [33456, 23900];

    fn tree(x: f32, y: f32, height: f32, radius: f32) -> Tree {
        Tree { at: [x, y], height, radius, colour: [60, 80, 50], leaves: Leaves::Unknown }
    }

    /// Trees 10 m high every 8 m, between two parts of a tile from west to east.
    fn wood(from: f32, to: f32, width: f32) -> Vec<Tree> {
        let step = 8.0 / width;
        let along = |a: f32, b: f32| (0..((b - a) / step) as usize).map(move |i| a + i as f32 * step);
        along(0.0, 1.0).flat_map(|y| along(from, to).map(move |x| tree(x, y, 10.0, 4.5))).collect()
    }

    fn flat() -> Relief {
        Relief { grid: 129, heights: vec![200.0; 129 * 129] }
    }

    #[test]
    fn tells_woods_from_trees_that_stand_alone() {
        let mut trees = wood(0.0, 0.5, 441.0);
        let many = trees.len();
        trees.extend((0..8).map(|i| tree(0.8, i as f32 / 8.0, 12.0, 5.0)));
        let closed = closed(&trees, 441.0);
        // Those at the edges may go either way: the wood ends there, as nothing is given beyond the tile.
        let inside =
            (0..many).filter(|&i| trees[i].at[0] < 0.4 && trees[i].at.iter().all(|v| (0.1..0.9).contains(v)));
        assert!(inside.clone().count() > 500);
        assert!(inside.clone().all(|i| closed[i]), "a hole in the wood");
        assert!(!closed[many..].iter().any(|&c| c), "a row of trees 55 m apart is no wood");
    }

    #[test]
    fn lies_on_the_crowns() {
        let relief = flat();
        let plot = Plot::new(TileId::new(16, HERE[0], HERE[1]), &relief);
        let canopy = Canopy::new(&wood(0.0, 0.5, plot.width() as f32), &plot, HERE);
        let highest = canopy.heights.iter().fold(0.0f32, |a, &b| a.max(b));
        assert!((9.0..12.0).contains(&highest), "{highest} m");
        let at = |u: f32, v: f32| canopy.heights[(v * 256.0) as usize * POINTS + (u * 256.0) as usize];
        for i in 1..50 {
            let v = i as f32 / 50.0;
            assert!(at(0.25, v) > 4.0, "a gap in a closed wood at {v}: {} m", at(0.25, v));
            assert_eq!(at(0.75, v), 0.0, "a wood in a field");
        }
        assert_eq!(canopy.positions.len(), canopy.uvs.len());
        assert!(canopy.indices.iter().all(|&i| (i as usize) < canopy.positions.len()));
    }

    /// Or a line would show in woods along each border.
    #[test]
    fn meets_the_next_tile() {
        let relief = flat();
        let [x, y] = HERE;
        let west = Plot::new(TileId::new(16, x, y), &relief);
        let trees = wood(0.7, 1.3, west.width() as f32);
        let near = |t: &&Tree| (-MARGIN..1.0 + MARGIN).contains(&t.at[0]);
        let own: Vec<Tree> = trees.iter().filter(near).copied().collect();
        let moved = trees.iter().map(|t| Tree { at: [t.at[0] - 1.0, t.at[1]], ..*t });
        let next: Vec<Tree> = moved.filter(|t| near(&t)).collect();
        let east = Plot::new(TileId::new(16, x + 1, y), &relief);
        let (a, b) = (Canopy::new(&own, &west, [x, y]), Canopy::new(&next, &east, [x + 1, y]));
        for row in 0..POINTS {
            let (end, start) = (a.heights[row * POINTS + POINTS - 1], b.heights[row * POINTS]);
            assert!((end - start).abs() < 0.05, "a step of {} m at {row}", end - start);
        }
    }
}
