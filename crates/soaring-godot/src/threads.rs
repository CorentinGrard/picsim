use crate::glider::GliderFlight;
use crate::terrain::{Terrain, placement};
use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture};
use godot::prelude::*;
use soaring_core::atmosphere::threads::{POINTS, Threads};

/// How many threads show the wind.
const COUNT: usize = 2600;

/// Sends the threads that show the wind to the graphics card. `threads.gdshader` draws them.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct WindThreads {
    threads: Option<Threads>,
    /// One row for each thread, and one column for each of its points, or for its moving end.
    heads: Option<Gd<ImageTexture>>,
    trails: Option<Gd<ImageTexture>>,
}

/// Puts numbers in a texture, which is made the first time.
fn send(texture: &mut Option<Gd<ImageTexture>>, columns: usize, numbers: &[u8]) {
    let bytes = PackedByteArray::from(numbers);
    let rows = numbers.len() / columns / 16;
    let Some(image) = Image::create_from_data(columns as i32, rows as i32, false, Format::RGBAF, &bytes)
    else {
        return;
    };
    match texture {
        Some(texture) => texture.update(&image),
        None => *texture = ImageTexture::create_from_image(&image),
    }
}

#[godot_api]
impl WindThreads {
    #[constant]
    const COUNT: i32 = COUNT as i32;
    #[constant]
    const POINTS: i32 = POINTS as i32;

    /// Lets the wind around the glider pull the threads, for `seconds` on the screen. Returns what the shader
    /// needs: `heads`, `trails`, the `latest` point, its `age` from 0 to 1, and the `place` where coordinates
    /// start. Empty while there is no wind to show.
    #[func]
    fn update(&mut self, flight: Gd<GliderFlight>, terrain: Gd<Terrain>, seconds: f64) -> VarDictionary {
        let flight = flight.bind();
        let Some((patch, weather, place)) = flight.wide_wind(true) else {
            // Not yet known, as after a new start: these threads were somewhere else.
            self.threads = None;
            return VarDictionary::new();
        };
        let threads = self.threads.get_or_insert_with(|| Threads::new(COUNT));
        threads.advance(&patch, weather, place, seconds as f32);
        let bytes: Vec<u8> = threads.heads().flatten().flat_map(f32::to_le_bytes).collect();
        send(&mut self.heads, 2, &bytes);
        if let Some(points) = threads.trails() {
            let bytes: Vec<u8> = points.as_flattened().iter().flat_map(|v| v.to_le_bytes()).collect();
            send(&mut self.trails, POINTS, &bytes);
        }
        let (Some(heads), Some(trails), Some(frame)) = (&self.heads, &self.trails, threads.frame()) else {
            return VarDictionary::new();
        };
        let (latest, age) = threads.latest();
        vdict! {
            "heads" => heads,
            "trails" => trails,
            "latest" => latest as i32,
            "age" => age,
            "place" => placement(&terrain.bind().frame(), &frame),
        }
    }

    /// Nobody looks any more.
    #[func]
    fn stop(&mut self, flight: Gd<GliderFlight>) {
        flight.bind().wide_wind(false);
        self.threads = None;
    }
}
