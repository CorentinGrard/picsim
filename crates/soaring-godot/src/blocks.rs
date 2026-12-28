use godot::classes::image::Format;
use godot::classes::rendering_device::{DataFormat, TextureType, TextureUsageBits};
use godot::classes::{
    Image, ImageTexture3D, RdTextureFormat, RdTextureView, RenderingDevice, RenderingServer, Texture3D,
    Texture3Drd,
};
use godot::prelude::*;
use std::rc::Rc;

/// Levels in a slice.
const SLICE: usize = 4;
/// Textures have as many levels as this goes into: another height then seldom needs another texture, which takes 5 ms.
const ROOM: usize = 8;
/// Blocks that are kept to be used again.
const KEPT: usize = 5;

/// Blocks of numbers for shaders, which change every few seconds.
///
/// The engine only replaces a 3D texture as a whole. That delays one frame by 3 ms for a picture of the cumulus, 16 MB, and
/// by 10 ms or more if it needs new memory. So this sends a slice at each frame to a texture that is not in use, through the
/// engine's lower interface. Where there is none, or where it does something else, blocks are made in the usual way.
#[derive(Default)]
pub struct Blocks {
    /// Nothing until it has been tried.
    device: Option<Option<Gd<RenderingDevice>>>,
    /// The texture through which slices go, and how wide it is.
    slice: Option<(usize, Rid)>,
    all: Vec<Rc<Held>>,
}

/// A texture of the lower interface, so wide and with so many levels.
struct Held {
    size: [usize; 2],
    rid: Rid,
    texture: Gd<Texture3Drd>,
}

/// A block on the graphics card. Its texture may have more levels, which mean nothing. It is not used for another block
/// before all copies of this are gone.
#[derive(Clone)]
pub struct Block {
    pub texture: Gd<Texture3D>,
    _held: Option<Rc<Held>>,
}

/// A block on its way there.
pub struct Coming {
    size: [usize; 2],
    done: usize,
    to: To,
}

enum To {
    Slices(Rc<Held>),
    Images(Array<Gd<Image>>),
}

impl Blocks {
    /// Begins a block of `n` × `n` cells on each level.
    pub fn begin(&mut self, n: usize, levels: usize) -> Coming {
        let size = [n, levels];
        let to = match self.held([n, levels.next_multiple_of(ROOM)]) {
            Some(held) => To::Slices(held),
            None => To::Images(Array::new()),
        };
        Coming { size, done: 0, to }
    }

    /// Sends some more levels of `cells`, which are all of them. Returns the block once all are there.
    pub fn send(&mut self, mut coming: Coming, cells: &[[u8; 4]], some: usize) -> Result<Block, Coming> {
        let [n, levels] = coming.size;
        let until = (coming.done + some).min(levels);
        while coming.done < until {
            let next = (coming.done + SLICE).min(until);
            let bytes = &cells[coming.done * n * n..next * n * n];
            match &mut coming.to {
                To::Slices(held) => {
                    if !self.copy(n, bytes.as_flattened(), held.rid, coming.done) {
                        // From now on in the usual way, and this one again from the start.
                        self.device = Some(None);
                        return Err(Coming { done: 0, to: To::Images(Array::new()), ..coming });
                    }
                }
                To::Images(images) => {
                    for level in bytes.chunks_exact(n * n) {
                        let bytes = PackedByteArray::from(level.as_flattened());
                        let image = Image::create_from_data(n as i32, n as i32, false, Format::RGBA8, &bytes);
                        images.push(&image.expect("as many bytes as the image needs"));
                    }
                }
            }
            coming.done = next;
        }
        if coming.done < levels {
            return Err(coming);
        }
        Ok(match coming.to {
            To::Slices(held) => Block { texture: held.texture.clone().upcast(), _held: Some(held) },
            To::Images(images) => {
                let mut texture = ImageTexture3D::new_gd();
                texture.create(Format::RGBA8, n as i32, n as i32, levels as i32, false, &images);
                Block { texture: texture.upcast(), _held: None }
            }
        })
    }

    /// Sends all of it at once.
    pub fn whole(&mut self, n: usize, levels: usize, cells: &[[u8; 4]]) -> Block {
        let mut coming = self.begin(n, levels);
        loop {
            match self.send(coming, cells, usize::MAX) {
                Ok(block) => return block,
                Err(again) => coming = again,
            }
        }
    }

    /// A texture of this size that nobody uses.
    fn held(&mut self, size: [usize; 2]) -> Option<Rc<Held>> {
        let mut device = self.device()?;
        if let Some(held) = self.all.iter().find(|h| h.size == size && Rc::strong_count(h) == 1) {
            return Some(held.clone());
        }
        if self.all.len() >= KEPT
            && let Some(old) = self.all.iter().position(|h| Rc::strong_count(h) == 1)
        {
            self.all.remove(old).free(&mut device);
        }
        let rid = create(&mut device, size)?;
        let mut texture = Texture3Drd::new_gd();
        texture.set_texture_rd_rid(rid);
        let held = Rc::new(Held { size, rid, texture });
        self.all.push(held.clone());
        Some(held)
    }

    /// Copies a slice to a texture, from this level on. Returns false if it was refused.
    fn copy(&mut self, n: usize, bytes: &[u8], to: Rid, level: usize) -> bool {
        let Some(mut device) = self.device() else { return false };
        if self.slice.is_none_or(|(wide, _)| wide != n) {
            if let Some((_, old)) = self.slice.take() {
                device.free_rid(old);
            }
            self.slice = create(&mut device, [n, SLICE]).map(|rid| (n, rid));
        }
        let Some((_, slice)) = self.slice else { return false };
        copy(&mut device, slice, n, bytes, to, level)
    }

    fn device(&mut self) -> Option<Gd<RenderingDevice>> {
        self.device
            .get_or_insert_with(|| {
                RenderingServer::singleton().get_rendering_device().filter(|device| works(device.clone()))
            })
            .clone()
    }
}

impl Drop for Blocks {
    fn drop(&mut self) {
        let Some(Some(mut device)) = self.device.take() else { return };
        self.all.drain(..).for_each(|held| held.free(&mut device));
        if let Some((_, slice)) = self.slice.take() {
            device.free_rid(slice);
        }
    }
}

impl Held {
    fn free(self: Rc<Self>, device: &mut Gd<RenderingDevice>) {
        self.texture.clone().set_texture_rd_rid(Rid::Invalid);
        device.free_rid(self.rid);
    }
}

/// A texture for so wide a block with so many levels.
fn create(device: &mut Gd<RenderingDevice>, [n, levels]: [usize; 2]) -> Option<Rid> {
    let mut format = RdTextureFormat::new_gd();
    format.set_texture_type(TextureType::TYPE_3D);
    format.set_format(DataFormat::R8G8B8A8_UNORM);
    format.set_width(n as u32);
    format.set_height(n as u32);
    format.set_depth(levels as u32);
    format.set_usage_bits(
        TextureUsageBits::SAMPLING_BIT
            | TextureUsageBits::CAN_UPDATE_BIT
            | TextureUsageBits::CAN_COPY_FROM_BIT
            | TextureUsageBits::CAN_COPY_TO_BIT,
    );
    let rid = device.texture_create(&format, &RdTextureView::new_gd());
    rid.is_valid().then_some(rid)
}

/// Copies some levels to a texture, through the one that is a slice of it.
fn copy(device: &mut Gd<RenderingDevice>, slice: Rid, n: usize, bytes: &[u8], to: Rid, level: usize) -> bool {
    use godot::global::Error;
    let high = bytes.len() / (4 * n * n);
    let mut all = PackedByteArray::from(bytes);
    all.resize(4 * n * n * SLICE);
    let size = Vector3::new(n as f32, n as f32, high as f32);
    let at = Vector3::new(0.0, 0.0, level as f32);
    device.texture_update(slice, 0, &all) == Error::OK
        && device.texture_copy(slice, to, Vector3::ZERO, at, size, 0, 0, 0, 0) == Error::OK
}

/// Whether slices arrive where they should: tries it with a small block.
fn works(mut device: Gd<RenderingDevice>) -> bool {
    const N: usize = 8;
    const LEVELS: usize = 2 * SLICE + 1;
    let [Some(to), Some(slice)] = [LEVELS, SLICE].map(|levels| create(&mut device, [N, levels])) else {
        return false;
    };
    let bytes: Vec<u8> = (0..4 * N * N * LEVELS).map(|i| (i * 7 % 251) as u8).collect();
    let sent = bytes
        .chunks(4 * N * N * SLICE)
        .enumerate()
        .all(|(i, bytes)| copy(&mut device, slice, N, bytes, to, i * SLICE));
    let right = sent && device.texture_get_data(to, 0).as_slice() == bytes;
    [to, slice].into_iter().for_each(|rid| device.free_rid(rid));
    if !right {
        godot_warn!("3D textures can't be sent in slices here: single frames may take longer");
    }
    right
}
