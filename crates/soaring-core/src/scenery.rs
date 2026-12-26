//! What stands on the ground: trees, buildings and power lines, as written by `tools/terrain/scenery.py`.

use crate::aero::Load;
use crate::gear::{Damage, Skid};
use glam::{DMat3, DVec3};
use std::io::{Error, ErrorKind, Result};

/// One file covers one tile of this zoom.
pub const SCENERY_ZOOM: u32 = 16;

/// Places are parts of the tile, from its north-west corner: to the east, then to the south. Heights are
/// in metres above the ground right there. Colours are as photographed, from 0 to 255.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    pub at: [f32; 2],
    pub height: f32,
    /// Of the crown, metres.
    pub radius: f32,
    pub colour: [u8; 3],
    pub leaves: Leaves,
}

/// What the land cover says of a tree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Leaves {
    /// Also in files made before it was known.
    #[default]
    Unknown,
    Broad,
    Needles,
    Shrub,
}

/// What a tree looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outline {
    /// Oaks, chestnuts, beeches and everything unknown.
    Round,
    /// Pines: a crown like a cushion on a bare trunk.
    Cushion,
    /// Firs, spruces and Douglas firs.
    Cone,
    /// Cypresses and poplars.
    Column,
    /// Leaves down to the ground.
    Bush,
}

impl Outline {
    /// How many there are, for the shaders.
    pub const COUNT: u32 = 5;
}

/// The trees around, from the forest inventory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wood {
    /// Hedges, gardens and fields, or not known.
    None,
    Broadleaved,
    MixedBroadleaved,
    MixedConifers,
    Pines,
    Firs,
}

impl Wood {
    /// From the numbers that `tools/terrain/scenery.py` writes.
    pub fn of(number: u8) -> Self {
        match number {
            1 => Self::Broadleaved,
            2 => Self::MixedBroadleaved,
            3 => Self::MixedConifers,
            4 => Self::Pines,
            5 => Self::Firs,
            _ => Self::None,
        }
    }
}

impl Tree {
    /// The survey measures each tree, but does not say what it is. The land cover tells leaves from needles, and the
    /// forest inventory pines from firs. Without the land cover, `chance` decides in a mixed wood, from 0 to 1. The
    /// parts of each kind, that a tree standing alone is a cypress or a poplar if it is more than two and a half times as
    /// high as wide, and that those lower than 3 or 4 m are bushes, are estimated.
    pub fn outline(&self, wood: Wood, chance: f32) -> Outline {
        let conifers = |part: f32| if chance < part { Outline::Cushion } else { Outline::Round };
        if self.leaves == Leaves::Shrub || self.height < 3.0 + chance && self.leaves != Leaves::Needles {
            return Outline::Bush;
        }
        match wood {
            Wood::None if self.height > 6.0 && self.height > 5.0 * self.radius => Outline::Column,
            Wood::Firs if self.leaves != Leaves::Broad => Outline::Cone,
            _ if self.leaves == Leaves::Needles => Outline::Cushion,
            _ if self.leaves == Leaves::Broad => Outline::Round,
            Wood::None | Wood::Broadleaved => Outline::Round,
            Wood::MixedBroadleaved => conifers(0.3),
            Wood::MixedConifers => conifers(0.7),
            Wood::Pines => Outline::Cushion,
            Wood::Firs => Outline::Cone,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    House,
    /// Hangars, barns, factories and shops.
    Hall,
    Greenhouse,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    /// Seen from above, one after the other. With four corners the ridge runs along the first side.
    pub corners: Vec<[f32; 2]>,
    /// Heights of the roof at its edge and at its ridge. The same for a flat roof.
    pub eaves: f32,
    pub ridge: f32,
    pub kind: Kind,
    pub colour: [u8; 3],
}

impl Building {
    /// Where the ground counts for its height.
    pub fn middle(&self) -> [f32; 2] {
        let n = self.corners.len().max(1) as f32;
        let sum = self.corners.iter().fold([0.0; 2], |s, c| [s[0] + c[0], s[1] + c[1]]);
        [sum[0] / n, sum[1] / n]
    }
}

/// A straight piece of cable. Long spans are made of several, so that they sag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cable {
    pub ends: [[f32; 2]; 2],
    pub heights: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pylon {
    pub at: [f32; 2],
    pub height: f32,
    /// Where the line goes, radians clockwise from north.
    pub heading: f32,
}

impl Pylon {
    /// A single pole, as small lines have, rather than a frame of steel.
    pub fn is_pole(&self) -> bool {
        self.height < 14.0
    }
}

/// Something tall that stands alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tower {
    pub at: [f32; 2],
    pub height: f32,
    pub kind: Tall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tall {
    Mast,
    WaterTower,
    Chimney,
    Windmill,
    /// Its height is that of the hub.
    Turbine,
}

impl Tall {
    /// Half its width at the widest, metres. Estimated, like all their shapes.
    pub fn radius(self) -> f64 {
        match self {
            Self::Mast => 0.6,
            Self::WaterTower => 6.0,
            Self::Chimney => 2.0,
            Self::Windmill => 3.5,
            Self::Turbine => 2.2,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Mast => "a mast",
            Self::WaterTower => "a water tower",
            Self::Chimney => "a chimney",
            Self::Windmill => "a windmill",
            Self::Turbine => "a wind turbine",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scenery {
    pub trees: Vec<Tree>,
    pub buildings: Vec<Building>,
    pub cables: Vec<Cable>,
    pub pylons: Vec<Pylon>,
    /// Not from the survey: see `landmarks.rs`.
    pub towers: Vec<Tower>,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (first, rest) = self
            .0
            .split_first_chunk::<N>()
            .ok_or_else(|| Error::new(ErrorKind::InvalidData, "scenery file too short"))?;
        self.0 = rest;
        Ok(*first)
    }

    fn byte(&mut self) -> Result<u8> {
        Ok(self.take::<1>()?[0])
    }

    fn short(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take()?))
    }

    fn count(&mut self) -> Result<usize> {
        Ok(u32::from_le_bytes(self.take()?) as usize)
    }

    /// May lie a little outside the tile.
    fn place(&mut self) -> Result<[f32; 2]> {
        let x = i16::from_le_bytes(self.take()?);
        let y = i16::from_le_bytes(self.take()?);
        Ok([x as f32 / 8192.0, y as f32 / 8192.0])
    }

    fn metres(&mut self) -> Result<f32> {
        Ok(self.short()? as f32 / 10.0)
    }

    /// Five bits of red, six of green and five of blue.
    fn colour(&mut self) -> Result<[u8; 3]> {
        let c = self.short()? as u32;
        let wide = |v: u32, most: u32| ((v * 255 + most / 2) / most) as u8;
        Ok([wide(c >> 11, 31), wide(c >> 5 & 63, 63), wide(c & 31, 31)])
    }

    fn many<T>(&mut self, count: usize, read: impl Fn(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        (0..count).map(|_| read(self)).collect()
    }
}

impl Scenery {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let mut r = Reader(bytes);
        let with_leaves = match &r.take::<4>()? {
            b"SSO1" => false,
            b"SSO2" => true,
            _ => return Err(Error::new(ErrorKind::InvalidData, "not a scenery file")),
        };
        let counts = [r.count()?, r.count()?, r.count()?, r.count()?];
        Ok(Self {
            trees: r.many(counts[0], |r| {
                let at = [r.short()? as f32 / 65536.0, r.short()? as f32 / 65536.0];
                let (height, radius) = (r.byte()? as f32 / 4.0, r.byte()? as f32 / 10.0);
                let colour = r.colour()?;
                let leaves = match if with_leaves { r.byte()? } else { 0 } {
                    1 => Leaves::Broad,
                    2 => Leaves::Needles,
                    3 => Leaves::Shrub,
                    _ => Leaves::Unknown,
                };
                Ok(Tree { at, height, radius, colour, leaves })
            })?,
            buildings: r.many(counts[1], |r| {
                let corners = r.byte()? as usize;
                let kind = match r.byte()? {
                    0 => Kind::House,
                    1 => Kind::Hall,
                    _ => Kind::Greenhouse,
                };
                let (eaves, ridge, colour) = (r.metres()?, r.metres()?, r.colour()?);
                Ok(Building { corners: r.many(corners, Reader::place)?, eaves, ridge, kind, colour })
            })?,
            cables: r.many(counts[2], |r| {
                Ok(Cable { ends: [r.place()?, r.place()?], heights: [r.metres()?, r.metres()?] })
            })?,
            pylons: r.many(counts[3], |r| {
                let (at, height) = (r.place()?, r.metres()?);
                Ok(Pylon { at, height, heading: r.short()? as f32 / 65536.0 * std::f32::consts::TAU })
            })?,
            towers: vec![],
        })
    }
}

/// Something to run into, in local axes: x east, y up, z south.
#[derive(Clone, Debug)]
pub enum Shape {
    /// The crown of a tree: a ball stretched upwards.
    Crown { middle: DVec3, radius: f64, half_height: f64 },
    /// Everything between the ground and a roof. `corners` are east and south.
    Block { corners: Vec<[f64; 2]>, eaves: f64, ridge: f64 },
    /// A straight piece of cable, or a mast.
    Line { from: DVec3, to: DVec3, radius: f64 },
}

#[derive(Clone, Debug)]
pub struct Obstacle {
    pub name: &'static str,
    pub shape: Shape,
}

/// Speed above which an obstacle breaks the glider, m/s, and how it holds a metre of glider back: newtons,
/// newtons per m/s and per m/s squared. Estimated: a glider that lands in the trees at 80 km/h stops
/// within some 30 metres, and one that meets a wall crumples over a few metres.
struct Hold {
    safe_speed: f64,
    drag: [f64; 3],
}

impl Obstacle {
    fn hold(&self) -> Hold {
        match self.shape {
            Shape::Crown { .. } => Hold { safe_speed: 5.0, drag: [0.0, 5.0, 0.5] },
            Shape::Block { .. } => Hold { safe_speed: 1.0, drag: [2500.0, 50.0, 0.0] },
            Shape::Line { .. } => Hold { safe_speed: 3.0, drag: [3000.0, 0.0, 0.0] },
        }
    }

    /// Whether a short straight part of the glider touches it.
    pub fn touches(&self, from: DVec3, to: DVec3) -> bool {
        let at = (from + to) / 2.0;
        match &self.shape {
            Shape::Crown { middle, radius, half_height } => {
                let d = at - *middle;
                (d.x * d.x + d.z * d.z) / (radius * radius) + (d.y / half_height).powi(2) < 1.0
            }
            Shape::Block { corners, eaves, ridge } => {
                let highest = at.y < ridge.max(*eaves);
                highest && inside(corners, [at.x, at.z]) && at.y < roof(corners, *eaves, *ridge, [at.x, at.z])
            }
            Shape::Line { from: a, to: b, radius } => apart(from, to, *a, *b) < *radius,
        }
    }
}

/// Whether a point is inside a closed shape: a line drawn from it crosses the edge an odd number of times.
fn inside(corners: &[[f64; 2]], at: [f64; 2]) -> bool {
    let mut odd = false;
    let mut last = corners.len().wrapping_sub(1);
    for (i, a) in corners.iter().enumerate() {
        let b = corners[last];
        if (a[1] > at[1]) != (b[1] > at[1]) && at[0] < (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1]) + a[0] {
            odd = !odd;
        }
        last = i;
    }
    odd
}

/// Height of a roof above a point of it.
fn roof(corners: &[[f64; 2]], eaves: f64, ridge: f64, at: [f64; 2]) -> f64 {
    let [a, b, _, d] = corners else { return eaves };
    let along = [b[0] - a[0], b[1] - a[1]];
    let from_side = |p: &[f64; 2]| (p[0] - a[0]) * along[1] - (p[1] - a[1]) * along[0];
    let part = from_side(&at) / from_side(d);
    eaves + (ridge - eaves) * (1.0 - (2.0 * part - 1.0).abs()).max(0.0)
}

/// Smallest distance between two straight lines with ends.
fn apart(a: DVec3, b: DVec3, c: DVec3, d: DVec3) -> f64 {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv, uw, vw) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let across = uu * vv - uv * uv;
    let s = if across > 1e-9 { ((uv * vw - vv * uw) / across).clamp(0.0, 1.0) } else { 0.0 };
    let t = if vv > 0.0 { ((uv * s + vw) / vv).clamp(0.0, 1.0) } else { 0.0 };
    let s = if uu > 0.0 { ((uv * t - uw) / uu).clamp(0.0, 1.0) } else { 0.0 };
    (w + u * s - v * t).length()
}

/// The glider among obstacles, in local axes.
pub struct Moving {
    /// Turns body axes into local ones.
    pub attitude: DMat3,
    /// Centre of gravity, its velocity and the turn rate.
    pub position: DVec3,
    pub velocity: DVec3,
    pub rotation: DVec3,
}

/// Forces and moments from the obstacles, about the centre of gravity and in body axes. The glider is made
/// of straight lines between its datum and the ends listed in `skids`.
pub fn collide(
    obstacles: &[Obstacle],
    skids: &[Skid],
    datum: DVec3,
    m: &Moving,
    damage: &mut Option<Damage>,
) -> Load {
    let mut load = Load::default();
    let back = m.attitude.transpose();
    for skid in skids {
        let end = DVec3::from(skid.at);
        let pieces = end.length().ceil().max(1.0);
        let point = |i: f64| m.attitude * (datum + end * (i / pieces));
        for i in 0..pieces as usize {
            let (from, to) = (point(i as f64), point(i as f64 + 1.0));
            let Some(hit) = obstacles.iter().find(|o| o.touches(m.position + from, m.position + to)) else {
                continue;
            };
            let at = (from + to) / 2.0;
            let velocity = m.velocity + m.rotation.cross(at);
            let speed = velocity.length();
            let hold = hit.hold();
            // Fades when it stops, or it would shake.
            let force =
                (hold.drag[0] + (hold.drag[1] + hold.drag[2] * speed) * speed) * (speed / 0.5).min(1.0);
            load.add(back * at, back * (velocity * (-force / speed.max(1e-6))));
            if damage.is_none() && speed > hold.safe_speed {
                *damage = Some(Damage { part: skid.name, on: hit.name });
            }
        }
    }
    load
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_tool_writes() {
        let mut b = b"SSO1".to_vec();
        for n in [1u32, 1, 1, 1] {
            b.extend(n.to_le_bytes());
        }
        b.extend([0, 128, 0, 64, 40, 35, 0xe0, 0x07]); // tree
        b.extend([3, 1, 55, 0, 75, 0, 0x1f, 0x00]); // building
        for v in [0i16, 0, 8192, 0, -4096, 8192] {
            b.extend(v.to_le_bytes());
        }
        b.extend([0, 0, 0, 0, 0, 32, 0, 0, 200, 0, 250, 0]); // cable
        b.extend([0, 32, 0, 32, 44, 1, 0, 64]); // pylon
        let s = Scenery::parse(&b).unwrap();
        assert_eq!(
            s.trees,
            [Tree {
                at: [0.5, 0.25],
                height: 10.0,
                radius: 3.5,
                colour: [0, 255, 0],
                leaves: Leaves::Unknown
            }]
        );
        let house = &s.buildings[0];
        assert_eq!(house.corners, [[0.0, 0.0], [1.0, 0.0], [-0.5, 1.0]]);
        assert_eq!((house.eaves, house.ridge, house.kind), (5.5, 7.5, Kind::Hall));
        assert_eq!(s.cables, [Cable { ends: [[0.0, 0.0], [1.0, 0.0]], heights: [20.0, 25.0] }]);
        assert_eq!((s.pylons[0].height, s.pylons[0].heading), (30.0, std::f32::consts::FRAC_PI_2));
        assert!(Scenery::parse(&b[..b.len() - 1]).is_err());
    }

    #[test]
    fn touches_only_what_is_there() {
        let near = |shape: Shape, x: f64, y: f64, z: f64| {
            let at = DVec3::new(x, y, z);
            Obstacle { name: "it", shape }.touches(at - DVec3::X * 0.5, at + DVec3::X * 0.5)
        };
        let tree = Shape::Crown { middle: DVec3::new(0.0, 6.0, 0.0), radius: 3.0, half_height: 4.0 };
        assert!(near(tree.clone(), 2.0, 6.0, 0.0) && near(tree.clone(), 0.0, 9.5, 0.0));
        assert!(!near(tree.clone(), 3.5, 6.0, 0.0) && !near(tree, 2.0, 9.0, 0.0));
        // Ten metres long, six wide: the ridge runs along x.
        let corners = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
        let house = Shape::Block { corners, eaves: 4.0, ridge: 6.0 };
        assert!(near(house.clone(), 5.0, 5.8, 3.0) && !near(house.clone(), 5.0, 5.8, 1.0));
        assert!(near(house.clone(), 5.0, 3.0, 0.2) && !near(house, 5.0, 3.0, -0.2));
        let cable =
            Shape::Line { from: DVec3::new(0.0, 20.0, -50.0), to: DVec3::new(0.0, 20.0, 50.0), radius: 0.2 };
        assert!(near(cable.clone(), 0.3, 20.1, 7.0) && !near(cable, 0.3, 20.3, 7.0));
    }

    #[test]
    fn reads_what_each_tree_is() {
        let mut b = b"SSO2".to_vec();
        for n in [2u32, 0, 0, 0] {
            b.extend(n.to_le_bytes());
        }
        b.extend([0, 128, 0, 64, 40, 35, 0xe0, 0x07, 2]);
        b.extend([0, 128, 0, 192, 8, 15, 0xe0, 0x07, 3]);
        let trees = Scenery::parse(&b).unwrap().trees;
        assert_eq!(trees.iter().map(|t| t.leaves).collect::<Vec<_>>(), [Leaves::Needles, Leaves::Shrub]);
        assert_eq!((trees[1].at, trees[1].height, trees[1].radius), ([0.5, 0.75], 2.0, 1.5));
    }

    #[test]
    fn trees_look_like_the_wood_around_them() {
        let tree =
            |height, radius| Tree { at: [0.0; 2], height, radius, colour: [0; 3], leaves: Leaves::Unknown };
        let oak = tree(9.0, 4.0);
        assert_eq!(oak.outline(Wood::None, 0.1), Outline::Round);
        assert_eq!(oak.outline(Wood::Pines, 0.9), Outline::Cushion);
        assert_eq!(oak.outline(Wood::Firs, 0.9), Outline::Cone);
        // Narrow trees are cypresses only where they stand alone: in a wood, they lack room.
        assert_eq!(tree(14.0, 1.5).outline(Wood::None, 0.5), Outline::Column);
        assert_eq!(tree(14.0, 1.5).outline(Wood::Broadleaved, 0.5), Outline::Round);
        // More pines where the inventory says that there are more.
        let pines =
            |wood| (0..100).filter(|&i| oak.outline(wood, i as f32 / 100.0) == Outline::Cushion).count();
        assert!(
            0 < pines(Wood::MixedBroadleaved) && pines(Wood::MixedBroadleaved) < pines(Wood::MixedConifers)
        );
        assert!(pines(Wood::MixedConifers) < 100 && pines(Wood::Broadleaved) == 0);
        // What the images show of each tree comes first.
        let pine = Tree { leaves: Leaves::Needles, ..oak };
        assert_eq!(pine.outline(Wood::MixedBroadleaved, 0.9), Outline::Cushion);
        assert_eq!(pine.outline(Wood::Firs, 0.9), Outline::Cone);
        assert_eq!(Tree { leaves: Leaves::Broad, ..oak }.outline(Wood::Pines, 0.1), Outline::Round);
        assert_eq!(tree(2.5, 1.5).outline(Wood::None, 0.5), Outline::Bush);
    }
}
