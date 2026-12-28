use crate::glider::GliderFlight;
use crate::terrain::Terrain;
use glam::DVec3;
use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture};
use godot::prelude::*;
use soaring_core::atmosphere::fog::Foggy;
use soaring_core::atmosphere::layers::TURNS;
use soaring_core::geo::{EQUATOR, Frame, Geodetic, square};

/// Sends fog and low cloud to the graphics card.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct FogView {
    map: Option<Gd<ImageTexture>>,
    /// Hour that the map shows, and its corner in the grid of the whole earth.
    shown: Option<(f64, [i64; 2])>,
    extent: (f32, f32),
    /// Columns that have some, in cells from the south-west.
    some: Vec<[f64; 2]>,
    /// How near and how far it is in each direction, and from where that is so, in cells.
    ways: Option<Gd<ImageTexture>>,
    seen_from: Option<[f64; 2]>,
    /// How far the wind has carried its shapes, metres.
    drifted: [f64; 2],
}

/// Hours after which a new map is made.
const EVERY: f64 = 2.0 / 3600.0;
/// The shapes on its top come back after so many cells of the country.
const REPEATS: f64 = 4.0;
/// Directions, from the east through the north, and how far the camera moves before they are looked at again, in cells.
const WAYS: usize = 512;
const MOVES: f64 = 0.1;

#[godot_api]
impl FogView {
    /// What the shaders need to draw it as seen from `camera`: the `map`, whose red, green, blue and alpha are the lower side
    /// and the top above the sea, metres, light stopped per metre, and how much of the sky is covered; `gaps`, where the
    /// camera is on the picture from which gaps are made, and how far eastwards and northwards the light goes for each metre
    /// down; `gaps_axes`, what part of that picture a metre eastwards, then northwards, crosses; `cover` where the camera is;
    /// `place` of the camera on it and, for the shapes, `shape`;
    /// parts of the map per `metre` and how many times the shapes go across it, `repeats`; the `low` and `high` ends of
    /// all of it; the camera's `height`, `east`, `north` and `up`; and light stopped per metre where it is, `here`, and as
    /// `over` above it. `ways` holds how near and how far it is, metres over the ground, in each direction from the east
    /// through the north. Empty without any.
    #[func]
    fn update(&mut self, flight: Gd<GliderFlight>, terrain: Gd<Terrain>, camera: Vector3) -> VarDictionary {
        let bound = flight.bind();
        let Some((foggy, hour)) = bound.fog() else {
            self.shown = None;
            return VarDictionary::new();
        };
        let old = self
            .shown
            .is_none_or(|(shown, corner)| (hour - shown).abs() >= EVERY || corner != foggy.fogs[1].corner);
        if old {
            if let Some((shown, _)) = self.shown {
                let seconds = ((hour - shown) * 3600.0).clamp(0.0, 60.0);
                let drift = bound.drift();
                (0..2).for_each(|i| self.drifted[i] += drift[i] * seconds);
            }
            self.draw(&foggy, hour);
        }
        let world = terrain.bind().frame();
        let eye = DVec3::new(camera.x as f64, camera.y as f64, camera.z as f64);
        let eye = Geodetic::from_ecef(world.to_ecef(eye));
        let turn = Frame::at(eye).axes.transpose() * world.axes;
        let row = |i: usize, sign: f64| {
            let r = turn.row(i) * sign;
            Vector3::new(r.x as f32, r.y as f32, r.z as f32)
        };
        let place = square(eye.lat, eye.lon);
        let (cells, wide) = foggy.cells_at(place, eye.lat);
        let n = foggy.fogs[1].n as f64;
        let corner = foggy.fogs[1].corner;
        if self.seen_from.is_none_or(|from| (from[0] - cells[0]).hypot(from[1] - cells[1]) > MOVES) {
            self.look_around(cells, wide / n);
        }
        let (Some(map), Some(ways)) = (&self.map, &self.ways) else { return VarDictionary::new() };
        let shape = [0, 1].map(|i| {
            let far = (cells[i] + corner[i] as f64) - self.drifted[i] / wide * n;
            (far / REPEATS).rem_euclid(1.0) as f32
        });
        let bank = foggy.at(place, hour);
        let metre = 1.0 / (EQUATOR * eye.lat.cos());
        let [here, one_east, one_north] = [[0.0, 0.0], [1000.0, 0.0], [0.0, 1000.0]]
            .map(|[e, n]| foggy.on_picture((place.0 + e * metre, place.1 - n * metre), hour));
        let [x, y] = here.map(|a| a.rem_euclid(TURNS) as f32);
        let axes =
            [one_east[0] - here[0], one_north[0] - here[0], one_east[1] - here[1], one_north[1] - here[1]]
                .map(|v| (v / 1000.0) as f32);
        let sun = bound.sun_over(place, hour);
        let lean = [0, 1].map(|i| (sun[i] / sun[2].max(0.1)) as f32);
        vdict! {
            "gaps" => Vector4::new(x, y, lean[0], lean[1]),
            "gaps_axes" => Vector4::new(axes[0], axes[1], axes[2], axes[3]),
            "cover" => bank.cover as f64,
            "map" => map,
            "ways" => ways,
            "place" => Vector2::new((cells[0] / n) as f32, (cells[1] / n) as f32),
            "shape" => Vector2::new(shape[0], shape[1]),
            "metre" => 1.0 / wide,
            "repeats" => n / REPEATS,
            "low" => self.extent.0 as f64,
            "high" => self.extent.1 as f64,
            "height" => eye.height,
            "east" => row(0, 1.0),
            "north" => row(2, -1.0),
            "up" => row(1, 1.0),
            "here" => foggy.look(place, eye.height as f32, hour).stops as f64,
            "over" => bank.above(eye.height as f32) as f64,
        }
    }

    /// How many times the light that would come from straight above is stopped on the way from the sun to a place.
    #[func]
    fn over(&self, flight: Gd<GliderFlight>, terrain: Gd<Terrain>, position: Vector3) -> f64 {
        let flight = flight.bind();
        let Some((foggy, hour)) = flight.fog() else { return 0.0 };
        let p = DVec3::new(position.x as f64, position.y as f64, position.z as f64);
        let place = Geodetic::from_ecef(terrain.bind().frame().to_ecef(p));
        let at = square(place.lat, place.lon);
        foggy.towards_sun(at, place.height as f32, hour, flight.sun_over(at, hour)) as f64
    }
}

impl FogView {
    fn draw(&mut self, foggy: &Foggy, hour: f64) {
        let banks = foggy.all(hour);
        let n = foggy.fogs[1].n as i32;
        let mut extent = (f32::MAX, f32::MIN);
        let mut bytes = Vec::with_capacity(banks.len() * 16);
        self.some.clear();
        self.seen_from = None;
        for (c, bank) in banks.iter().enumerate() {
            if bank.stops > 0.0 {
                self.some.push([c % n as usize, c / n as usize].map(|i| i as f64 + 0.5));
                extent = (extent.0.min(bank.base), extent.1.max(bank.top));
            }
            for value in [bank.base, bank.top, bank.stops, bank.cover] {
                bytes.extend(value.to_le_bytes());
            }
        }
        self.shown = Some((hour, foggy.fogs[1].corner));
        self.extent = extent;
        // Graphics cards filter numbers of 16 bits faster. They are still right to within a metre or two.
        show(&mut self.map, n, n, Format::RGBAF, Some(Format::RGBAH), bytes);
    }

    /// Finds how near and how far it is in each direction from a place, for the shaders to look nowhere else.
    fn look_around(&mut self, from: [f64; 2], metres: f64) {
        // A column shows up to the middle of the next ones, and the camera moves a little.
        const REACH: f64 = std::f64::consts::SQRT_2 + 2.0 * MOVES;
        let mut ways = vec![[f32::MAX, 0.0]; WAYS];
        for at in &self.some {
            let [east, north] = [0, 1].map(|i| at[i] - from[i]);
            let far = east.hypot(north);
            // The size of cells differs by a few percent between the south and the north.
            let [near, end] =
                [0.95 * (far - REACH).max(0.0), 1.05 * (far + REACH)].map(|d| (d * metres) as f32);
            let half = if far > REACH { (REACH / far).asin() } else { std::f64::consts::PI };
            let turn = WAYS as f64 / std::f64::consts::TAU;
            let (middle, half) = (north.atan2(east) * turn, (half * turn).min(WAYS as f64 / 2.0));
            for way in (middle - half).floor() as i64..=(middle + half).floor() as i64 {
                let way = &mut ways[way.rem_euclid(WAYS as i64) as usize];
                *way = [way[0].min(near), way[1].max(end)];
            }
        }
        self.seen_from = Some(from);
        let bytes = ways.as_flattened().iter().flat_map(|v| v.to_le_bytes()).collect();
        show(&mut self.ways, WAYS as i32, 1, Format::RGF, None, bytes);
    }
}

/// Changes a picture, which the shaders keep, or makes it. It is given to them in the form `kept`, if there is one.
fn show(
    picture: &mut Option<Gd<ImageTexture>>,
    wide: i32,
    high: i32,
    format: Format,
    kept: Option<Format>,
    bytes: Vec<u8>,
) {
    let bytes = PackedByteArray::from(bytes);
    let Some(mut image) = Image::create_from_data(wide, high, false, format, &bytes) else { return };
    if let Some(kept) = kept {
        image.convert(kept);
    }
    match picture {
        Some(picture) => picture.update(&image),
        None => *picture = ImageTexture::create_from_image(&image),
    }
}
