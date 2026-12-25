//! Turning a relief grid into triangles.

use crate::geo::{Frame, Geodetic, TileId};
use crate::tileset::Relief;
use glam::DVec3;

pub struct TileMesh {
    /// Where the mesh sits. Positions are relative to it, so single precision is enough.
    pub frame: Frame,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
}

/// `step` keeps one sample out of `step`; it must divide the grid evenly.
pub fn build(id: TileId, relief: &Relief, step: usize) -> TileMesh {
    let full = relief.grid - 1;
    let n = full / step;
    let (lat, lon) = id.point(0.5, 0.5);
    let frame = Frame::at(Geodetic { lat, lon, height: relief.sample(0.5, 0.5) });
    let spacing = (id.width() / full as f64) as f32;

    let mut mesh = TileMesh { frame, positions: Vec::new(), normals: Vec::new(), uvs: Vec::new() };
    for row in 0..=n {
        for col in 0..=n {
            let (c, r) = (col * step, row * step);
            let (u, v) = (c as f64 / full as f64, r as f64 / full as f64);
            let (lat, lon) = id.point(u, v);
            let p = frame.to_local(Geodetic { lat, lon, height: relief.at(c, r) as f64 }.to_ecef());
            mesh.positions.push(p.as_vec3().to_array());
            mesh.uvs.push([u as f32, v as f32]);

            let (c0, c1) = (c.saturating_sub(step), (c + step).min(full));
            let (r0, r1) = (r.saturating_sub(step), (r + step).min(full));
            let dx = (relief.at(c1, r) - relief.at(c0, r)) / ((c1 - c0) as f32 * spacing);
            let dz = (relief.at(c, r1) - relief.at(c, r0)) / ((r1 - r0) as f32 * spacing);
            let normal = DVec3::new(-dx as f64, 1.0, -dz as f64).normalize();
            mesh.normals.push(normal.as_vec3().to_array());
        }
    }
    // A skirt hanging from the edges hides the cracks between tiles of different detail.
    let depth = (id.width() * 0.05).max(2.0) as f32;
    for i in perimeter(n) {
        let [x, y, z] = mesh.positions[i];
        mesh.positions.push([x, y - depth, z]);
        mesh.normals.push(mesh.normals[i]);
        mesh.uvs.push(mesh.uvs[i]);
    }
    mesh
}

/// Height of the triangles that `build` makes, at a fraction of the tile. Between the points it keeps, they pass a
/// little above or below the relief.
pub fn height(relief: &Relief, step: usize, u: f32, v: f32) -> f32 {
    let n = (relief.grid - 1) / step;
    let (x, y) = (u.clamp(0.0, 1.0) * n as f32, v.clamp(0.0, 1.0) * n as f32);
    let (col, row) = ((x as usize).min(n - 1), (y as usize).min(n - 1));
    let (fx, fy) = (x - col as f32, y - row as f32);
    let at = |i, j| relief.at((col + i) * step, (row + j) * step);
    let (a, d) = (at(0, 0), at(1, 1));
    // Each cell is cut from its north-west corner to its south-east one.
    if fx > fy {
        let b = at(1, 0);
        a + fx * (b - a) + fy * (d - b)
    } else {
        let c = at(0, 1);
        a + fy * (c - a) + fx * (d - c)
    }
}

/// Triangles for a tile of `n` x `n` cells plus its skirt. Front faces are clockwise (Godot).
pub fn indices(n: usize) -> Vec<i32> {
    let side = n + 1;
    let mut out = Vec::with_capacity(n * n * 6 + n * 24);
    for row in 0..n {
        for col in 0..n {
            let a = row * side + col;
            let (b, c, d) = (a + 1, a + side, a + side + 1);
            out.extend([a, b, d, a, d, c].map(|i| i as i32));
        }
    }
    let edge: Vec<_> = perimeter(n).collect();
    for (i, &p) in edge.iter().enumerate() {
        let j = (i + 1) % edge.len();
        let q = edge[j];
        let (below_p, below_q) = (side * side + i, side * side + j);
        out.extend([q, p, below_p, q, below_p, below_q].map(|i| i as i32));
    }
    out
}

/// Edge vertices, clockwise seen from above, starting at the north-west corner.
fn perimeter(n: usize) -> impl Iterator<Item = usize> {
    let side = n + 1;
    let north = 0..n;
    let east = (0..n).map(move |r| r * side + n);
    let south = (1..=n).rev().map(move |c| n * side + c);
    let west = (1..=n).rev().map(move |r| r * side);
    north.chain(east).chain(south).chain(west)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_are_those_of_the_triangles() {
        let grid = 9;
        let heights = (0..grid * grid).map(|i| (i * 37 % 23) as f32).collect();
        let relief = Relief { grid, heights };
        let id = TileId::containing(18, 0.76, 0.06);
        let mesh = build(id, &relief, 2);
        let base = relief.sample(0.5, 0.5) as f32;
        // Parts of each corner, for some places inside a triangle.
        for parts in [[0.2, 0.3, 0.5], [0.7, 0.1, 0.2], [0.1, 0.8, 0.1]] {
            for corners in indices(4).chunks(3).take(4 * 4 * 2) {
                let mix = |of: &dyn Fn(usize) -> f32| -> f32 {
                    corners.iter().zip(parts).map(|(&c, part)| of(c as usize) * part).sum()
                };
                let found = height(&relief, 2, mix(&|c| mesh.uvs[c][0]), mix(&|c| mesh.uvs[c][1]));
                let drawn = mix(&|c| mesh.positions[c][1]) + base;
                assert!((found - drawn).abs() < 0.01, "{found} m instead of {drawn} m");
            }
        }
    }
}
