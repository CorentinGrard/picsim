//! Roads, water and vineyards as lines, written by `tools/terrain/ways.py`, and how far places are from the edges of the
//! first two.
//!
//! An image is blurred from close by, however fine it is. A distance to an edge is not: between two points of a grid it
//! changes evenly, so the edge itself falls between them where it should.

use std::io::{Error, ErrorKind, Result};

/// One file covers one tile of this zoom.
pub const WAYS_ZOOM: u32 = 12;
/// Each file also knows what lies this far outside of its tile, as a part of it.
const MARGIN: f32 = 1.0 / 16.0;
/// Squares along one side, margin included, by which pieces are found again: 125 m wide in France.
const SQUARES: usize = 64;
/// No road is wider than twice this, metres.
const HALF_WIDEST: f32 = 13.0;

/// Points along one side of a tile whose distances are known, both edges included.
pub const POINTS: usize = 257;
/// Distances are told apart up to so many steps between these points.
pub const REACH: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Water,
    /// Where the file ends, not the water.
    Border,
    Paved,
    /// Gravel or earth.
    Bare,
}

/// A straight piece of a road or of the edge of water. Places are parts of the tile, eastwards then southwards.
#[derive(Clone, Copy, Debug)]
struct Piece {
    ends: [[f32; 2]; 2],
    what: What,
    /// Half its width, metres.
    half: f32,
}

/// How far the nearest edges are, metres. Negative on the road, or in the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edges {
    pub paved: f32,
    /// Of a road or track of gravel or earth.
    pub bare: f32,
    pub water: f32,
}

/// Vines whose rows all go one way.
struct Vineyard {
    /// How many rows there are in a tile eastwards and southwards, and the part of one at its corner. They stand where the
    /// sum is a whole number.
    rows: [f32; 3],
    /// Closed lines around it and around the holes in it.
    rings: Vec<Vec<[f32; 2]>>,
    low: [f32; 2],
    high: [f32; 2],
}

impl Vineyard {
    fn holds(&self, at: [f32; 2]) -> bool {
        if (0..2).any(|axis| at[axis] < self.low[axis] || at[axis] > self.high[axis]) {
            return false;
        }
        self.crossings(at[1]).iter().filter(|x| **x < at[0]).count() % 2 == 1
    }

    /// Where its edges cross a line from west to east, from the west.
    fn crossings(&self, south: f32) -> Vec<f32> {
        let sides = self.rings.iter().flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)));
        let mut found: Vec<f32> = sides
            .filter(|(a, b)| (a[1] > south) != (b[1] > south))
            .map(|(a, b)| a[0] + (south - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
            .collect();
        found.sort_unstable_by(f32::total_cmp);
        found
    }
}

/// A piece of a row of vines: its middle, as parts of the tile, and which way the row goes, eastwards and southwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vines {
    pub at: [f32; 2],
    pub along: [f32; 2],
}

#[derive(Default)]
pub struct Ways {
    pieces: Vec<Piece>,
    /// Pieces that touch each square, by row, and edges of water that cross each row of squares.
    squares: Vec<Vec<u32>>,
    rows: Vec<Vec<u32>>,
    vineyards: Vec<Vineyard>,
}

/// Which square a part of the tile is in.
fn square(part: f32) -> usize {
    (((part + MARGIN) / (1.0 + 2.0 * MARGIN) * SQUARES as f32).max(0.0) as usize).min(SQUARES - 1)
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N]> {
    let (first, rest) =
        bytes.split_first_chunk::<N>().ok_or_else(|| Error::new(ErrorKind::InvalidData, "ways cut short"))?;
    *bytes = rest;
    Ok(*first)
}

/// As whole numbers, and as parts of the tile.
type Point = ([u16; 2], [f32; 2]);

fn points(bytes: &mut &[u8]) -> Result<Vec<Point>> {
    let count = u16::from_le_bytes(take(bytes)?);
    (0..count)
        .map(|_| {
            let [a, b, c, d] = take(bytes)?;
            let whole = [u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d])];
            Ok((whole, whole.map(|v| v as f32 / u16::MAX as f32 * (1.0 + 2.0 * MARGIN) - MARGIN)))
        })
        .collect()
}

impl Ways {
    pub fn parse(mut bytes: &[u8]) -> Result<Self> {
        let bytes = &mut bytes;
        if &take::<4>(bytes)? != b"SSW1" {
            return Err(Error::new(ErrorKind::InvalidData, "not a file of ways"));
        }
        let mut count = || take(bytes).map(u32::from_le_bytes);
        let [waters, roads, vineyards] = [count()?, count()?, count()?];
        let mut pieces = Vec::new();
        for _ in 0..waters {
            let ring = points(bytes)?;
            let next = ring.iter().cycle().skip(1);
            pieces.extend(ring.iter().zip(next).map(|(a, b)| {
                let edge = |axis: usize| a.0[axis] == b.0[axis] && [0, u16::MAX].contains(&a.0[axis]);
                let what = if edge(0) || edge(1) { What::Border } else { What::Water };
                Piece { ends: [a.1, b.1], what, half: 0.0 }
            }));
        }
        for _ in 0..roads {
            let [kind, _lanes, width] = take(bytes)?;
            let what = if kind == 0 { What::Paved } else { What::Bare };
            let line = points(bytes)?;
            let half = width as f32 / 20.0;
            pieces.extend(line.windows(2).map(|p| Piece { ends: [p[0].1, p[1].1], what, half }));
        }
        let mut fields = Vec::new();
        for _ in 0..vineyards {
            let rows: [f32; 3] = [take(bytes)?, take(bytes)?, take(bytes)?].map(f32::from_le_bytes);
            // They are some 2 m apart, on tiles of some 7 km.
            if !(500.0..10_000.0).contains(&rows[0].hypot(rows[1])) || !(0.0..=1.0).contains(&rows[2]) {
                return Err(Error::new(ErrorKind::InvalidData, "impossible rows of vines"));
            }
            let [rings] = take(bytes)?;
            let ring = |_| Ok(points(bytes)?.into_iter().map(|p| p.1).collect());
            let rings: Vec<Vec<_>> = (0..rings).map(ring).collect::<Result<_>>()?;
            let bound = |start: f32, pick: fn(f32, f32) -> f32| {
                [0, 1].map(|axis| rings.iter().flatten().map(|p| p[axis]).fold(start, pick))
            };
            let (low, high) = (bound(f32::MAX, f32::min), bound(f32::MIN, f32::max));
            fields.push(Vineyard { rows, rings, low, high });
        }
        let mut ways = Self {
            vineyards: fields,
            pieces,
            squares: vec![Vec::new(); SQUARES * SQUARES],
            rows: vec![Vec::new(); SQUARES],
        };
        for (i, piece) in ways.pieces.iter().enumerate() {
            let [cols, rows] = [0, 1].map(|axis| {
                let [a, b] = piece.ends.map(|e| square(e[axis]));
                a.min(b)..=a.max(b)
            });
            for row in rows {
                if matches!(piece.what, What::Water | What::Border) {
                    ways.rows[row].push(i as u32);
                }
                if piece.what != What::Border {
                    ways.squares[row * SQUARES..][cols.clone()].iter_mut().for_each(|s| s.push(i as u32));
                }
            }
        }
        Ok(ways)
    }

    /// The pieces that may be within `reach`, a part of the tile, of a rectangle, each once.
    fn near(&self, low: [f32; 2], high: [f32; 2], reach: f32) -> Vec<&Piece> {
        if self.pieces.is_empty() {
            return Vec::new();
        }
        let [cols, rows] = [0, 1].map(|axis| square(low[axis] - reach)..=square(high[axis] + reach));
        let mut found: Vec<u32> = rows
            .flat_map(|row| self.squares[row * SQUARES..][cols.clone()].iter().flatten())
            .copied()
            .collect();
        found.sort_unstable();
        found.dedup();
        found.into_iter().map(|i| &self.pieces[i as usize]).collect()
    }

    /// Where the edges of water cross a line from west to east, from the west.
    fn crossings(&self, south: f32) -> Vec<f32> {
        let Some(row) = self.rows.get(square(south)) else { return Vec::new() };
        let mut found: Vec<f32> = row
            .iter()
            .filter_map(|&i| {
                let [a, b] = self.pieces[i as usize].ends;
                let crosses = (a[1] > south) != (b[1] > south);
                crosses.then(|| a[0] + (south - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
            })
            .collect();
        found.sort_unstable_by(f32::total_cmp);
        found
    }

    /// How far the edges are from a part of the tile, up to `reach` metres. `width` is that of the tile.
    pub fn at(&self, at: [f32; 2], width: f32, reach: f32) -> Edges {
        let mut edges = Edges { paved: reach, bare: reach, water: reach };
        for piece in self.near(at, at, (reach + HALF_WIDEST) / width) {
            edges.count(piece, piece.distance(at) * width);
        }
        if self.crossings(at[1]).iter().filter(|x| **x < at[0]).count() % 2 == 1 {
            edges.water = -edges.water;
        }
        edges
    }

    pub fn is_vineyard(&self, at: [f32; 2]) -> bool {
        self.vineyards.iter().any(|v| v.holds(at))
    }

    /// The rows of vines between two corners, in pieces `length` metres long. All as parts of the tile, which is `width`
    /// metres wide. Pieces whose middle is outside are left out, so that each is in one of several rectangles only.
    pub fn vines(&self, low: [f32; 2], high: [f32; 2], width: f32, length: f32) -> Vec<Vines> {
        let mut found = Vec::new();
        for field in &self.vineyards {
            // The part of it that is in the rectangle.
            let from = [0, 1].map(|axis| low[axis].max(field.low[axis]));
            let to = [0, 1].map(|axis| high[axis].min(field.high[axis]));
            if from[0] >= to[0] || from[1] >= to[1] {
                continue;
            }
            let [east, south, part] = field.rows;
            let often = east.hypot(south);
            let across = [east / often, south / often];
            let along = [-across[1], across[0]];
            // How far its corners reach in a direction.
            let reach = |way: [f32; 2]| {
                let ends = [0, 1].map(|axis| {
                    let ends = [from[axis] * way[axis], to[axis] * way[axis]];
                    [ends[0].min(ends[1]), ends[0].max(ends[1])]
                });
                [ends[0][0] + ends[1][0], ends[0][1] + ends[1][1]]
            };
            let [first, last] = reach(across).map(|r| r * often + part);
            let step = length / width;
            for row in first.ceil() as i32..=last.floor() as i32 {
                // Gaps between plants are not beside each other.
                let start = (row as f32 * 0.618).rem_euclid(1.0);
                let away = (row as f32 - part) / often;
                let [first, last] = reach(along).map(|r| r / step - start);
                for i in first.ceil() as i32..=last.floor() as i32 {
                    let on = (i as f32 + start) * step;
                    let at = [0, 1].map(|axis| across[axis] * away + along[axis] * on);
                    let inside = (0..2).all(|axis| at[axis] >= low[axis] && at[axis] < high[axis]);
                    if inside && field.holds(at) {
                        found.push(Vines { at, along });
                    }
                }
            }
        }
        found
    }

    /// Writes the distances of the points of `grid` between `first` and `last`, which lie `step` apart, from `corner`
    /// on: all as parts of this tile, which is `width` metres wide.
    fn fill(
        &self,
        grid: &mut Grid,
        first: [usize; 2],
        last: [usize; 2],
        corner: [f32; 2],
        step: f32,
        width: f32,
    ) {
        let reach = grid.known;
        let place = |i: usize, axis: usize| corner[axis] + (i - first[axis]) as f32 * step;
        let far = [place(last[0], 0), place(last[1], 1)];
        for piece in self.near(corner, far, (reach + HALF_WIDEST) / width) {
            if !grid.roads && piece.what != What::Water {
                continue;
            }
            let around = (reach + piece.half) / width;
            let [cols, rows] = [0, 1].map(|axis| {
                let [a, b] = piece.ends.map(|e| e[axis]);
                let point = |part: f32| (part - corner[axis]) / step + first[axis] as f32;
                let from = point(a.min(b) - around).ceil().max(first[axis] as f32) as usize;
                let to = (point(a.max(b) + around).floor() + 1.0).max(0.0) as usize;
                from..to.min(last[axis] + 1)
            });
            for row in rows {
                for col in cols.clone() {
                    let away = piece.distance([place(col, 0), place(row, 1)]) * width;
                    grid.points[row * POINTS + col].count(piece, away);
                }
            }
        }
        for row in first[1]..=last[1] {
            let crossings = self.crossings(place(row, 1));
            let mut passed = 0;
            for col in first[0]..=last[0] {
                while crossings.get(passed).is_some_and(|x| *x < place(col, 0)) {
                    passed += 1;
                }
                let water = &mut grid.points[row * POINTS + col].water;
                *water = if passed % 2 == 1 { -water.abs() } else { water.abs() };
            }
        }
        for field in &self.vineyards {
            // The points between two parts of the tile, those on the first included.
            let between = |axis: usize, from: f32, to: f32| {
                let point =
                    |part: f32| ((part - corner[axis]) / step + first[axis] as f32).ceil().max(0.0) as usize;
                point(from).max(first[axis])..point(to).min(last[axis] + 1)
            };
            for row in between(1, field.low[1], field.high[1]) {
                for inside in field.crossings(place(row, 1)).as_chunks::<2>().0 {
                    let cols = between(0, inside[0], inside[1]);
                    if !cols.is_empty() {
                        grid.vines[row * POINTS..][cols].fill(true);
                    }
                }
            }
        }
    }
}

impl Piece {
    /// To its middle line, as a part of the tile.
    fn distance(&self, at: [f32; 2]) -> f32 {
        let [a, b] = self.ends;
        let (along, off) = ([b[0] - a[0], b[1] - a[1]], [at[0] - a[0], at[1] - a[1]]);
        let length = along[0] * along[0] + along[1] * along[1];
        let part = if length > 0.0 {
            ((off[0] * along[0] + off[1] * along[1]) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (off[0] - part * along[0]).hypot(off[1] - part * along[1])
    }
}

impl Edges {
    fn count(&mut self, piece: &Piece, away: f32) {
        let edge = match piece.what {
            What::Water => &mut self.water,
            What::Paved => &mut self.paved,
            What::Bare => &mut self.bare,
            What::Border => return,
        };
        *edge = edge.min(away - piece.half);
    }
}

/// Distances all over a tile of any zoom.
pub struct Grid {
    /// `POINTS` rows of as many, from the north-west corner.
    points: Vec<Edges>,
    /// The end of their scale, metres, and up to where they are known.
    reach: f32,
    known: f32,
    /// Whether it knows roads.
    roads: bool,
    /// Which of the points are among vines.
    vines: Vec<bool>,
}

impl Grid {
    /// For a tile that is `up` zooms finer than the files, or coarser if negative. `width` is that of the tile, and
    /// `ways` gives the file that is so many tiles from the north-west one that it touches. `None` if there is nothing to
    /// draw. Only the finest know roads: on the others, these are thinner than a point.
    pub fn new(
        up: i32,
        part: [f32; 2],
        width: f32,
        ways: impl Fn(u32, u32) -> Option<std::sync::Arc<Ways>>,
    ) -> Option<Self> {
        /// Points are at least so close on tiles that show roads, metres.
        const ROADS: f32 = 4.0;
        let last = POINTS - 1;
        let step = width / last as f32;
        let reach = REACH * step;
        let nothing = Edges { paved: reach, bare: reach, water: reach };
        let mut grid = Self {
            points: vec![nothing; POINTS * POINTS],
            reach,
            // From so far away, nobody looks beside an edge, and there are very many: only the points on both sides matter.
            known: if up < 0 { 1.5 * step } else { reach },
            roads: step <= ROADS,
            vines: vec![false; POINTS * POINTS],
        };
        if up >= 0 {
            let whole = width * (1u32 << up) as f32;
            ways(0, 0)?.fill(&mut grid, [0; 2], [last; 2], part, step / whole, whole);
        } else {
            let files = 1usize << -up;
            let each = last / files;
            let whole = width / files as f32;
            for row in 0..files {
                for col in 0..files {
                    if let Some(ways) = ways(col as u32, row as u32) {
                        let first = [col * each, row * each];
                        ways.fill(&mut grid, first, first.map(|f| f + each), [0.0; 2], step / whole, whole);
                    }
                }
            }
        }
        let something = grid.points.iter().any(|p| p.paved.min(p.bare).min(p.water) < reach);
        (something || grid.vines.contains(&true)).then_some(grid)
    }

    /// Four bytes for each point: paved, bare, water and vines. 128 is on the edge, more is inside it, and the ends of
    /// the scale are `REACH` steps away. Vines are 255, anything else 0.
    pub fn bytes(&self) -> Vec<u8> {
        let byte = |edge: f32| (128.0 - edge / self.reach * 127.0).round().clamp(1.0, 255.0) as u8;
        let vines = self.vines.iter().map(|v| if *v { 255 } else { 0 });
        self.points
            .iter()
            .zip(vines)
            .flat_map(|(p, v)| [byte(p.paved), byte(p.bare), byte(p.water), v])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Metres, for a tile of zoom 12 in France.
    const WIDTH: f32 = 7060.0;

    fn whole(part: f32) -> [u8; 2] {
        (((part + MARGIN) / (1.0 + 2.0 * MARGIN) * 65535.0).round() as u16).to_le_bytes()
    }

    fn line(b: &mut Vec<u8>, points: &[[f32; 2]]) {
        b.extend((points.len() as u16).to_le_bytes());
        b.extend(points.iter().flatten().flat_map(|v| whole(*v)));
    }

    /// A lake with an island, a paved road of 6 m from west to east, and a track of 3 m that leaves it southwards.
    fn some() -> Vec<u8> {
        let mut b = b"SSW1".to_vec();
        b.extend([2u32, 2, 1].iter().flat_map(|n| n.to_le_bytes()));
        line(&mut b, &[[0.2, 0.2], [0.4, 0.2], [0.4, 0.4], [0.2, 0.4]]);
        line(&mut b, &[[0.28, 0.28], [0.28, 0.32], [0.32, 0.32], [0.32, 0.28]]);
        b.extend([0, 2, 60]);
        line(&mut b, &[[-0.05, 0.6], [0.5, 0.6], [1.05, 0.6]]);
        b.extend([2, 0, 30]);
        line(&mut b, &[[0.5, 0.6], [0.5, 0.9]]);
        // 2.5 m from one row to the next, which lies further north-east.
        let often = WIDTH / 2.5;
        b.extend([often * 0.6, often * -0.8, 0.25].iter().flat_map(|v: &f32| v.to_le_bytes()));
        b.push(1);
        line(&mut b, &[[0.70, 0.1], [0.72, 0.1], [0.72, 0.13], [0.70, 0.13]]);
        b
    }

    #[test]
    fn tells_roads_from_water() {
        let ways = Ways::parse(&some()).unwrap();
        let at = |u: f32, v: f32| ways.at([u, v], WIDTH, 20.0);
        let near =
            |found: f32, metres: f32| assert!((found - metres).abs() < 0.2, "{found} m, not {metres} m");
        near(at(0.3, 0.6).paved, -3.0);
        near(at(0.3, 0.6 + 8.0 / WIDTH).paved, 5.0);
        near(at(0.5 + 4.0 / WIDTH, 0.8).bare, 2.5);
        near(at(0.2 + 5.0 / WIDTH, 0.3).water, -5.0);
        near(at(0.2 - 5.0 / WIDTH, 0.3).water, 5.0);
        // On the island, and far from everything.
        near(at(0.3, 0.3).water, 20.0);
        assert_eq!(at(0.8, 0.8), Edges { paved: 20.0, bare: 20.0, water: 20.0 });
        assert!(Ways::parse(&some()[..60]).is_err());
    }

    #[test]
    fn vines_stand_in_rows() {
        let ways = Ways::parse(&some()).unwrap();
        assert!(
            ways.is_vineyard([0.71, 0.12])
                && !ways.is_vineyard([0.69, 0.12])
                && !ways.is_vineyard([0.3, 0.3])
        );
        let all = ways.vines([0.0; 2], [1.0; 2], WIDTH, 2.0);
        // A field of 141 by 212 m.
        let expected = 0.02 * 0.03 * WIDTH * WIDTH / 2.5 / 2.0;
        assert!((all.len() as f32 / expected - 1.0).abs() < 0.02, "{} pieces, not {expected}", all.len());
        for v in &all {
            let row = (v.at[0] * 0.6 - v.at[1] * 0.8) * WIDTH / 2.5 + 0.25;
            assert!((row - row.round()).abs() < 0.002, "{v:?} stands beside its row, at {row}");
            assert!((v.along[0] * 0.6 - v.along[1] * 0.8).abs() < 1e-6 && ways.is_vineyard(v.at));
        }
        // Squares side by side hold the same ones, each once.
        let mut squares = Vec::new();
        for (i, j) in (0..8).flat_map(|i| (0..8).map(move |j| (i, j))) {
            let low = [0.69 + i as f32 / 200.0, 0.09 + j as f32 / 150.0];
            squares.extend(ways.vines(
                low,
                [0.69 + (i + 1) as f32 / 200.0, 0.09 + (j + 1) as f32 / 150.0],
                WIDTH,
                2.0,
            ));
        }
        assert_eq!(squares.len(), all.len());
        // The grids of tiles know the same field, also where it crosses their border.
        let ways = Arc::new(ways);
        for (up, part) in [(0, [0.0; 2]), (4, [0.6875, 0.125]), (4, [0.6875, 0.0625])] {
            let n = (1u32 << up) as f32;
            let grid = Grid::new(up, part, WIDTH / n, |_, _| Some(ways.clone())).unwrap();
            let step = 1.0 / n / (POINTS - 1) as f32;
            let place =
                |i: usize| [part[0] + (i % POINTS) as f32 * step, part[1] + (i / POINTS) as f32 * step];
            assert!(grid.vines.iter().enumerate().all(|(i, v)| *v == ways.is_vineyard(place(i))), "{up}");
            assert!(grid.bytes().as_chunks::<4>().0.iter().zip(&grid.vines).all(|(b, v)| (b[3] > 0) == *v));
            assert!(grid.vines.iter().filter(|v| **v).count() > 20);
        }
    }

    #[test]
    fn grids_of_all_zooms_agree() {
        let ways = Arc::new(Ways::parse(&some()).unwrap());
        let mut compared = 0;
        for up in [0, 2, 4, 6] {
            let n = 1u32 << up;
            // The tile that holds a corner of the lake, and one along the road.
            for middle in [[0.4001, 0.4001], [0.5001, 0.6001]] {
                let part = middle.map(|m: f32| (m * n as f32).floor() / n as f32);
                let grid = Grid::new(up, part, WIDTH / n as f32, |_, _| Some(ways.clone()));
                // Only roads are there, too thin for this zoom.
                if up == 2 && middle[0] > 0.5 {
                    assert!(grid.is_none());
                    continue;
                }
                let grid = grid.unwrap();
                for (i, point) in grid.points.iter().enumerate().step_by(97) {
                    let step = 1.0 / n as f32 / (POINTS - 1) as f32;
                    let at = [part[0] + (i % POINTS) as f32 * step, part[1] + (i / POINTS) as f32 * step];
                    let alone = ways.at(at, WIDTH, grid.reach);
                    assert!((point.water - alone.water).abs() < 0.02, "{up} {at:?}: {point:?} {alone:?}");
                    if up >= 4 {
                        assert!((point.paved - alone.paved).abs() < 0.02, "{up} {at:?}: {point:?} {alone:?}");
                        assert!((point.bare - alone.bare).abs() < 0.02, "{up} {at:?}: {point:?} {alone:?}");
                    }
                    compared += 1;
                }
            }
        }
        assert!(compared > 4000);
        // Nothing there.
        assert!(Grid::new(4, [0.75, 0.75], WIDTH / 16.0, |_, _| Some(ways.clone())).is_none());
        assert!(Grid::new(4, [0.5, 0.5], WIDTH / 16.0, |_, _| None).is_none());
    }

    /// The sea fills four tiles: no shore may show where they meet, nor where the files end.
    #[test]
    fn water_goes_on_from_one_file_to_the_next() {
        let mut b = b"SSW1".to_vec();
        b.extend([1u32, 0, 0].iter().flat_map(|n| n.to_le_bytes()));
        let (low, high) = (-MARGIN, 1.0 + MARGIN);
        line(&mut b, &[[low, low], [high, low], [high, high], [low, high]]);
        let sea = Arc::new(Ways::parse(&b).unwrap());
        let grid = Grid::new(-1, [0.0; 2], 2.0 * WIDTH, |_, _| Some(sea.clone())).unwrap();
        assert!(grid.points.iter().all(|p| p.water == -grid.reach));
        assert!(grid.bytes().as_chunks::<4>().0.iter().all(|p| p[2] == 255 && p[0] < 2));
        // A coast between two files.
        let half = Grid::new(-1, [0.0; 2], 2.0 * WIDTH, |col, _| (col == 0).then(|| sea.clone())).unwrap();
        assert!(half.points[100 * POINTS + 60].water < 0.0 && half.points[100 * POINTS + 200].water > 0.0);
    }
}
