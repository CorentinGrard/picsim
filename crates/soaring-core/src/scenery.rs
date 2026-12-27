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
    Church,
    /// Castles, towers and the like.
    Castle,
    /// Garages, huts and shelters.
    Shed,
}

/// What walls are made of. Rendered ones show nothing of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walls {
    Rendered,
    Stone,
    Concrete,
    Brick,
    Wood,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    Tiles,
    Slate,
    Sheet,
    /// Gravel or concrete, on flat roofs.
    Gravel,
}

/// One side of a building seen from above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Wall,
    /// Where it was cut into parts: only what is above the roof of the other part shows.
    Cut,
    /// Below the roof of the other part everywhere.
    Hidden,
}

/// A building, or a part of one that has a simple roof.
#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    /// Seen from above, one after the other, and what is between each and the next.
    pub corners: Vec<[f32; 2]>,
    pub sides: Vec<Side>,
    /// The roof is the lowest of these planes: one when it is flat or leans, two for a gable, up to four when it slopes
    /// at its ends too. Each is its height at the middle, above the ground there, then what it gains across the
    /// tile eastwards and southwards, metres.
    pub planes: Vec<[f32; 3]>,
    pub kind: Kind,
    pub walls: Walls,
    pub cover: Cover,
    /// 0 when not known.
    pub storeys: u8,
    /// The same for all parts of a building, and any number.
    pub look: u8,
    /// Of the roof, as photographed, if it were level.
    pub colour: [u8; 3],
    /// How far the roof is on the aerial image from where it stands, metres eastwards and southwards.
    pub shift: [f32; 2],
    /// For each plane, what to multiply the light of the image with, to take away the sunshine of that day.
    pub gains: Vec<f32>,
}

impl Building {
    /// Where the ground counts for its height.
    pub fn middle(&self) -> [f32; 2] {
        let n = self.corners.len().max(1) as f32;
        let sum = self.corners.iter().fold([0.0; 2], |s, c| [s[0] + c[0], s[1] + c[1]]);
        [sum[0] / n, sum[1] / n]
    }

    /// Height of the roof there, above the ground at the middle.
    pub fn height(&self, at: [f32; 2]) -> f32 {
        let from = self.middle();
        let plane = |p: &[f32; 3]| p[0] + p[1] * (at[0] - from[0]) + p[2] * (at[1] - from[1]);
        self.planes.iter().map(plane).fold(f32::MAX, f32::min)
    }

    /// Between its edge and its ridge.
    pub fn mean_height(&self) -> f32 {
        let edge: f32 = self.corners.iter().map(|c| self.height(*c)).sum();
        (edge / self.corners.len().max(1) as f32 + self.height(self.middle())) / 2.0
    }

    /// The planes of its roof in metres: the height of each at zero, and what it gains per metre eastwards and
    /// southwards. `middle` is where the middle of the building is, and `ground` its height there; `width` that of
    /// the tile.
    pub fn roof(&self, middle: [f64; 2], ground: f64, width: f64) -> Vec<[f64; 3]> {
        let plane = |p: &[f32; 3]| {
            let (east, south) = (p[1] as f64 / width, p[2] as f64 / width);
            [ground + p[0] as f64 - east * middle[0] - south * middle[1], east, south]
        };
        self.planes.iter().map(plane).collect()
    }

    /// From the two heights that the first files had. With four corners the ridge runs along the first side.
    fn with_ridge(corners: Vec<[f32; 2]>, eaves: f32, ridge: f32, kind: Kind, colour: [u8; 3]) -> Self {
        let mut b = Self {
            sides: vec![Side::Wall; corners.len()],
            planes: vec![[eaves, 0.0, 0.0]],
            walls: Walls::Rendered,
            cover: if kind == Kind::House { Cover::Tiles } else { Cover::Sheet },
            storeys: 0,
            look: corners.first().map_or(0, |c| (c[0] * 57344.0 + c[1] * 8192.0) as i32 as u8),
            corners,
            kind,
            colour,
            shift: [0.0; 2],
            gains: vec![1.0; 2],
        };
        if let [a, end, _, d] = b.corners[..]
            && ridge > eaves + 0.2
        {
            // How far a point is from the first side, as a part of the width.
            let along = [end[0] - a[0], end[1] - a[1]];
            let far = |p: [f32; 2]| (p[0] - a[0]) * along[1] - (p[1] - a[1]) * along[0];
            let width = far(d);
            if width != 0.0 {
                let rise = 2.0 * (ridge - eaves);
                let gain = [rise * along[1] / width, -rise * along[0] / width];
                let middle = far(b.middle()) / width;
                b.planes = vec![
                    [eaves + rise * middle, gain[0], gain[1]],
                    [eaves + rise * (1.0 - middle), -gain[0], -gain[1]],
                ];
            }
        }
        b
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

    fn signed(&mut self) -> Result<f32> {
        Ok(i16::from_le_bytes(self.take()?) as f32)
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

    fn kind(&mut self) -> Result<Kind> {
        Ok(match self.byte()? {
            0 => Kind::House,
            1 => Kind::Hall,
            2 => Kind::Greenhouse,
            3 => Kind::Church,
            4 => Kind::Castle,
            _ => Kind::Shed,
        })
    }

    fn old_building(&mut self) -> Result<Building> {
        let (corners, kind) = (self.byte()? as usize, self.kind()?);
        let (eaves, ridge, colour) = (self.metres()?, self.metres()?, self.colour()?);
        Ok(Building::with_ridge(self.many(corners, Self::place)?, eaves, ridge, kind, colour))
    }

    fn building(&mut self) -> Result<Building> {
        let (corners, planes, kind) = (self.byte()? as usize, self.byte()? as usize, self.kind()?);
        let walls = match self.byte()? {
            1 | 2 => Walls::Stone,
            3 => Walls::Concrete,
            4 => Walls::Brick,
            6 => Walls::Wood,
            _ => Walls::Rendered,
        };
        let cover = match self.byte()? {
            1 => Cover::Tiles,
            2 => Cover::Slate,
            3 => Cover::Sheet,
            _ => Cover::Gravel,
        };
        let (storeys, look, colour) = (self.byte()?, self.byte()?, self.colour()?);
        let shift = self.take::<2>()?.map(|v| v as i8 as f32 / 10.0);
        let planes = self.many(planes, |r| {
            let [height, east, south] = [r.signed()?, r.signed()?, r.signed()?];
            Ok(([height / 100.0, east / 16.0, south / 16.0], r.byte()? as f32 / 64.0))
        })?;
        let (planes, gains) = planes.into_iter().unzip();
        // Two bits each.
        let sides = self.many(corners.div_ceil(4), Self::byte)?;
        let side = |i: usize| match sides[i / 4] >> (i % 4 * 2) & 3 {
            0 => Side::Wall,
            1 => Side::Cut,
            _ => Side::Hidden,
        };
        let sides = (0..corners).map(side).collect();
        let corners = self.many(corners, Self::place)?;
        Ok(Building { corners, sides, planes, kind, walls, cover, storeys, look, colour, shift, gains })
    }

    fn many<T>(&mut self, count: usize, read: impl Fn(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        (0..count).map(|_| read(self)).collect()
    }
}

impl Scenery {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let mut r = Reader(bytes);
        let new = match &r.take::<4>()? {
            b"SSO1" => false,
            b"SSO3" => true,
            _ => return Err(Error::new(ErrorKind::InvalidData, "not a scenery file")),
        };
        let counts = [r.count()?, r.count()?, r.count()?, r.count()?];
        Ok(Self {
            trees: r.many(counts[0], |r| {
                let at = [r.short()? as f32 / 65536.0, r.short()? as f32 / 65536.0];
                let (height, radius) = (r.byte()? as f32 / 4.0, r.byte()? as f32 / 10.0);
                let colour = r.colour()?;
                let leaves = match if new { r.byte()? } else { 0 } {
                    1 => Leaves::Broad,
                    2 => Leaves::Needles,
                    3 => Leaves::Shrub,
                    _ => Leaves::Unknown,
                };
                Ok(Tree { at, height, radius, colour, leaves })
            })?,
            buildings: r.many(counts[1], if new { Reader::building } else { Reader::old_building })?,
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
    /// Everything between the ground and a roof. `corners` are east and south. The roof is the lowest of `planes`: the
    /// height of each at zero, and what it gains per metre eastwards and southwards.
    Block { corners: Vec<[f64; 2]>, planes: Vec<[f64; 3]> },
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
            Shape::Block { corners, planes } => {
                planes.iter().all(|p| at.y < p[0] + p[1] * at.x + p[2] * at.z)
                    && inside(corners, [at.x, at.z])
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
        assert_eq!((house.height([0.1, 0.1]), house.kind), (5.5, Kind::Hall));
        assert_eq!(s.cables, [Cable { ends: [[0.0, 0.0], [1.0, 0.0]], heights: [20.0, 25.0] }]);
        assert_eq!((s.pylons[0].height, s.pylons[0].heading), (30.0, std::f32::consts::FRAC_PI_2));
        assert!(Scenery::parse(&b[..b.len() - 1]).is_err());
    }

    #[test]
    fn reads_parts_of_buildings() {
        let mut b = b"SSO3".to_vec();
        for n in [0u32, 1, 0, 0] {
            b.extend(n.to_le_bytes());
        }
        // A church of stone under two slopes of slate, cut on one side.
        b.extend([4, 2, 3, 1, 2, 1, 77, 0x1f, 0x00, 12, 0xfb]);
        for (plane, gain) in [([600i16, 0, 160], 64), ([700, 0, -160], 96)] {
            b.extend(plane.iter().flat_map(|v| v.to_le_bytes()));
            b.push(gain);
        }
        b.push(0b1000_0100);
        for v in [0i16, 0, 4096, 0, 4096, 2048, 0, 2048] {
            b.extend(v.to_le_bytes());
        }
        let church = &Scenery::parse(&b).unwrap().buildings[0];
        assert_eq!((church.kind, church.walls, church.cover), (Kind::Church, Walls::Stone, Cover::Slate));
        assert_eq!(church.sides, [Side::Wall, Side::Cut, Side::Wall, Side::Hidden]);
        assert_eq!((church.look, church.storeys, church.corners[2]), (77, 1, [0.5, 0.25]));
        assert_eq!((church.shift, &church.gains[..]), ([1.2, -0.5], &[1.0, 1.5][..]));
        assert_eq!([0.0, 0.125, 0.25].map(|south| church.height([0.3, south])), [4.75, 6.0, 5.75]);
        // The same in metres, on a hill of 100 m, from a point that is not on the tile.
        let roof = church.roof([-20.0, 30.0], 100.0, 400.0);
        let at = |south: f64| roof.iter().map(|p| p[0] + p[1] * 5.0 + p[2] * south).fold(f64::MAX, f64::min);
        assert!((at(30.0) - 106.0).abs() < 1e-6 && (at(80.0) - 105.75).abs() < 1e-6);
        assert!(Scenery::parse(&b[..b.len() - 1]).is_err());
    }

    #[test]
    fn first_files_had_a_ridge_along_the_first_side() {
        let corners = vec![[0.1, 0.1], [0.3, 0.1], [0.3, 0.2], [0.1, 0.2]];
        for turned in 0..4 {
            let mut corners = corners.clone();
            corners.rotate_left(turned);
            let along = turned % 2 == 0;
            let b = Building::with_ridge(corners, 4.0, 6.0, Kind::House, [0; 3]);
            let near =
                |at: [f32; 2], height: f32| assert!((b.height(at) - height).abs() < 1e-4, "{turned} {at:?}");
            near([0.2, 0.15], 6.0);
            near([0.1, 0.15], if along { 6.0 } else { 4.0 });
            near([0.2, 0.1], if along { 4.0 } else { 6.0 });
        }
        assert_eq!(Building::with_ridge(corners, 4.0, 4.0, Kind::House, [0; 3]).planes.len(), 1);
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
        // 4 m high at its edges and 6 m at its ridge.
        let house = Shape::Block { corners, planes: vec![[4.0, 0.0, 2.0 / 3.0], [8.0, 0.0, -2.0 / 3.0]] };
        assert!(near(house.clone(), 5.0, 5.8, 3.0) && !near(house.clone(), 5.0, 5.8, 1.0));
        assert!(near(house.clone(), 5.0, 3.0, 0.2) && !near(house, 5.0, 3.0, -0.2));
        let cable =
            Shape::Line { from: DVec3::new(0.0, 20.0, -50.0), to: DVec3::new(0.0, 20.0, 50.0), radius: 0.2 };
        assert!(near(cable.clone(), 0.3, 20.1, 7.0) && !near(cable, 0.3, 20.3, 7.0));
    }

    #[test]
    fn reads_what_each_tree_is() {
        let mut b = b"SSO3".to_vec();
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
