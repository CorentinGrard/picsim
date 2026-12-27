//! Turns buildings (see `houses.rs`), towers and power lines into triangles and lines.

use crate::geo::{Frame, Geodetic, TileId};
use crate::houses;
use crate::paint::Patch;
use crate::scenery::{Scenery, Tall};
use crate::tileset::Relief;
use glam::DVec3;
use std::collections::HashMap;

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
    /// Roofs.
    Tiles,
    Slate,
    Sheet,
    Gravel,
    /// Walls.
    Render,
    Stone,
    Brick,
    Boards,
    Concrete,
    Cladding,
    Glass,
    /// Anything else, plain.
    Metal,
    Trim,
}

impl Material {
    pub const COUNT: u32 = 16;
}

#[derive(Default)]
pub struct Solid {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// On walls, how many windows and how many storeys further from its corner and its foot. On roofs, metres along the
    /// slope and up. See `houses.rs`.
    pub uvs: Vec<[f32; 2]>,
    /// On walls, metres from one window to the next, and from one storey to the next: 0 without windows. On roofs, the
    /// place on the image of the tile, which `paint.rs` turns into that on its sheet: 0 without an image.
    pub cells: Vec<[f32; 2]>,
    /// As photographed or chosen, 0 to 1, then the material.
    pub colours: Vec<([f32; 3], Material)>,
    /// Pairs of points.
    pub lines: Vec<[f32; 3]>,
    /// Roofs that the aerial image shows.
    pub patches: Vec<Patch>,
}

impl Solid {
    /// Adds a flat shape seen from the side `normal` points to, whichever way its corners turn.
    pub(crate) fn face(
        &mut self,
        corners: &[(DVec3, [f32; 2])],
        normal: DVec3,
        colour: ([f32; 3], Material),
    ) {
        for i in 1..corners.len() - 1 {
            self.triangle([corners[0], corners[i], corners[i + 1]], normal, colour);
        }
    }

    pub(crate) fn triangle(
        &mut self,
        t: [(DVec3, [f32; 2]); 3],
        normal: DVec3,
        colour: ([f32; 3], Material),
    ) {
        let [a, b, c] = t;
        // Front faces are clockwise (Godot).
        let clockwise = (c.0 - a.0).cross(b.0 - a.0).dot(normal) > 0.0;
        for (p, uv) in if clockwise { [a, b, c] } else { [a, c, b] } {
            self.positions.push(p.as_vec3().to_array());
            self.normals.push(normal.as_vec3().to_array());
            self.uvs.push(uv);
            self.colours.push(colour);
            self.cells.push([0.0; 2]);
        }
    }

    /// Keeps corners that are the same only once, and returns three of them for each triangle. For the very end, as
    /// `patches` count the corners as they were.
    pub fn share_corners(&mut self) -> Vec<i32> {
        self.patches.clear();
        let mut known = HashMap::with_capacity(self.positions.len());
        let mut kept = 0;
        let mut triangles = Vec::with_capacity(self.positions.len());
        for i in 0..self.positions.len() {
            let ([x, y, z], [u, v], [w, h]) = (self.positions[i], self.uvs[i], self.cells[i]);
            let ([a, b, c], ([red, green, blue], stuff)) = (self.normals[i], self.colours[i]);
            let all = [x, y, z, u, v, w, h, a, b, c, red, green, blue].map(f32::to_bits);
            let at = *known.entry((all, stuff as u32)).or_insert(kept);
            if at == kept {
                self.positions[at] = self.positions[i];
                self.normals[at] = self.normals[i];
                self.uvs[at] = self.uvs[i];
                self.cells[at] = self.cells[i];
                self.colours[at] = self.colours[i];
                kept += 1;
            }
            triangles.push(at as i32);
        }
        self.positions.truncate(kept);
        self.normals.truncate(kept);
        self.uvs.truncate(kept);
        self.cells.truncate(kept);
        self.colours.truncate(kept);
        triangles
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

const STEEL: ([f32; 3], Material) = ([0.45, 0.47, 0.48], Material::Metal);
/// Poles, of wood or concrete.
const WEATHERED: ([f32; 3], Material) = ([0.42, 0.39, 0.35], Material::Metal);

pub fn build(scenery: &Scenery, plot: &Plot) -> Solid {
    let mut out = Solid::default();
    for b in &scenery.buildings {
        houses::build(&mut out, b, plot);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenery::{Pylon, Tower};

    fn plot(relief: &Relief) -> Plot<'_> {
        Plot::new(TileId::new(16, 33456, 23880), relief)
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
    fn sharing_corners_changes_no_triangle() {
        let relief = Relief { grid: 2, heights: vec![50.0; 4] };
        let towers = vec![Tower { at: [0.5, 0.5], height: 24.0, kind: Tall::Windmill }];
        let scenery = Scenery { towers, ..Default::default() };
        let (before, mut after) = (build(&scenery, &plot(&relief)), build(&scenery, &plot(&relief)));
        let triangles = after.share_corners();
        assert_eq!(triangles.len(), before.positions.len());
        assert!(after.positions.len() < before.positions.len() * 3 / 4);
        for (i, at) in triangles.iter().map(|t| *t as usize).enumerate() {
            assert_eq!(after.positions[at], before.positions[i]);
            assert_eq!(after.normals[at], before.normals[i]);
            assert_eq!((after.uvs[at], after.cells[at]), (before.uvs[i], before.cells[i]));
            assert_eq!(after.colours[at].0, before.colours[i].0);
        }
        let lengths = [after.normals.len(), after.uvs.len(), after.cells.len(), after.colours.len()];
        assert_eq!(lengths, [after.positions.len(); 4]);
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
