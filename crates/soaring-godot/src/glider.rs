use crate::terrain::Terrain;
use glam::{DMat3, DVec3};
use godot::prelude::*;
use soaring_core::aero::Controls;
use soaring_core::air::StillAir;
use soaring_core::atmosphere::clouds::Picture;
use soaring_core::atmosphere::live::{Detail, LiveAir, Weather};
use soaring_core::atmosphere::surface::{clear_sky, sun, sun_colour};
use soaring_core::flight::{FIRM, Flight, GRAVITY};
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::twin_iii;
use soaring_core::ground::{ASPHALT, Ground, Runway, SHORT_GRASS, Terrain as TerrainGround};
use soaring_core::hands::{self, Hands};
use soaring_core::tileset::Tileset;
use std::path::Path;
use std::sync::Arc;

/// The glider being flown.
///
/// Set the controls, call `advance` every frame, then place the model with `placement`.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct GliderFlight {
    /// Stick to the right, stick back and right pedal are positive, from -1 to 1.
    #[var]
    aileron: f64,
    #[var]
    elevator: f64,
    #[var]
    rudder: f64,
    /// 0 closed, 1 open.
    #[var]
    airbrakes: f64,
    /// Nose up is positive.
    #[var]
    trim: f64,
    flight: Option<Flight>,
    /// Still air until `start_air` has been called.
    air: Option<LiveAir>,
    weather: Weather,
    /// Hold the stick for people who only have keys.
    hands: Option<Hands>,
    /// The world to land on. There is none until `open_ground` has been called.
    world: Option<(Arc<Tileset>, Vec<Runway>)>,
}

/// Weather described in Godot; anything missing is as usual.
fn weather(numbers: &VarDictionary) -> Weather {
    let usual = Weather::default();
    let number =
        |key: &str, other: f64| numbers.get(key).and_then(|v| v.try_to::<f64>().ok()).unwrap_or(other);
    Weather {
        day: number("day", usual.day),
        hour: number("hour", usual.hour),
        wind_from: number("wind_from", usual.wind_from),
        wind_speed: number("wind_speed", usual.wind_speed * 3.6) / 3.6,
        mixed_to: number("mixed_to", usual.mixed_to),
        temperature: number("temperature", usual.temperature),
        dew_point: number("dew_point", usual.dew_point),
        station: number("station", usual.station),
        ..usual
    }
}

impl GliderFlight {
    /// Time of the air, the clouds just before and after it, and how fast they drift.
    #[allow(clippy::type_complexity)]
    pub fn clouds(&self) -> Option<(f64, [Option<Arc<Picture>>; 2], [f64; 2])> {
        self.air.as_ref().map(|air| {
            let (time, pictures) = air.clouds();
            (time, pictures, air.drift())
        })
    }

    pub fn coming_clouds(&self) -> Option<Arc<Picture>> {
        self.air.as_ref()?.coming_clouds()
    }

    fn hour(&self) -> f64 {
        self.air.as_ref().map_or(self.weather.hour, |air| air.conditions().0)
    }
}

#[godot_api]
impl GliderFlight {
    /// Tells the glider what it can land on: a folder of terrain tiles, and runways as dictionaries
    /// with `ends` (two pairs of latitude and longitude), `width` in metres and `surface`.
    #[func]
    fn open_ground(&mut self, folder: GString, runways: VarArray) {
        let pair = |v: &Variant| {
            let v = v.try_to::<VarArray>().ok()?;
            let of = |i: usize| v.get(i)?.try_to::<f64>().ok();
            Some(Geodetic::from_degrees(of(0)?, of(1)?, 0.0))
        };
        let runway = |v: Variant| {
            let v = v.try_to::<VarDictionary>().ok()?;
            let ends = v.get("ends")?.try_to::<VarArray>().ok()?;
            let hard = v.get("surface").is_some_and(|s| s.to_string() == "asphalt");
            Some(Runway {
                ends: [pair(&ends.get(0)?)?, pair(&ends.get(1)?)?],
                width: v.get("width")?.try_to().ok()?,
                surface: if hard { ASPHALT } else { SHORT_GRASS },
            })
        };
        let strips: Vec<Runway> = runways.iter_shared().filter_map(runway).collect();
        if strips.len() < runways.len() {
            godot_error!("Some runways in {folder} make no sense and are left out");
        }
        match Tileset::open(Path::new(&folder.to_string())) {
            Ok(tiles) => self.world = Some((Arc::new(tiles), strips)),
            Err(error) => godot_error!("Cannot read the ground: {error}"),
        }
    }

    /// Height of the ground above sea level, from the finest relief there is, whether shown or not.
    #[func]
    fn ground_height(&self, latitude: f64, longitude: f64) -> f64 {
        let Some((tiles, _)) = &self.world else { return 0.0 };
        let ground = TerrainGround::new(tiles.clone(), vec![]);
        ground.height(Geodetic::from_degrees(latitude, longitude, 0.0), 0.0, 0.0)
    }

    /// Starts simulating the air around a place. It takes about a minute; see `air_progress`.
    ///
    /// `weather` may hold day (1 to 365), hour (UTC), wind_from (degrees), wind_speed (km/h), mixed_to
    /// (height in metres of the inversion that stops thermals and clouds), temperature and dew_point
    /// (°C near the ground) and station (height of that ground). `detail` is a cell width in metres.
    /// Prepared air is kept in the folder `saved`, so that the same day starts at once next time.
    #[func]
    fn start_air(
        &mut self,
        folder: GString,
        latitude: f64,
        longitude: f64,
        weather: VarDictionary,
        detail: f64,
        saved: GString,
    ) {
        self.air = None;
        self.weather = self::weather(&weather);
        let weather = self.weather.clone();
        // Keep the simulated square about as wide whatever the cells.
        let usual = Detail::default();
        let cells = ((usual.cells as f64 * usual.width / detail / 16.0).round() as usize * 16).max(64);
        let detail = Detail {
            cells,
            width: detail,
            thickness: 0.75 * detail,
            saved: Some(saved.to_string().into()),
            ..usual
        };
        match Tileset::open(Path::new(&folder.to_string())) {
            Ok(tiles) => {
                let place = Geodetic::from_degrees(latitude, longitude, 0.0);
                self.air = Some(LiveAir::start(Arc::new(tiles), weather, detail, place));
            }
            Err(error) => godot_error!("Cannot read the terrain: {error}"),
        }
    }

    /// Height above sea level from which cumulus form in such weather. Above `mixed_to`, the day is blue.
    #[func]
    fn cloud_base(&self, weather: VarDictionary) -> f64 {
        self::weather(&weather).condensation()
    }

    /// The sun: `direction` towards it in the terrain's coordinates, `colour` of its light after
    /// crossing the air, and `strength`, all light on level ground compared with summer noon.
    #[func]
    fn sun(&self, terrain: Gd<Terrain>, latitude: f64, longitude: f64) -> VarDictionary {
        let place = Geodetic::from_degrees(latitude, longitude, 0.0);
        let [east, north, up] = sun(self.weather.day, self.hour(), place.lat, place.lon);
        let local = Frame::at(place).axes * DVec3::new(east, up, -north);
        let d = terrain.bind().frame().axes.transpose() * local;
        let (direct, sky) = clear_sky(up);
        let [red, green, blue] = sun_colour(up).map(|c| c as f32);
        vdict! {
            "direction" => Vector3::new(d.x as f32, d.y as f32, d.z as f32),
            "colour" => Color::from_rgb(red, green, blue),
            "strength" => (direct * up.max(0.0) + sky) / 1000.0,
        }
    }

    /// From 0 to 1. The glider can start when it reaches 1.
    #[func]
    fn air_progress(&self) -> f64 {
        self.air.as_ref().map_or(1.0, |air| air.progress() as f64)
    }

    /// Arrows that show the air around the glider: 16 numbers each, for a `MultiMesh` with colours.
    /// Coordinates are relative to `air_frame`. Red rises, blue sinks.
    #[func]
    fn air_arrows(&self) -> PackedFloat32Array {
        let Some(patch) = self.air.as_ref().and_then(|air| air.patch()) else {
            return PackedFloat32Array::new();
        };
        let mut numbers = Vec::new();
        for ([x, y, z], [east, north, up]) in patch.0.arrows(patch.1) {
            // Red or blue is the strength of lift or sink; weak air is left out.
            let strength = (up.abs() / 4.0).min(1.0);
            if up.abs() < 1.0 {
                continue;
            }
            let along = Vector3::new(east, up, -north);
            let long = along.normalized();
            let side = long.cross(Vector3::new(0.31, 0.17, 0.93)).normalized();
            let other = long.cross(side);
            let (thick, length) = (3.0 + 5.0 * strength, 12.0 * along.length().min(6.0));
            let (a, b, c) = (side * thick, long * length, other * thick);
            numbers.extend([a.x, b.x, c.x, x, a.y, b.y, c.y, y, a.z, b.z, c.z, z]);
            numbers.extend(if up > 0.0 { [0.95, 0.25, 0.1] } else { [0.15, 0.4, 1.0] });
            numbers.push(0.15 + 0.6 * strength);
        }
        numbers.into()
    }

    /// Where the coordinates of `air_arrows` start.
    #[func]
    fn air_frame(&self, terrain: Gd<Terrain>) -> Transform3D {
        let Some(patch) = self.air.as_ref().and_then(|air| air.patch()) else { return Transform3D::IDENTITY };
        crate::terrain::placement(&terrain.bind().frame(), &patch.0.frame())
    }

    /// Starts in a steady glide. Angles in degrees, height in metres above sea level, speed in km/h.
    #[func]
    fn start(&mut self, latitude: f64, longitude: f64, height: f64, heading: f64, speed: f64) {
        let place = Geodetic::from_degrees(latitude, longitude, height);
        let (heading, speed) = (heading.to_radians(), speed / 3.6);
        let mut flight = match self.air.as_mut().and_then(|air| air.advance(0.0, place, None)) {
            Some(air) => Flight::new(twin_iii(), place, heading, speed, &air),
            None => Flight::new(twin_iii(), place, heading, speed, &StillAir),
        };
        let c = flight.controls;
        (self.aileron, self.elevator, self.rudder) = (c.aileron, c.elevator, c.rudder);
        (self.airbrakes, self.trim) = (c.airbrakes, c.trim);
        if let Some((tiles, runways)) = &self.world {
            flight.ground = Some(Box::new(TerrainGround::new(tiles.clone(), runways.clone())));
        }
        self.flight = Some(flight);
        self.hands = None;
    }

    #[func]
    fn advance(&mut self, seconds: f64) {
        let Some(flight) = &mut self.flight else { return };
        flight.controls = Controls {
            aileron: self.aileron.clamp(-1.0, 1.0),
            elevator: self.elevator.clamp(-1.0, 1.0),
            rudder: self.rudder.clamp(-1.0, 1.0),
            airbrakes: self.airbrakes.clamp(0.0, 1.0),
            trim: self.trim.clamp(-1.0, 1.0),
        };
        // After a long freeze, slow down rather than catch up all at once.
        let seconds = seconds.min(0.1);
        let place = Geodetic::from_ecef(flight.state.position);
        let ground = flight.ground_height();
        match self.air.as_mut().and_then(|air| air.advance(seconds, place, ground)) {
            Some(air) => flight.advance(seconds, &air),
            None => flight.advance(seconds, &StillAir),
        }
    }

    /// Where to draw the glider, in the terrain's coordinates. The origin is the centre of gravity.
    #[func]
    fn placement(&self, terrain: Gd<Terrain>) -> Transform3D {
        let Some(flight) = &self.flight else { return Transform3D::IDENTITY };
        let (origin, attitude) = flight.shown();
        crate::terrain::placement(
            &terrain.bind().frame(),
            &Frame { origin, axes: DMat3::from_quat(attitude) },
        )
    }

    /// Position of the datum (wing leading edge at the root) from the centre of gravity.
    #[func]
    fn datum(&self) -> Vector3 {
        let g = twin_iii();
        Vector3::new(0.0, g.cg_below as f32, -g.cg_aft as f32)
    }

    /// Right half of the wing, one entry per station: distance out, chord, leading edge aft of the datum, incidence in degrees.
    #[func]
    fn wing_shape(&self) -> PackedVector4Array {
        twin_iii()
            .wing
            .iter()
            .map(|s| Vector4::new(s.span as f32, s.chord as f32, s.leading_edge as f32, s.incidence as f32))
            .collect()
    }

    /// Where to put the stick, right and back, to follow arrow keys: -1, 0 or 1 in each direction.
    /// Keys say where the wings and the nose should go, and the glider stays there afterwards.
    #[func]
    fn hands(&mut self, keys: Vector2, seconds: f64) -> Vector2 {
        let Some(flight) = &self.flight else { return Vector2::ZERO };
        let hands = self.hands.get_or_insert_with(|| Hands::new(flight));
        let [right, back] = hands.stick([keys.x as f64, keys.y as f64], flight, seconds);
        Vector2::new(right as f32, back as f32)
    }

    /// Tells the hands that somebody else has the stick. Next time, they keep the glider as they find it.
    #[func]
    fn let_go(&mut self) {
        self.hands = None;
    }

    /// Where to put the pedals when nobody has any.
    #[func]
    fn feet(&self, aileron: f64) -> f64 {
        self.flight.as_ref().map_or(0.0, |flight| hands::feet(aileron, flight))
    }

    /// The wheels: `middle` from the datum, `radius`, and whether the pedals steer it.
    #[func]
    fn wheels(&self) -> Array<VarDictionary> {
        let wheel = |w: &soaring_core::gear::Wheel| {
            let middle = Vector3::new(0.0, w.height as f32, w.aft as f32);
            vdict! { "middle" => middle, "radius" => w.radius, "steering" => w.steering }
        };
        twin_iii().wheels.iter().map(wheel).collect()
    }

    /// How far each wheel is pushed up now, metres.
    #[func]
    fn wheels_pushed(&self) -> PackedFloat32Array {
        let Some(flight) = &self.flight else { return PackedFloat32Array::new() };
        let wheels = flight.airframe.glider.wheels;
        let pushed = wheels.iter().zip(flight.contacts.loads()).map(|(w, load)| (load / w.stiffness) as f32);
        pushed.collect()
    }

    /// The last landing, or nothing before the first touch: `airspeed` in km/h and `sink` in m/s at that
    /// instant, the `hardest` load in g, `distance` rolled in metres, whether it has `stopped`, `on` what,
    /// and what is `broken`, if anything.
    #[func]
    fn landing(&self) -> VarDictionary {
        let Some(flight) = &self.flight else { return VarDictionary::new() };
        let Some(l) = flight.landing else {
            // It may hit a tree long before the ground.
            return flight.damage().map_or_else(VarDictionary::new, |d| {
                vdict! { "broken" => d.part, "against" => d.on }
            });
        };
        let place = Geodetic::from_ecef(flight.state.position);
        let surface = flight.ground.as_ref().map(|g| g.surface(place, 0.0, 0.0));
        let broken = flight.damage();
        vdict! {
            "airspeed" => l.airspeed * 3.6,
            "sink" => l.sink,
            "firm" => FIRM,
            "hardest" => l.hardest,
            "distance" => l.distance,
            "stopped" => l.stopped,
            "on" => surface.map_or("", |s| s.name),
            "broken" => broken.map_or("", |d| d.part),
            "against" => broken.map_or("", |d| d.on),
        }
    }

    /// Wind at a place near the glider: its speed in km/h and where it comes from in degrees. Empty when
    /// the place is too far to know.
    #[func]
    fn wind_at(&self, latitude: f64, longitude: f64, height: f64) -> PackedFloat64Array {
        let place = Geodetic::from_degrees(latitude, longitude, height);
        let wind = match &self.air {
            Some(air) => air.wind_at(place),
            None => Some([0.0; 3]),
        };
        let Some([east, north, _]) = wind else { return PackedFloat64Array::new() };
        let from = (-east).atan2(-north).to_degrees().rem_euclid(360.0);
        PackedFloat64Array::from([east.hypot(north) * 3.6, from])
    }

    /// Speeds in km/h, heights in metres, climb in m/s, angles in degrees. `ground_speed` is in m/s, and
    /// `wheels` is the weight they carry compared with that of the glider.
    #[func]
    fn readings(&self) -> VarDictionary {
        let Some(flight) = &self.flight else { return VarDictionary::new() };
        let r = flight.readings;
        let g = &flight.airframe.glider;
        let place = Geodetic::from_ecef(flight.state.position);
        let axes = Frame::at(place).axes.transpose() * DMat3::from_quat(flight.state.attitude);
        let nose = -axes.z_axis;
        let level = nose.cross(DVec3::Y).normalize_or_zero();
        let (hour, thermals) = self.air.as_ref().map_or((self.weather.hour, 0.0), |air| air.conditions());
        let wind = flight.wind();
        vdict! {
            "airspeed" => r.indicated_airspeed * 3.6,
            "never_exceed" => g.never_exceed,
            "height" => r.height,
            "climb" => r.climb,
            "vario" => r.vario,
            "sideslip" => r.sideslip,
            "load" => r.load_factor,
            "clearance" => r.clearance,
            "ground_speed" => r.ground_speed,
            "wheels" => flight.contacts.loads().sum::<f64>() / (g.mass * GRAVITY),
            "hour" => hour,
            "thermals" => thermals as f64,
            "wind_speed" => wind.x.hypot(wind.z) * 3.6,
            "wind_from" => (-wind.x).atan2(wind.z).to_degrees().rem_euclid(360.0),
            "lift" => wind.y,
            "heading" => nose.x.atan2(-nose.z).to_degrees().rem_euclid(360.0),
            "bank" => (-axes.x_axis.y).atan2(axes.x_axis.dot(level)).to_degrees(),
            "pitch" => nose.y.clamp(-1.0, 1.0).asin().to_degrees(),
        }
    }
}
