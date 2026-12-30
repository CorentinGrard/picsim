//! Land in squares, as written by `tools/terrain/pack.py`. Each square is a tile of a low zoom with all that lies in it,
//! in one file for each kind of thing. Its files are only opened once somebody asks for something in it, so that a
//! country costs no more than what is flown over.
//!
//! A square that is only seen from afar may be there in a coarse form. The names of its files then have `far` in them.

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
/// The last file of a square to be written: without it, some of the others may be missing.
const ABOUT: &str = ".about.json";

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
    far: bool,
    /// Bytes of its relief, which hardly ever stay the same when it changes.
    length: u64,
    files: [Option<Lazy>; KINDS.len()],
    /// Lowest and highest point of each tile of relief, in the order of its file.
    heights: OnceLock<Vec<(f32, f32)>>,
}

pub struct Squares {
    all: HashMap<TileId, Square>,
    /// Zooms of the squares, the finest first.
    zooms: Vec<u32>,
}

/// The squares in a folder whose files are all there, by the path that their names begin with, such as `…/9-261-186` or
/// `…/9-261-186.far`.
pub fn in_folder(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if let Some(square) = path.to_str().and_then(|path| path.strip_suffix(ABOUT)) {
            found.push(square.into());
        }
    }
    found.sort();
    Ok(found)
}

impl Squares {
    /// Opens squares by the paths that `in_folder` gives. A whole one counts more than its coarse form. None at all is an
    /// error.
    pub fn open(paths: &[PathBuf]) -> Result<Self> {
        let mut squares = Self { all: HashMap::new(), zooms: Vec::new() };
        for path in paths {
            let Some((id, far)) = path.file_name().and_then(|name| name.to_str()).and_then(name) else {
                continue;
            };
            if far && squares.all.contains_key(&id) {
                continue;
            }
            let files = KINDS.map(|(_, kind)| {
                let mut whole = path.clone().into_os_string();
                whole.push(format!(".{kind}.pmtiles"));
                let path = PathBuf::from(whole);
                path.exists().then(|| Lazy { path, pack: OnceLock::new() })
            });
            let relief = files[Kind::Relief as usize].as_ref();
            let length = relief.and_then(|file| Some(file.path.metadata().ok()?.len())).unwrap_or(0);
            squares.all.insert(id, Square { far, length, files, heights: OnceLock::new() });
            if !squares.zooms.contains(&id.z) {
                squares.zooms.push(id.z);
            }
        }
        squares.zooms.sort_by(|a, b| b.cmp(a));
        if squares.all.is_empty() { Err(ErrorKind::NotFound.into()) } else { Ok(squares) }
    }

    /// What the squares are that reach into a part of the whole earth's square: which, in which form, and how long the file
    /// of their relief is. In order.
    pub fn within(&self, [(west, north), (east, south)]: [(f64, f64); 2]) -> Vec<(TileId, bool, u64)> {
        let reaches = |id: &TileId| {
            let n = (1u64 << id.z) as f64;
            let (x, y) = (id.x as f64, id.y as f64);
            x < east * n && x + 1.0 > west * n && y < south * n && y + 1.0 > north * n
        };
        let mut found: Vec<_> = self.all.iter().filter(|(id, _)| reaches(id)).collect();
        found.sort_by_key(|(id, _)| **id);
        found.into_iter().map(|(id, square)| (*id, square.far, square.length)).collect()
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

/// The square that a name is of, such as `9-261-186`, and whether it is the coarse form.
pub fn name(name: &str) -> Option<(TileId, bool)> {
    let square = name.strip_suffix(".far");
    let numbers: Vec<u32> =
        square.unwrap_or(name).split('-').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let [z, x, y] = numbers[..] else { return None };
    (z <= 20 && x >> z == 0 && y >> z == 0).then(|| (TileId::new(z, x, y), square.is_some()))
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
    fn squares_are_known_by_their_names() {
        let square = TileId::new(9, 261, 186);
        assert_eq!(name("9-261-186"), Some((square, false)));
        assert_eq!(name("9-261-186.far"), Some((square, true)));
        for other in ["9-261", "9-600-1", "9-1-1.near", "9-1-1-1", "far", "40-1-1", ""] {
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
