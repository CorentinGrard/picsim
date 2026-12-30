//! Terrain tiles on disk: either in squares, as written by `tools/terrain/pack.py`, or each in a file of its own, as
//! written by `tools/terrain/terrain.py`.

use crate::finer::{Finer, There};
use crate::geo::{EQUATOR, Geodetic, TileId, square};
use crate::landmarks::Landmarks;
use crate::scenery::Scenery;
use crate::squares::{self, Kind, Squares};
use crate::ways::{WAYS_ZOOM, Ways};
use std::collections::HashMap;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn invalid(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what)
}

fn u32_at(b: &[u8], at: usize) -> Result<u32> {
    let bytes = b.get(at..at + 4).ok_or_else(|| invalid("file too short"))?;
    Ok(u32::from_le_bytes(bytes.try_into().unwrap()))
}

pub const LAND_ZOOM: u32 = 12;
pub const LAND_PIXELS: usize = 256;
/// The maps of woods cover as much.
pub const WOOD_PIXELS: usize = 512;
/// Heights on earth, metres, and the most detailed tiles that a map has.
const LOWEST: f32 = -1000.0;
const HIGHEST: f32 = 10_000.0;
const DEEPEST: u32 = 24;
/// Image pixels along one side of a tile.
pub const TILE_PIXELS: usize = 512;
/// Down to this zoom, ground whose relief ends is still cut into smaller tiles, because the triangles of a tile only
/// reach every second point of its relief.
const CUT_TO: u32 = 16;
/// Finer images are only wanted where those on the disk reach this zoom: 1.7 m per pixel in France. Elsewhere, services
/// have nothing finer either, although some send it blown up.
const SHARP: u32 = 15;

enum Store {
    /// Each tile in a file of its own, with the lowest and highest point of each.
    Folder {
        dir: PathBuf,
        tiles: HashMap<TileId, (f32, f32)>,
    },
    Squares(Squares),
}

/// The list of available tiles. Tiles themselves are read on demand.
pub struct Tileset {
    store: Store,
    roots: Vec<TileId>,
    pub landmarks: Landmarks,
    /// Images from a service, where those of the squares are coarser.
    finer: Option<Arc<Finer>>,
}

impl Tileset {
    /// Everything in a folder.
    pub fn open(dir: &Path) -> Result<Self> {
        match std::fs::read(dir.join("index.bin")) {
            Ok(index) => {
                let tiles = Self::from_index(dir.to_path_buf(), &index)?;
                Ok(tiles.with_landmarks([dir.join("landmarks.csv")]))
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Self::of_squares(&squares::in_folder(dir)?),
            Err(e) => Err(e),
        }
    }

    /// Some squares, by the paths that `squares::in_folder` gives.
    pub fn of_squares(paths: &[PathBuf]) -> Result<Self> {
        let squares = Squares::open(paths)?;
        let roots = squares.roots();
        let texts = paths.iter().map(|path| {
            let mut whole = path.clone().into_os_string();
            whole.push(".landmarks.csv");
            PathBuf::from(whole)
        });
        let tiles =
            Self { store: Store::Squares(squares), roots, landmarks: Landmarks::default(), finer: None };
        Ok(tiles.with_landmarks(texts))
    }

    /// Also shows these images, which are finer than those of the squares. Land that is not in squares stays as it is.
    pub fn with_finer(mut self, finer: Arc<Finer>) -> Self {
        self.finer = matches!(self.store, Store::Squares(_)).then_some(finer);
        self
    }

    fn with_landmarks(mut self, files: impl IntoIterator<Item = PathBuf>) -> Self {
        let texts: Vec<String> =
            files.into_iter().filter_map(|path| std::fs::read_to_string(path).ok()).collect();
        self.landmarks = Landmarks::parse(&texts.join("\n"));
        self
    }

    pub fn from_index(dir: PathBuf, index: &[u8]) -> Result<Self> {
        if index.get(..4) != Some(b"SSI1") {
            return Err(invalid("not a terrain index"));
        }
        let count = u32_at(index, 4)? as usize;
        let mut tiles = HashMap::with_capacity(count.min(index.len() / 20));
        for i in 0..count {
            let at = 8 + i * 20;
            let id = TileId::new(u32_at(index, at)?, u32_at(index, at + 4)?, u32_at(index, at + 8)?);
            let range = (f32::from_bits(u32_at(index, at + 12)?), f32::from_bits(u32_at(index, at + 16)?));
            let on_earth = id.z <= DEEPEST && id.x >> id.z == 0 && id.y >> id.z == 0;
            if !(on_earth && LOWEST < range.0 && range.0 <= range.1 && range.1 < HIGHEST) {
                return Err(invalid("damaged terrain index"));
            }
            tiles.insert(id, range);
        }
        let mut roots: Vec<_> =
            tiles.keys().copied().filter(|t| t.parent().is_none_or(|p| !tiles.contains_key(&p))).collect();
        roots.sort();
        Ok(Self { store: Store::Folder { dir, tiles }, roots, landmarks: Landmarks::default(), finer: None })
    }

    /// Tells the land within so many metres of a place from any other, and from what it was before some of it was
    /// downloaded.
    pub fn signature(&self, place: Geodetic, metres: f64) -> String {
        let (x, y) = square(place.lat, place.lon);
        let far = metres / (EQUATOR * place.lat.cos());
        match &self.store {
            Store::Folder { tiles, .. } => format!("{} tiles", tiles.len()),
            Store::Squares(squares) => {
                format!("{:?}", squares.within([(x - far, y - far), (x + far, y + far)]))
            }
        }
    }

    /// How many tiles or squares there are.
    pub fn len(&self) -> usize {
        match &self.store {
            Store::Folder { tiles, .. } => tiles.len(),
            Store::Squares(squares) => squares.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn roots(&self) -> &[TileId] {
        &self.roots
    }

    /// Lowest and highest point of a tile that has a relief of its own.
    pub fn height_range(&self, id: TileId) -> Option<(f32, f32)> {
        match &self.store {
            Store::Folder { tiles, .. } => tiles.get(&id).copied(),
            Store::Squares(squares) => squares.height_range(id),
        }
    }

    /// The same, or that of the smallest tile around it.
    pub fn heights_around(&self, id: TileId) -> Option<(f32, f32)> {
        std::iter::successors(Some(id), |t| t.parent()).find_map(|t| self.height_range(t))
    }

    /// Whether the image of a tile came from a service.
    pub fn has_finer(&self, id: TileId) -> bool {
        self.finer.as_ref().is_some_and(|finer| finer.has(id) == There::Yes)
    }

    /// Whether to ask a service for the image of a tile, because only coarser ones are there.
    pub fn wants(&self, id: TileId) -> bool {
        id.z > SHARP
            && self.finer.as_ref().is_some_and(|finer| finer.wants(id))
            && self.has_image(id.up(id.z - SHARP))
            && !self.has_image(id)
    }

    /// The image of a tile that came from a service is of no use.
    pub fn give_up(&self, id: TileId) {
        if let Some(finer) = &self.finer {
            finer.give_up(id);
        }
    }

    /// Whether these tiles show more than the one around them thanks to a service. Not before all have come that will.
    fn are_finer(&self, tiles: [TileId; 4]) -> bool {
        let Some(finer) = self.finer.as_ref().filter(|_| tiles[0].z > SHARP) else { return false };
        let there = tiles.map(|id| finer.has(id));
        there.contains(&There::Yes) && there.iter().all(|t| matches!(t, There::Yes | There::Never))
    }

    /// Whether a tile has an image of its own on the disk, for good.
    pub fn has_image(&self, id: TileId) -> bool {
        match &self.store {
            Store::Folder { tiles, .. } => tiles.contains_key(&id),
            Store::Squares(squares) => squares.has(Kind::Images, id),
        }
    }

    /// Zoom of the finest image of a position on the Web Mercator square (see `geo::square`), if there is one.
    pub fn finest_image(&self, (x, y): (f64, f64)) -> Option<u32> {
        (0..=DEEPEST).rev().find(|z| {
            let n = (1u64 << z) as f64;
            self.has_image(TileId::new(*z, (x * n) as u32, (y * n) as u32))
        })
    }

    /// Whether anybody looked for trees and buildings there.
    pub fn has_scenery(&self, id: TileId) -> bool {
        match &self.store {
            Store::Folder { tiles, .. } => tiles.contains_key(&id),
            Store::Squares(squares) => squares.has(Kind::Scenery, id) || self.landmarks.are_in(id),
        }
    }

    /// Children, if the tile can be replaced by all four of them. In squares, one that shows more is enough: the others
    /// show a part of what is around them.
    pub fn children(&self, id: TileId) -> Option<[TileId; 4]> {
        let children = id.children();
        let better = match &self.store {
            Store::Folder { tiles, .. } => children.iter().all(|c| tiles.contains_key(c)),
            Store::Squares(squares) => {
                let has = |id| squares.has(Kind::Relief, id) || squares.has(Kind::Images, id);
                children.into_iter().any(has)
                    || id.z < CUT_TO && squares.has(Kind::Relief, id)
                    || self.are_finer(children)
            }
        };
        better.then_some(children)
    }

    /// Reads one of the files beside the tiles, if there is one.
    fn beside(&self, dir: &Path, kind: &str, id: TileId) -> Result<Option<Vec<u8>>> {
        match std::fs::read(dir.join(format!("{kind}/{}/{}/{}.{kind}", id.z, id.x, id.y))) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// What covers the ground: land, woods or ways.
    fn read_cover(&self, which: usize, x: u32, y: u32) -> Result<Option<Vec<u8>>> {
        let id = TileId::new(LAND_ZOOM, x, y);
        match &self.store {
            Store::Folder { dir, .. } => self.beside(dir, ["land", "woods", "ways"][which], id),
            Store::Squares(squares) => match squares.read(Kind::Cover, id) {
                Ok(all) => third(&all, which),
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e),
            },
        }
    }

    /// Land cover: `LAND_PIXELS` rows of as many WorldCover classes, from the north-west corner.
    pub fn read_land(&self, x: u32, y: u32) -> Result<Vec<u8>> {
        let land = self.read_cover(0, x, y)?.ok_or(ErrorKind::NotFound)?;
        if land.len() == LAND_PIXELS * LAND_PIXELS { Ok(land) } else { Err(invalid("damaged land cover")) }
    }

    /// What woods are made of: `WOOD_PIXELS` rows of as many numbers for `Wood::of`. `None` where no forest inventory
    /// was added to the terrain.
    pub fn read_woods(&self, x: u32, y: u32) -> Result<Option<Vec<u8>>> {
        match self.read_cover(1, x, y)? {
            Some(woods) if woods.len() != WOOD_PIXELS * WOOD_PIXELS => Err(invalid("damaged map of woods")),
            woods => Ok(woods),
        }
    }

    /// Roads, water and vineyards. `None` where there are none, or where they were not added to the terrain.
    pub fn read_ways(&self, x: u32, y: u32) -> Result<Option<Ways>> {
        const { assert!(WAYS_ZOOM == LAND_ZOOM) };
        self.read_cover(2, x, y)?.map(|bytes| Ways::parse(&bytes)).transpose()
    }

    /// Trees, buildings and power lines. Nothing where there is no file.
    pub fn read_scenery(&self, id: TileId) -> Result<Scenery> {
        let bytes = match &self.store {
            Store::Folder { dir, .. } => self.beside(dir, "scenery", id)?,
            Store::Squares(squares) => match squares.read(Kind::Scenery, id) {
                Err(e) if e.kind() == ErrorKind::NotFound => None,
                bytes => Some(bytes?),
            },
        };
        let mut scenery = bytes.map(|bytes| Scenery::parse(&bytes)).transpose()?.unwrap_or_default();
        self.landmarks.add_to(id, &mut scenery);
        Ok(scenery)
    }

    /// The relief of a tile that has its own.
    pub fn relief(&self, id: TileId) -> Result<Relief> {
        match &self.store {
            Store::Folder { .. } => Ok(self.read(id)?.relief),
            Store::Squares(squares) => Relief::parse(&squares.read(Kind::Relief, id)?),
        }
    }

    /// What it takes to draw a tile. In squares, what it lacks comes from the smallest tile around it that has it.
    pub fn read(&self, id: TileId) -> Result<Tile> {
        let squares = match &self.store {
            Store::Folder { dir, .. } => {
                let path = dir.join(id.z.to_string()).join(id.x.to_string()).join(format!("{}.tile", id.y));
                let tile = Tile::parse(&std::fs::read(path)?)?;
                return if tile.id != id { Err(invalid("tile in the wrong place")) } else { Ok(tile) };
            }
            Store::Squares(squares) => squares,
        };
        let relief_of = around(squares, Kind::Relief, id);
        let mut relief = self.relief(relief_of)?;
        if relief_of != id {
            relief = relief.part(id.part_of(relief_of));
        }
        let (image, image_of) = match self.finer_image(id) {
            Some(found) => found,
            None => self.image_on_disk(id)?,
        };
        Ok(Tile { id, relief, image, image_of })
    }

    /// The image of a tile, or of the smallest one around it, from a service if that is finer than what the squares have.
    fn finer_image(&self, id: TileId) -> Option<(Vec<u8>, TileId)> {
        let finer = self.finer.as_ref()?;
        let around = std::iter::successors(Some(id), |t| t.parent()).take_while(|t| t.z > SHARP);
        around.take_while(|t| !self.has_image(*t)).find_map(|t| Some((finer.read(t).ok()?, t)))
    }

    /// The image of a tile, or of the smallest one around it, without those from a service.
    pub fn image_on_disk(&self, id: TileId) -> Result<(Vec<u8>, TileId)> {
        match &self.store {
            Store::Folder { .. } => Ok((self.read(id)?.image, id)),
            Store::Squares(squares) => {
                let image_of = around(squares, Kind::Images, id);
                Ok((squares.read(Kind::Images, image_of)?, image_of))
            }
        }
    }
}

/// The smallest tile around one, or itself, that has something of a kind.
fn around(squares: &Squares, kind: Kind, id: TileId) -> TileId {
    let found = std::iter::successors(Some(id), |t| t.parent()).find(|t| squares.has(kind, *t));
    // Nobody has it, or the file is damaged: reading it tells.
    found.unwrap_or(id)
}

/// One of three parts, each after its length. An empty one means that there is none.
fn third(mut all: &[u8], which: usize) -> Result<Option<Vec<u8>>> {
    for i in 0..3 {
        let length = u32_at(all, 0)? as usize;
        let part = all
            .get(4..4usize.saturating_add(length))
            .ok_or_else(|| invalid("cover of the ground too short"))?;
        if i == which {
            return Ok((!part.is_empty()).then(|| part.to_vec()));
        }
        all = &all[4 + length..];
    }
    Ok(None)
}

pub struct Tile {
    pub id: TileId,
    pub relief: Relief,
    /// JPEG or WebP.
    pub image: Vec<u8>,
    /// The tile that the image shows: this one, or one around it.
    pub image_of: TileId,
}

impl Tile {
    pub fn parse(b: &[u8]) -> Result<Self> {
        const HEAD: usize = 24;
        if b.len() < HEAD || &b[..4] != b"SST1" {
            return Err(invalid("not a terrain tile"));
        }
        let (z, shift) = (b[4] as u32, b[5]);
        let grid = u16::from_le_bytes([b[6], b[7]]) as usize;
        let base = u32_at(b, 8)? as i32 as f64 / 32.0;
        let id = TileId::new(z, u32_at(b, 12)?, u32_at(b, 16)?);
        let jpeg_len = u32_at(b, 20)? as usize;
        let relief_end = HEAD + grid * grid * 2;
        if grid < 2 || shift > 5 || b.len() != relief_end + jpeg_len {
            return Err(invalid("damaged terrain tile"));
        }
        let step = 1.0 / (1u32 << shift) as f64;
        let heights = b[HEAD..relief_end]
            .as_chunks()
            .0
            .iter()
            .map(|&c| (base + u16::from_le_bytes(c) as f64 * step) as f32)
            .collect();
        Ok(Self { id, relief: Relief { grid, heights }, image: b[relief_end..].to_vec(), image_of: id })
    }
}

/// Heights on a square grid, rows from north to south, edges included.
#[derive(Clone)]
pub struct Relief {
    pub grid: usize,
    pub heights: Vec<f32>,
}

impl Relief {
    /// From a file of a square. Of each height, it only holds how far it is from what its neighbours in the north and
    /// in the west make expect, which packs well.
    pub fn parse(b: &[u8]) -> Result<Self> {
        const HEAD: usize = 12;
        if b.len() < HEAD || &b[..4] != b"SSR1" {
            return Err(invalid("not a relief"));
        }
        let (shift, grid) = (b[4], u16::from_le_bytes([b[6], b[7]]) as usize);
        let count = grid * grid;
        if grid < 2 || shift > 5 || b.len() != HEAD + 2 * count {
            return Err(invalid("damaged relief"));
        }
        // The lower half of all numbers, then the upper one.
        let (low, high) = b[HEAD..].split_at(count);
        let mut whole = vec![0i32; count];
        for i in 0..count {
            let folded = u16::from_le_bytes([low[i], high[i]]) as i32;
            let more = (folded >> 1) ^ -(folded & 1);
            let (row, col) = (i / grid, i % grid);
            let expected = match (row, col) {
                (0, 0) => u32_at(b, 8)? as i32,
                (0, _) => whole[i - 1],
                (_, 0) => whole[i - grid],
                _ => whole[i - 1].wrapping_add(whole[i - grid]).wrapping_sub(whole[i - grid - 1]),
            };
            whole[i] = expected.wrapping_add(more);
        }
        let step = 1.0 / (1u32 << shift) as f64;
        let heights: Vec<f32> = whole.into_iter().map(|h| (h as f64 * step) as f32).collect();
        if heights.iter().all(|h| (LOWEST..HIGHEST).contains(h)) {
            Ok(Self { grid, heights })
        } else {
            Err(invalid("damaged relief"))
        }
    }

    /// The relief of a smaller tile inside: where it starts and how wide it is, as parts of this one.
    pub fn part(&self, ([left, top], wide): ([f64; 2], f64)) -> Self {
        let along = |i: usize| i as f64 / (self.grid - 1) as f64 * wide;
        let points = (0..self.grid * self.grid).map(|i| (along(i % self.grid), along(i / self.grid)));
        Self {
            grid: self.grid,
            heights: points.map(|(u, v)| self.sample(left + u, top + v) as f32).collect(),
        }
    }

    pub fn at(&self, col: usize, row: usize) -> f32 {
        self.heights[row * self.grid + col]
    }

    /// Height at a fraction of the tile, interpolated between samples.
    pub fn sample(&self, u: f64, v: f64) -> f64 {
        let n = (self.grid - 1) as f64;
        let (x, y) = (u.clamp(0.0, 1.0) * n, v.clamp(0.0, 1.0) * n);
        let (c, r) = ((x as usize).min(self.grid - 2), (y as usize).min(self.grid - 2));
        let (fx, fy) = (x - c as f64, y - r as f64);
        let h = |c, r| self.at(c, r) as f64;
        let north = h(c, r) * (1.0 - fx) + h(c + 1, r) * fx;
        let south = h(c, r + 1) * (1.0 - fx) + h(c + 1, r + 1) * fx;
        north * (1.0 - fy) + south * fy
    }

    pub fn sample_at(&self, id: TileId, g: Geodetic) -> f64 {
        let (u, v) = id.fraction(g.lat, g.lon);
        self.sample(u, v)
    }
}
