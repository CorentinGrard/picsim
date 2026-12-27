//! Turns a building into triangles: walls up to its roof, a roof that reaches over them, and a chimney.
//!
//! The survey gives the outline and the roof, and the aerial image what the roof looks like (see `paint.rs`). Windows,
//! doors, chimneys and the colours of walls are invented, always the same for the same building.

use crate::models::{Material, Plot, Solid};
use crate::paint::Patch;
use crate::scenery::{Building, Cover, Kind, Side, Walls};
use glam::{DVec2, DVec3};

/// Colours of rendered walls, estimated. Under tiles: white, cream, sand, pale pink and ochre, as in the south.
/// Under other roofs: white and grey.
const WARM: [[f32; 3]; 8] = [
    [0.86, 0.83, 0.77],
    [0.83, 0.78, 0.69],
    [0.80, 0.73, 0.63],
    [0.78, 0.71, 0.64],
    [0.84, 0.77, 0.66],
    [0.74, 0.69, 0.62],
    [0.80, 0.71, 0.57],
    [0.69, 0.66, 0.61],
];
const COLD: [[f32; 3]; 4] = [[0.86, 0.85, 0.82], [0.80, 0.79, 0.76], [0.73, 0.72, 0.69], [0.82, 0.79, 0.73]];
const STONE: [[f32; 3]; 3] = [[0.66, 0.61, 0.53], [0.61, 0.57, 0.50], [0.70, 0.66, 0.58]];
/// Metres from one window to the next, and from floor to floor. Estimated.
const BAY: f64 = 3.3;
const STOREY: f64 = 2.8;

type Colour = ([f32; 3], Material);

/// The lowest of a few planes, each as its height at zero and what it gains per metre along x and z.
struct Roof(Vec<[f64; 3]>);

fn on(plane: &[f64; 3], at: DVec2) -> f64 {
    plane[0] + plane[1] * at.x + plane[2] * at.y
}

impl Roof {
    fn height(&self, at: DVec2) -> f64 {
        self.0.iter().map(|p| on(p, at)).fold(f64::MAX, f64::min)
    }

    /// Where the roof bends between two points, from 0 to 1, both ends included.
    fn bends(&self, a: DVec2, b: DVec2) -> Vec<f64> {
        let mut out = vec![0.0, 1.0];
        for (i, p) in self.0.iter().enumerate() {
            for q in &self.0[i + 1..] {
                let (from, to) = (on(p, a) - on(q, a), on(p, b) - on(q, b));
                let t = from / (from - to);
                if from * to < 0.0 && (0.001..0.999).contains(&t) {
                    let at = a.lerp(b, t);
                    if on(p, at) < self.height(at) + 1e-6 {
                        out.push(t);
                    }
                }
            }
        }
        out.sort_by(f64::total_cmp);
        out.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        out
    }
}

pub(crate) fn build(out: &mut Solid, b: &Building, plot: &Plot) {
    let n = b.corners.len();
    if n < 3 || b.planes.is_empty() {
        return;
    }
    let flat = |p: DVec3| DVec2::new(p.x, p.z);
    let middle = plot.place(b.middle(), 0.0);
    let roof = Roof(b.roof([middle.x, middle.z], middle.y, plot.width()));
    let feet: Vec<DVec3> = b.corners.iter().map(|c| plot.place(*c, 0.0)).collect();
    let outline: Vec<DVec2> = feet.iter().map(|p| flat(*p)).collect();
    let turns = area(&outline).signum();
    // Out of the building, across each side.
    let across: Vec<DVec2> = (0..n)
        .map(|i| (outline[(i + 1) % n] - outline[i]).normalize_or_zero())
        .map(|along| DVec2::new(along.y, -along.x) * turns)
        .collect();
    let (wall, cover) = colours(b);

    walls(out, b, &roof, &feet, &across, wall);
    let level = b.planes.len() == 1 && roof.0[0][1].hypot(roof.0[0][2]) < 0.05;
    // How far the roof reaches over the walls, and how thick its edge is, metres. Estimated.
    let (over, thick) = match b.kind {
        Kind::Greenhouse => (0.0, 0.0),
        Kind::Hall | Kind::Shed => (0.15, 0.1),
        _ if level => (0.1, 0.25),
        Kind::Castle => (0.15, 0.2),
        Kind::House | Kind::Church => (0.3, 0.16),
    };
    let reach = |i: usize| if b.sides[i] == Side::Wall { over } else { 0.0 };
    let edge = widen(&outline, &across, reach);
    slopes(out, b, &roof, [&outline, &edge], cover, plot.width());
    let up = |at: DVec2, less: f64| DVec3::new(at.x, roof.height(at) - less, at.y);
    let trim = |c: [f32; 3], by: f32| (c.map(|c| c * by), Material::Trim);
    for i in (0..n).filter(|i| reach(*i) > 0.0) {
        let (from, to) = (edge[i], edge[(i + 1) % n]);
        let (inner_from, inner_to) = (outline[i], outline[(i + 1) % n]);
        let normal = DVec3::new(across[i].x, 0.0, across[i].y);
        for w in roof.bends(from, to).windows(2) {
            let [a, c] = [from.lerp(to, w[0]), from.lerp(to, w[1])];
            let quad = [up(a, 0.0), up(c, 0.0), up(c, thick), up(a, thick)];
            out.face(&quad.map(|p| (p, [0.0; 2])), normal, trim(cover.0, 0.8));
            let [d, e] = [inner_from.lerp(inner_to, w[0]), inner_from.lerp(inner_to, w[1])];
            let below = [up(a, thick), up(c, thick), up(e, thick), up(d, thick)];
            let down = (below[1] - below[0]).cross(below[3] - below[0]).normalize_or(DVec3::NEG_Y);
            let down = if down.y > 0.0 { -down } else { down };
            out.face(&below.map(|p| (p, [0.0; 2])), down, trim(wall.0, 0.85));
        }
    }
    if b.kind == Kind::House && !level && area(&outline).abs() / 2.0 > 55.0 {
        chimney(out, b, &roof, &outline, wall.0);
    }
}

/// Of its walls and its roof.
fn colours(b: &Building) -> (Colour, Colour) {
    let look = b.look as usize;
    let tiled = b.cover == Cover::Tiles;
    let wall = match (b.kind, b.walls) {
        (Kind::Greenhouse, _) => ([0.75, 0.80, 0.80], Material::Glass),
        (Kind::Church | Kind::Castle, _) => (STONE[look % 3], Material::Stone),
        // The register names what is below the plaster too. Estimated: two in five show their stones.
        (_, Walls::Stone) if look % 5 < 2 => (STONE[look % 3], Material::Stone),
        (_, Walls::Wood) => ([0.45, 0.36, 0.27], Material::Boards),
        (Kind::Hall, Walls::Rendered) if !tiled => ([0.66, 0.66, 0.64], Material::Cladding),
        // Blocks and bricks are mostly rendered under tiles.
        (_, Walls::Brick) if !tiled => ([0.56, 0.33, 0.25], Material::Brick),
        (_, Walls::Concrete) => ([0.70, 0.69, 0.66], Material::Concrete),
        _ if tiled || b.kind == Kind::Shed => (WARM[look % WARM.len()], Material::Render),
        _ => (COLD[look % COLD.len()], Material::Render),
    };
    let cover = match b.cover {
        _ if b.kind == Kind::Greenhouse => (wall.0, Material::Glass),
        Cover::Tiles => (b.colour.map(|c| c as f32 / 255.0), Material::Tiles),
        Cover::Slate => (b.colour.map(|c| c as f32 / 255.0), Material::Slate),
        Cover::Sheet => (b.colour.map(|c| c as f32 / 255.0), Material::Sheet),
        Cover::Gravel => (b.colour.map(|c| c as f32 / 255.0), Material::Gravel),
    };
    (wall, cover)
}

fn walls(out: &mut Solid, b: &Building, roof: &Roof, feet: &[DVec3], across: &[DVec2], wall: Colour) {
    let n = feet.len();
    let lowest = feet.iter().map(|f| f.y).fold(f64::MAX, f64::min) - 0.5;
    // Windows are counted from another number on each building, so that each has its own.
    let own = (b.look as f32) * 32.0;
    for i in 0..n {
        let (from, to) = (feet[i], feet[(i + 1) % n]);
        let (a, c) = (DVec2::new(from.x, from.z), DVec2::new(to.x, to.z));
        let length = a.distance(c);
        if length < 0.05 || b.sides[i] == Side::Hidden {
            continue;
        }
        let normal = DVec3::new(across[i].x, 0.0, across[i].y);
        let foot = from.y.max(to.y);
        let tops: Vec<(f64, f64)> =
            roof.bends(a, c).into_iter().map(|t| (t, roof.height(a.lerp(c, t)).max(lowest + 0.1))).collect();
        // Below this height, the wall has windows. Above, it is a gable.
        let head = tops[0].1.min(tops[tops.len() - 1].1);
        let storeys = match (b.kind, b.storeys as f64) {
            // Long windows from top to bottom.
            (Kind::Church, _) => 1.0,
            (Kind::Hall, _) => ((head - foot) / 5.0).round().max(1.0),
            // What the register says, if it can be.
            (_, s) if s > 0.0 && (2.3..4.2).contains(&((head - foot) / s)) => s,
            _ => ((head - foot) / STOREY).round().max(1.0),
        };
        let storey = (head - foot) / storeys;
        let bays = match b.kind {
            Kind::Shed | Kind::Greenhouse => 0.0,
            Kind::Church | Kind::Hall => (length / 5.0).round(),
            Kind::Castle => (length / 5.0).floor(),
            Kind::House => (length / BAY).round(),
        };
        let blank = b.sides[i] == Side::Cut || bays < 1.0 || storey < 2.1;
        let first = out.positions.len();
        let place = |t: f64, y: f64| {
            let at = a.lerp(c, t);
            let along = own + (i as f64 * 8.0 + t * bays.max(1.0)) as f32;
            (DVec3::new(at.x, y, at.y), [along, ((y - foot) / storey.max(1.0)) as f32])
        };
        if head > lowest {
            let quad = [place(0.0, lowest), place(1.0, lowest), place(1.0, head), place(0.0, head)];
            out.face(&quad, normal, wall);
        }
        if !blank {
            let cell = [(length / bays) as f32, storey as f32];
            out.cells[first..].fill(cell);
        }
        let mut gable = vec![place(0.0, head), place(1.0, head)];
        gable.extend(tops.iter().rev().filter(|(_, y)| *y > head + 0.01).map(|(t, y)| place(*t, *y)));
        if gable.len() > 2 {
            out.face(&gable, normal, wall);
        }
    }
}

/// The part of each plane that is the lowest, up to the walls and up to the edge of the roof, and where the image
/// shows it.
fn slopes(
    out: &mut Solid,
    b: &Building,
    roof: &Roof,
    [walls, edge]: [&[DVec2]; 2],
    cover: Colour,
    width: f64,
) {
    let seen = |at: DVec2| [0, 1].map(|a| ((at[a] + b.shift[a] as f64) / width + 0.5) as f32);
    let pieces = triangulate(edge);
    for (i, plane) in roof.0.iter().enumerate() {
        let lowest = |shape: &[DVec2]| {
            let mut shape = shape.to_vec();
            for other in roof.0.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, p)| p) {
                shape = clip(&shape, |at| on(other, at) - on(plane, at));
            }
            shape.dedup_by(|a, b| a.distance_squared(*b) < 1e-6);
            shape
        };
        let normal = DVec3::new(-plane[1], 1.0, -plane[2]).normalize();
        let rise = DVec2::new(plane[1], plane[2]);
        let up = rise.normalize_or(DVec2::Y);
        let along = DVec2::new(-up.y, up.x);
        let steep = (1.0 + rise.length_squared()).sqrt();
        let first = out.positions.len();
        // Cut along the ridges only now: a hollow outline would fall apart into pieces that hang together.
        for t in &pieces {
            let shape = lowest(&t.map(|i| edge[i]));
            if shape.len() < 3 || area(&shape).abs() < 1e-3 {
                continue;
            }
            let corner = |at: &DVec2| {
                let from = *at - walls[0];
                let uv = [from.dot(along) as f32, (from.dot(up) * steep) as f32];
                (DVec3::new(at.x, on(plane, *at), at.y), uv)
            };
            out.face(&shape.iter().map(corner).collect::<Vec<_>>(), normal, cover);
        }
        if cover.1 == Material::Glass || out.positions.len() == first {
            continue;
        }
        for k in first..out.positions.len() {
            let [x, _, z] = out.positions[k].map(f64::from);
            out.cells[k] = seen(DVec2::new(x, z));
        }
        out.patches.push(Patch {
            corners: lowest(walls).into_iter().map(seen).collect(),
            gain: b.gains.get(i).copied().unwrap_or(1.0),
            colour: b.colour,
            points: first..out.positions.len(),
        });
    }
}

/// Somewhere near the ridge, as high as it needs to draw.
fn chimney(out: &mut Solid, b: &Building, roof: &Roof, outline: &[DVec2], wall: [f32; 3]) {
    let n = outline.len();
    let middle = outline.iter().sum::<DVec2>() / n as f64;
    let look = b.look as usize;
    let at = middle.lerp(outline[look % n], 0.35 + (look / 16) as f64 * 0.02);
    let along = (outline[1] - outline[0]).normalize_or(DVec2::X);
    if b.sides.iter().all(|s| *s != Side::Wall) || !inside(outline, at) {
        return;
    }
    let ridge = outline.iter().map(|c| roof.height(c.lerp(middle, 0.9))).fold(f64::MIN, f64::max);
    let foot = roof.height(at) - 0.5;
    let top = (foot + 1.4).max(ridge + 0.4).min(foot + 2.4);
    let (u, v) = (along * 0.4, DVec2::new(-along.y, along.x) * 0.27);
    let ring = [u + v, u - v, -u - v, -u + v].map(|d| at + d);
    let colour = |by: f32| (wall.map(|c| c * by), Material::Trim);
    for i in 0..4 {
        let (p, q) = (ring[i], ring[(i + 1) % 4]);
        let side =
            [(p, foot), (q, foot), (q, top), (p, top)].map(|(p, y)| (DVec3::new(p.x, y, p.y), [0.0; 2]));
        let normal = ((p + q) / 2.0 - at).normalize();
        out.face(&side, DVec3::new(normal.x, 0.0, normal.y), colour(0.92));
    }
    out.face(&ring.map(|p| (DVec3::new(p.x, top, p.y), [0.0; 2])), DVec3::Y, colour(0.35));
}

fn inside(p: &[DVec2], at: DVec2) -> bool {
    let crosses = |a: DVec2, b: DVec2| {
        (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x
    };
    p.iter().zip(p.iter().cycle().skip(1)).filter(|(a, b)| crosses(**a, **b)).count() % 2 == 1
}

/// The outline with each side moved outwards.
fn widen(p: &[DVec2], across: &[DVec2], by: impl Fn(usize) -> f64) -> Vec<DVec2> {
    let n = p.len();
    (0..n)
        .map(|i| {
            let before = (i + n - 1) % n;
            let ((m, d), (k, e)) = ((across[before], by(before)), (across[i], by(i)));
            let turn = m.perp_dot(k);
            let most = d.max(e);
            if turn.abs() < 0.2 {
                return p[i] + if d > e { m * d } else { k * e };
            }
            // Where both sides meet again.
            let out = DVec2::new(d * k.y - e * m.y, e * m.x - d * k.x) / turn;
            p[i] + out.clamp_length_max(2.0 * most)
        })
        .collect()
}

/// The part of a shape where something is not negative, which changes evenly.
fn clip(p: &[DVec2], keep: impl Fn(DVec2) -> f64) -> Vec<DVec2> {
    let mut out = Vec::with_capacity(p.len() + 2);
    for (a, b) in p.iter().zip(p.iter().cycle().skip(1)) {
        let (u, v) = (keep(*a), keep(*b));
        if u >= 0.0 {
            out.push(*a);
        }
        if (u >= 0.0) != (v >= 0.0) {
            out.push(a.lerp(*b, u / (u - v)));
        }
    }
    out
}

/// Twice the area, positive when the corners turn from x to y.
fn area(p: &[DVec2]) -> f64 {
    p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| a.perp_dot(*b)).sum()
}

/// Cuts a shape into triangles, one corner after the other.
fn triangulate(p: &[DVec2]) -> Vec<[usize; 3]> {
    let turns = area(p).signum();
    let mut left: Vec<usize> = (0..p.len()).collect();
    let mut out = Vec::with_capacity(p.len());
    while left.len() > 2 {
        let n = left.len();
        let around = |k: usize| [left[(k + n - 1) % n], left[k], left[(k + 1) % n]];
        let turn = |a: usize, b: usize, c: usize| (p[b] - p[a]).perp_dot(p[c] - p[a]) * turns;
        let free = |&k: &usize| {
            let [a, b, c] = around(k);
            let covers = |&i: &usize| {
                ![a, b, c].contains(&i) && turn(a, b, i) > 0.0 && turn(b, c, i) > 0.0 && turn(c, a, i) > 0.0
            };
            turn(a, b, c) > 0.0 && !left.iter().any(covers)
        };
        // Outlines that cross themselves have no free corner left: any will do.
        let k = (0..n).find(free).unwrap_or(0);
        out.push(around(k));
        left.remove(k);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::TileId;
    use crate::tileset::Relief;

    /// A house of 12 by 8 m in the shape of an L, turned a little, on a slope.
    fn house(planes: Vec<[f32; 3]>, sides: Vec<Side>) -> Building {
        let outline = [[0.0, 0.0], [12.0, 0.0], [12.0, 4.0], [6.0, 4.0], [6.0, 8.0], [0.0, 8.0]];
        let turned = |p: [f64; 2]| {
            let (sin, cos) = 0.4f64.sin_cos();
            let metres = [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos];
            metres.map(|v| (0.3 + v / WIDTH) as f32)
        };
        Building {
            corners: outline.map(turned).to_vec(),
            sides,
            gains: vec![1.0; planes.len()],
            planes,
            kind: Kind::House,
            walls: Walls::Rendered,
            cover: Cover::Tiles,
            storeys: 2,
            look: 77,
            colour: [170, 120, 100],
            shift: [1.5, -0.5],
        }
    }

    /// About that of a tile.
    const WIDTH: f64 = 441.0;

    fn on_a_slope(test: impl Fn(&Plot)) {
        let relief = Relief { grid: 2, heights: vec![200.0, 230.0, 190.0, 240.0] };
        test(&Plot::new(TileId::new(16, 33447, 23882), &relief));
    }

    /// Two slopes of 0.4, and a third across one end.
    fn hip() -> Vec<[f32; 3]> {
        let slope = 0.4 * WIDTH as f32;
        vec![[7.0, 0.2 * slope, slope], [7.4, -0.2 * slope, -slope], [7.6, slope, 0.1 * slope]]
    }

    fn triangles(solid: &Solid) -> impl Iterator<Item = ([DVec3; 3], Material, usize)> + '_ {
        solid
            .positions
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .map(|(i, t)| (t.map(|p| DVec3::from(p.map(f64::from))), solid.colours[i * 3].1, i * 3))
    }

    #[test]
    fn the_roof_that_shows_is_the_one_that_gliders_hit() {
        on_a_slope(|plot| {
            let b = house(hip(), vec![Side::Wall; 6]);
            let mut solid = Solid::default();
            build(&mut solid, &b, plot);
            let ground = plot.place(b.middle(), 0.0).y;
            let mut seen = 0;
            for (t, _, _) in triangles(&solid).filter(|(_, m, _)| *m == Material::Tiles) {
                let at = (t[0] + t[1] + t[2]) / 3.0;
                let part = [at.x, at.z].map(|v| (v / plot.width() + 0.5) as f32);
                assert!((ground + b.height(part) as f64 - at.y).abs() < 0.02, "{at}");
                seen += 1;
            }
            assert!(seen > 5);
        });
    }

    #[test]
    fn roofs_have_no_holes_and_reach_over_the_walls() {
        on_a_slope(|plot| {
            for (sides, over) in [(Side::Wall, 0.3), (Side::Cut, 0.0)] {
                let mut solid = Solid::default();
                build(&mut solid, &house(hip(), vec![sides; 6]), plot);
                let size: f64 = triangles(&solid)
                    .filter(|(_, m, _)| *m == Material::Tiles)
                    .map(|(t, _, _)| (t[1] - t[0]).cross(t[2] - t[0]).y.abs() / 2.0)
                    .sum();
                // The outline, a strip around it, and its corners: five turn outwards and one inwards.
                let scale = plot.width() / WIDTH;
                let expected = 72.0 * scale * scale + 40.0 * scale * over + 4.0 * over * over;
                assert!((size - expected).abs() < 0.05, "{size} {expected}");
            }
        });
    }

    #[test]
    fn windows_are_on_walls_that_stand_free_only() {
        on_a_slope(|plot| {
            let count = |sides: Vec<Side>| {
                let mut solid = Solid::default();
                build(&mut solid, &house(vec![[6.0, 0.0, 0.0]], sides), plot);
                let walls: Vec<usize> =
                    triangles(&solid).filter(|(_, m, _)| *m == Material::Render).map(|(_, _, i)| i).collect();
                (walls.len(), walls.iter().filter(|i| solid.cells[**i][0] > 0.0).count())
            };
            assert_eq!(count(vec![Side::Wall; 6]), (12, 12));
            assert_eq!(count(vec![Side::Cut; 6]), (12, 0));
            assert_eq!(count(vec![Side::Hidden; 6]), (0, 0));
            use Side::*;
            assert_eq!(count(vec![Wall, Cut, Wall, Hidden, Wall, Hidden]), (8, 6));
        });
    }

    #[test]
    fn yards_stay_open() {
        on_a_slope(|plot| {
            // 20 by 16 m, with a yard of 8 by 6 m. A seam leads to it and back, as the tool writes it.
            let outline = [[0.0, 0.0], [20.0, 0.0], [20.0, 16.0], [0.0, 16.0]];
            let yard = [[6.0, 5.0], [6.0, 11.0], [14.0, 11.0], [14.0, 5.0]];
            let corners = [&outline[..1], &yard[..], &yard[..1], &outline[..]].concat();
            let mut sides = vec![Side::Wall; 10];
            (sides[0], sides[5]) = (Side::Hidden, Side::Hidden);
            let mut b = house(vec![[6.0, 0.0, 0.0]], sides);
            b.corners = corners.iter().map(|c| c.map(|v: f64| (0.3 + v / WIDTH) as f32)).collect();
            b.cover = Cover::Tiles;
            let mut solid = Solid::default();
            build(&mut solid, &b, plot);
            let scale = plot.width() / WIDTH;
            let covers = |at: [f64; 2]| {
                let [x, z] = at.map(|v| ((0.3 + v / WIDTH) - 0.5) * plot.width());
                triangles(&solid).filter(|(_, m, _)| *m == Material::Tiles).any(|(t, _, _)| {
                    let turn = |a: DVec3, b: DVec3| (b.x - a.x) * (z - a.z) - (b.z - a.z) * (x - a.x);
                    let turns = [turn(t[0], t[1]), turn(t[1], t[2]), turn(t[2], t[0])];
                    turns.iter().all(|v| *v > 0.0) || turns.iter().all(|v| *v < 0.0)
                })
            };
            for at in [[10.0, 8.1], [6.6, 5.7], [13.4, 10.3]] {
                assert!(!covers(at), "{at:?}");
            }
            for at in [[3.0, 2.0], [3.1, 8.2], [10.3, 13.1], [17.2, 8.3], [10.1, 2.2]] {
                assert!(covers(at), "{at:?}");
            }
            // Level roofs reach 0.1 m over the walls, into the yard too.
            let size: f64 = triangles(&solid)
                .filter(|(_, m, _)| *m == Material::Tiles)
                .map(|(t, _, _)| (t[1] - t[0]).cross(t[2] - t[0]).y.abs() / 2.0)
                .sum();
            let side = |v: f64, over: f64| v * scale + 2.0 * over;
            let expected = side(20.0, 0.1) * side(16.0, 0.1) - side(8.0, -0.1) * side(6.0, -0.1);
            assert!((size - expected).abs() < 0.1, "{size} {expected}");
            // Four walls look out, and four into the yard.
            let walls = triangles(&solid).filter(|(_, m, _)| *m == Material::Render).count();
            assert_eq!(walls, 16);
        });
    }

    #[test]
    fn walls_look_outwards_and_reach_the_ground() {
        on_a_slope(|plot| {
            let b = house(hip(), vec![Side::Wall; 6]);
            let mut solid = Solid::default();
            build(&mut solid, &b, plot);
            let corners: Vec<DVec2> =
                b.corners.iter().map(|c| plot.place(*c, 0.0)).map(|p| DVec2::new(p.x, p.z)).collect();
            for (t, _, i) in triangles(&solid).filter(|(_, m, _)| *m == Material::Render) {
                let middle = (t[0] + t[1] + t[2]) / 3.0;
                let normal = DVec3::from(solid.normals[i].map(f64::from));
                let beside = |by: f64| DVec2::new(middle.x + normal.x * by, middle.z + normal.z * by);
                assert!(inside(&corners, beside(-0.05)) && !inside(&corners, beside(0.05)));
            }
            let lowest = solid.positions.iter().map(|p| p[1] as f64).fold(f64::MAX, f64::min);
            assert!(b.corners.iter().all(|c| lowest < plot.place(*c, 0.0).y - 0.4));
        });
    }

    #[test]
    fn each_slope_knows_where_the_image_shows_it() {
        on_a_slope(|plot| {
            let b = house(hip(), vec![Side::Wall; 6]);
            let mut solid = Solid::default();
            build(&mut solid, &b, plot);
            assert_eq!(solid.patches.len(), 3);
            for patch in &solid.patches {
                for i in patch.points.clone() {
                    assert_eq!(solid.colours[i].1, Material::Tiles);
                    let part = |v: f32| v as f64 / plot.width() + 0.5;
                    let [x, _, z] = solid.positions[i];
                    let off = [solid.cells[i][0] as f64 - part(x), solid.cells[i][1] as f64 - part(z)];
                    assert!((off[0] * plot.width() - 1.5).abs() < 0.01);
                    assert!((off[1] * plot.width() + 0.5).abs() < 0.01);
                }
            }
        });
    }
}
