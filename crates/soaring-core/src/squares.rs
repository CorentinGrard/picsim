//! Land in squares, as written by `tools/terrain/pack.py`. Each square is a tile of a low zoom with all that lies in it,
//! in one file for each kind of thing. Its files are only opened once somebody asks for something in it, so that a
//! country costs no more than what is flown over.

use crate::geo::TileId;
use crate::pack::Pack;
use crate::tileset::invalid;
use std::collections::HashMap;
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Relief,
    Images,
    /// Land cover, kinds of woods, roads, water and vines.
    Cover,
    /// Trees, buildings and power lines.
    Scenery,
}

const KINDS: [(Kind, &str); 4] =
    [(Kind::Relief, "relief"), (Kind::Images, "images"), (Kind::Cover, "cover"), (Kind::Scenery, "scenery")];

/// A file, opened when needed. A damaged one stays closed, and says why each time.
struct Lazy {
    path: PathBuf,
    pack: OnceLock<std::result::Result<Pack, String>>,
}

impl Lazy {
    fn get(&self) -> std::result::Result<&Pack, &String> {
        let open = || Pack::open(&self.path).map_err(|e| format!("{}: {e}", self.path.display()));
        self.pack.get_or_init(open).as_ref()
    }
}

#[derive(Default)]
struct Square {
    files: [Option<Lazy>; KINDS.len()],
    /// Lowest and highest point of each tile of relief, in the order of its file.
    heights: OnceLock<Vec<(f32, f32)>>,
}

pub struct Squares {
    all: HashMap<TileId, Square>,
    /// Zooms of the squares, the finest first.
    zooms: Vec<u32>,
}

impl Squares {
    /// Looks for files such as `9-261-186.relief.pmtiles`. Nothing is an error too.
    pub fn open(dir: &Path) -> Result<Self> {
        let mut squares = Self { all: HashMap::new(), zooms: Vec::new() };
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            let Some((id, kind)) = path.file_name().and_then(|name| name.to_str()).and_then(name) else {
                continue;
            };
            let file = Lazy { path, pack: OnceLock::new() };
            squares.all.entry(id).or_default().files[kind as usize] = Some(file);
            if !squares.zooms.contains(&id.z) {
                squares.zooms.push(id.z);
            }
        }
        squares.zooms.sort_by(|a, b| b.cmp(a));
        if squares.all.is_empty() { Err(ErrorKind::NotFound.into()) } else { Ok(squares) }
    }

    /// The tiles that no other one holds.
    pub fn roots(&self) -> Vec<TileId> {
        let held = |id: &TileId| id.parent().is_some_and(|p| self.has(Kind::Relief, p));
        let mut roots: Vec<_> = self.all.keys().filter(|id| !held(id)).copied().collect();
        roots.sort();
        roots
    }

    /// How many squares there are.
    #[allow(clippy::len_without_is_empty, reason = "land without squares is refused when it is opened")]
    pub fn len(&self) -> usize {
        self.all.len()
    }

    /// The squares around a tile, the smallest first.
    fn around(&self, id: TileId) -> impl Iterator<Item = &Square> {
        let zooms = self.zooms.iter().filter(move |zoom| **zoom <= id.z);
        zooms.filter_map(move |zoom| self.all.get(&id.up(id.z - zoom)))
    }

    /// The file that has a tile, and which one it is there.
    fn find(&self, kind: Kind, id: TileId) -> Option<(&Square, &Pack, usize)> {
        self.around(id).find_map(|square| {
            let pack = square.files[kind as usize].as_ref()?.get().ok()?;
            Some((square, pack, pack.place(id)?))
        })
    }

    pub fn has(&self, kind: Kind, id: TileId) -> bool {
        self.find(kind, id).is_some()
    }

    pub fn read(&self, kind: Kind, id: TileId) -> Result<Vec<u8>> {
        if let Some((_, pack, _)) = self.find(kind, id) {
            return pack.read(id);
        }
        // It may only be missing because its file is damaged.
        let files = self.around(id).filter_map(|square| square.files[kind as usize].as_ref());
        match files.filter_map(|file| file.get().err()).next() {
            Some(why) => Err(invalid(why)),
            None => Err(ErrorKind::NotFound.into()),
        }
    }

    pub fn height_range(&self, id: TileId) -> Option<(f32, f32)> {
        let (square, pack, place) = self.find(Kind::Relief, id)?;
        // A file without them still has its relief: any height is possible then.
        let heights = square.heights.get_or_init(|| heights(&pack.about, pack.len()).unwrap_or_default());
        Some(heights.get(place).copied().unwrap_or((0.0, 0.0)))
    }
}

/// The square and the kind of a file.
fn name(name: &str) -> Option<(TileId, Kind)> {
    let mut parts = name.strip_suffix(".pmtiles")?.split('.');
    let (square, what) = (parts.next()?, parts.next()?);
    let (kind, _) = KINDS.iter().find(|(_, name)| *name == what)?;
    let numbers: Vec<u32> = square.split('-').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let [z, x, y] = numbers[..] else { return None };
    (z <= 20 && x >> z == 0 && y >> z == 0 && parts.next().is_none()).then(|| (TileId::new(z, x, y), *kind))
}

/// The lowest and the highest point of each tile, whole metres, from the text about its file.
fn heights(about: &str, tiles: usize) -> Option<Vec<(f32, f32)>> {
    let (_, list) = about.split_once("\"heights\":[")?;
    let (list, _) = list.split_once(']')?;
    let all: Vec<f32> =
        list.split(',').map(|n| n.trim().parse::<i16>().ok().map(f32::from)).collect::<Option<_>>()?;
    let pairs: Vec<_> = all.as_chunks().0.iter().map(|&[low, high]| (low, high)).collect();
    (pairs.len() == tiles && pairs.iter().all(|(low, high)| low <= high)).then_some(pairs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_known_by_their_names() {
        let square = TileId::new(9, 261, 186);
        assert_eq!(name("9-261-186.relief.pmtiles"), Some((square, Kind::Relief)));
        assert_eq!(name("9-261-186.scenery.pmtiles"), Some((square, Kind::Scenery)));
        for other in ["9-261.relief.pmtiles", "9-600-1.relief.pmtiles", "9-1-1.notes.pmtiles", "map.xcm", ""]
        {
            assert_eq!(name(other), None, "{other}");
        }
    }

    #[test]
    fn heights_come_with_the_relief() {
        let about = r#"{"attribution":"IGN","heights":[120,480,-3,0],"name":"relief"}"#;
        assert_eq!(heights(about, 2), Some(vec![(120.0, 480.0), (-3.0, 0.0)]));
        assert_eq!(heights(about, 3), None);
        assert_eq!(heights(r#"{"heights":[5,4]}"#, 1), None);
        assert_eq!(heights("{}", 0), None);
    }
}
