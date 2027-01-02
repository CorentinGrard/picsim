use crate::flights::Replay;
use crate::terrain::Terrain;
use glam::{DMat3, DVec3};
use godot::prelude::*;
use soaring_core::aero::{Airframe, Controls};
use soaring_core::air::{Air, Arriving, CalmAir, standard};
use soaring_core::atmosphere::climate;
use soaring_core::atmosphere::clouds::Picture;
use soaring_core::atmosphere::course::{Course, Soundings};
use soaring_core::atmosphere::fog::Foggy;
use soaring_core::atmosphere::layers::Layers;
use soaring_core::atmosphere::live::{Detail, LiveAir, Patch, Weather, is_kept};
use soaring_core::atmosphere::local::Sky;
use soaring_core::atmosphere::real_day::{Hour, Level, Profile, RealDay, Said};
use soaring_core::atmosphere::storms::Stormy;
use soaring_core::atmosphere::surface::{clear_sky, sun, sun_colour};
use soaring_core::atmosphere::swell::Swell;
use soaring_core::chart::Chart;
use soaring_core::computer;
use soaring_core::flight::{FELT, FIRM, Flight, GRAVITY};
use soaring_core::geo::{Frame, Geodetic, from_square, square};
use soaring_core::glider::{Build, Glider, Shape, twin_iii};
use soaring_core::gliders::{self, PILOT};
use soaring_core::ground::{ASPHALT, Ground, Runway, SHORT_GRASS, Terrain as TerrainGround};
use soaring_core::hands::{self, Hands};
use soaring_core::lessons::Coach;
use soaring_core::looks::{Side, Tip};
use soaring_core::recording::Recording;
use soaring_core::tileset::Tileset;
use soaring_core::windsock::{self, Windsock};
use soaring_core::yarn::{self, Yarn};
use std::path::PathBuf;
use std::sync::Arc;

thread_local! {
    /// What was found out about gliders with their load, by name and kilograms of people and water: it takes a moment.
    static FOUND: std::cell::RefCell<std::collections::HashMap<(String, i64, i64), Found>> = Default::default();
}

/// See `GliderFlight::performance`.
#[derive(Clone)]
struct Found {
    can: gliders::Performance,
    mass: f64,
    loading: f64,
    fastest: f64,
    polar: Vec<Vector2>,
}

impl Found {
    fn of(glider: Glider) -> Self {
        let (mass, fastest) = (glider.mass, glider.never_exceed);
        let loading = mass / area(&glider);
        let frame = Airframe::new(glider);
        let can = gliders::performance(&frame);
        let speeds: Vec<f64> = (0..18)
            .map(|i| can.slowest * 1.02 + (0.95 * fastest - can.slowest) * (i as f64 / 17.0).powf(1.3))
            .collect();
        let glides = speeds.iter().zip(gliders::glides_at(&frame, &speeds));
        let polar =
            glides.filter_map(|(speed, t)| t.map(|t| Vector2::new(*speed as f32, t.sink as f32))).collect();
        Self { can, mass, loading, fastest, polar }
    }
}

/// The glider being flown.
///
/// Set the controls, call `advance` every frame, then place the model with `placement`.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct GliderFlight {
    /// Stick to the right, stick back and right pedal are positive, from -1 to 1.
    #[var]
    pub(crate) aileron: f64,
    #[var]
    pub(crate) elevator: f64,
    #[var]
    pub(crate) rudder: f64,
    /// 0 closed, 1 open.
    #[var]
    pub(crate) airbrakes: f64,
    /// Nose up is positive.
    #[var]
    pub(crate) trim: f64,
    /// Degrees down, one of the settings of the glider.
    #[var]
    pub(crate) flaps: f64,
    /// Whether the flaps follow the speed by themselves.
    #[var]
    #[init(val = true)]
    automatic_flaps: bool,
    #[var]
    pub(crate) wheel_up: bool,
    /// Pressure at sea level set on the altimeter, hPa.
    #[var]
    #[init(val = 1013.0)]
    pub(crate) subscale: f64,
    /// The one being flown, or the next.
    #[init(val = twin_iii())]
    pub(crate) glider: Glider,
    pub(crate) flight: Option<Flight>,
    /// Still air until `start_air` has been called.
    pub(crate) air: Option<LiveAir>,
    /// The weather from the start of the flight on.
    #[init(val = Weather::default().into())]
    pub(crate) course: Course,
    /// Its pressure and warmth, which are there before its air. Without weather, those of the standard atmosphere.
    day: Option<Soundings>,
    pub(crate) waits: bool,
    pub(crate) yarn: Option<Yarn>,
    /// Hold the stick for people who only have keys.
    pub(crate) hands: Option<Hands>,
    /// Load factor over the last two seconds or so.
    pub(crate) load: f64,
    /// The world to land on. There is none until `open_ground` has been called.
    pub(crate) world: Option<(Arc<Tileset>, Vec<Runway>)>,
    socks: Vec<Windsock>,
    /// This flight so far.
    pub(crate) kept: Recording,
    /// The flight that is shown again, if any.
    pub(crate) replay: Option<Replay>,
    /// The instructor, during a lesson.
    pub(crate) coach: Option<Coach>,
    /// How far the clock is ahead of that of the air, hours, after taking over from the middle of a flight.
    pub(crate) ahead: f64,
    /// How much of the wind has come to a glider that already flew in still air, from 0 to 1.
    #[init(val = 1.0)]
    arrived: f64,
}

/// Weather described in Godot; anything missing is as usual. The sea and the soil are then not numbers: see `ground_of`.
fn weather(numbers: &VarDictionary) -> Weather {
    let usual = Weather::default();
    // Godot keeps 330 and 330.0 apart.
    let number = |key: &str, other: f64| {
        let value = numbers.get(key);
        value
            .and_then(|v| v.try_to().ok().or_else(|| v.try_to::<i64>().ok().map(|i| i as f64)))
            .unwrap_or(other)
    };
    Weather {
        day: number("day", usual.day),
        hour: number("hour", usual.hour),
        wind_from: number("wind_from", usual.wind_from),
        wind_speed: number("wind_speed", usual.wind_speed * 3.6) / 3.6,
        wind_aloft: number("wind_aloft", number("wind_speed", usual.wind_aloft * 3.6)) / 3.6,
        mixed_to: number("mixed_to", usual.mixed_to),
        temperature: number("temperature", usual.temperature),
        dew_point: number("dew_point", usual.dew_point),
        station: number("station", usual.station),
        moist_at: number("moist_at", usual.moist_at),
        pressure: number("pressure", usual.pressure),
        profile: profile(numbers),
        middle: number("middle", 0.0),
        high: number("high", 0.0),
        low: number("low", 0.0),
        rain: number("rain", 0.0),
        sea: number("sea", f64::NAN),
        soil: number("soil", f64::NAN),
        ..usual
    }
    .unstable(number("storms", 0.0))
    .within_reason()
}

/// Coldest sea that somebody may choose, °C. Below, and with a soil below 0, both are as usual at that time of the year.
const COLDEST: f64 = 5.0;

/// The same weather with what the sea and the soil are usually like at a place, unless they were chosen.
fn ground_of(weather: Weather, place: Geodetic) -> Weather {
    let [sea, soil] = usual_ground(weather.day, place);
    Weather {
        sea: if weather.sea >= COLDEST { weather.sea } else { sea },
        soil: if weather.soil >= 0.0 { weather.soil.min(1.0) } else { soil },
        ..weather
    }
}

/// Temperature of the sea, °C, and moisture of the soil, from 0 to 1, on a day of the year around a place.
fn usual_ground(day: f64, place: Geodetic) -> [f64; 2] {
    [climate::sea(day, place.lat, place.lon), climate::soil(day, place.lat, place.lon)]
}

/// The weather around a place, with what comes `later`, and what was `earlier` on that day: lists of such weathers, each
/// with its `hour`. `around` may hold the same for other places: at the crossings of its `latitudes` and `longitudes`,
/// degrees, both from the lowest, the list `there` has a weather for each, in rows from the south-west. Without it, changes
/// come from one side.
fn course(numbers: &VarDictionary, place: Geodetic) -> Course {
    let own = hours_of(numbers).map(|w| ground_of(w, place));
    let around = numbers.get("around").and_then(|a| a.try_to::<VarDictionary>().ok());
    let Some(around) = around else {
        // What a weather service says of one place tells nothing of the others, and its evening does not come from the west.
        return if own.start().profile.is_some() { own } else { own.coming_to(place) };
    };
    let list = |key: &str| around.get(key).and_then(|l| l.try_to::<VarArray>().ok()).unwrap_or_default();
    let degrees = |key: &str| -> Vec<f64> {
        list(key).iter_shared().filter_map(|d| d.try_to::<f64>().ok()).map(f64::to_radians).collect()
    };
    let there: Vec<_> =
        list("there").iter_shared().filter_map(|w| w.try_to::<VarDictionary>().ok()).collect();
    let there = there.iter().map(|w| hours_of(w).map(|w| ground_of(w, place))).collect();
    own.among(degrees("latitudes"), degrees("longitudes"), there)
}

/// Air that does not move, at the hour when the flight begins.
fn calm(day: &Option<Soundings>, hour: f64) -> impl Air + '_ {
    CalmAir(move |height| day.as_ref().map_or_else(|| standard(height), |day| day.at(hour, height)))
}

/// The same for one place alone.
fn hours_of(numbers: &VarDictionary) -> Course {
    let others = ["earlier", "later"].into_iter().flat_map(|key| {
        let list = numbers.get(key).and_then(|l| l.try_to::<VarArray>().ok()).unwrap_or_default();
        let list = list.iter_shared().filter_map(|w| w.try_to::<VarDictionary>().ok());
        list.map(|w| weather(&w)).collect::<Vec<_>>()
    });
    Course::new(weather(numbers), others)
}

/// The other way round.
fn told(w: &Weather) -> VarDictionary {
    let mut numbers = vdict! {
        "day" => w.day,
        "hour" => w.hour,
        "wind_from" => w.wind_from,
        "wind_speed" => w.wind_speed * 3.6,
        "wind_aloft" => w.wind_aloft * 3.6,
        "mixed_to" => w.mixed_to,
        "temperature" => w.temperature,
        "dew_point" => w.dew_point,
        "station" => w.station,
        "moist_at" => w.moist_at,
        "pressure" => w.pressure,
        "middle" => w.middle,
        "high" => w.high,
        "low" => w.low,
        "rain" => w.rain,
        "storms" => w.storms(),
    };
    for (key, value) in [("sea", w.sea), ("soil", w.soil)] {
        if value.is_finite() {
            numbers.set(key, value);
        }
    }
    if let Some(profile) = &w.profile {
        let level = |l: &Level| [l.height, l.wind[0], l.wind[1], l.potential, l.humidity];
        let levels: PackedFloat64Array = profile.0.iter().flat_map(level).collect();
        numbers.set("levels", &levels);
    }
    numbers
}

/// The air of a real day, five numbers for each height: that height, wind towards the east and the north, potential
/// temperature and humidity.
fn profile(numbers: &VarDictionary) -> Option<Profile> {
    let levels = numbers.get("levels")?;
    // A flight that was kept or a setting may give them as an ordinary array.
    let levels = match levels.try_to::<PackedFloat64Array>() {
        Ok(levels) => levels.to_vec(),
        Err(_) => {
            levels.try_to::<VarArray>().ok()?.iter_shared().map(|v| v.try_to().ok()).collect::<Option<_>>()?
        }
    };
    let level = |l: &[f64; 5]| Level { height: l[0], wind: [l[1], l[2]], potential: l[3], humidity: l[4] };
    let levels: Vec<Level> = levels.as_chunks().0.iter().map(level).collect();
    let good = levels.len() > 1 && levels.windows(2).all(|l| l[1].height > l[0].height);
    good.then_some(Profile(levels))
}

/// What a weather service said, hour by hour: dictionaries with `temperature`, `dew_point`, `pressure`, `middle`, `high`,
/// `mixed` and `levels`, six numbers for each pressure (see `Said`), and `low`, and `heat` and `vapour`, if it told them
/// (see `Hour`).
fn real_day(hours: &Array<VarDictionary>) -> Option<RealDay> {
    let hour = |h: VarDictionary| {
        let number = |key: &str| h.get(key)?.try_to::<f64>().ok();
        let levels = h.get("levels")?.try_to::<PackedFloat64Array>().ok()?;
        let said = |l: &[f64; 6]| Said {
            pressure: l[0],
            height: l[1],
            temperature: l[2],
            humidity: l[3],
            wind_from: l[4],
            wind_speed: l[5],
        };
        Some(Hour {
            temperature: number("temperature")?,
            dew_point: number("dew_point")?,
            pressure: number("pressure")?,
            middle: number("middle")?,
            high: number("high")?,
            low: number("low"),
            rain: number("rain").unwrap_or(0.0),
            mixed: number("mixed")?,
            given: number("heat").zip(number("vapour")).map(|(heat, vapour)| [heat, vapour]),
            levels: levels.as_slice().as_chunks().0.iter().map(said).collect(),
        })
    };
    hours.iter_shared().map(hour).collect::<Option<_>>().map(RealDay)
}

impl GliderFlight {
    fn foresee(&mut self, course: Course, place: Geodetic) {
        self.day = Some(course.soundings((place.lat, place.lon)));
        self.course = course;
    }

    /// Time of the air, the clouds just before and after it, how fast they drift and how far they have come.
    #[allow(clippy::type_complexity)]
    pub fn clouds(&self) -> Option<(f64, [Option<Arc<Picture>>; 2], [[f64; 2]; 2])> {
        self.air.as_ref().map(|air| {
            let (time, pictures) = air.clouds();
            (time, pictures, [air.drift(), air.gone()])
        })
    }

    /// Where cumulus stand over the country, and the place around which the simulated ones are.
    pub fn sky(&self) -> Option<(Arc<Sky>, Geodetic)> {
        let air = self.air.as_ref()?;
        Some((air.sky()?, air.glider()))
    }

    /// Fog and low cloud of the country, if there are any, and the hour, UTC.
    pub fn fog(&self) -> Option<(Foggy, f64)> {
        self.air.as_ref()?.fog()
    }

    /// Speed at which clouds drift, eastwards and northwards, m/s.
    pub fn drift(&self) -> [f64; 2] {
        self.air.as_ref().map_or([0.0; 2], |air| air.drift())
    }

    /// The layers of cloud far above the thermals at an hour, UTC.
    pub fn layers(&self, hour: f64) -> Layers {
        let layers = self.course.layers(hour);
        match self.air.as_ref().and_then(|air| air.layers()) {
            Some(known) => layers.like(&known),
            None => layers,
        }
    }

    /// Direction of the sun at a place (see `geo::square`) and an hour, UTC: east, north, up.
    pub fn sun_over(&self, (x, y): (f64, f64), hour: f64) -> [f64; 3] {
        let (lat, lon) = from_square(x, y);
        sun(self.course.start().day, hour, lat, lon)
    }

    /// Showers and storms of the country, if there are any, and the hour, UTC.
    pub fn storms(&self) -> Option<(Stormy, f64)> {
        self.air.as_ref()?.storms()
    }

    /// The mountain waves, once the air is ready, and how far they are from the first ones to the second.
    pub fn waves(&self) -> Option<(Arc<Swell>, f32)> {
        self.air.as_ref()?.waves()
    }

    /// The wind for a few kilometres around, for as long as somebody is `looking`, and where that is: around the
    /// glider, or around whoever watches without it.
    pub fn wide_wind(&self, looking: bool) -> Option<(Arc<Patch>, Geodetic)> {
        let air = self.air.as_ref()?;
        Some((air.wide(looking)?, air.place()))
    }

    pub fn coming_clouds(&self) -> Option<Arc<Picture>> {
        self.air.as_ref()?.coming_clouds()
    }

    pub(crate) fn hour(&self) -> f64 {
        if let Some(replay) = &self.replay {
            return replay.hour();
        }
        self.air.as_ref().map_or(self.course.start().hour, |air| air.conditions().0) + self.ahead
    }
}

/// Opens land as the game names it (see `Shelf` in shelf.gd): a folder, or squares by the path that the names of their
/// files begin with.
pub fn tiles_of(land: &PackedStringArray) -> std::io::Result<Tileset> {
    let paths: Vec<PathBuf> = land.as_slice().iter().map(|path| path.to_string().into()).collect();
    match &paths[..] {
        [folder] if folder.is_dir() => Tileset::open(folder),
        squares => Tileset::of_squares(squares),
    }
}

/// Reads the runways that somebody measured, dictionaries with `ends`, `width` and `surface`.
pub fn strips(runways: &VarArray) -> Vec<Runway> {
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
        godot_error!("Some runways make no sense and are left out");
    }
    strips
}

/// Seconds that the wind takes to come to a glider that already flies in still air. By trial: a strong wind that came at
/// once took 22 km/h away from it, and brought it close to its stall.
const ARRIVES: f64 = 30.0;

/// A chart as Godot reads it: see `GliderFlight::relief`.
fn drawn(chart: Chart) -> VarDictionary {
    let [(north, west), (south, east)] = chart.corners.map(|(x, y)| from_square(x, y));
    let heights: PackedFloat32Array = chart.heights.into_iter().collect();
    vdict! {
        "heights" => &heights,
        "width" => chart.width as i64,
        "height" => chart.height as i64,
        "north" => north.to_degrees(),
        "south" => south.to_degrees(),
        "west" => west.to_degrees(),
        "east" => east.to_degrees(),
    }
}

/// The simulated square with cells of a width, metres, and the folder where its air is kept.
fn square_of(width: f64, saved: &GString) -> Detail {
    // Keep it about as wide whatever the cells, except the finest: there would be more of them than a computer can follow
    // in a flight.
    let usual = Detail::default();
    let most = if width < 30.0 { 256 } else { 320 };
    let cells = ((usual.cells as f64 * usual.width / width / 16.0).round() as usize * 16).clamp(64, most);
    Detail { cells, width, thickness: 0.75 * width, saved: Some(saved.to_string().into()), ..usual }
}

#[godot_api]
impl GliderFlight {
    /// Tells the glider what it can land on: the land (see `tiles_of`), and runways as dictionaries
    /// with `ends` (two pairs of latitude and longitude), `width` in metres and `surface`.
    #[func]
    fn open_ground(&mut self, land: PackedStringArray, runways: VarArray) {
        let strips = strips(&runways);
        match tiles_of(&land) {
            Ok(tiles) => {
                let more = tiles.landmarks.runways.iter().map(|(_, runway)| runway.clone());
                let strips = strips.into_iter().chain(more).collect();
                self.world = Some((Arc::new(tiles), strips));
            }
            Err(error) => godot_error!("Cannot read the ground: {error}"),
        }
    }

    /// Runways that OpenStreetMap knows, as dictionaries like those of `open_ground`, with a `name`.
    #[func]
    fn more_runways(&self) -> Array<VarDictionary> {
        let Some((tiles, _)) = &self.world else { return Array::new() };
        let one = |(name, r): &(String, Runway)| {
            let end = |e: Geodetic| varray![e.lat.to_degrees(), e.lon.to_degrees()];
            vdict! {
                "name" => &GString::from(name),
                "ends" => &varray![&end(r.ends[0]), &end(r.ends[1])],
                "width" => r.width,
                "surface" => if r.surface == ASPHALT { "asphalt" } else { "grass" },
            }
        };
        tiles.landmarks.runways.iter().map(one).collect()
    }

    /// Latitudes and longitudes of windsocks.
    #[func]
    fn windsocks(&self) -> Array<PackedFloat64Array> {
        let Some((tiles, _)) = &self.world else { return Array::new() };
        let place = |p: &Geodetic| PackedFloat64Array::from([p.lat.to_degrees(), p.lon.to_degrees()]);
        tiles.landmarks.windsocks.iter().map(place).collect()
    }

    /// Height of the ground above sea level, from the finest relief there is, whether shown or not.
    #[func]
    pub(crate) fn ground_height(&self, latitude: f64, longitude: f64) -> f64 {
        let Some((tiles, _)) = &self.world else { return 0.0 };
        let ground = TerrainGround::new(tiles.clone(), vec![]);
        ground.height(Geodetic::from_degrees(latitude, longitude, 0.0), 0.0, 0.0)
    }

    /// Starts simulating the air around a place. It takes about a minute; see `air_progress`.
    ///
    /// `weather` may hold day (1 to 365), hour (UTC), wind_from (degrees), wind_speed and wind_aloft (km/h,
    /// above the thermals and at 5000 m), mixed_to (height in metres of the inversion that stops thermals and
    /// clouds), storms (how easily clouds grow through it, from 0, not at all, to 1, violent storms), moist_at (height of
    /// moist air where waves make clouds, or 0), temperature and dew_point
    /// (°C near the ground), station (height of that ground), pressure (hPa at sea level), middle and high (cover of
    /// clouds of middle height and of high ones, 0 to 1), sea (its temperature, °C) and soil (how much water it holds, 0
    /// to 1; both as usual that month if missing or negative), and `later`, a list of such weathers at later hours,
    /// between which it changes steadily. `earlier` may hold some of the same day before the start, which only tell how
    /// it began. `detail` is a cell width in metres.
    /// Prepared air is kept in the folder `saved`, so that the same day starts at once next time.
    #[func]
    fn start_air(
        &mut self,
        land: PackedStringArray,
        latitude: f64,
        longitude: f64,
        weather: VarDictionary,
        detail: f64,
        saved: GString,
    ) {
        self.air = None;
        let place = Geodetic::from_degrees(latitude, longitude, 0.0);
        self.foresee(course(&weather, place), place);
        let course = self.course.clone();
        let detail = square_of(detail, &saved);
        match tiles_of(&land) {
            Ok(tiles) => self.air = Some(LiveAir::start(Arc::new(tiles), course, detail, place)),
            Err(error) => godot_error!("Cannot read the terrain: {error}"),
        }
    }

    /// Shows the hour and the light of this weather, without its air. See `start_air`.
    #[func]
    fn show_weather(&mut self, latitude: f64, longitude: f64, weather: VarDictionary) {
        self.air = None;
        let place = Geodetic::from_degrees(latitude, longitude, 0.0);
        self.foresee(course(&weather, place), place);
    }

    /// Whether this air was prepared before, so that `start_air` has it ready in a moment.
    #[func]
    fn is_air_kept(
        &self,
        latitude: f64,
        longitude: f64,
        weather: VarDictionary,
        detail: f64,
        saved: GString,
    ) -> bool {
        let Some((tiles, _)) = &self.world else { return false };
        let place = Geodetic::from_degrees(latitude, longitude, 0.0);
        is_kept(tiles.clone(), &course(&weather, place), &square_of(detail, &saved), place)
    }

    /// The air has come while the glider was already flying in still air: its wind now grows from nothing.
    #[func]
    fn let_wind_come(&mut self) {
        self.arrived = 0.0;
    }

    /// The relief of the whole terrain for a map: `heights`, metres above the sea, in rows from north to south, `width`
    /// points in each, and the edges of the map, degrees: `north`, `south`, `west` and `east`. At most `most` points along each side,
    /// evenly on the map of Mercator. Empty without a terrain.
    #[func]
    fn relief(&self, most: i64) -> VarDictionary {
        self.world
            .as_ref()
            .and_then(|(tiles, _)| Chart::new(tiles, most.max(1) as usize))
            .map_or_else(VarDictionary::new, drawn)
    }

    /// The same of the land within so many metres of a place, in about `most` points along each side.
    #[func]
    fn relief_around(&self, latitude: f64, longitude: f64, metres: f64, most: i64) -> VarDictionary {
        let Some((tiles, _)) = &self.world else { return VarDictionary::new() };
        let place = square(latitude.to_radians(), longitude.to_radians());
        drawn(Chart::around(tiles, place, metres, most.max(1) as usize))
    }

    /// A place on the square map of Mercator, from 0 to 1 eastwards and southwards.
    #[func]
    fn on_map(latitude: f64, longitude: f64) -> PackedFloat64Array {
        let (x, y) = square(latitude.to_radians(), longitude.to_radians());
        PackedFloat64Array::from([x, y])
    }

    /// The height above the sea closest to `height` where a flight can begin over a place without being in a cloud, see
    /// `Patch::clear_height`. The same if the air is not ready yet.
    #[func]
    fn clear_height(&self, latitude: f64, longitude: f64, height: f64) -> f64 {
        let place = Geodetic::from_degrees(latitude, longitude, height);
        let patch = self.air.as_ref().and_then(|air| air.patch());
        patch.map_or(height, |(patch, _)| patch.clear_height(place, 300.0))
    }

    /// A weather for `start_air` as it is at a later hour, UTC, with what comes after.
    #[func]
    fn weather_then(weather: VarDictionary, hour: f64) -> VarDictionary {
        let course = hours_of(&weather).starting_at(hour);
        let mut then = told(course.start());
        for (key, others) in [("earlier", course.earlier()), ("later", course.later())] {
            let others: Array<VarDictionary> = others.iter().map(told).collect();
            then.set(key, &others);
        }
        then
    }

    /// Temperature of the sea, °C, and moisture of the soil, 0 to 1, that are usual around a place on a day of the year.
    #[func]
    fn usual_ground(day: f64, latitude: f64, longitude: f64) -> Vector2 {
        let [sea, soil] = usual_ground(day, Geodetic::from_degrees(latitude, longitude, 0.0));
        Vector2::new(sea as f32, soil as f32)
    }

    /// The weather of a real day for `start_air`, from what a weather service said of each of its hours (see `real_day`),
    /// if a flight starts at this hour, UTC, where the ground is `station` metres high. `day` counts from 1 to 365.
    /// Empty if the service left too much out.
    #[func]
    fn weather_of(hours: Array<VarDictionary>, day: f64, hour: f64, station: f64) -> VarDictionary {
        let said = real_day(&hours);
        let Some(w) = said.as_ref().and_then(|d| d.weather(day, hour, station)) else {
            return VarDictionary::new();
        };
        // It says nothing of the sea, and not always something of the soil.
        let soil = said.and_then(|d| d.soil()).unwrap_or(f64::NAN);
        let mut weather = Weather { sea: f64::NAN, soil, ..w };
        // With a day for each of several places, needless digits would fill the files of flights.
        let short = |x: f64, digits: i32| (x * 10f64.powi(digits)).round() / 10f64.powi(digits);
        for level in weather.profile.iter_mut().flat_map(|p| &mut p.0) {
            *level = Level {
                height: short(level.height, 0),
                wind: level.wind.map(|w| short(w, 2)),
                potential: short(level.potential, 2),
                humidity: short(level.humidity, 3),
            };
        }
        told(&weather)
    }

    /// Part of the sunlight that clouds far above the thermals keep from the ground in such weather, on average, 0 to 1.
    #[func]
    fn dims(weather: VarDictionary) -> f64 {
        self::weather(&weather).dims()
    }

    /// The layers of cloud far above the thermals in such weather, from the lowest to the highest: the height of each,
    /// metres, and the part of the sky that it covers.
    #[func]
    fn layers_of(weather: VarDictionary) -> PackedVector2Array {
        let layers = self::weather(&weather).layers();
        let some = layers.iter().filter(|layer| layer.cover > 0.0);
        some.map(|layer| Vector2::new(layer.base as f32, layer.cover as f32)).collect()
    }

    /// Height above sea level from which cumulus form in such weather. Above `mixed_to`, the day is blue.
    #[func]
    fn cloud_base(&self, weather: VarDictionary) -> f64 {
        self::weather(&weather).condensation()
    }

    /// What clouds may become in such weather: 0 for nothing more than cumulus, 1 for showers, and 2 for storms.
    #[func]
    fn threat(&self, weather: VarDictionary) -> i64 {
        self::weather(&weather).growth().threat() as i64
    }

    /// The sun: `direction` towards it in the terrain's coordinates, `colour` of its light after
    /// crossing the air, and `strength`, all light on level ground compared with summer noon.
    #[func]
    fn sun(&self, terrain: Gd<Terrain>, latitude: f64, longitude: f64) -> VarDictionary {
        let place = Geodetic::from_degrees(latitude, longitude, 0.0);
        let now = self.course.at(self.hour());
        let [east, north, up] = sun(now.day, now.hour, place.lat, place.lon);
        let turn = terrain.bind().frame().axes.transpose() * Frame::at(place).axes;
        let (d, vertical) = (turn * DVec3::new(east, up, -north), turn * DVec3::Y);
        let (direct, sky) = clear_sky(up);
        let [red, green, blue] = sun_colour(up).map(|c| c as f32);
        vdict! {
            "direction" => Vector3::new(d.x as f32, d.y as f32, d.z as f32),
            "colour" => Color::from_rgb(red, green, blue),
            "strength" => (direct * up.max(0.0) + sky) / 1000.0,
            "height" => up,
            "up" => Vector3::new(vertical.x as f32, vertical.y as f32, vertical.z as f32),
        }
    }

    /// From 0 to 1. The glider can start when it reaches 1.
    #[func]
    fn air_progress(&self) -> f64 {
        self.air.as_ref().map_or(1.0, |air| air.progress() as f64)
    }

    /// Every glider there is: `id`, `name`, `seats`, published best `glide`, `span` and `length` in metres, `area` in m², masses
    /// `empty` and `most` in kg, room for `water` in kg, whether it has `flaps` and a wheel that `folds`,
    /// and what it is made of.
    #[func]
    fn gliders() -> Array<VarDictionary> {
        let one = |(id, _): (&str, &str)| {
            let g = gliders::glider(id)?;
            Some(vdict! {
                "id" => g.id,
                "name" => g.name,
                "seats" => g.seats as i64,
                "span" => 2.0 * g.wing.last()?.span,
                "area" => area(&g),
                "length" => g.hull.tail - g.hull.nose,
                "empty" => g.empty,
                "most" => g.most,
                "water" => g.water_room(),
                "flaps" => !g.flaps.is_empty(),
                "folds" => g.wheel_drag.is_some(),
                "build" => build(&g),
                "glide" => gliders::published().find(|p| p.id == g.id).map_or_else(|| gliders::performance(&Airframe::new(g.clone())).glide, |p| p.glide),
                "estimated" => g.id != twin_iii().id,
            })
        };
        gliders::all().filter_map(one).collect()
    }

    /// What a glider does with this load, in kg: best `glide` and lowest `sink` in m/s, each with its
    /// speed in km/h, `slowest` speed, `mass`, wing `loading` in kg/m², and its `polar`, as pairs of speed and
    /// sink. Found by flying the model.
    #[func]
    fn performance(id: GString, people: f64, water: f64) -> VarDictionary {
        let named = (id.to_string(), people.round() as i64, water.round() as i64);
        let known = FOUND.with_borrow(|found| found.get(&named).cloned());
        let Some(Found { can: p, mass, loading, fastest, polar }) = known.or_else(|| {
            let found = Found::of(gliders::glider(&named.0)?.loaded(people, water));
            FOUND.with_borrow_mut(|all| all.insert(named, found.clone()));
            Some(found)
        }) else {
            return VarDictionary::new();
        };
        let polar: PackedVector2Array = polar.into_iter().collect();
        vdict! {
            "glide" => p.glide,
            "glide_speed" => p.glide_speed,
            "sink" => p.sink,
            "sink_speed" => p.sink_speed,
            "slowest" => p.slowest,
            "never_exceed" => fastest,
            "mass" => mass,
            "loading" => loading,
            "polar" => &polar,
        }
    }

    /// The same for a flight computer, see `computer::glider_file`.
    #[func]
    fn file_for_computer(id: GString, people: f64, water: f64) -> GString {
        let known =
            Self::performance(id.clone(), people, water).get("polar").map(|p| p.to::<PackedVector2Array>());
        let file = || {
            let glider = gliders::glider(&id.to_string())?.loaded(people, water);
            let polar: Vec<[f64; 2]> = known?.as_slice().iter().map(|p| [p.x as f64, p.y as f64]).collect();
            computer::glider_file(&glider, people, area(&glider), &computer::useful(&polar))
        };
        GString::from(&file().unwrap_or_default())
    }

    /// Takes another glider for the next `start`, with this load of people and water, in kg.
    #[func]
    fn choose(&mut self, id: GString, people: f64, water: f64) {
        match gliders::glider(&id.to_string()) {
            Some(glider) => self.glider = glider.loaded(people.max(0.5 * PILOT), water),
            None => godot_error!("There is no glider called {id}"),
        }
    }

    /// Comfortable speed for this glider and load, km/h: about that of the best glide.
    #[func]
    fn usual_speed(&self) -> f64 {
        1.43 * self.glider.stall
    }

    /// Settings of the flaps, in degrees down, from the fastest to the one for landing. Empty without flaps.
    #[func]
    fn flap_settings(&self) -> PackedFloat64Array {
        self.glider.flaps.iter().copied().collect()
    }

    /// What to add to the angle of the flaps to have what the maker calls it, degrees.
    #[func]
    fn flaps_neutral(&self) -> f64 {
        self.glider.look.moving.neutral
    }

    /// Whether the wheel folds away.
    #[func]
    fn wheel_folds(&self) -> bool {
        self.glider.wheel_drag.is_some()
    }

    /// Starts in a steady glide. Angles in degrees, height in metres above sea level, speed in km/h.
    #[func]
    pub(crate) fn start(&mut self, latitude: f64, longitude: f64, height: f64, heading: f64, speed: f64) {
        let place = Geodetic::from_degrees(latitude, longitude, height);
        let (heading, speed) = (heading.to_radians(), speed / 3.6);
        let glider = self.glider.clone();
        let still = calm(&self.day, self.course.start().hour);
        let mut flight = match self.air.as_mut().and_then(|air| air.advance(0.0, place, None)) {
            Some(air) => Flight::new(glider, place, heading, speed, &air),
            None => Flight::new(glider, place, heading, speed, &still),
        };
        flight.instruments.set(self.subscale);
        let c = flight.controls;
        (self.aileron, self.elevator, self.rudder) = (c.aileron, c.elevator, c.rudder);
        (self.airbrakes, self.trim) = (c.airbrakes, c.trim);
        (self.flaps, self.wheel_up) = (c.flaps, c.wheel_up);
        if let Some((tiles, runways)) = &self.world {
            flight.ground = Some(Box::new(TerrainGround::new(tiles.clone(), runways.clone())));
        }
        flight.yarn = self.yarn.clone();
        self.flight = Some(flight);
        self.hands = None;
        self.load = 1.0;
        (self.kept, self.replay, self.ahead) = (Recording::default(), None, 0.0);
        self.coach = None;
        self.arrived = 1.0;
    }

    /// Tells the air that somebody looks from the camera while the glider hangs still or is shown in a replay, and lets
    /// `seconds` pass. That is 0 during a pause and in the free camera.
    #[func]
    fn watch(&mut self, terrain: Gd<Terrain>, camera: Vector3, seconds: f64) {
        let (Some(flight), Some(air)) = (&self.flight, &mut self.air) else { return };
        let camera = DVec3::new(camera.x as f64, camera.y as f64, camera.z as f64);
        let place = Geodetic::from_ecef(terrain.bind().frame().to_ecef(camera));
        air.watch(seconds.min(0.1), place, Geodetic::from_ecef(flight.state.position));
    }

    /// Whether the glider hangs still until the air comes back around it, after a look at somewhere else.
    #[func]
    fn waits_for_air(&self) -> bool {
        self.waits
    }

    #[func]
    fn advance(&mut self, seconds: f64) {
        let Some(flight) = &mut self.flight else { return };
        let place = Geodetic::from_ecef(flight.state.position);
        self.waits = self.air.as_mut().is_some_and(|air| air.is_ready() && !air.surrounds(place));
        if self.waits {
            return;
        }
        flight.instruments.subscale = self.subscale;
        let glider = &flight.airframe.glider;
        if self.automatic_flaps && !glider.flaps.is_empty() {
            // Averaged, because moving the flaps changes it for a moment.
            self.load += (flight.readings.load_factor - self.load) * (seconds / 2.0).min(1.0);
            self.flaps = settle_flaps(flight, self.load, self.flaps, self.airbrakes);
        }
        // Folding it on the ground would drop the glider on its belly: a catch prevents that.
        self.wheel_up &=
            glider.wheel_drag.is_some() && !(flight.contacts.touching() && !flight.controls.wheel_up);
        // A hand moves them about this fast, in degrees per second.
        let moves = 12.0 * seconds.min(0.1);
        let flaps = flight.controls.flaps;
        let flaps = flaps + (self.flaps - flaps).clamp(-moves, moves);
        flight.controls = Controls {
            aileron: self.aileron.clamp(-1.0, 1.0),
            elevator: self.elevator.clamp(-1.0, 1.0),
            rudder: self.rudder.clamp(-1.0, 1.0),
            airbrakes: self.airbrakes.clamp(0.0, 1.0),
            trim: self.trim.clamp(-1.0, 1.0),
            flaps,
            wheel_up: self.wheel_up,
        };
        // After a long freeze, slow down rather than catch up all at once.
        let seconds = seconds.min(0.1);
        let ground = flight.ground_height();
        let still = calm(&self.day, self.course.start().hour);
        match self.air.as_mut().and_then(|air| air.advance(seconds, place, ground)) {
            Some(air) if self.arrived < 1.0 => {
                self.arrived = (self.arrived + seconds / ARRIVES).min(1.0);
                // Slowly at first and at the end.
                let part = self.arrived * self.arrived * (3.0 - 2.0 * self.arrived);
                flight.advance(seconds, &Arriving { air: &air, still: &still, part });
            }
            Some(air) => flight.advance(seconds, &air),
            None => flight.advance(seconds, &still),
        }
        self.kept.follow(flight);
        if let Some(coach) = &mut self.coach {
            coach.follow(flight, seconds);
        }
    }

    /// Points of the yaw string, and its radius.
    #[constant]
    const YARN_POINTS: i32 = yarn::POINTS as i32;
    #[func]
    fn yarn_radius() -> f64 {
        yarn::RADIUS
    }

    /// Sticks a yaw string on the canopy, at `place` from the datum, whose axes go to the right, off the glass and
    /// to the rear along the glass. `bulge` is how much the glass curves away across and along, 1/m.
    #[func]
    fn tie_yarn(&mut self, place: Transform3D, bulge: Vector2) {
        let double = |v: Vector3| DVec3::new(v.x as f64, v.y as f64, v.z as f64);
        let axes = [place.basis.col_a(), place.basis.col_b(), place.basis.col_c()].map(double);
        let from = double(place.origin + self.datum());
        let axes = DMat3::from_cols(axes[0], axes[1], axes[2]);
        let bulge = glam::DVec2::new(bulge.x as f64, bulge.y as f64);
        self.yarn = Some(Yarn::new(from, axes, bulge));
        if let Some(flight) = &mut self.flight {
            flight.yarn = self.yarn.clone();
        }
    }

    /// Where the yaw string is, from its fixed end on, in the axes given to `tie_yarn`.
    #[func]
    fn yarn(&self) -> PackedVector3Array {
        let yarn = self.flight.as_ref().and_then(|f| f.yarn.as_ref()).or(self.yarn.as_ref());
        let points = yarn.into_iter().flat_map(|y| y.points());
        points.map(|p| Vector3::new(p.x as f32, p.y as f32, p.z as f32)).collect()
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
        let g = &self.glider;
        Vector3::new(0.0, g.cg_below as f32, -g.cg_aft as f32)
    }

    /// Right half of the wing, one entry per station: distance out, chord, leading edge aft of the datum, incidence in degrees.
    #[func]
    fn wing_shape(&self) -> PackedVector4Array {
        self.glider
            .wing
            .iter()
            .map(|s| Vector4::new(s.span as f32, s.chord as f32, s.leading_edge as f32, s.incidence as f32))
            .collect()
    }

    /// How far the ailerons hang because of the flaps, degrees down.
    #[func]
    fn droop(&self) -> f64 {
        self.glider.look.moving.droop(self.flaps)
    }

    /// What the flight model knows of the rest: `tail_shape` is T, cross or V, `seats`, `build`, the distances out
    /// between which `ailerons` and `airbrakes` lie, `folds` if the wheel does, and `skid` if it lands on one.
    /// `aileron_depth` and `flap_depth`, zero without flaps of their own, are parts of the chord at their inner and
    /// outer ends, and `aileron_travel` goes up, then down, degrees. Airbrakes come out on the `top`, on `both` sides or at
    /// the `edge`, at `brake_place` along the chord, and are `brake_height` metres high. `brake_look`: their colour and "holes".
    #[func]
    fn shape(&self) -> VarDictionary {
        let g = &self.glider;
        let both = |s: (f64, f64)| Vector2::new(s.0 as f32, s.1 as f32);
        let half = g.wing.last().unwrap().span as f32;
        let m = &g.look.moving;
        vdict! {
            "id" => g.id,
            "tail_shape" => match g.shape { Shape::T => "T", Shape::Cross => "cross", Shape::V => "V" },
            "seats" => g.seats as i64,
            "build" => build(g),
            "ailerons" => both(m.ailerons) * half,
            "aileron_depth" => both(m.aileron_depth),
            "aileron_travel" => both(g.aileron_travel),
            "flap_depth" => both(m.flap_depth.unwrap_or_default()),
            "airbrakes" => both(m.brakes.span) * half,
            "brake_side" => match m.brakes.side { Side::Top => "top", Side::Both => "both", Side::Edge => "edge" },
            "brake_place" => m.brakes.place,
            "brake_height" => m.brakes.height,
            "brake_look" => &m.brakes.look.split_whitespace().map(GString::from).collect::<PackedStringArray>(),
            "folds" => g.wheel_drag.is_some(),
            "skid" => g.skids.iter().any(|s| s.name == "nose skid"),
        }
    }

    /// How it looks (see `Look` in soaring-core), in metres aft of the datum and above it. `measured` tells whether
    /// that comes from a drawing. `rings` follow the hull: aft, top, bottom, half width. `section`: height of its widest
    /// place, part of the whole, and the powers of the curves above and below. `sides`, for a hull covered with fabric:
    /// its right side at each ring, from the bottom to the top, as in `Fabric::side`, where `sides_middle` is the widest
    /// place. `runner`: lower side of the skid below the nose, if known. `hood`, if the canopy stands on the hull: aft,
    /// top, lower edge. `fairings`: how far those of
    /// the main wheel and of the nose wheel reach below it. `glass` is the lower edge of the canopy, `posts` the frames across it. `fin` has
    /// four corners, or none with a V tail. `rises` gives the height of the wing at some distances out.
    #[func]
    fn look(&self) -> VarDictionary {
        const RINGS: usize = 90;
        let g = &self.glider;
        let l = &g.look;
        let place = |p: &[f64; 2]| Vector2::new(p[0] as f32, p[1] as f32);
        let (from, to) = (l.nose(), l.outline.last().unwrap()[0]);
        let rings: PackedVector4Array = (0..=RINGS)
            .map(|i| {
                // Closer to each other near the nose.
                let aft = from + (to - from) * (i as f64 / RINGS as f64).powf(1.5);
                let [top, bottom, wide] = l.deck(aft);
                Vector4::new(aft as f32, top as f32, bottom as f32, wide as f32)
            })
            .collect();
        let sides: PackedVector2Array = (rings.as_slice().iter())
            .filter_map(|r| l.side(r.x as f64))
            .flat_map(|side| side.into_iter().map(|p| Vector2::new(p[0] as f32, p[1] as f32)))
            .collect();
        let hood: PackedVector4Array = (l.hood.iter())
            .flat_map(|h| (0..=RINGS).map(move |i| (h, (i as f64 / RINGS as f64).powi(2))))
            .filter_map(|(h, part)| {
                let aft = h.from() + (h.to() - h.from()) * part;
                h.at(aft).map(|[top, edge]| Vector4::new(aft as f32, top as f32, edge as f32, 0.0))
            })
            .collect();
        let half = g.wing.last().unwrap().span;
        let rises: PackedVector2Array =
            g.rise.iter().map(|r| r[0]).chain([half]).map(|out| place(&[out, g.height_at(out)])).collect();
        let s = &l.stabiliser;
        let stripe = |places: &[[f64; 3]]| -> PackedVector3Array {
            places.iter().map(|p| Vector3::new(p[0] as f32, p[1] as f32, p[2] as f32)).collect()
        };
        vdict! {
            "measured" => l.measured,
            "tail_measured" => l.tail_source == "drawing",
            "rings" => &rings,
            "boxy" => l.boxy,
            "section" => Vector3::new(l.cut.waist as f32, l.cut.powers[0] as f32, l.cut.powers[1] as f32),
            "sides" => &sides,
            "sides_middle" => l.fabric.as_ref().map_or(0, |f| f.count().1 as i64),
            "runner" => &l.runner.iter().map(place).collect::<PackedVector2Array>(),
            "doors" => l.doors.map_or(Vector3::ZERO, |d| Vector3::new(d[0] as f32, d[1] as f32, d[2] as f32)),
            "engine" => place(&l.engine.unwrap_or_default()),
            "engine_slots" => &l.slots.iter().map(place).collect::<PackedVector2Array>(),
            "inlet" => l.inlet,
            "tail_corner" => l.tail_corner,
            "window" => &l.window.iter().map(place).collect::<PackedVector2Array>(),
            "hood" => &hood,
            "hood_power" => l.hood.as_ref().map_or(2.0, |h| h.power),
            "fairings" => Vector2::new(l.fairings[0] as f32, l.fairings[1] as f32),
            "glass" => &l.glass.iter().map(place).collect::<PackedVector2Array>(),
            "open" => l.open,
            "posts" => &l.posts.iter().map(place).collect::<PackedVector2Array>(),
            "fin" => &l.fin.iter().flatten().map(place).collect::<PackedVector2Array>(),
            "rudder" => l.rudder,
            "rudder_above" => l.rudder_above,
            "stabiliser_at" => place(&s.front),
            "stabiliser" => &[s.root, s.tip, s.half, s.sweep, s.slope].into_iter().collect::<PackedFloat64Array>(),
            "elevator" => s.elevator,
            "strut" => &l.strut.into_iter().flatten().collect::<PackedFloat64Array>(),
            "rises" => &rises,
            "round_tips" => l.tip == Tip::Round,
            "tips_down" => l.tip == Tip::Down,
            "tips_lip" => l.tip == Tip::Lip,
            "hooded" => l.hood.is_some(),
            "winglet" => if let Tip::Winglet(height) = l.tip { height } else { 0.0 },
            "paint" => &l.paint.iter().map(|p| GString::from(*p)).collect::<PackedStringArray>(),
            "trim" => l.trim,
            "tips" => l.tips,
            "neck" => l.neck.map_or(Vector3::ZERO, |n| Vector3::new(n[0] as f32, n[1] as f32, n[2] as f32)),
            "stripe" => &stripe(&l.stripe),
            "second_stripe" => &stripe(&l.second_stripe),
            "second_colour" => l.second_colour.unwrap_or(""),
            "stripe_gaps" => &l.gaps.iter().map(place).collect::<PackedVector2Array>(),
            "stripe_colour" => l.stripe_colour.unwrap_or(""),
            "nose_point" => l.nose_point.map_or(Vector4::ZERO, |n| {
                Vector4::new(n[0] as f32, n[1] as f32, n[2] as f32, n[3] as f32)
            }),
            "name_style" => l.name.map_or("", |n| n.how),
            "name_colour" => l.name.map_or("", |n| n.colour),
            "name_words" => l.name.map_or("", |n| n.words),
            "name_at" => l.name.map_or(Vector3::ZERO, |n| Vector3::new(n.at[0] as f32, n.at[1] as f32, n.at[2] as f32)),
            "thick" => &l.thick.iter().map(place).collect::<PackedVector2Array>(),
            "bumps" => &l.bumps.iter().copied().collect::<PackedFloat64Array>(),
            "eyes" => &l.eyes.iter().copied().collect::<PackedFloat64Array>(),
            "corners" => place(&l.corners.unwrap_or_default()),
            "horn" => l.horn.map_or(Vector3::ZERO, |h| Vector3::new(h[0] as f32, h[1] as f32, h[2] as f32)),
            "tail_skid" => g.skids.iter().find(|s| s.name == "tail skid").map_or(Vector2::ZERO, |s| place(&[s.at[2], s.at[1]])),
        }
    }

    /// Marks on the airspeed indicator, km/h, as certification rules ask (CS 22.1545): `slow` (1.1 times the
    /// stall at the heaviest), `rough` (fastest in rough air), `never`, `approach` (yellow triangle), and, with
    /// flaps, `flaps_from` and `flaps_to` for the white arc.
    #[func]
    fn speed_marks(&self) -> VarDictionary {
        let g = &self.glider;
        let heavy = g.stall * (g.most / g.mass).sqrt();
        let mut marks = vdict! {
            "slow" => g.marks.slow.unwrap_or(1.1 * heavy),
            "rough" => g.manoeuvring,
            "never" => g.never_exceed,
            "approach" => g.marks.approach.unwrap_or(1.35 * heavy),
        };
        if !g.flaps.is_empty() {
            let (from, to) = g.marks.flaps.unwrap_or((heavy, 0.6 * g.never_exceed));
            marks.set("flaps_from", from);
            marks.set("flaps_to", to);
        }
        marks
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
        self.glider.wheels.iter().map(wheel).collect()
    }

    /// How the wings bend, the left one first: factors of u², u³, u⁴ and u⁵ in their height, metres, where u goes
    /// from 0 at the hull to 1 at the tip.
    #[func]
    fn bent(&self) -> PackedVector4Array {
        let bent = self.flight.as_ref().map_or([glam::DVec4::ZERO; 2], |f| f.bent());
        bent.map(|b| Vector4::new(b.x as f32, b.y as f32, b.z as f32, b.w as f32)).into_iter().collect()
    }

    /// How far each wheel is pushed up now, metres.
    #[func]
    fn wheels_pushed(&self) -> PackedFloat32Array {
        let Some(flight) = &self.flight else { return PackedFloat32Array::new() };
        let wheels = &flight.airframe.glider.wheels;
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

    /// Lets the wind blow for a while on the windsock of that number in `windsocks`, and returns the ends of its
    /// stripes from the top of its pole, metres: x east, y up, z south. Too far away to know the wind, it stays as
    /// it was.
    #[func]
    fn blow_windsock(&mut self, number: i64, ground: f64, seconds: f64) -> PackedVector3Array {
        let Some((tiles, _)) = &self.world else { return PackedVector3Array::new() };
        let place = tiles.landmarks.windsocks[number as usize];
        let top = Geodetic { height: ground + windsock::POLE, ..place };
        let wind = self.air.as_ref().map_or(Some([0.0; 3]), |air| air.wind_at(top, ground));
        self.socks.resize_with(tiles.landmarks.windsocks.len(), Windsock::default);
        let sock = &mut self.socks[number as usize];
        if let Some([east, north, _]) = wind {
            sock.blow([east, north], seconds);
        }
        sock.points().iter().map(|p| Vector3::new(p.x as f32, p.y as f32, p.z as f32)).collect()
    }

    /// How fast the wind blows over a place at `ground` metres above the sea, in metres per second, at the height where
    /// waves on water are compared with it. Negative if it is not known there.
    #[func]
    fn wind_on_water(&self, latitude: f64, longitude: f64, ground: f64) -> f64 {
        /// Metres.
        const HEIGHT: f64 = 12.5;
        let place = Geodetic::from_degrees(latitude, longitude, ground + HEIGHT);
        let wind = self.air.as_ref().map_or(Some([0.0; 3]), |air| air.wind_at(place, ground));
        wind.map_or(-1.0, |[east, north, _]| east.hypot(north))
    }

    /// What the instruments show, with their delays and errors: `airspeed` in km/h, `altitude` in metres,
    /// `vane` and electronic `vario` in m/s, its `mean` over 20 s, `compass` in degrees, `ball` from -1 to 1,
    /// `load` with its `least` and `most` in g, outside `temperature` in °C, and `subscale` in hPa.
    #[func]
    fn instruments(&self) -> VarDictionary {
        let Some(flight) = &self.flight else { return VarDictionary::new() };
        let i = &flight.instruments;
        vdict! {
            "airspeed" => i.airspeed * 3.6,
            "altitude" => i.altitude,
            "vane" => i.vane,
            "vario" => i.vario,
            "mean" => i.mean,
            "compass" => i.compass,
            "ball" => i.ball,
            "turn" => i.turn,
            "load" => i.load,
            "least" => i.least,
            "most" => i.largest,
            "temperature" => i.temperature,
            "subscale" => i.subscale,
        }
    }

    /// The truth. Speeds in km/h, heights in metres, climb in m/s, angles in degrees. `ground_speed` is in
    /// m/s, and `wheels` is the weight they carry compared with that of the glider. `shaking` goes from 0, when nobody
    /// would notice, to 1 in a full stall. `rain`, `hail` and `droplets` of clouds are in g/m³, `wet` says how wet the wing
    /// is, from 0 to 1, `wets` what a dry one would gain each second, and `ice` is how thick it is there, mm.
    #[func]
    fn readings(&self) -> VarDictionary {
        let Some(flight) = &self.flight else { return VarDictionary::new() };
        let r = flight.readings;
        let g = &flight.airframe.glider;
        let place = Geodetic::from_ecef(flight.state.position);
        let axes = Frame::at(place).axes.transpose() * DMat3::from_quat(flight.state.attitude);
        let nose = -axes.z_axis;
        let level = nose.cross(DVec3::Y).normalize_or_zero();
        let thermals = self.air.as_ref().map_or(0.0, |air| air.conditions().1);
        let wind = flight.wind();
        vdict! {
            "airspeed" => r.indicated_airspeed * 3.6,
            "never_exceed" => g.never_exceed,
            "height" => r.height,
            "climb" => r.climb,
            "vario" => flight.instruments.vario,
            "sideslip" => r.sideslip,
            "load" => r.load_factor,
            "shaking" => ((r.shaking / FELT).max(1.0).ln() / SHAKEN.ln()).min(1.0),
            "clearance" => r.clearance,
            "ground_speed" => r.ground_speed,
            "rain" => 1000.0 * r.water.rain,
            "hail" => 1000.0 * r.water.hail,
            "droplets" => 1000.0 * r.water.cloud,
            "wet" => r.skin.wet,
            "wets" => r.skin.wets,
            "ice" => 1000.0 * r.skin.ice,
            "wheels" => flight.contacts.loads().sum::<f64>() / (g.mass * GRAVITY),
            "hour" => self.hour(),
            "time" => flight.time,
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

/// In a full stall, wings shake about this many times harder than people just notice.
const SHAKEN: f64 = 12.0;

/// Wing area, m².
fn area(g: &Glider) -> f64 {
    g.wing.windows(2).map(|w| (w[0].chord + w[1].chord) * (w[1].span - w[0].span)).sum()
}

fn build(g: &Glider) -> &'static str {
    match g.build {
        Build::Wood => "wood",
        Build::Metal => "metal",
        Build::Glass => "glass",
        Build::Late => "late",
    }
}

/// Flaps for people who leave them alone: best for the speed and load, and the landing setting once the airbrakes
/// open near the ground. Changes only when clearly better, so that they don't move all the time.
fn settle_flaps(flight: &Flight, load: f64, now: f64, airbrakes: f64) -> f64 {
    let g = &flight.airframe.glider;
    let r = &flight.readings;
    let last = *g.flaps.last().unwrap();
    if r.clearance < 200.0 && (airbrakes > 0.1 || now == last) {
        return last;
    }
    let at = |speed: f64| g.best_flaps(speed, load.max(0.5));
    let speed = r.indicated_airspeed;
    let (slower, faster) = (at(0.95 * speed), at(1.05 * speed));
    if (faster..=slower).contains(&now) { now } else { at(speed) }
}
