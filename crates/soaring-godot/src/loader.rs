//! Reads and prepares tiles on background threads.

use soaring_core::cover::{Cover, Shares};
use soaring_core::finer::quarters;
use soaring_core::geo::TileId;
use soaring_core::mesh::{self, TileMesh};
use soaring_core::tileset::{Relief, Tile, Tileset};
use std::collections::{HashSet, VecDeque};
use std::io::Cursor;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};

/// Everything the main thread needs to display a tile.
pub struct Prepared {
    pub mesh: TileMesh,
    /// Of each point of the mesh.
    pub cover: Vec<Shares>,
    pub relief: Relief,
    pub image_size: usize,
    /// RGBA pixels, followed by every smaller version down to 1x1.
    pub pixels: Vec<u8>,
    /// The tile that the image was made for: this one, or one around it.
    pub image_of: TileId,
    /// How far the edges of roads and water are, where there are any: see `Cover::edges`.
    pub edges: Option<Vec<u8>>,
}

pub type Loaded<T> = (TileId, Result<T, String>);

#[derive(Default)]
struct Queue {
    waiting: VecDeque<TileId>,
    /// Being prepared, or prepared but not collected yet.
    busy: HashSet<TileId>,
    stop: bool,
}

/// Prepares something for each tile it is asked for.
pub struct Loader<T> {
    shared: Arc<(Mutex<Queue>, Condvar)>,
    results: Receiver<Loaded<T>>,
    threads: Vec<JoinHandle<()>>,
}

impl<T: Send + 'static> Loader<T> {
    pub fn new(
        threads: usize,
        prepare: impl Fn(TileId) -> Result<T, String> + Send + Sync + 'static,
    ) -> Self {
        let prepare = Arc::new(prepare);
        let shared = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let (sender, results) = channel();
        let threads = (0..threads)
            .map(|_| {
                let (shared, prepare, sender) = (shared.clone(), prepare.clone(), sender.clone());
                std::thread::spawn(move || work(&shared, &*prepare, &sender))
            })
            .collect();
        Self { shared, results, threads }
    }

    /// Replaces the list of tiles to load, so tiles no longer needed are never read.
    pub fn request(&self, wanted: &[TileId]) {
        let (queue, wake) = &*self.shared;
        let mut queue = queue.lock().unwrap();
        let waiting = wanted.iter().copied().filter(|t| !queue.busy.contains(t)).collect();
        queue.waiting = waiting;
        if !queue.waiting.is_empty() {
            wake.notify_all();
        }
    }

    pub fn collect(&self) -> Option<Loaded<T>> {
        let loaded = self.results.try_recv().ok()?;
        self.shared.0.lock().unwrap().busy.remove(&loaded.0);
        Some(loaded)
    }
}

impl<T> Drop for Loader<T> {
    fn drop(&mut self) {
        self.shared.0.lock().unwrap().stop = true;
        self.shared.1.notify_all();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

fn work<T>(
    shared: &(Mutex<Queue>, Condvar),
    prepare: &impl Fn(TileId) -> Result<T, String>,
    out: &Sender<Loaded<T>>,
) {
    loop {
        let id = {
            let mut queue = shared.0.lock().unwrap();
            loop {
                if queue.stop {
                    return;
                }
                if let Some(id) = queue.waiting.pop_front() {
                    queue.busy.insert(id);
                    break id;
                }
                queue = shared.1.wait(queue).unwrap();
            }
        };
        if out.send((id, prepare(id))).is_err() {
            return;
        }
    }
}

/// `step` as in `mesh::build`.
pub fn prepare(tiles: &Tileset, cover: &Cover, id: TileId, step: usize) -> Result<Prepared, String> {
    let (tile, mut pixels, width) = read(tiles, id)?;
    add_smaller_versions(&mut pixels, width, width);
    let mesh = mesh::build(id, &tile.relief, step);
    let edges = cover.edges(id);
    let cover = cover.at(id, &mesh.uvs);
    Ok(Prepared {
        mesh,
        cover,
        relief: tile.relief,
        image_size: width,
        pixels,
        image_of: tile.image_of,
        edges,
    })
}

/// A tile with its RGBA pixels, and those along its side: fewer where its image is that of a tile around it.
pub fn read(tiles: &Tileset, id: TileId) -> Result<(Tile, Vec<u8>, usize), String> {
    loop {
        let tile = tiles.read(id).map_err(|e| e.to_string())?;
        let came = quarters(&tile.image).is_some();
        match image_of(&tile) {
            Ok((mut pixels, side)) => {
                if came && has_gaps(&pixels, side) {
                    fill_gaps(&mut pixels, side, || {
                        let (image, image_of) = tiles.image_on_disk(id).ok()?;
                        self::image_of(&Tile { id, relief: tile.relief.clone(), image, image_of }).ok()
                    });
                }
                return Ok((tile, pixels, side));
            }
            // Whatever the service sent, it is no image. There is another one around it.
            Err(_) if came => tiles.give_up(tile.image_of),
            Err(why) => return Err(why),
        }
    }
}

/// The same image with more pixels along its side. It shows no more than before.
pub fn enlarge(pixels: &[u8], side: usize, to: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(to * to * 4);
    // The two pixels around a place, and how much of the second one.
    let around = |i: usize| {
        let at = ((i as f32 + 0.5) * side as f32 / to as f32 - 0.5).clamp(0.0, (side - 1) as f32);
        (at as usize, (at as usize + 1).min(side - 1), at.fract())
    };
    let columns: Vec<_> = (0..to).map(around).collect();
    for row in 0..to {
        let (above, below, down) = around(row);
        for &(left, right, along) in &columns {
            for c in 0..4 {
                let at = |row: usize, col: usize| pixels[(row * side + col) * 4 + c] as f32;
                let of = |row| at(row, left) * (1.0 - along) + at(row, right) * along;
                out.push((of(above) * (1.0 - down) + of(below) * down).round() as u8);
            }
        }
    }
    out
}

/// The RGBA pixels that show a tile, and those along its side: fewer where its image is that of a tile around it.
pub fn image_of(tile: &Tile) -> Result<(Vec<u8>, usize), String> {
    let (pixels, side) = decode(&tile.image)?;
    let ([left, top], wide) = tile.id.part_of(tile.image_of);
    let size = ((side as f64 * wide) as usize).max(1);
    if size == side {
        return Ok((pixels, side));
    }
    let [left, top] = [left, top].map(|part| (part * side as f64) as usize);
    let rows = (top..top + size).flat_map(|row| &pixels[(row * side + left) * 4..][..size * 4]);
    Ok((rows.copied().collect(), size))
}

/// Pixels along the blocks that JPEG images are made of.
const BLOCK: usize = 8;

/// Whether each block of an image is white all over. Services send that where they have no image.
fn white_blocks(pixels: &[u8], side: usize) -> Vec<bool> {
    let along = side / BLOCK;
    let white = |row: usize, col: usize| {
        pixels[(row * side + col * BLOCK) * 4..][..BLOCK * 4].iter().all(|v| *v >= 253)
    };
    let block = |i: usize| (0..BLOCK).all(|row| white(i / along * BLOCK + row, i % along));
    (0..along * along).map(block).collect()
}

fn has_gaps(pixels: &[u8], side: usize) -> bool {
    white_blocks(pixels, side).contains(&true)
}

/// Puts the pixels of a coarser image of the same ground where there is only white. Snow hardly changes by that.
fn fill_gaps(pixels: &mut [u8], side: usize, coarser: impl FnOnce() -> Option<(Vec<u8>, usize)>) {
    /// The last pixels before a gap are not quite white.
    const NEARLY: u8 = 225;
    let Some((other, wide)) = coarser() else { return };
    let (white, along) = (white_blocks(pixels, side), side / BLOCK);
    let nearby = |row: usize, col: usize| {
        let around = |v: usize| v.saturating_sub(1)..(v + 2).min(along);
        around(row).any(|r| around(col).any(|c| white[r * along + c]))
    };
    for i in 0..along * along {
        let (row, col) = (i / along, i % along);
        if !nearby(row, col) {
            continue;
        }
        for y in row * BLOCK..(row + 1) * BLOCK {
            for x in col * BLOCK..(col + 1) * BLOCK {
                let pixel = &mut pixels[(y * side + x) * 4..][..4];
                if pixel.iter().all(|v| *v >= NEARLY) {
                    let from = y * wide / side * wide + x * wide / side;
                    pixel.copy_from_slice(&other[from * 4..][..4]);
                }
            }
        }
    }
}

/// The RGBA pixels of a square image, JPEG or WebP or in quarters, and those along its side.
pub fn decode(image: &[u8]) -> Result<(Vec<u8>, usize), String> {
    match quarters(image) {
        Some(four) => {
            let one = |quarter: &[u8]| (!quarter.is_empty()).then(|| decode_one(quarter)).transpose();
            join(&four.into_iter().map(one).collect::<Result<Vec<_>, _>>()?)
        }
        None => decode_one(image),
    }
}

/// One image of its four quarters, each with its side. White where the service has none.
fn join(four: &[Option<(Vec<u8>, usize)>]) -> Result<(Vec<u8>, usize), String> {
    let half = four.iter().flatten().map(|(_, side)| *side).next().ok_or("no image at all")?;
    if four.iter().flatten().any(|(_, side)| *side != half) {
        return Err("quarters of several sizes".into());
    }
    let mut whole = vec![255; half * half * 16];
    for (i, quarter) in four.iter().enumerate() {
        let Some((pixels, _)) = quarter else { continue };
        let first = i / 2 * half * half * 2 + i % 2 * half;
        for (row, line) in pixels.chunks_exact(half * 4).enumerate() {
            whole[(first + row * half * 2) * 4..][..half * 4].copy_from_slice(line);
        }
    }
    Ok((whole, half * 2))
}

fn decode_one(image: &[u8]) -> Result<(Vec<u8>, usize), String> {
    let (pixels, width, height) =
        if image.starts_with(b"RIFF") { decode_webp(image) } else { decode_jpeg(image) }?;
    if width != height || !width.is_power_of_two() {
        return Err(format!("unexpected image size {width}x{height}"));
    }
    Ok((pixels, width))
}

fn decode_jpeg(image: &[u8]) -> Result<(Vec<u8>, usize, usize), String> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(image), options);
    let pixels = decoder.decode().map_err(|e| format!("{e:?}"))?;
    let (width, height) = decoder.dimensions().ok_or("image without a size")?;
    Ok((pixels, width, height))
}

fn decode_webp(image: &[u8]) -> Result<(Vec<u8>, usize, usize), String> {
    /// Larger ones are a mistake, pixels along a side.
    const LARGEST: u32 = 8192;
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(image)).map_err(|e| e.to_string())?;
    let (width, height) = decoder.dimensions();
    if width > LARGEST || height > LARGEST {
        return Err(format!("unexpected image size {width}x{height}"));
    }
    let mut colours = vec![0; decoder.output_buffer_size().ok_or("image without a size")?];
    decoder.read_image(&mut colours).map_err(|e| e.to_string())?;
    let pixels = if decoder.has_alpha() {
        colours
    } else {
        colours.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect()
    };
    Ok((pixels, width as usize, height as usize))
}

/// Appends each half-size version after the previous one, as graphics cards expect.
pub fn add_smaller_versions(pixels: &mut Vec<u8>, width: usize, height: usize) {
    let (mut start, mut w, mut h) = (0, width, height);
    pixels.reserve(w * h * 4 / 3 + 64);
    while w > 1 || h > 1 {
        let half = ((w / 2).max(1), (h / 2).max(1));
        let next = pixels.len();
        for y in 0..half.1 {
            let rows = [y * 2, (y * 2 + 1).min(h - 1)].map(|y| start + y * w * 4);
            for x in 0..half.0 {
                let cols = [x * 2, (x * 2 + 1).min(w - 1)].map(|x| x * 4);
                for c in 0..4 {
                    let sum: u32 = rows.iter().flat_map(|r| cols.map(|x| pixels[r + x + c] as u32)).sum();
                    pixels.push(((sum + 2) / 4) as u8);
                }
            }
        }
        (start, w, h) = (next, half.0, half.1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soaring_core::finer::of_quarters;

    /// Each pixel tells its column and its row.
    fn image(side: u32) -> Vec<u8> {
        let pixels: Vec<u8> =
            (0..side * side).flat_map(|i| [(i % side) as u8, (i / side) as u8, 200]).collect();
        let mut out = Vec::new();
        let encoder = image_webp::WebPEncoder::new(&mut out);
        encoder.encode(&pixels, side, side, image_webp::ColorType::Rgb8).unwrap();
        out
    }

    fn tile(id: TileId, image: Vec<u8>, image_of: TileId) -> Tile {
        Tile { id, relief: Relief { grid: 2, heights: vec![0.0; 4] }, image, image_of }
    }

    #[test]
    fn a_borrowed_image_is_cut_to_the_tile() {
        let around = TileId::new(15, 100, 200);
        let (pixels, side) = image_of(&tile(around, image(64), around)).unwrap();
        assert_eq!(
            (side, pixels.len(), &pixels[4 * (64 * 3 + 5)..][..4]),
            (64, 64 * 64 * 4, &[5, 3, 200, 255][..])
        );
        // The third from the west and the second from the north, of four each way.
        let (pixels, side) = image_of(&tile(TileId::new(17, 402, 801), image(64), around)).unwrap();
        assert_eq!((side, pixels.len()), (16, 16 * 16 * 4));
        assert_eq!(
            (&pixels[..4], &pixels[pixels.len() - 4..]),
            (&[32, 16, 200, 255][..], &[47, 31, 200, 255][..])
        );
        // Never less than a pixel.
        assert_eq!(image_of(&tile(TileId::new(22, 100 << 7, 200 << 7), image(64), around)).unwrap().1, 1);
    }

    #[test]
    fn larger_images_show_the_same() {
        let (pixels, side) = decode(&image(8)).unwrap();
        let larger = enlarge(&pixels, side, 32);
        let at = |row: usize, col: usize| &larger[(row * 32 + col) * 4..][..4];
        assert_eq!(
            (larger.len(), at(0, 0), at(31, 31)),
            (32 * 32 * 4, &[0, 0, 200, 255][..], &[7, 7, 200, 255][..])
        );
        // Halfway between the third and the fourth column.
        assert_eq!((at(5, 13)[0], at(5, 14)[0]), (3, 3));
        assert!((1..32).all(|col| at(9, col)[0] >= at(9, col - 1)[0]));
        assert_eq!(enlarge(&pixels, side, side), pixels);
    }

    #[test]
    fn quarters_make_one_image() {
        let of = |shade: u8| {
            let mut out = Vec::new();
            let encoder = image_webp::WebPEncoder::new(&mut out);
            encoder.encode(&[shade; 32 * 32 * 3], 32, 32, image_webp::ColorType::Rgb8).unwrap();
            out
        };
        let four = [of(10), of(20), of(30), of(255)];
        let (mut pixels, side) = decode(&of_quarters([&four[0], &four[1], &four[2], &four[3]])).unwrap();
        assert_eq!((side, pixels.len()), (64, 64 * 64 * 4));
        let at = |pixels: &[u8], row: usize, col: usize| pixels[(row * 64 + col) * 4];
        let corners = |pixels: &[u8]| [(0, 0), (31, 32), (32, 31), (32, 32)].map(|(r, c)| at(pixels, r, c));
        assert_eq!(corners(&pixels), [10, 20, 30, 255]);
        assert!(decode(&of_quarters([&four[0], &four[1], &image(64), &four[3]])).is_err());
        assert!(decode(&of_quarters([&four[0], &four[1], b"no image", &four[3]])).is_err());
        let without_last = decode(&of_quarters([&four[0], &four[1], &four[2], b""])).unwrap();
        assert!(without_last == (pixels.clone(), side) && decode(&of_quarters([b""; 4])).is_err());
        // White means that there was no image: a coarser one shows there, and nowhere else.
        assert!(has_gaps(&pixels, 64) && !has_gaps(&decode(&image(64)).unwrap().0, 64));
        fill_gaps(&mut pixels, 64, || Some((vec![77; 8 * 8 * 4], 8)));
        assert_eq!(corners(&pixels), [10, 20, 30, 77]);
        assert!(!has_gaps(&pixels, 64));
    }

    #[test]
    fn broken_images_are_refused() {
        let whole = image(64);
        assert!(decode(&whole).is_ok());
        for broken in [&whole[..whole.len() / 2], &whole[..12], b"RIFF", b"\xff\xd8\xff", b""] {
            assert!(decode(broken).is_err());
        }
    }
}
