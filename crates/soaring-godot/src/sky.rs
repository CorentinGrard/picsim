//! Works out the colour of the sky away from the display, and gives it to the shaders.

use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture};
use godot::prelude::*;
use soaring_core::sky::{Atmosphere, HIGH, Haze, WIDE, molecules};
use std::sync::Arc;
use std::thread::JoinHandle;

/// Height above sea level, metres, and sine of the height of the sun.
type Seen = [f64; 2];

struct Done {
    air: Arc<Atmosphere>,
    seen: Seen,
    picture: Vec<[f32; 3]>,
}

/// The sky and the haze of the day, seen from the camera.
#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct SkyLight {
    air: Option<Arc<Atmosphere>>,
    seen: Seen,
    work: Option<JoinHandle<Done>>,
    /// It stays the same one: only what it holds changes.
    texture: Option<Gd<ImageTexture>>,
}

fn vector(c: [f64; 3]) -> Vector3 {
    Vector3::new(c[0] as f32, c[1] as f32, c[2] as f32)
}

#[godot_api]
impl SkyLight {
    /// Call it at each frame, with how far one sees near the ground and the top of the haze, metres, the height of the
    /// camera above sea level, and the sine of the height of the sun. True when the colours have changed.
    #[func]
    fn update(&mut self, visibility: f64, top: f64, height: f64, sun: f64) -> bool {
        let haze = Haze::new(visibility, top);
        let known = self.air.clone().filter(|air| air.haze == haze);
        // Low down and near sunset, small changes show more.
        let [last_height, last_sun] = self.seen;
        let finer = if sun < 0.02 { 0.0005 } else { 0.002 };
        let fits =
            (height - last_height).abs() < 20.0 + 0.02 * height.abs() && (sun - last_sun).abs() < finer;
        if self.work.is_none() && !(known.is_some() && fits) {
            let work = move || {
                let air = known.unwrap_or_else(|| Arc::new(Atmosphere::new(haze)));
                let picture = air.picture(height, sun);
                Done { air, seen: [height, sun], picture }
            };
            self.work = std::thread::Builder::new().name("sky".into()).spawn(work).ok();
        }
        // The very first one is worth waiting for.
        if !self.work.as_ref().is_some_and(|w| w.is_finished() || self.texture.is_none()) {
            return false;
        }
        let Some(Ok(done)) = self.work.take().map(JoinHandle::join) else { return false };
        (self.air, self.seen) = (Some(done.air), done.seen);
        self.show(&done.picture);
        true
    }

    #[func]
    fn picture(&self) -> Option<Gd<ImageTexture>> {
        self.texture.clone()
    }

    /// Light on level ground under a clear sky, compared with that on a sheet that faces the sun above the air. 0 before
    /// the first `update`.
    #[func]
    fn daylight(&self, sun: f64) -> f64 {
        self.air.as_ref().map_or(0.0, |air| air.daylight(sun))
    }

    /// Sunlight that reaches `count` heights, from sea level to `top`, metres, all as far from each other: things far up
    /// still have white light when the ground has none.
    #[func]
    fn sunshine(&self, top: f64, count: i64, sun: f64) -> PackedVector3Array {
        let Some(air) = &self.air else { return PackedVector3Array::new() };
        (0..count).map(|i| vector(air.light(top * i as f64 / (count - 1) as f64, sun)[0])).collect()
    }

    /// What the shaders need to put haze in front of things: light that `molecules` and `haze` stop for each metre at
    /// sea level, the `top` of the haze, and in it, `sunlight` and light that comes from `around`. Then both `above` it.
    #[func]
    fn haze(&self) -> VarDictionary {
        let Some(air) = &self.air else { return VarDictionary::new() };
        let [height, sun] = self.seen;
        let [[direct, around], [direct_above, around_above]] = air.lights(height, sun);
        vdict! {
            "molecules" => vector(molecules()),
            "haze" => vector(air.haze.stops),
            "top" => air.haze.top,
            "sunlight" => vector(direct),
            "around" => vector(around),
            "sunlight_above" => vector(direct_above),
            "around_above" => vector(around_above),
        }
    }
}

impl SkyLight {
    fn show(&mut self, picture: &[[f32; 3]]) {
        let bytes: Vec<u8> =
            picture.iter().flat_map(|c| [c[0], c[1], c[2], 1.0]).flat_map(f32::to_le_bytes).collect();
        let bytes = PackedByteArray::from(bytes);
        let image = Image::create_from_data(WIDE as i32, 2 * HIGH as i32, false, Format::RGBAF, &bytes);
        let Some(mut image) = image else { return };
        // Not every graphics card smooths the longer numbers.
        image.convert(Format::RGBAH);
        match &mut self.texture {
            Some(texture) => texture.update(&image),
            None => self.texture = ImageTexture::create_from_image(&image),
        }
    }
}
