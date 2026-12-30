//! Finer images of the ground that a map service sent during a flight. They are kept on the disk for later flights as long
//! as there is room: the ground that nobody has looked at for longest goes first.
//!
//! One file holds all images of a block of ground, so that there is little to list at the start and to delete later. New
//! images are added at its end. A file that ends too early, because the computer was switched off for instance, loses its
//! last image only.

use crate::geo::TileId;
use crate::tileset::invalid;
use flate2::Crc;
use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::SystemTime;

/// Zoom of a block, about 1.8 km wide in France. Coarser images are alone in theirs.
const BLOCK: u32 = 14;
const FIRST: &[u8; 4] = b"SFI1";
/// Before each image: zoom, column, row, length and checksum.
const HEAD: usize = 20;
/// Larger images are a mistake, bytes.
const LARGEST: usize = 1 << 23;
const QUARTERS: &[u8; 4] = b"SFQ1";
const ENDS: &str = ".images";

/// Four images that show the quarters of a tile, north-west, north-east, south-west and south-east, as one.
pub fn of_quarters(quarters: [&[u8]; 4]) -> Vec<u8> {
    let mut whole = QUARTERS.to_vec();
    quarters.iter().for_each(|q| whole.extend((q.len() as u32).to_le_bytes()));
    quarters.iter().for_each(|q| whole.extend(*q));
    whole
}

/// What `of_quarters` was given. Nothing if the image is not made of quarters.
pub fn quarters(whole: &[u8]) -> Option<[&[u8]; 4]> {
    let (lengths, mut rest) = whole.strip_prefix(QUARTERS)?.split_at_checked(16)?;
    let mut found = [&rest[..0]; 4];
    for (quarter, length) in found.iter_mut().zip(lengths.as_chunks().0) {
        (*quarter, rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize)?;
    }
    Some(found)
}

/// Whether an image is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum There {
    Yes,
    No,
    /// Its file is being looked at.
    Soon,
    /// Nobody has it: no use asking again during this game.
    Never,
}

struct Block {
    bytes: u64,
    used: SystemTime,
    /// Where each image is in the file, and how long. Nothing until somebody asks for one.
    images: Option<HashMap<TileId, (u64, u32)>>,
}

#[derive(Default)]
struct State {
    blocks: HashMap<TileId, Block>,
    /// Blocks whose files are being looked at.
    asked: HashSet<TileId>,
    most: u64,
    /// Images that nobody has, or that make no sense.
    nowhere: HashSet<TileId>,
    /// Down to which zoom a service has images, by the ground that it covers. Nothing while none may be asked.
    served: HashMap<TileId, u32>,
    /// Why the last image could not be kept.
    why: Option<String>,
}

impl State {
    fn bytes(&self) -> u64 {
        self.blocks.values().map(|b| b.bytes).sum()
    }

    fn forget(&mut self, id: TileId) {
        if let Some(images) = self.blocks.get_mut(&block_of(id)).and_then(|b| b.images.as_mut()) {
            images.remove(&id);
        }
    }
}

struct Shared {
    folder: PathBuf,
    state: Mutex<State>,
}

enum Job {
    Look(TileId),
    Keep(TileId, Vec<u8>),
    MakeRoom,
    Clear,
}

/// The images in a folder. A thread of its own does what takes long.
pub struct Finer {
    shared: Arc<Shared>,
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
    /// Two games at once would spoil the files of each other.
    _alone: File,
}

fn block_of(id: TileId) -> TileId {
    id.up(id.z.saturating_sub(BLOCK))
}

impl Finer {
    /// Opens a folder, which is made if needed, and keeps at most so many bytes there. Fails if another game uses it.
    pub fn open(folder: &Path, most: u64) -> Result<Self> {
        std::fs::create_dir_all(folder)?;
        let alone = File::create(folder.join("in-use"))?;
        alone.try_lock()?;
        let mut state = State { most, ..State::default() };
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let Some(id) =
                entry.file_name().to_str().and_then(|name| name.strip_suffix(ENDS)).and_then(named)
            else {
                continue;
            };
            let about = entry.metadata()?;
            let used = about.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            state.blocks.insert(id, Block { bytes: about.len(), used, images: None });
        }
        let shared = Arc::new(Shared { folder: folder.to_path_buf(), state: Mutex::new(state) });
        let (jobs, work) = channel();
        let own = shared.clone();
        let thread =
            std::thread::Builder::new().name("finer images".into()).spawn(move || run(&own, &work))?;
        let finer = Self { shared, jobs: Some(jobs), thread: Some(thread), _alone: alone };
        finer.ask(Job::MakeRoom);
        Ok(finer)
    }

    pub fn folder(&self) -> &Path {
        &self.shared.folder
    }

    fn ask(&self, job: Job) {
        if let Some(jobs) = &self.jobs {
            // It only fails once the thread is gone, and then nothing is kept any more.
            let _ = jobs.send(job);
        }
    }

    /// Whether the image of a tile is there. Its ground then counts as looked at.
    pub fn has(&self, id: TileId) -> There {
        let at = block_of(id);
        let mut state = self.shared.state.lock().unwrap();
        let missing = if state.nowhere.contains(&id) { There::Never } else { There::No };
        let Some(block) = state.blocks.get_mut(&at) else { return missing };
        match &block.images {
            Some(images) if images.contains_key(&id) => {
                block.used = SystemTime::now();
                There::Yes
            }
            Some(_) => missing,
            None => {
                if state.asked.insert(at) {
                    drop(state);
                    self.ask(Job::Look(at));
                }
                There::Soon
            }
        }
    }

    /// Whether to ask a service for the image of a tile.
    pub fn wants(&self, id: TileId) -> bool {
        let deepest = {
            let state = self.shared.state.lock().unwrap();
            let mut around = std::iter::successors(Some(id), |t| t.parent());
            if state.served.is_empty() { None } else { around.find_map(|t| state.served.get(&t).copied()) }
        };
        deepest.is_some_and(|deepest| id.z <= deepest) && self.has(id) == There::No
    }

    /// Which ground services have images of, and down to which zoom. Nothing if none may be asked.
    pub fn serve(&self, served: HashMap<TileId, u32>) {
        self.shared.state.lock().unwrap().served = served;
    }

    /// The image of a tile that is there. A damaged one is forgotten, and may come again.
    pub fn read(&self, id: TileId) -> Result<Vec<u8>> {
        let place = {
            let state = self.shared.state.lock().unwrap();
            state.blocks.get(&block_of(id)).and_then(|b| b.images.as_ref()?.get(&id).copied())
        };
        let (from, length) = place.ok_or(ErrorKind::NotFound)?;
        let image = read_at(&self.shared.path(block_of(id)), id, from, length as usize);
        if image.is_err() {
            self.shared.state.lock().unwrap().forget(id);
        }
        image
    }

    /// Nobody has an image of a tile, or only one that is of no use.
    pub fn give_up(&self, id: TileId) {
        let mut state = self.shared.state.lock().unwrap();
        state.forget(id);
        state.nowhere.insert(id);
    }

    /// Keeps an image from now on. It is there a moment later.
    pub fn keep(&self, id: TileId, image: Vec<u8>) {
        self.ask(Job::Keep(id, image));
    }

    /// Bytes on the disk.
    pub fn bytes(&self) -> u64 {
        self.shared.state.lock().unwrap().bytes()
    }

    /// Keeps at most so many bytes from now on.
    pub fn limit(&self, most: u64) {
        self.shared.state.lock().unwrap().most = most;
        self.ask(Job::MakeRoom);
    }

    /// Deletes all images.
    pub fn clear(&self) {
        self.ask(Job::Clear);
    }

    /// Why the last image could not be kept, if so.
    pub fn why(&self) -> Option<String> {
        self.shared.state.lock().unwrap().why.clone()
    }
}

impl Drop for Finer {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The block that a file is of, by its name without its end.
fn named(name: &str) -> Option<TileId> {
    let numbers: Vec<u32> = name.split('-').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let [z, x, y] = numbers[..] else { return None };
    (z <= BLOCK && x >> z == 0 && y >> z == 0).then(|| TileId::new(z, x, y))
}

fn number(bytes: &[u8], which: usize) -> u32 {
    u32::from_le_bytes(bytes[4 * which..][..4].try_into().unwrap())
}

fn sum(bytes: &[u8]) -> u32 {
    let mut crc = Crc::new();
    crc.update(bytes);
    crc.sum()
}

fn read_at(path: &Path, id: TileId, from: u64, length: usize) -> Result<Vec<u8>> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(from))?;
    let mut all = vec![0; HEAD + length];
    file.read_exact(&mut all)?;
    let image = all.split_off(HEAD);
    let known = [id.z, id.x, id.y, length as u32, sum(&image)];
    if (0..5).any(|i| number(&all, i) != known[i]) {
        return Err(invalid("damaged finer image"));
    }
    Ok(image)
}

impl Shared {
    fn path(&self, block: TileId) -> PathBuf {
        self.folder.join(format!("{}-{}-{}{ENDS}", block.z, block.x, block.y))
    }

    /// Lists the images in the file of a block, and cuts off what makes no sense at its end.
    fn look(&self, block: TileId) -> Result<HashMap<TileId, (u64, u32)>> {
        let mut file = OpenOptions::new().read(true).write(true).open(self.path(block))?;
        let whole = file.metadata()?.len();
        let mut images = HashMap::new();
        let mut first = [0; 4];
        let mut at = 0;
        if file.read_exact(&mut first).is_ok() && &first == FIRST {
            at = 4;
            let mut head = [0; HEAD];
            while file.read_exact(&mut head).is_ok() {
                let [z, x, y, length] = [0, 1, 2, 3].map(|i| number(&head, i));
                let next = at + HEAD as u64 + length as u64;
                let on_earth = z <= 24 && x >> z == 0 && y >> z == 0;
                if !on_earth
                    || block_of(TileId::new(z, x, y)) != block
                    || length as usize > LARGEST
                    || next > whole
                {
                    break;
                }
                images.insert(TileId::new(z, x, y), (at, length));
                at = file.seek(SeekFrom::Start(next))?;
            }
        }
        if images.is_empty() {
            drop(file);
            std::fs::remove_file(self.path(block))?;
            return Err(ErrorKind::NotFound.into());
        }
        if at < whole {
            file.set_len(at)?;
        }
        // For the next game: this ground was looked at today.
        let _ = file.set_modified(SystemTime::now());
        Ok(images)
    }

    /// Adds an image to the end of the file of its block. Returns where it begins there.
    fn add(&self, id: TileId, image: &[u8]) -> Result<u64> {
        let path = self.path(block_of(id));
        let mut file = OpenOptions::new().write(true).create(true).truncate(false).open(path)?;
        let end = file.seek(SeekFrom::End(0))?;
        let mut from = end;
        let mut all = Vec::with_capacity(4 + HEAD + image.len());
        if from == 0 {
            all.extend(FIRST);
            from = 4;
        }
        [id.z, id.x, id.y, image.len() as u32, sum(image)].iter().for_each(|n| all.extend(n.to_le_bytes()));
        all.extend(image);
        if let Err(e) = file.write_all(&all) {
            // The disk may be full. Half an image would hide the next ones.
            let _ = file.set_len(end);
            return Err(e);
        }
        Ok(from)
    }

    fn keep(&self, id: TileId, image: &[u8]) {
        let at = block_of(id);
        let unknown = self.state.lock().unwrap().blocks.get(&at).is_some_and(|b| b.images.is_none());
        if unknown {
            self.take_look(at);
        }
        let added = if image.len() > LARGEST { Err(invalid("too large")) } else { self.add(id, image) };
        let mut state = self.state.lock().unwrap();
        match added {
            Ok(from) => {
                let used = SystemTime::now();
                let new = || Block { bytes: 0, used, images: Some(HashMap::new()) };
                let block = state.blocks.entry(at).or_insert_with(new);
                block.used = used;
                block.bytes = from + (HEAD + image.len()) as u64;
                block.images.get_or_insert_default().insert(id, (from, image.len() as u32));
                state.why = None;
            }
            Err(e) => state.why = Some(e.to_string()),
        }
    }

    fn take_look(&self, block: TileId) {
        let found = self.look(block);
        let mut state = self.state.lock().unwrap();
        state.asked.remove(&block);
        match found {
            Ok(images) => {
                let bytes = images.values().map(|(from, length)| from + HEAD as u64 + *length as u64).max();
                if let Some(known) = state.blocks.get_mut(&block) {
                    known.bytes = bytes.unwrap_or(0);
                    known.images = Some(images);
                }
            }
            Err(_) => {
                state.blocks.remove(&block);
            }
        }
    }

    /// Deletes the blocks that nobody has looked at for longest until what is left fits, apart from `last`.
    fn make_room(&self, last: Option<TileId>) {
        let mut stays = HashSet::new();
        stays.extend(last);
        loop {
            let oldest = {
                let mut state = self.state.lock().unwrap();
                if state.bytes() <= state.most {
                    return;
                }
                let others = state.blocks.iter().filter(|(id, _)| !stays.contains(*id));
                let Some((&oldest, _)) = others.min_by_key(|(id, block)| (block.used, **id)) else { return };
                // Nobody may begin to read what is about to go.
                state.blocks.get_mut(&oldest).unwrap().images = Some(HashMap::new());
                oldest
            };
            let gone = match std::fs::remove_file(self.path(oldest)) {
                Err(e) => e.kind() == ErrorKind::NotFound,
                Ok(()) => true,
            };
            let mut state = self.state.lock().unwrap();
            if gone {
                state.blocks.remove(&oldest);
            } else {
                // Another program holds it.
                stays.insert(oldest);
            }
        }
    }
}

fn run(shared: &Shared, jobs: &Receiver<Job>) {
    for job in jobs {
        match job {
            Job::Look(block) => shared.take_look(block),
            Job::Keep(id, image) => {
                shared.keep(id, &image);
                shared.make_room(Some(block_of(id)));
            }
            Job::MakeRoom => shared.make_room(None),
            Job::Clear => {
                let most = std::mem::replace(&mut shared.state.lock().unwrap().most, 0);
                shared.make_room(None);
                shared.state.lock().unwrap().most = most;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("picsim-finer-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let asked = Instant::now();
        while !done() {
            assert!(asked.elapsed().as_secs() < 20, "{what} takes too long");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn image(id: TileId, length: usize) -> Vec<u8> {
        (0..length).map(|i| (i as u32 * 7 + id.x * 3 + id.y + id.z) as u8).collect()
    }

    /// A tile in a block of its own.
    fn tile(which: u32) -> TileId {
        TileId::new(17, (8000 + which) * 8 + 3, 6000 * 8 + 5)
    }

    #[test]
    fn images_are_there_again_in_the_next_game() {
        let folder = Folder::new("again");
        let coarse = TileId::new(12, 2000, 1500);
        let all = [tile(0), tile(0).children()[2], tile(0).parent().unwrap(), tile(1), coarse];
        {
            let finer = Finer::open(&folder.0, 1 << 30).unwrap();
            assert_eq!(finer.has(tile(0)), There::No);
            for (i, id) in all.iter().enumerate() {
                finer.keep(*id, image(*id, 1000 * i));
            }
            until("keeping", || all.iter().all(|id| finer.has(*id) == There::Yes));
            assert!(Finer::open(&folder.0, 1 << 30).is_err(), "two games at once");
        }
        let finer = Finer::open(&folder.0, 1 << 30).unwrap();
        assert_eq!(finer.has(tile(0)), There::Soon);
        until("looking", || all.iter().all(|id| finer.has(*id) == There::Yes));
        for (i, id) in all.iter().enumerate() {
            assert_eq!(finer.read(*id).unwrap(), image(*id, 1000 * i));
        }
        assert_eq!(finer.has(tile(0).children()[1]), There::No);
        let on_disk =
            std::fs::read_dir(&folder.0).unwrap().map(|f| f.unwrap().metadata().unwrap().len()).sum();
        assert_eq!(finer.bytes(), on_disk);
        // An image that comes twice counts the second time.
        finer.keep(tile(1), image(coarse, 50));
        until("keeping", || finer.read(tile(1)).unwrap().len() == 50);
        finer.clear();
        until("deleting", || finer.bytes() == 0);
        assert_eq!(finer.has(tile(0)), There::No);
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 1);
    }

    #[test]
    fn only_what_a_service_has_is_wanted() {
        let folder = Folder::new("wanted");
        let finer = Finer::open(&folder.0, 1 << 30).unwrap();
        let id = tile(0);
        assert!(!finer.wants(id), "nobody may be asked");
        finer.serve(HashMap::from([(id.up(8), 17)]));
        assert!(finer.wants(id) && !finer.wants(id.children()[0]) && !finer.wants(tile(300)));
        finer.give_up(id);
        assert!(!finer.wants(id) && finer.has(id) == There::Never);
        let beside = TileId::new(id.z, id.x + 1, id.y);
        finer.keep(beside, image(beside, 10));
        until("keeping", || finer.has(beside) == There::Yes);
        assert!(!finer.wants(beside) && finer.has(id) == There::Never);
        // It came, but makes no sense.
        finer.give_up(beside);
        assert!(!finer.wants(beside) && finer.read(beside).is_err());
    }

    #[test]
    fn what_nobody_looks_at_goes_first() {
        let folder = Folder::new("room");
        let finer = Finer::open(&folder.0, 10_500).unwrap();
        for i in 0..10 {
            finer.keep(tile(i), image(tile(i), 1000));
        }
        until("keeping", || finer.has(tile(9)) == There::Yes);
        assert!((0..10).all(|i| finer.has(tile(i)) == There::Yes));
        std::thread::sleep(Duration::from_millis(5));
        // Somebody flies over the first one again, and then further away.
        assert_eq!(finer.has(tile(0)), There::Yes);
        for i in 10..13 {
            finer.keep(tile(i), image(tile(i), 1000));
        }
        until("keeping", || finer.has(tile(12)) == There::Yes && finer.bytes() <= 10_500);
        let left: Vec<u32> = (0..13).filter(|i| finer.has(tile(*i)) == There::Yes).collect();
        assert_eq!(left, [0, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        assert!(finer.read(tile(2)).is_err());
        finer.limit(3000);
        until("making room", || finer.bytes() <= 3000);
        // An image larger than all the room there is stays until the next one comes.
        finer.keep(tile(20), image(tile(20), 5000));
        until("keeping", || finer.has(tile(20)) == There::Yes && finer.bytes() < 6000);
    }

    #[test]
    fn damaged_files_lose_only_what_is_damaged() {
        let folder = Folder::new("damaged");
        let all = tile(3).children();
        {
            let finer = Finer::open(&folder.0, 1 << 30).unwrap();
            all.iter().for_each(|id| finer.keep(*id, image(*id, 2000)));
            until("keeping", || finer.has(all[3]) == There::Yes);
        }
        let block = block_of(tile(3));
        let path = folder.0.join(format!("14-{}-{}{ENDS}", block.x, block.y));
        let mut bytes = std::fs::read(&path).unwrap();
        // Another byte inside the second image, and an end inside the last one.
        bytes[4 + HEAD + 2000 + HEAD + 500] ^= 1;
        bytes.truncate(bytes.len() - 300);
        std::fs::write(&path, &bytes).unwrap();
        std::fs::write(folder.0.join("14-1-1.images"), b"nothing").unwrap();
        std::fs::write(folder.0.join("14-99999-1.images"), b"nowhere").unwrap();
        std::fs::write(folder.0.join("holiday.jpg"), b"not ours").unwrap();
        let finer = Finer::open(&folder.0, 1 << 30).unwrap();
        until("looking", || finer.has(all[0]) != There::Soon);
        assert_eq!(all.map(|id| finer.has(id)), [There::Yes, There::Yes, There::Yes, There::No]);
        assert_eq!(finer.read(all[0]).unwrap(), image(all[0], 2000));
        assert!(finer.read(all[1]).is_err());
        assert_eq!(finer.has(all[1]), There::No);
        assert_eq!(finer.read(all[2]).unwrap(), image(all[2], 2000));
        // What was cut off comes again, after what is still good.
        finer.keep(all[3], image(all[3], 700));
        until("keeping", || finer.has(all[3]) == There::Yes);
        assert_eq!(finer.read(all[3]).unwrap(), image(all[3], 700));
        assert_eq!(finer.read(all[2]).unwrap(), image(all[2], 2000));
        until("looking", || finer.has(TileId::new(14, 1, 1)) != There::Soon);
        assert_eq!(finer.has(TileId::new(14, 1, 1)), There::No);
        finer.clear();
        until("deleting", || finer.bytes() == 0);
        assert!(folder.0.join("holiday.jpg").exists() && folder.0.join("14-99999-1.images").exists());
    }

    #[test]
    fn quarters_come_back_as_they_were() {
        let parts: [&[u8]; 4] = [b"one", b"", b"three", b"4"];
        let whole = of_quarters(parts);
        assert_eq!(quarters(&whole), Some(parts));
        assert_eq!(quarters(&whole[..whole.len() - 1]), None);
        assert_eq!(quarters(b"SFQ1\xff\xff\xff\xff"), None);
        assert_eq!(quarters(b"\xff\xd8\xff"), None);
    }
}
