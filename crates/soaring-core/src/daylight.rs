//! Pieces of a cockpit made ready to be drawn: which edges are sharp, how flat plates with holes are cut into triangles, and
//! how much light of the sky reaches each place, straight and off the other surfaces. The sun is not in it.
//!
//! Light is compared with what a flat place under the open sky gets. The sky is as bright everywhere, and the ground sends
//! back a quarter of it.

use glam::{Vec2, Vec3, Vec3A};
use rayon::prelude::*;
use std::collections::HashMap;

pub type Triangle = [Vec3; 3];

const GROUND: f32 = 0.25;
/// Rays for each place that is drawn, for each patch that sends light on, and for each point of a field.
pub const RAYS: usize = 48;
const RAYS_BETWEEN: usize = 32;
const RAYS_AROUND: usize = 160;
/// How far from a surface its rays start, metres.
const OFF: f32 = 0.0012;
/// Triangles in the smallest boxes.
const LEAF: usize = 4;
/// Triangles this close to each other that face about the same way send the same light on, metres.
const PATCH: f32 = 0.05;
/// In how many places a box may be cut each way.
const CUTS: usize = 12;

fn sky(way: Vec3) -> f32 {
    let t = ((way.y + 0.05) / 0.1).clamp(0.0, 1.0);
    GROUND + (1.0 - GROUND) * t * t * (3.0 - 2.0 * t)
}

/// Directions around `up`, more of them where they count more.
fn around(up: Vec3, rays: usize) -> impl Iterator<Item = Vec3> {
    let a = up.any_orthonormal_vector();
    let b = up.cross(a);
    (0..rays).map(move |i| {
        let r = ((i as f32 + 0.5) / rays as f32).sqrt();
        let turn = i as f32 * 2.399_963;
        (a * turn.cos() + b * turn.sin()) * r + up * (1.0 - r * r).max(0.0).sqrt()
    })
}

struct Node {
    least: Vec3A,
    most: Vec3A,
    /// The first triangle and how many, or the second child and 0. The first child always follows.
    first: u32,
    count: u32,
}

/// Everything that light can fall on.
pub struct Surfaces {
    /// A corner, and the ways from it to the other two.
    triangles: Vec<[Vec3A; 3]>,
    nodes: Vec<Node>,
    /// What each side of each triangle sends on.
    sent: Vec<[f32; 2]>,
}

impl Surfaces {
    /// `given`: each triangle, with the part of the light that it sends back. `bounces`: how often light is sent on.
    pub fn new(given: &[(Triangle, f32)], bounces: usize) -> Self {
        let mut order: Vec<u32> = (0..given.len() as u32).collect();
        let middles: Vec<Vec3> = given.iter().map(|(t, _)| (t[0] + t[1] + t[2]) / 3.0).collect();
        let mut nodes = Vec::with_capacity(given.len());
        if !given.is_empty() {
            divide(given, &middles, &mut order, 0, &mut nodes);
        }
        let sorted: Vec<&(Triangle, f32)> = order.iter().map(|&i| &given[i as usize]).collect();
        let triangles =
            sorted.iter().map(|(t, _)| [t[0], t[1] - t[0], t[2] - t[0]].map(Vec3A::from)).collect();
        // The largest triangle of each patch speaks for the others.
        let mut patches: HashMap<_, usize> = HashMap::new();
        let mut speakers: Vec<(f32, Vec3, Vec3)> = Vec::new();
        let patch_of: Vec<usize> = sorted
            .iter()
            .map(|(t, _)| {
                let (n, at) = ((t[1] - t[0]).cross(t[2] - t[0]), (t[0] + t[1] + t[2]) / 3.0);
                let way = (n.normalize_or_zero() * 1.4).round().as_ivec3();
                let patch = *patches.entry(((at / PATCH).floor().as_ivec3(), way)).or_insert(speakers.len());
                if patch == speakers.len() {
                    speakers.push((0.0, at, Vec3::ZERO));
                }
                if n.length() > speakers[patch].0 {
                    speakers[patch] = (n.length(), at, n.normalize_or_zero());
                }
                patch
            })
            .collect();
        let mut made = Self { sent: vec![[0.0; 2]; sorted.len()], triangles, nodes };
        for _ in 0..bounces {
            let gets: Vec<[f32; 2]> = speakers
                .par_iter()
                .map(
                    |&(size, at, n)| {
                        if size > 0.0 { [n, -n].map(|n| made.light(at, n, RAYS_BETWEEN)) } else { [0.0; 2] }
                    },
                )
                .collect();
            made.sent =
                sorted.iter().zip(&patch_of).map(|((_, bright), &p)| gets[p].map(|l| l * bright)).collect();
        }
        made
    }

    /// The nearest triangle in this direction.
    fn hit(&self, from: Vec3, way: Vec3) -> Option<usize> {
        if self.nodes.is_empty() {
            return None;
        }
        let (from, way) = (Vec3A::from(from), Vec3A::from(way));
        let over = way.recip();
        // How far away a box begins, or infinity if the ray misses it.
        let enters = |node: &Node| {
            let (a, b) = ((node.least - from) * over, (node.most - from) * over);
            let enters = a.min(b).max_element().max(0.0);
            if enters <= a.max(b).min_element() { enters } else { f32::INFINITY }
        };
        let (mut nearest, mut found) = (f32::INFINITY, None);
        let mut todo = [(0u32, 0.0f32); 64];
        todo[0].1 = enters(&self.nodes[0]);
        let mut left = 1;
        while left > 0 {
            left -= 1;
            let (index, begins) = todo[left];
            if begins >= nearest {
                continue;
            }
            let node = &self.nodes[index as usize];
            if node.count == 0 {
                let mut children = [index + 1, node.first].map(|i| (i, enters(&self.nodes[i as usize])));
                // The nearer one is looked at first.
                if children[0].1 < children[1].1 {
                    children.swap(0, 1);
                }
                for child in children {
                    if child.1 < nearest {
                        todo[left] = child;
                        left += 1;
                    }
                }
                continue;
            }
            let first = node.first as usize;
            for (k, triangle) in self.triangles[first..first + node.count as usize].iter().enumerate() {
                if let Some(far) = crosses(triangle, from, way)
                    && far < nearest
                {
                    (nearest, found) = (far, Some(first + k));
                }
            }
        }
        found
    }

    fn arrives(&self, from: Vec3, way: Vec3) -> f32 {
        match self.hit(from, way) {
            None => sky(way),
            Some(i) => {
                let [_, a, b] = self.triangles[i];
                let behind = a.cross(b).dot(way.into()) > 0.0;
                self.sent[i][usize::from(behind)]
            }
        }
    }

    fn light(&self, at: Vec3, normal: Vec3, rays: usize) -> f32 {
        around(normal, rays).map(|way| self.arrives(at + normal * OFF, way)).sum::<f32>() / rays as f32
    }

    /// How much light each place gets that faces this way, by so many rays, such as `RAYS`.
    pub fn lights(&self, places: &[(Vec3, Vec3)], rays: usize) -> Vec<f32> {
        places.par_iter().map(|&(at, normal)| self.light(at, normal, rays)).collect()
    }

    /// What anything small gets at these points: `[a, b, c, d]`, where a surface that faces `n` gets a·n.x + b·n.y + c·n.z + d.
    pub fn field(&self, points: &[Vec3]) -> Vec<[f32; 4]> {
        points
            .par_iter()
            .map(|&at| {
                let (mut all, mut sided) = (0.0, Vec3::ZERO);
                for i in 0..RAYS_AROUND {
                    let y = 1.0 - (2 * i + 1) as f32 / RAYS_AROUND as f32;
                    let turn = i as f32 * 2.399_963;
                    let r = (1.0 - y * y).sqrt();
                    let way = Vec3::new(r * turn.cos(), y, r * turn.sin());
                    let light = self.arrives(at, way);
                    all += light;
                    sided += way * light;
                }
                (sided * 2.0 / RAYS_AROUND as f32).extend(all / RAYS_AROUND as f32).into()
            })
            .collect()
    }
}

/// Makes a box around `order`, whose first triangle is the `start`th of all, and boxes within.
fn divide(given: &[(Triangle, f32)], middles: &[Vec3], order: &mut [u32], start: u32, nodes: &mut Vec<Node>) {
    let (mut least, mut most) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for &i in order.iter() {
        for p in given[i as usize].0 {
            least = least.min(p);
            most = most.max(p);
        }
        low = low.min(middles[i as usize]);
        high = high.max(middles[i as usize]);
    }
    let index = nodes.len();
    nodes.push(Node { least: least.into(), most: most.into(), first: start, count: order.len() as u32 });
    if order.len() <= LEAF {
        return;
    }
    let wide = high - low;
    let axis = if wide.x > wide.y && wide.x > wide.z { 0 } else { usize::from(wide.z > wide.y) + 1 };
    // Where a cut leaves the least surface for rays to hit, times what is behind it.
    let slot = |i: u32| {
        let part = (middles[i as usize][axis] - low[axis]) / wide[axis].max(1e-9);
        ((part * CUTS as f32) as usize).min(CUTS - 1)
    };
    let mut slots = [(0usize, Vec3::INFINITY, Vec3::NEG_INFINITY); CUTS];
    for &i in order.iter() {
        let (count, least, most) = &mut slots[slot(i)];
        *count += 1;
        for p in given[i as usize].0 {
            *least = least.min(p);
            *most = most.max(p);
        }
    }
    let cost = |slots: &[(usize, Vec3, Vec3)]| {
        let (count, least, most) = slots
            .iter()
            .fold((0, Vec3::INFINITY, Vec3::NEG_INFINITY), |a, b| (a.0 + b.0, a.1.min(b.1), a.2.max(b.2)));
        let d = (most - least).max(Vec3::ZERO);
        if count == 0 { 0.0 } else { count as f32 * (d.x * d.y + d.y * d.z + d.z * d.x) }
    };
    let cut = (1..CUTS)
        .min_by(|&a, &b| {
            let [a, b] = [a, b].map(|k| cost(&slots[..k]) + cost(&slots[k..]));
            a.total_cmp(&b)
        })
        .unwrap();
    order.sort_unstable_by_key(|&i| slot(i) >= cut);
    let mut half: usize = slots[..cut].iter().map(|s| s.0).sum();
    if half == 0 || half == order.len() {
        // All in one place.
        half = order.len() / 2;
    }
    let (a, b) = order.split_at_mut(half);
    divide(given, middles, a, start, nodes);
    nodes[index].first = nodes.len() as u32;
    nodes[index].count = 0;
    divide(given, middles, b, start + half as u32, nodes);
}

/// How far away a ray crosses a triangle, by Möller and Trumbore.
fn crosses(&[corner, a, b]: &[Vec3A; 3], from: Vec3A, way: Vec3A) -> Option<f32> {
    let p = way.cross(b);
    let det = a.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = (from - corner) / det;
    let u = s.dot(p);
    let q = s.cross(a);
    let v = way.dot(q);
    let far = b.dot(q);
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0).then_some(far)
}

/// Points, the direction that each faces, and triangles between them.
#[derive(Default)]
pub struct Skin {
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub indices: Vec<u32>,
}

/// Joins loose triangles where they touch. Edges look sharp where two of them meet at more than `sharp` radians. The front is
/// where they are clockwise, as in Godot.
pub fn join(faces: &[Triangle], sharp: f32) -> Skin {
    let key = |p: Vec3| (p * 20_000.0).round().as_ivec3();
    let mut at: HashMap<glam::IVec3, Vec<u32>> = HashMap::new();
    // As long as twice the area, so that large ones count more.
    let facing: Vec<Vec3> = faces.iter().map(|t| (t[2] - t[0]).cross(t[1] - t[0])).collect();
    for (i, t) in faces.iter().enumerate() {
        for &p in t {
            at.entry(key(p)).or_default().push(i as u32);
        }
    }
    let least = sharp.cos();
    let mut skin = Skin::default();
    let mut known = HashMap::new();
    for (t, own) in faces.iter().zip(&facing) {
        let straight = own.normalize_or_zero();
        if straight == Vec3::ZERO {
            continue;
        }
        for &p in t {
            let n = at[&key(p)]
                .iter()
                .map(|&i| facing[i as usize])
                .filter(|n| n.normalize_or_zero().dot(straight) >= least)
                .sum::<Vec3>()
                .try_normalize()
                .unwrap_or(straight);
            let index = *known.entry((key(p), (n * 500.0).round().as_ivec3())).or_insert_with(|| {
                skin.points.push(p);
                skin.normals.push(n);
                skin.points.len() as u32 - 1
            });
            skin.indices.push(index);
        }
    }
    skin
}

fn cross(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b - a).perp_dot(c - a)
}

fn within(p: Vec2, [a, b, c]: [Vec2; 3]) -> bool {
    cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
}

fn turned(ring: &[Vec2], left: bool) -> Vec<Vec2> {
    let area: f32 = (0..ring.len()).map(|i| ring[i].perp_dot(ring[(i + 1) % ring.len()])).sum();
    let mut ring = ring.to_vec();
    if (area > 0.0) != left {
        ring.reverse();
    }
    ring
}

/// Cuts a plate with holes into triangles that turn left, none of whose edges is longer than `longest`. The holes may not touch.
pub fn plate(outline: &[Vec2], holes: &[Vec<Vec2>], longest: f32) -> Vec<[Vec2; 3]> {
    let mut ring = turned(outline, true);
    let right = |hole: &Vec<Vec2>| hole.iter().map(|p| p.x).fold(f32::MIN, f32::max);
    let mut holes: Vec<Vec<Vec2>> = holes.iter().filter(|h| h.len() > 2).map(|h| turned(h, false)).collect();
    holes.sort_by(|a, b| right(b).total_cmp(&right(a)));
    // Each hole is joined to what is right of it, as David Eberly describes: what is left has no holes.
    for hole in &holes {
        let start = (0..hole.len()).max_by(|&a, &b| hole[a].x.total_cmp(&hole[b].x)).unwrap();
        let from = hole[start];
        let n = ring.len();
        let mut best: Option<(f32, usize)> = None;
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if a.y <= from.y && b.y >= from.y && b.y > a.y {
                let x = a.x + (from.y - a.y) / (b.y - a.y) * (b.x - a.x);
                if x >= from.x && best.is_none_or(|(least, _)| x < least) {
                    best = Some((x, if a.x > b.x { i } else { (i + 1) % n }));
                }
            }
        }
        let Some((x, mut to)) = best else { continue };
        let (crossing, seen) = (Vec2::new(x, from.y), ring[to]);
        let corner = if seen.y < from.y { [from, seen, crossing] } else { [from, crossing, seen] };
        let mut least = f32::INFINITY;
        for i in 0..n {
            let p = ring[i];
            let bends_in = cross(ring[(i + n - 1) % n], p, ring[(i + 1) % n]) < 0.0;
            if bends_in && p != seen && within(p, corner) {
                let slope = (p.y - from.y).abs() / (p.x - from.x).max(1e-9);
                if slope < least {
                    (least, to) = (slope, i);
                }
            }
        }
        let bridge = (0..=hole.len()).map(|k| hole[(start + k) % hole.len()]).chain([ring[to]]);
        let after = ring.split_off(to + 1);
        ring.extend(bridge);
        ring.extend(after);
    }
    let mut left: Vec<usize> = (0..ring.len()).collect();
    let mut found = Vec::with_capacity(ring.len());
    let mut i = 0;
    let mut tried = 0;
    while left.len() > 3 {
        let n = left.len();
        let [a, b, c] = [left[(i + n - 1) % n], left[i % n], left[(i + 1) % n]].map(|k| ring[k]);
        let turn = cross(a, b, c);
        let ear = turn > 0.0
            && !left
                .iter()
                .any(|&k| ring[k] != a && ring[k] != b && ring[k] != c && within(ring[k], [a, b, c]));
        // After a whole round without an ear, whatever is there goes: only rounding can lead there.
        if ear || turn.abs() < 1e-12 || tried > n {
            if turn > 1e-12 {
                found.push([a, b, c]);
            }
            left.remove(i % n);
            i = (i % n).saturating_sub(1);
            tried = 0;
        } else {
            i = (i + 1) % n;
            tried += 1;
        }
    }
    if let [a, b, c] = left[..] {
        found.push([a, b, c].map(|k| ring[k]));
    }
    let mut fine = Vec::new();
    while let Some([a, b, c]) = found.pop() {
        let sides = [a.distance(b), b.distance(c), c.distance(a)];
        let most = sides[0].max(sides[1]).max(sides[2]);
        if most <= longest {
            fine.push([a, b, c]);
            continue;
        }
        let (a, b, c) = if most == sides[0] {
            (a, b, c)
        } else if most == sides[1] {
            (b, c, a)
        } else {
            (c, a, b)
        };
        let middle = (a + b) / 2.0;
        found.push([a, middle, c]);
        found.push([middle, b, c]);
    }
    fine
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two triangles between four corners.
    fn square(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> Vec<Triangle> {
        vec![[a, b, c], [a, c, d]]
    }

    fn floor(half: f32, up: f32) -> Vec<Triangle> {
        let p = |x: f32, z: f32| Vec3::new(x * half, up, z * half);
        square(p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0))
    }

    #[test]
    fn the_open_sky_is_the_measure() {
        let open = Surfaces::new(&[], 2);
        let light =
            open.lights(&[(Vec3::ZERO, Vec3::Y), (Vec3::ZERO, Vec3::NEG_Y), (Vec3::ZERO, Vec3::X)], RAYS);
        assert!((light[0] - 1.0).abs() < 0.02, "{light:?}");
        assert!((light[1] - GROUND).abs() < 0.02, "{light:?}");
        assert!((light[2] - (1.0 + GROUND) / 2.0).abs() < 0.03, "{light:?}");
    }

    #[test]
    fn a_roof_takes_as_much_as_it_covers() {
        // A disc seen under an angle whose sine is s covers s² of the light.
        let roof: Vec<_> = (0..64)
            .map(|i| {
                let p = |k: i32| Vec3::new((k as f32 * 0.09817).cos(), 1.0, (k as f32 * 0.09817).sin());
                ([Vec3::Y, p(i), p(i + 1)], 0.0)
            })
            .collect();
        let light = Surfaces::new(&roof, 2).lights(&[(Vec3::ZERO, Vec3::Y)], RAYS);
        assert!((light[0] - 0.5).abs() < 0.04, "{light:?}");
    }

    #[test]
    fn bright_walls_send_light_on() {
        let under = |bright: f32| {
            let given: Vec<_> =
                floor(1.0, 0.3).into_iter().chain(floor(3.0, 0.0)).map(|t| (t, bright)).collect();
            Surfaces::new(&given, 2).lights(&[(Vec3::new(0.0, 0.001, 0.0), Vec3::Y)], RAYS)[0]
        };
        assert!(under(0.0) < 0.12 && under(0.8) > under(0.0) + 0.05, "{} {}", under(0.0), under(0.8));
    }

    #[test]
    fn a_field_says_what_a_surface_gets() {
        let given: Vec<_> = floor(1.0, 0.5).into_iter().map(|t| (t, 0.3)).collect();
        let surfaces = Surfaces::new(&given, 2);
        let at = Vec3::new(0.8, 0.0, 0.2);
        let [a, b, c, d] = surfaces.field(&[at])[0];
        for n in [Vec3::Y, Vec3::X, Vec3::NEG_X, Vec3::NEG_Y] {
            let exact = surfaces.lights(&[(at, n)], RAYS)[0];
            let field = Vec3::new(a, b, c).dot(n) + d;
            assert!((exact - field).abs() < 0.12, "{n}: {exact} {field}");
        }
    }

    #[test]
    fn only_flat_edges_are_smooth() {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let mut faces = square(p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(1.0, 0.0, 1.0), p(0.0, 0.0, 1.0));
        faces.extend(square(p(1.0, 0.0, 0.0), p(2.0, 0.1, 0.0), p(2.0, 0.1, 1.0), p(1.0, 0.0, 1.0)));
        assert_eq!(join(&faces, 0.5).points.len(), 6);
        assert_eq!(join(&faces, 0.05).points.len(), 8);
        assert_eq!(join(&faces, 0.5).indices.len(), 12);
    }

    #[test]
    fn plates_keep_their_holes() {
        let ring = |x: f32, y: f32, r: f32| -> Vec<Vec2> {
            (0..48).map(|k| Vec2::new(x, y) + r * Vec2::from_angle(k as f32 * 0.1309)).collect()
        };
        let area = |ring: &[Vec2]| {
            (0..ring.len()).map(|i| ring[i].perp_dot(ring[(i + 1) % ring.len()])).sum::<f32>().abs() / 2.0
        };
        let outline = ring(0.0, 0.0, 0.2);
        let holes = vec![
            ring(-0.086, 0.05, 0.04),
            ring(0.0, 0.06, 0.04),
            ring(0.086, 0.05, 0.04),
            ring(0.0, -0.05, 0.028),
            ring(0.0, -0.13, 0.04),
        ];
        let cut = plate(&outline, &holes, 0.03);
        let whole: f32 = cut.iter().map(|t| cross(t[0], t[1], t[2]) / 2.0).sum();
        let right = area(&outline) - holes.iter().map(|h| area(h)).sum::<f32>();
        assert!((whole - right).abs() < 1e-5, "{whole} {right}");
        for t in &cut {
            let middle = (t[0] + t[1] + t[2]) / 3.0;
            assert!(cross(t[0], t[1], t[2]) > 0.0 && t[0].distance(t[1]) <= 0.03);
            assert!(
                [(-0.086, 0.05, 0.04), (0.0, 0.06, 0.04), (0.0, -0.05, 0.028)]
                    .iter()
                    .all(|&(x, y, r)| middle.distance(Vec2::new(x, y)) > r * 0.99)
            );
        }
    }
}
