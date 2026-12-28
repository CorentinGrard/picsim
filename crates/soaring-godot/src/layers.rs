use crate::glider::GliderFlight;
use crate::terrain::Terrain;
use glam::DVec3;
use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture};
use godot::prelude::*;
use soaring_core::atmosphere::layers::{self, Layers, SLOTS, TURNS};
use soaring_core::geo::{EQUATOR, Frame, Geodetic, square};
use std::sync::mpsc::{Receiver, channel};

/// Sends the layers of cloud far above the thermals to the graphics card, and their shade on the ground.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct LayerView {
    /// The two maps of what is `shown`.
    covers: Option<Gd<ImageTexture>>,
    shade: Option<Gd<ImageTexture>>,
    shown: Option<Shade>,
    /// The next shade, on its way.
    coming: Option<Receiver<Shade>>,
}

/// The light that all layers let through to the ground, at two times, and what takes too long to be worked out between two
/// frames.
struct Shade {
    /// Hour, UTC, of the first.
    hour: f64,
    /// Cells around the earth, and the south-west one.
    around: f64,
    corner: [i64; 2],
    /// For each cell: all light, and what comes straight from the sun, at the first time, then at the second.
    cells: Vec<[u8; 4]>,
    /// At the first time, how much of the sky each layer covers over the country, on a map with `COLUMNS` along each side.
    /// Then cells of the country around the earth, its south-west one, and how many it has along each side.
    covers: Vec<[u8; 4]>,
    country: (f64, [i64; 2], usize),
    /// Part of the sunlight that each lets through on average: all of it, and what comes straight from the sun.
    usual: [[f32; 2]; SLOTS],
}

/// Columns of the map of the covers along each side.
const COLUMNS: usize = 128;
/// Cells of the map of the shade along each side, their width, metres, and hours between its two times.
const CELLS: usize = 256;
const WIDTH: f64 = 500.0;
const SHADE_EVERY: f64 = 6.0 / 3600.0;
/// Height above the sea for which it is right, metres.
const GROUND: f64 = 400.0;

impl Shade {
    fn of(times: [(Layers, [f64; 3]); 2], hour: f64, around: f64, corner: [i64; 2]) -> Self {
        let byte = |v: f32| (v * 255.0).round() as u8;
        let cells = (0..CELLS * CELLS).map(|c| {
            let [x, y] = [c % CELLS, c / CELLS];
            let place = [x as i64 + corner[0], y as i64 + corner[1]].map(|a| (a as f64 + 0.5) / around);
            let [a, b] = times
                .each_ref()
                .map(|(layers, sun)| layers.sunlight((place[0], 1.0 - place[1]), GROUND, *sun, WIDTH));
            [a[0], a[1], b[0], b[1]].map(byte)
        });
        let (now, sun) = &times[0];
        let country = now.map().map_or((1.0, [0, 0], 1), |m| (m.around, m.corner, m.n));
        let step = country.2 as f64 / COLUMNS as f64;
        let covers = (0..COLUMNS * COLUMNS).map(|c| {
            let [x, y] = [c % COLUMNS, c / COLUMNS].map(|a| (a as f64 + 0.5) * step);
            let at = [x + country.1[0] as f64, y + country.1[1] as f64].map(|a| a / country.0);
            std::array::from_fn(|slot| byte(now.cover(slot, (at[0], 1.0 - at[1])) as f32))
        });
        let usual = std::array::from_fn(|slot| now.usual_light(slot, sun[2]));
        Self { hour, around, corner, cells: cells.collect(), covers: covers.collect(), country, usual }
    }

    /// Where a place is on the map, from 0 to 1, and the part of it that a metre takes there.
    fn at(&self, (x, y): (f64, f64), lat: f64) -> ([f64; 2], f64) {
        let whole = CELLS as f64;
        let at = [x * self.around - self.corner[0] as f64, (1.0 - y) * self.around - self.corner[1] as f64];
        (at.map(|a| a / whole), self.around / (EQUATOR * lat.cos()) / whole)
    }

    /// Whether it is of no use any more to a camera at a place: too old, not yet true, or too far away.
    fn is_lost(&self, hour: f64, place: (f64, f64), lat: f64) -> bool {
        let ([x, y], _) = self.at(place, lat);
        !(self.hour - 0.1 * SHADE_EVERY..self.hour + 20.0 * SHADE_EVERY).contains(&hour)
            || (x - 0.5).hypot(y - 0.5) > 0.3
    }
}

fn place_of(terrain: &Gd<Terrain>, position: Vector3) -> Geodetic {
    let p = DVec3::new(position.x as f64, position.y as f64, position.z as f64);
    Geodetic::from_ecef(terrain.bind().frame().to_ecef(p))
}

#[godot_api]
impl LayerView {
    /// The picture that their shapes are drawn from: see `Shapes` in layers.rs of the core.
    #[func]
    fn shapes() -> Option<Gd<ImageTexture>> {
        let (side, bytes) = (layers::SIDE as i32, PackedByteArray::from(layers::picture()));
        let mut image = Image::create_from_data(side, side, false, Format::RGBA8, &bytes)?;
        image.generate_mipmaps();
        ImageTexture::create_from_image(&image)
    }

    /// The picture that the lumps of sheets of low cloud are drawn from: see `picture_of_lumps` in layers.rs of the core.
    #[func]
    fn lumps() -> Option<Gd<ImageTexture>> {
        let bytes: Vec<u8> =
            layers::picture_of_lumps().iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        let side = layers::LUMPS_SIDE as i32;
        let mut image =
            Image::create_from_data(side, side, false, Format::RGF, &PackedByteArray::from(bytes))?;
        image.convert(Format::RGH);
        image.generate_mipmaps();
        ImageTexture::create_from_image(&image)
    }

    /// What the shaders need to draw them as seen from `camera`. `skies` holds for each its height, how much light its
    /// thickest parts stop, 0 if there is none, and where the camera is on the picture of the shapes; `axes` what part of
    /// that picture a metre eastwards, then northwards, crosses, along and across the wind; `light` the part of the
    /// sunlight that those above leave to it. `covers` is a map of how much of the sky each covers, `covers_place` where
    /// the camera is on it, with the part of it that a metre takes. `shade` is a map of the light that comes through all of
    /// them, `shade_place` the same for it, but for the light that reaches the camera, and `shade_part` how far it is from
    /// its first time to its second. That place moves by `shade_east` and `shade_north` for each metre of the world, and
    /// eastwards and northwards by `shade_lean` for each metre down, whose third number is the height of the lowest layer.
    /// `usual` is the part of the light that comes through all of them on average. `over` is the part that comes through
    /// those above the camera on average, and `here` what really does where it is: all of it, and what comes straight from
    /// the sun. Then the camera's `height`, `east`, `north` and `up`. Empty without any.
    #[func]
    fn update(&mut self, flight: Gd<GliderFlight>, terrain: Gd<Terrain>, camera: Vector3) -> VarDictionary {
        let flight = flight.bind();
        let hour = flight.hour();
        let now = flight.layers(hour);
        if !now.is_any() {
            (self.shown, self.coming) = (None, None);
            return VarDictionary::new();
        }
        let eye = place_of(&terrain, camera);
        let turn = Frame::at(eye).axes.transpose() * terrain.bind().frame().axes;
        let row = |i: usize, sign: f64| {
            let r = turn.row(i) * sign;
            Vector3::new(r.x as f32, r.y as f32, r.z as f32)
        };
        let place = square(eye.lat, eye.lon);
        // Parts of the map of the earth that a metre takes.
        let metre = 1.0 / (EQUATOR * eye.lat.cos());

        self.cast(&flight, hour, place, eye.lat);
        let (Some(shade), Some(shown), Some(covers)) = (&self.shade, &self.shown, &self.covers) else {
            return VarDictionary::new();
        };
        let (mut skies, mut axes) = (PackedVector4Array::new(), PackedVector4Array::new());
        let (mut parts, mut mist) = (PackedVector4Array::new(), [0.0f32; SLOTS]);
        let mut light = [1.0f32; SLOTS];
        for (slot, layer) in now.layers.iter().enumerate() {
            let depth = if layer.cover > 0.0 { layer.depth(slot) as f32 } else { 0.0 };
            let [here, east, north] = [[0.0, 0.0], [1000.0, 0.0], [0.0, 1000.0]]
                .map(|[e, n]| now.at(slot, (place.0 + e * metre, place.1 - n * metre)));
            let [x, y] = here.map(|a| a.rem_euclid(TURNS) as f32);
            skies.push(Vector4::new(layer.height() as f32, depth, x, y));
            let [a, b, c, d] = [east[0] - here[0], north[0] - here[0], east[1] - here[1], north[1] - here[1]]
                .map(|v| (v / 1000.0) as f32);
            axes.push(Vector4::new(a, b, c, d));
            let [above, under] = layer.around(eye.height);
            parts.push(Vector4::new(above.0 as f32, under.0 as f32, above.1 as f32, under.1 as f32));
            mist[slot] = now.stops(slot, place, eye.height) as f32;
            light[..slot].iter_mut().for_each(|l| *l *= shown.usual[slot][0]);
        }

        let (around, corner, n) = shown.country;
        let on_covers = [place.0 * around - corner[0] as f64, (1.0 - place.1) * around - corner[1] as f64];
        let on_covers = on_covers.map(|a| (a / n as f64) as f32);

        let ([x, y], shade_metre) = shown.at(place, eye.lat);
        let sun = flight.sun_over(place, hour);
        let [all, straight] = now.sunlight(place, eye.height, sun, 100.0);
        // Light goes down along the rays of the sun: whoever is higher gets that of a place further on.
        let lean = [0, 1].map(|i| sun[i] / sun[2].max(0.1));
        let [x, y] = [
            x - lean[0] * (eye.height - GROUND) * shade_metre,
            y - lean[1] * (eye.height - GROUND) * shade_metre,
        ];
        let along = |axis: usize| {
            let level = [row(0, 1.0), row(2, -1.0)][axis];
            (level - row(1, 1.0) * lean[axis] as f32) * shade_metre as f32
        };
        // What the lowest of them hides from the sun is below it only.
        let lowest = now.layers.iter().filter(|l| l.cover > 0.0).map(|l| l.height()).fold(f64::MAX, f64::min);
        let over = |what: usize| -> f32 {
            let left = now.layers.iter().zip(&shown.usual).map(|(layer, usual)| {
                let above = (layer.top - eye.height) / (layer.top - layer.base).max(1.0);
                1.0 + (usual[what] - 1.0) * above.clamp(0.0, 1.0) as f32
            });
            left.product()
        };
        vdict! {
            "skies" => &skies,
            "axes" => &axes,
            "parts" => &parts,
            "mist" => Vector4::new(mist[0], mist[1], mist[2], mist[3]),
            "light" => Vector4::new(light[0], light[1], light[2], light[3]),
            "covers" => covers,
            "covers_place" => Vector3::new(on_covers[0], on_covers[1], (metre * around / n as f64) as f32),
            "shade" => shade,
            "shade_place" => Vector3::new(x as f32, y as f32, shade_metre as f32),
            "shade_lean" => Vector3::new(lean[0] as f32, lean[1] as f32, lowest as f32),
            "shade_east" => along(0),
            "shade_north" => along(1),
            "usual" => shown.usual.iter().map(|usual| usual[0]).product::<f32>() as f64,
            "over" => Vector2::new(over(0), over(1)),
            "shade_part" => ((hour - shown.hour) / SHADE_EVERY).clamp(0.0, 1.0),
            "here" => Vector2::new(all, straight),
            "height" => eye.height,
            "east" => row(0, 1.0),
            "north" => row(2, -1.0),
            "up" => row(1, 1.0),
        }
    }

    /// Part of the sunlight that they let through to a place: all of it, and what comes straight from the sun.
    #[func]
    fn sunlight(flight: Gd<GliderFlight>, terrain: Gd<Terrain>, position: Vector3) -> Vector2 {
        let flight = flight.bind();
        let (hour, at) = (flight.hour(), place_of(&terrain, position));
        let place = square(at.lat, at.lon);
        let [all, straight] =
            flight.layers(hour).sunlight(place, at.height, flight.sun_over(place, hour), 50.0);
        Vector2::new(all, straight)
    }
}

impl LayerView {
    /// Sees to the shade: the one on show, and the next, which takes some hundredths of a second.
    fn cast(&mut self, flight: &GliderFlight, hour: f64, place: (f64, f64), lat: f64) {
        // Cells around the earth: those on show, unless the camera has gone so far that they would be too large or small.
        let around = (EQUATOR * lat.cos() / WIDTH).round();
        let around = match &self.shown {
            Some(s) if (s.around / around - 1.0).abs() < 0.02 => s.around,
            _ => around,
        };
        let corner = [place.0, 1.0 - place.1].map(|a| (a * around) as i64 - CELLS as i64 / 2);
        let work = |hour: f64| {
            let times = [hour, hour + SHADE_EVERY].map(|h| (flight.layers(h), flight.sun_over(place, h)));
            move || Shade::of(times, hour, around, corner)
        };
        let next = match &self.shown {
            Some(s) => {
                // After a jump in time or space, the old one stays until there is another: that takes 0.1 s.
                let lost = s.is_lost(hour, place, lat);
                let ends = if lost { hour } else { s.hour + SHADE_EVERY };
                if self.coming.is_none() {
                    let (send, receive) = channel();
                    let work = work(ends.max(hour));
                    let thread = std::thread::Builder::new().name("shade".into());
                    // Without a thread, the shade stays as it is for now.
                    let began = thread.spawn(move || drop(send.send(work())));
                    self.coming = began.is_ok().then_some(receive);
                }
                if hour < ends { None } else { self.coming.as_ref().and_then(|c| c.try_recv().ok()) }
            }
            // At the start, it has to be there at once.
            None => Some(work(hour)()),
        };
        if let Some(next) = next {
            self.coming = None;
            show(&mut self.shade, CELLS as i32, &next.cells);
            show(&mut self.covers, COLUMNS as i32, &next.covers);
            self.shown = Some(next);
        }
    }
}

/// Changes a picture, which the shaders keep, or makes it.
fn show(picture: &mut Option<Gd<ImageTexture>>, side: i32, cells: &[[u8; 4]]) {
    let bytes = PackedByteArray::from(cells.as_flattened());
    let Some(image) = Image::create_from_data(side, side, false, Format::RGBA8, &bytes) else { return };
    match picture {
        Some(picture) => picture.update(&image),
        None => *picture = ImageTexture::create_from_image(&image),
    }
}
