//! Reads and prepares tiles on background threads.

use soaring_core::cover::{Cover, Shares};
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
    let tile = tiles.read(id).map_err(|e| e.to_string())?;
    let (mut pixels, width) = image_of(&tile)?;
    add_smaller_versions(&mut pixels, width, width);
    let mesh = mesh::build(id, &tile.relief, step);
    let edges = cover.edges(id);
    let cover = cover.at(id, &mesh.uvs);
    Ok(Prepared { mesh, cover, relief: tile.relief, image_size: width, pixels, edges })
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

/// The RGBA pixels of a square image, JPEG or WebP, and those along its side.
pub fn decode(image: &[u8]) -> Result<(Vec<u8>, usize), String> {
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
    fn broken_images_are_refused() {
        let whole = image(64);
        assert!(decode(&whole).is_ok());
        for broken in [&whole[..whole.len() / 2], &whole[..12], b"RIFF", b"\xff\xd8\xff", b""] {
            assert!(decode(broken).is_err());
        }
    }
}
