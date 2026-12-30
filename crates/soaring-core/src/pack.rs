//! One file with many tiles, in the open form of [PMTiles 3](https://github.com/protomaps/PMTiles): a head, lists of
//! where each tile is, some text about them, and the tiles.

use crate::geo::TileId;
use flate2::read::GzDecoder;
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const HEAD: usize = 127;
/// Anything beyond these is a mistake: bytes of a list or of a tile, tiles in a file, and lists within lists.
const LARGEST: u64 = 1 << 26;
const MOST: u64 = 1 << 22;
const DEEPEST: u32 = 3;

fn invalid(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what)
}

/// Tiles that follow each other and are the same, mostly just one.
struct Run {
    /// Number of the first, see `number`.
    first: u64,
    tiles: u64,
    /// How many tiles come before it in this file.
    before: u64,
    /// Bytes from the start of the file, and how many.
    at: u64,
    length: u64,
}

/// A file whose lists were read. Tiles are read on demand.
pub struct Pack {
    path: PathBuf,
    size: u64,
    zipped: bool,
    runs: Vec<Run>,
    /// What its maker says about it, as JSON.
    pub about: String,
}

impl Pack {
    pub fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        let size = file.metadata()?.len();
        let mut head = [0; HEAD];
        file.read_exact(&mut head)?;
        if &head[..8] != b"PMTiles\x03" {
            return Err(invalid("not a file of tiles"));
        }
        let number = |at: usize| u64::from_le_bytes(head[at..at + 8].try_into().unwrap());
        let lists = Lists { size, zipped: is_zipped(head[97])?, leaves: number(40), tiles: number(56) };
        let mut runs = Vec::new();
        lists.read(&mut file, number(8), number(16), 0, &mut runs)?;
        let mut before = 0;
        let mut next = 0;
        for run in &mut runs {
            run.before = before;
            before += run.tiles;
            if run.first < next || before > MOST {
                return Err(invalid("damaged list of tiles"));
            }
            next = run.first + run.tiles;
        }
        let about = part(&mut file, size, number(24), number(32), lists.zipped)?;
        let about = String::from_utf8(about).map_err(|_| invalid("damaged text about tiles"))?;
        Ok(Self { path: path.into(), size, zipped: is_zipped(head[98])?, runs, about })
    }

    /// How many tiles it has.
    pub fn len(&self) -> usize {
        self.runs.last().map_or(0, |run| run.before + run.tiles) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    fn run(&self, id: TileId) -> Option<(&Run, u64)> {
        let number = number(id)?;
        let run = self.runs[..self.runs.partition_point(|run| run.first <= number)].last()?;
        (number - run.first < run.tiles).then_some((run, number))
    }

    /// Where a tile is among all those of the file, if it is there.
    pub fn place(&self, id: TileId) -> Option<usize> {
        self.run(id).map(|(run, number)| (run.before + number - run.first) as usize)
    }

    pub fn read(&self, id: TileId) -> Result<Vec<u8>> {
        let (run, _) = self.run(id).ok_or(ErrorKind::NotFound)?;
        // Opened each time, because a system only allows so many open files, and a country has more.
        part(&mut File::open(&self.path)?, self.size, run.at, run.length, self.zipped)
    }
}

fn is_zipped(how: u8) -> Result<bool> {
    match how {
        1 => Ok(false),
        2 => Ok(true),
        _ => Err(invalid("tiles packed in an unknown way")),
    }
}

/// Reads some bytes of a file and unpacks them.
fn part(file: &mut File, size: u64, at: u64, length: u64, zipped: bool) -> Result<Vec<u8>> {
    if length > LARGEST || at.checked_add(length).is_none_or(|end| end > size) {
        return Err(invalid("file of tiles too short"));
    }
    file.seek(SeekFrom::Start(at))?;
    let mut bytes = vec![0; length as usize];
    file.read_exact(&mut bytes)?;
    if !zipped {
        return Ok(bytes);
    }
    let mut unpacked = Vec::new();
    GzDecoder::new(&bytes[..]).take(LARGEST).read_to_end(&mut unpacked)?;
    Ok(unpacked)
}

struct Lists {
    size: u64,
    zipped: bool,
    /// Where lists within lists start, and where tiles do.
    leaves: u64,
    tiles: u64,
}

impl Lists {
    fn read(&self, file: &mut File, at: u64, length: u64, depth: u32, runs: &mut Vec<Run>) -> Result<()> {
        let bytes = part(file, self.size, at, length, self.zipped)?;
        let mut rest = &bytes[..];
        let n = varint(&mut rest)?;
        // Each takes four numbers.
        if n > rest.len() as u64 / 4 || depth > DEEPEST {
            return Err(invalid("damaged list of tiles"));
        }
        let mut column = || (0..n).map(|_| varint(&mut rest)).collect::<Result<Vec<u64>>>();
        let (firsts, tiles, lengths, offsets) = (column()?, column()?, column()?, column()?);
        let (mut first, mut end) = (0u64, 0u64);
        for i in 0..n as usize {
            first = first.checked_add(firsts[i]).ok_or_else(|| invalid("damaged list of tiles"))?;
            let offset = if offsets[i] == 0 && i > 0 { end } else { offsets[i].wrapping_sub(1) };
            end = offset.checked_add(lengths[i]).ok_or_else(|| invalid("damaged list of tiles"))?;
            let from = |start: u64| start.checked_add(offset).ok_or_else(|| invalid("damaged list of tiles"));
            if tiles[i] == 0 {
                self.read(file, from(self.leaves)?, lengths[i], depth + 1, runs)?;
            } else if tiles[i] > MOST || first > u64::MAX / 2 || runs.len() as u64 >= MOST {
                return Err(invalid("damaged list of tiles"));
            } else {
                let (at, length) = (from(self.tiles)?, lengths[i]);
                runs.push(Run { first, tiles: tiles[i], before: 0, at, length });
            }
        }
        Ok(())
    }
}

/// A whole number in groups of 7 bits, the lowest first.
fn varint(bytes: &mut &[u8]) -> Result<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first().ok_or_else(|| invalid("list of tiles too short"))?;
        *bytes = rest;
        value |= ((byte & 0x7f) as u64) << shift;
        if byte < 0x80 {
            return Ok(value);
        }
    }
    Err(invalid("damaged list of tiles"))
}

/// Number of a tile among those of the whole world: all of one zoom after those of the zoom before, along a Hilbert
/// curve, so that neighbours mostly follow each other. Nothing for one that is not on the map.
pub fn number(id: TileId) -> Option<u64> {
    if id.z > 30 || id.x >> id.z != 0 || id.y >> id.z != 0 {
        return None;
    }
    let (mut x, mut y) = (id.x as u64, id.y as u64);
    let mut number = ((1u64 << (2 * id.z)) - 1) / 3;
    for bit in (0..id.z).rev() {
        let s = 1u64 << bit;
        let (right, down) = ((x & s != 0) as u64, (y & s != 0) as u64);
        number += (s * s) * ((3 * right) ^ down);
        (x, y) = (x & (s - 1), y & (s - 1));
        if down == 0 {
            if right == 1 {
                (x, y) = (s - 1 - x, s - 1 - y);
            }
            (x, y) = (y, x);
        }
    }
    Some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_have_the_numbers_of_the_standard() {
        let numbers = [(0, 0, 0, 0), (1, 0, 0, 1), (1, 0, 1, 2), (1, 1, 1, 3), (1, 1, 0, 4), (2, 0, 0, 5)];
        for (z, x, y, wanted) in numbers.into_iter().chain([(12, 3423, 1763, 19_078_479)]) {
            assert_eq!(number(TileId::new(z, x, y)), Some(wanted), "{z}/{x}/{y}");
        }
        assert_eq!(number(TileId::new(3, 8, 0)), None);
        // Each number once.
        let mut all: Vec<_> = (0..64 * 64).map(|i| number(TileId::new(6, i % 64, i / 64)).unwrap()).collect();
        all.sort();
        assert!(all.iter().enumerate().all(|(i, n)| *n == 1365 + i as u64));
    }
}
