//! Turns buildings and power lines into triangles and lines.

use crate::geo::{Frame, Geodetic, TileId};
use crate::scenery::{Building, Kind, Scenery, Tall};
use crate::tileset::Relief;
use glam::{DVec2, DVec3};

/// Ground of one tile, flat enough to ignore the roundness of the earth: a centimetre at its corners.
pub struct Plot<'a> {
    pub frame: Frame,
    relief: &'a Relief,
    width: f64,
    height: f64,
}

impl<'a> Plot<'a> {
    pub fn new(id: TileId, relief: &'a Relief) -> Self {
        let (lat, lon) = id.point(0.5, 0.5);
        let height = relief.sample(0.5, 0.5);
        Self { frame: Frame::at(Geodetic { lat, lon, height }), relief, width: id.width(), height }
    }

    /// From a part of the tile and a height above the ground there, to `frame`.
    pub fn place(&self, at: [f32; 2], above: f64) -> DVec3 {
        let (u, v) = (at[0] as f64, at[1] as f64);
        let ground = self.relief.sample(u, v) - self.height;
        DVec3::new((u - 0.5) * self.width, ground + above, (v - 0.5) * self.width)
    }

    /// Length of its sides, metres.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// Which way the ground faces there, over some 7 m.
    pub fn normal(&self, at: [f32; 2]) -> [f32; 3] {
        const NEAR: f32 = 1.0 / 128.0;
        let rise = |du: f32, dv: f32| {
            self.place([at[0] + du, at[1] + dv], 0.0).y - self.place([at[0] - du, at[1] - dv], 0.0).y
        };
        // At the border, one of the two points is on it.
        let far = |v: f32| (((v + NEAR).min(1.0) - (v - NEAR).max(0.0)) as f64 * self.width).max(0.1);
        let (east, south) = (rise(NEAR, 0.0) / far(at[0]), rise(0.0, NEAR) / far(at[1]));
        DVec3::new(-east, 1.0, -south).normalize().as_vec3().to_array()
    }
}

/// What a surface is, for the shader.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Material {
    Roof,
    HouseWall,
    HallWall,
    Glass,
    Metal,
}

#[derive(Default)]
pub struct Solid {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Metres along a wall and above its foot.
    pub uvs: Vec<[f32; 2]>,
    /// As photographed or chosen, 0 to 1, then the material.
    pub colours: Vec<([f32; 3], Material)>,
    /// Pairs of points.
    pub lines: Vec<[f32; 3]>,
}

impl Solid {
    /// Adds a flat shape seen from the side `normal` points to, whichever way its corners turn.
    fn face(&mut self, corners: &[(DVec3, [f32; 2])], normal: DVec3, colour: ([f32; 3], Material)) {
        for i in 1..corners.len() - 1 {
            self.triangle([corners[0], corners[i], corners[i + 1]], normal, colour);
        }
    }

    fn triangle(&mut self, t: [(DVec3, [f32; 2]); 3], normal: DVec3, colour: ([f32; 3], Material)) {
        let [a, b, c] = t;
        // Front faces are clockwise (Godot).
        let clockwise = (c.0 - a.0).cross(b.0 - a.0).dot(normal) > 0.0;
        for (p, uv) in if clockwise { [a, b, c] } else { [a, c, b] } {
            self.positions.push(p.as_vec3().to_array());
            self.normals.push(normal.as_vec3().to_array());
            self.uvs.push(uv);
            self.colours.push(colour);
        }
    }

    /// A straight square bar.
    fn bar(&mut self, from: DVec3, to: DVec3, width: f64, colour: ([f32; 3], Material)) {
        let along = (to - from).normalize_or(DVec3::Y);
        let side = along.any_orthonormal_vector();
        let other = along.cross(side);
        for (n, across) in [(side, other), (other, side), (-side, other), (-other, side)] {
            let (out, half) = (n * width / 2.0, across * width / 2.0);
            let corners = [from + out - half, from + out + half, to + out + half, to + out - half];
            self.face(&corners.map(|c| (c, [0.0; 2])), n, colour);
        }
    }
}

/// Colours of rendered walls around the Mediterranean, estimated: cream, sand, ochre, white, grey.
const WALLS: [[f32; 3]; 5] =
    [[0.80, 0.72, 0.60], [0.74, 0.64, 0.50], [0.76, 0.66, 0.52], [0.84, 0.81, 0.75], [0.62, 0.59, 0.55]];
const STEEL: ([f32; 3], Material) = ([0.45, 0.47, 0.48], Material::Metal);
/// Poles, of wood or concrete.
const WEATHERED: ([f32; 3], Material) = ([0.42, 0.39, 0.35], Material::Metal);

pub fn build(scenery: &Scenery, plot: &Plot) -> Solid {
    let mut out = Solid::default();
    for b in &scenery.buildings {
        building(&mut out, b, plot);
    }
    for c in &scenery.cables {
        for i in 0..2 {
            out.lines.push(plot.place(c.ends[i], c.heights[i] as f64).as_vec3().to_array());
        }
    }
    for p in &scenery.pylons {
        let (foot, height, heading) = (plot.place(p.at, 0.0), p.height as f64, p.heading as f64);
        if p.is_pole() {
            pole(&mut out, foot, height, heading);
        } else {
            pylon(&mut out, foot, height, heading);
        }
    }
    for t in &scenery.towers {
        tower(&mut out, plot.place(t.at, 0.0), t.height as f64, t.kind);
    }
    out
}

fn building(out: &mut Solid, b: &Building, plot: &Plot) {
    let ground = plot.place(b.middle(), 0.0).y;
    let (eaves, ridge) = (ground + b.eaves as f64, ground + b.ridge as f64);
    let feet: Vec<DVec3> = b.corners.iter().map(|c| plot.place(*c, 0.0)).collect();
    let flat: Vec<DVec2> = feet.iter().map(|p| DVec2::new(p.x, p.z)).collect();
    let turns = area(&flat).signum();
    let photographed = b.colour.map(|c| c as f32 / 255.0);
    // The same building always gets the same wall.
    let pick = (b.corners[0][0] * 8192.0) as i32 as usize * 7 + (b.corners[0][1] * 8192.0) as i32 as usize;
    let (roof, wall) = match b.kind {
        Kind::House => ((photographed, Material::Roof), (WALLS[pick % 5], Material::HouseWall)),
        Kind::Hall => ((photographed, Material::Roof), ([0.66, 0.66, 0.64], Material::HallWall)),
        Kind::Greenhouse => (([0.75, 0.80, 0.80], Material::Glass), ([0.75, 0.80, 0.80], Material::Glass)),
    };
    let n = feet.len();
    let gable = n == 4 && ridge > eaves + 0.2;
    let top = |i: usize| DVec3::new(feet[i].x, eaves, feet[i].z);
    let lowest = feet.iter().map(|f| f.y).fold(f64::MAX, f64::min) - 0.5;
    for i in 0..n {
        let (a, c) = (feet[i], feet[(i + 1) % n]);
        let along = DVec3::new(c.x - a.x, 0.0, c.z - a.z);
        let length = along.length();
        if length < 0.05 {
            continue;
        }
        let normal = DVec3::new(along.z, 0.0, -along.x) / length * turns;
        // Windows are counted from the ground, not from the foundations.
        let foot = (lowest - a.y.max(c.y)) as f32;
        let head = (eaves - a.y.max(c.y)) as f32;
        let l = length as f32;
        let under = |p: DVec3| DVec3::new(p.x, lowest, p.z);
        let mut corners = vec![(under(a), [0.0, foot]), (under(c), [l, foot]), (top((i + 1) % n), [l, head])];
        if gable && i % 2 == 1 {
            let peak = (top(i) + top((i + 1) % n)) / 2.0 + DVec3::Y * (ridge - eaves);
            corners.push((peak, [l / 2.0, head]));
        }
        corners.push((top(i), [0.0, head]));
        // Fanned from the foot, a wall with a gable stays convex.
        out.face(&corners, normal, wall);
    }
    if gable {
        let rise = DVec3::Y * (ridge - eaves);
        let peaks = [(top(3) + top(0)) / 2.0 + rise, (top(1) + top(2)) / 2.0 + rise];
        for (low, high) in
            [([top(0), top(1)], [peaks[1], peaks[0]]), ([top(2), top(3)], [peaks[0], peaks[1]])]
        {
            let n = (low[1] - low[0]).cross(high[0] - low[0]).normalize_or(DVec3::Y);
            let corners = [low[0], low[1], high[0], high[1]].map(|p| (p, [0.0; 2]));
            out.face(&corners, n * n.y.signum(), roof);
        }
    } else {
        for t in triangulate(&flat) {
            out.triangle(t.map(|i| (top(i), [0.0; 2])), DVec3::Y, roof);
        }
    }
}

/// A lattice tower with three arms. Shapes vary a lot; this one is estimated.
fn pylon(out: &mut Solid, foot: DVec3, height: f64, heading: f64) {
    let along = DVec3::new(heading.sin(), 0.0, -heading.cos());
    let across = DVec3::new(-along.z, 0.0, along.x);
    let base = height * 0.09;
    let corner = |i: usize, half: f64| {
        let (a, b) = [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)][i % 4];
        (along * a + across * b) * half
    };
    // Narrows up to the waist, then hardly.
    let half = |part: f64| if part < 0.65 { base * (1.0 - part / 0.65 * 0.8) } else { base * 0.2 };
    let levels = [0.0, 0.2, 0.37, 0.52, 0.65, 0.8, 1.0];
    let at = |i: usize, part: f64| foot + DVec3::Y * (height * part) + corner(i, half(part));
    for w in levels.windows(2) {
        for i in 0..4 {
            out.bar(at(i, w[0]), at(i, w[1]), 0.22, STEEL);
            out.bar(at(i, w[0]), at(i + 1, w[1]), 0.12, STEEL);
            out.bar(at(i + 1, w[0]), at(i, w[1]), 0.12, STEEL);
        }
    }
    for part in [0.8, 0.98] {
        let middle = foot + DVec3::Y * (height * part);
        let reach = across * 5.0;
        for side in [-1.0, 1.0] {
            out.bar(middle, middle + reach * side, 0.25, STEEL);
            out.bar(middle - DVec3::Y * 1.5, middle + reach * side, 0.15, STEEL);
        }
    }
}

fn pole(out: &mut Solid, foot: DVec3, height: f64, heading: f64) {
    let across = DVec3::new(heading.cos(), 0.0, heading.sin());
    let top = foot + DVec3::Y * height;
    out.bar(foot, top, 0.28, WEATHERED);
    out.bar(top - across, top + across, 0.12, STEEL);
}

fn tower(out: &mut Solid, foot: DVec3, height: f64, kind: Tall) {
    let r = kind.radius();
    match kind {
        // Red and white, as those that pilots must see.
        Tall::Mast => {
            let parts = (height / 6.0).ceil().max(3.0) as usize;
            for i in 0..parts {
                let at = |i: usize| foot + DVec3::Y * (height * i as f64 / parts as f64);
                let colour = if (parts - i) % 2 == 1 { [0.62, 0.10, 0.07] } else { [0.85, 0.85, 0.84] };
                out.bar(at(i), at(i + 1), (0.012 * height).clamp(0.2, 0.7), (colour, Material::Metal));
            }
        }
        Tall::WaterTower => {
            let tank = height.min(20.0) * 0.32;
            let up = height - tank;
            let profile =
                [(0.0, 0.42 * r), (0.8 * up, 0.36 * r), (up, r), (height - 0.6, r), (height, 0.25 * r)];
            tube(out, foot, &profile, [0.74, 0.73, 0.70]);
        }
        Tall::Chimney => tube(out, foot, &[(0.0, r), (height, 0.6 * r), (height, 0.1)], [0.60, 0.52, 0.47]),
        Tall::Windmill => {
            tube(out, foot, &[(0.0, r), (0.78 * height, 0.85 * r)], [0.68, 0.62, 0.52]);
            tube(out, foot, &[(0.78 * height, 0.95 * r), (height, 0.05)], [0.35, 0.30, 0.27]);
        }
        Tall::Turbine => {
            let white = ([0.86, 0.87, 0.87], Material::Metal);
            tube(out, foot, &[(0.0, r), (height, 0.6 * r)], white.0);
            // Blades stand still, facing north-west, where most strong winds come from here.
            let hub = foot + DVec3::Y * (height + 1.0);
            let facing = DVec3::new(-1.0, 0.0, -1.0).normalize();
            out.bar(hub - facing * 5.0, hub + facing * 4.0, 3.2, white);
            let side = facing.cross(DVec3::Y);
            for i in 0..3 {
                let (sin, cos) = (0.4 + i as f64 * std::f64::consts::TAU / 3.0).sin_cos();
                let along = side * sin + DVec3::Y * cos;
                let from = hub + facing * 4.0;
                let length = 0.42 * height;
                out.bar(from, from + along * 0.5 * length, 1.5, white);
                out.bar(from + along * 0.5 * length, from + along * length, 0.8, white);
            }
        }
    }
}

/// A round shape given by its radius at some heights above its foot.
fn tube(out: &mut Solid, foot: DVec3, profile: &[(f64, f64)], colour: [f32; 3]) {
    const SIDES: usize = 12;
    let point = |(height, radius): (f64, f64), side: usize| {
        let (sin, cos) = (std::f64::consts::TAU * side as f64 / SIDES as f64).sin_cos();
        foot + DVec3::new(cos * radius, height, sin * radius)
    };
    for w in profile.windows(2) {
        for side in 0..SIDES {
            let corners =
                [point(w[0], side), point(w[0], side + 1), point(w[1], side + 1), point(w[1], side)];
            let out_there = point((0.0, 1.0), side) + point((0.0, 1.0), side + 1) - foot * 2.0;
            let slope = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(out_there);
            let normal = if slope.dot(out_there) + slope.y * 1e-3 < 0.0 { -slope } else { slope };
            out.face(&corners.map(|c| (c, [0.0, 0.0])), normal, (colour, Material::Metal));
        }
    }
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
    use crate::scenery::{Pylon, Tower};

    fn plot(relief: &Relief) -> Plot<'_> {
        Plot::new(TileId::new(16, 33456, 23880), relief)
    }

    #[test]
    fn cuts_an_l_shape_without_spilling() {
        let l = [(0, 0), (4, 0), (4, 1), (1, 1), (1, 3), (0, 3)].map(|(x, y)| DVec2::new(x as f64, y as f64));
        for turned in [false, true] {
            let mut l = l.to_vec();
            if turned {
                l.reverse();
            }
            let cut = triangulate(&l);
            let sum: f64 = cut.iter().map(|t| area(&t.map(|i| l[i])).abs()).sum();
            assert!(cut.len() == 4 && (sum - area(&l).abs()).abs() < 1e-9, "{cut:?}");
        }
    }

    #[test]
    fn faces_look_outwards() {
        let relief = Relief { grid: 2, heights: vec![100.0, 104.0, 100.0, 104.0] };
        let plot = plot(&relief);
        let corners = vec![[0.5, 0.5], [0.55, 0.5], [0.55, 0.52], [0.5, 0.52]];
        for (ridge, reversed) in [(7.0, false), (5.0, false), (7.0, true)] {
            let mut corners = corners.clone();
            if reversed {
                corners.reverse();
            }
            let colour = [200, 100, 80];
            let house = Building { corners, eaves: 5.0, ridge, kind: Kind::House, colour };
            let middle = plot.place(house.middle(), 2.5);
            let solid = build(&Scenery { buildings: vec![house], ..Default::default() }, &plot);
            for t in solid.positions.chunks(3).zip(solid.normals.chunks(3)) {
                let [a, b, c] = [0, 1, 2].map(|i| glam::Vec3::from(t.0[i]).as_dvec3());
                let normal = glam::Vec3::from(t.1[0]).as_dvec3();
                assert!(normal.dot((a + b + c) / 3.0 - middle) > 0.0);
                assert!((c - a).cross(b - a).normalize().dot(normal) > 0.99);
            }
            // Roof level with the middle of the ground, which slopes.
            let top = solid.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            assert!((top - (0.1 + ridge)).abs() < 0.02, "{top}");
        }
    }

    #[test]
    fn towers_look_outwards_and_have_their_height() {
        let relief = Relief { grid: 2, heights: vec![50.0; 4] };
        for kind in [Tall::Mast, Tall::WaterTower, Tall::Chimney, Tall::Windmill] {
            let towers = vec![Tower { at: [0.5, 0.5], height: 24.0, kind }];
            let solid = build(&Scenery { towers, ..Default::default() }, &plot(&relief));
            let top = solid.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            assert!((23.9..24.3).contains(&top), "{kind:?} {top}");
            for (p, n) in solid.positions.iter().zip(&solid.normals) {
                assert!(p[0] * n[0] + p[2] * n[2] > -1.0, "{kind:?} {p:?} {n:?}");
            }
        }
    }

    #[test]
    fn pylons_are_as_high_as_measured() {
        let relief = Relief { grid: 2, heights: vec![50.0; 4] };
        let pylons = vec![Pylon { at: [0.2, 0.7], height: 30.0, heading: 1.0 }];
        let solid = build(&Scenery { pylons, ..Default::default() }, &plot(&relief));
        let top = solid.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((29.9..30.4).contains(&top) && solid.lines.is_empty());
    }
}
