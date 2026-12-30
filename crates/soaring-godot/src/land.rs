use crate::glider::GliderFlight;
use crate::terrain::Terrain;
use glam::DVec3;
use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture};
use godot::prelude::*;
use soaring_core::chart::Chart;
use soaring_core::geo::{EQUATOR, Geodetic, square};
use soaring_core::tileset::Tileset;
use std::sync::Arc;
use std::thread::{JoinHandle, spawn};

/// How far cumulus are drawn, metres: `FAR` in clouds.gdshader.
const FAR: f64 = 60_000.0;
/// How far the camera goes from the middle of the map before another one is made, metres.
const MOVES: f64 = 8_000.0;
/// Points along each side: one for each 140 m or so.
const POINTS: usize = 1024;

/// Sends the height of the land around the camera to the graphics card, for the clouds that touch it.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct LandView {
    shown: Option<Shown>,
    /// The next map, made while the game goes on.
    coming: Option<JoinHandle<Made>>,
}

struct Shown {
    tiles: Arc<Tileset>,
    middle: (f64, f64),
    /// Corners in the north-west and in the south-east.
    corners: [(f64, f64); 2],
    top: f32,
    map: Gd<ImageTexture>,
}

struct Made {
    tiles: Arc<Tileset>,
    middle: (f64, f64),
    chart: Chart,
}

#[godot_api]
impl LandView {
    /// Heights of the land around the `camera`: a `map` in metres above the sea, the highest of them as `top`, and `place`:
    /// where the camera is on it, eastwards and southwards, then the parts of it that a metre crosses in both directions.
    /// Empty before it is known.
    #[func]
    fn update(&mut self, flight: Gd<GliderFlight>, terrain: Gd<Terrain>, camera: Vector3) -> VarDictionary {
        let flight = flight.bind();
        let Some((tiles, _)) = &flight.world else { return VarDictionary::new() };
        let world = terrain.bind().frame();
        let camera = DVec3::new(camera.x as f64, camera.y as f64, camera.z as f64);
        let eye = Geodetic::from_ecef(world.to_ecef(camera));
        let (here, round) = (square(eye.lat, eye.lon), EQUATOR * eye.lat.cos());
        if self.coming.as_ref().is_some_and(|c| c.is_finished()) {
            // One that failed leaves the last map in use.
            if let Some(made) = self.coming.take().and_then(|c| c.join().ok()) {
                self.show(made);
            }
        }
        self.shown.take_if(|s| !Arc::ptr_eq(&s.tiles, tiles));
        let away = |from: (f64, f64)| {
            // The short way round the earth.
            let east = (here.0 - from.0 + 0.5).rem_euclid(1.0) - 0.5;
            east.hypot(here.1 - from.1) * round
        };
        if self.coming.is_none() && self.shown.as_ref().is_none_or(|s| away(s.middle) > MOVES) {
            let tiles = tiles.clone();
            self.coming = Some(spawn(move || {
                let chart = Chart::around(&tiles, here, FAR + MOVES, POINTS);
                Made { tiles, middle: here, chart }
            }));
        }
        let Some(shown) = &self.shown else { return VarDictionary::new() };
        let [(west, north), (east, south)] = shown.corners;
        let (wide, high) = (east - west, south - north);
        let place = [(here.0 - west).rem_euclid(1.0) / wide, (here.1 - north) / high];
        let metre = [wide, high].map(|of| 1.0 / (round * of));
        vdict! {
            "map" => &shown.map,
            "top" => shown.top as f64,
            "place" => Vector4::new(place[0] as f32, place[1] as f32, metre[0] as f32, metre[1] as f32),
        }
    }
}

impl LandView {
    fn show(&mut self, Made { tiles, middle, chart }: Made) {
        let bytes: Vec<u8> = chart.heights.iter().flat_map(|h| h.to_le_bytes()).collect();
        let (width, height) = (chart.width as i32, chart.height as i32);
        let bytes = PackedByteArray::from(bytes);
        let Some(mut image) = Image::create_from_data(width, height, false, Format::RF, &bytes) else {
            return;
        };
        // Cards smooth between half numbers, not always between full ones. They are right to within 4 m.
        image.convert(Format::RH);
        let Some(map) = ImageTexture::create_from_image(&image) else { return };
        let top = chart.heights.iter().copied().fold(0.0, f32::max);
        self.shown = Some(Shown { tiles, middle, corners: chart.corners, top, map });
    }
}
