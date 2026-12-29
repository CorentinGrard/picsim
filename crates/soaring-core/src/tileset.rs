//! Terrain tiles on disk, as written by `tools/terrain/terrain.py`.

use crate::geo::{Geodetic, TileId};
use crate::landmarks::Landmarks;
use crate::scenery::Scenery;
use crate::ways::{WAYS_ZOOM, Ways};
use std::collections::HashMap;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

fn invalid(what: &str) -> Error {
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

/// The list of available tiles. Tiles themselves are read on demand.
pub struct Tileset {
    dir: PathBuf,
    /// Lowest and highest point of each tile.
    tiles: HashMap<TileId, (f32, f32)>,
    roots: Vec<TileId>,
    pub landmarks: Landmarks,
}

impl Tileset {
    pub fn open(dir: &Path) -> Result<Self> {
        let index = std::fs::read(dir.join("index.bin"))?;
        let mut tiles = Self::from_index(dir.to_path_buf(), &index)?;
        if let Ok(text) = std::fs::read_to_string(dir.join("landmarks.csv")) {
            tiles.landmarks = Landmarks::parse(&text);
        }
        Ok(tiles)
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
        Ok(Self { dir, tiles, roots, landmarks: Landmarks::default() })
    }

    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    pub fn roots(&self) -> &[TileId] {
        &self.roots
    }

    pub fn height_range(&self, id: TileId) -> Option<(f32, f32)> {
        self.tiles.get(&id).copied()
    }

    /// Children, if the tile can be replaced by all four of them.
    pub fn children(&self, id: TileId) -> Option<[TileId; 4]> {
        let children = id.children();
        children.iter().all(|c| self.tiles.contains_key(c)).then_some(children)
    }

    /// Land cover: `LAND_PIXELS` rows of as many WorldCover classes, from the north-west corner.
    pub fn read_land(&self, x: u32, y: u32) -> Result<Vec<u8>> {
        let path = self.dir.join(format!("land/{LAND_ZOOM}/{x}/{y}.land"));
        let land = std::fs::read(path)?;
        if land.len() == LAND_PIXELS * LAND_PIXELS { Ok(land) } else { Err(invalid("damaged land cover")) }
    }

    /// What woods are made of: `WOOD_PIXELS` rows of as many numbers for `Wood::of`. `None` where no forest inventory
    /// was added to the terrain.
    pub fn read_woods(&self, x: u32, y: u32) -> Result<Option<Vec<u8>>> {
        let path = self.dir.join(format!("woods/{LAND_ZOOM}/{x}/{y}.woods"));
        match std::fs::read(path) {
            Ok(woods) if woods.len() == WOOD_PIXELS * WOOD_PIXELS => Ok(Some(woods)),
            Ok(_) => Err(invalid("damaged map of woods")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Roads, water and vineyards. `None` where there are none, or where they were not added to the terrain.
    pub fn read_ways(&self, x: u32, y: u32) -> Result<Option<Ways>> {
        match std::fs::read(self.dir.join(format!("ways/{WAYS_ZOOM}/{x}/{y}.ways"))) {
            Ok(bytes) => Ways::parse(&bytes).map(Some),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Trees, buildings and power lines. Nothing where there is no file.
    pub fn read_scenery(&self, id: TileId) -> Result<Scenery> {
        let path = self.dir.join(format!("scenery/{}/{}/{}.scenery", id.z, id.x, id.y));
        let mut scenery = match std::fs::read(path) {
            Ok(bytes) => Scenery::parse(&bytes)?,
            Err(e) if e.kind() == ErrorKind::NotFound => Scenery::default(),
            Err(e) => return Err(e),
        };
        self.landmarks.add_to(id, &mut scenery);
        Ok(scenery)
    }

    pub fn read(&self, id: TileId) -> Result<Tile> {
        let path = self.dir.join(id.z.to_string()).join(id.x.to_string()).join(format!("{}.tile", id.y));
        let tile = Tile::parse(&std::fs::read(path)?)?;
        if tile.id != id { Err(invalid("tile in the wrong place")) } else { Ok(tile) }
    }
}

pub struct Tile {
    pub id: TileId,
    pub relief: Relief,
    pub jpeg: Vec<u8>,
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
        Ok(Self { id, relief: Relief { grid, heights }, jpeg: b[relief_end..].to_vec() })
    }
}

/// Heights on a square grid, rows from north to south, edges included.
#[derive(Clone)]
pub struct Relief {
    pub grid: usize,
    pub heights: Vec<f32>,
}

impl Relief {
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
