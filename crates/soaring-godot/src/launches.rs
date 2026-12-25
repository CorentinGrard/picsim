use crate::glider::GliderFlight;
use crate::terrain::{Terrain, placement};
use glam::{DMat3, DVec3};
use godot::prelude::*;
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::ground::{Ground, Terrain as TerrainGround};
use soaring_core::launch::{self, Launch, Phase, Why};

/// Leaving the ground behind a winch or an aeroplane.
#[godot_api(secondary)]
impl GliderFlight {
    /// How far the ground stays open and nearly level ahead of a place, metres, up to the longest cable of a winch.
    /// `heading` is in degrees.
    #[func]
    fn launch_room(&self, latitude: f64, longitude: f64, heading: f64) -> f64 {
        let Some(ground) = self.ground() else { return 0.0 };
        launch::room(&ground, on(&ground, latitude, longitude), heading.to_radians())
    }

    /// Stands the glider on the ground, with a helper at its wing tip.
    #[func]
    fn stand(&mut self, latitude: f64, longitude: f64, heading: f64) {
        let Some(ground) = self.ground() else { return };
        let height = ground.height(Geodetic::from_degrees(latitude, longitude, 0.0), 0.0, 0.0);
        // Anywhere in the air first, for the trim and the instruments.
        self.start(latitude, longitude, height + 300.0, heading, 1.43 * self.glider.stall);
        let Some(flight) = &mut self.flight else { return };
        flight.controls.airbrakes = 0.0;
        let place = Geodetic::from_degrees(latitude, longitude, 0.0);
        flight.stand(place.lat, place.lon, heading.to_radians(), Box::new(ground));
        (self.aileron, self.elevator, self.rudder, self.airbrakes) = (0.0, 0.0, 0.0, 0.0);
    }

    /// Hooks the standing glider on to a winch that is `away` metres ahead. The cable breaks at the height
    /// `breaks_at`, metres, unless it is 0.
    #[func]
    fn hook_winch(&mut self, away: f64, breaks_at: f64) {
        self.hook(|flight, start, heading, ground| {
            let mut launch =
                Launch::winch(&flight.airframe.glider, start, heading, away, &flight.state, ground);
            launch.breaks_at = (breaks_at > 0.0).then_some(breaks_at);
            launch
        });
    }

    /// Hooks the standing glider on to an aeroplane, which tows it up to `top` metres above the ground here.
    #[func]
    fn hook_tug(&mut self, top: f64) {
        self.hook(|flight, start, heading, ground| {
            Launch::tow(&flight.airframe.glider, start, heading, top, &flight.state, ground)
        });
    }

    /// The pilot is ready: the launch begins.
    #[func]
    fn ready(&mut self) {
        if let Some(launch) = self.flight.as_mut().and_then(|f| f.launch.as_mut()) {
            launch.ready();
        }
    }

    /// The pilot pulls the handle that lets the cable go.
    #[func]
    fn release(&mut self) {
        if let Some(launch) = self.flight.as_mut().and_then(|f| f.launch.as_mut()) {
            launch.release();
        }
    }

    /// What pulls the glider: `tow` tells an aeroplane from a winch, `phase` is "stands", "slack", "goes" or "free",
    /// `why` it is free: "pilot", "hook", "weak link", "cable" or "tug", the `pull` is in N and compared with the
    /// `link`, and `rocks` tells that the aeroplane asks the glider to leave. Empty without a launch.
    #[func]
    fn launch(&self) -> VarDictionary {
        let Some(launch) = self.flight.as_ref().and_then(|f| f.launch.as_ref()) else {
            return VarDictionary::new();
        };
        let (phase, why) = match launch.phase {
            Phase::Stands => ("stands", ""),
            Phase::Slack => ("slack", ""),
            Phase::Goes => ("goes", ""),
            Phase::Free(why) => (
                "free",
                match why {
                    Why::Pilot => "pilot",
                    Why::Hook => "hook",
                    Why::WeakLink => "weak link",
                    Why::Cable => "cable",
                    Why::Tug => "tug",
                },
            ),
        };
        vdict! {
            "tow" => launch.tug().is_some(),
            "phase" => phase,
            "why" => why,
            "pull" => launch.pull(),
            "link" => launch.link,
            "rocks" => launch.tug().is_some_and(|t| t.rocks()),
        }
    }

    /// The cable from the glider on, in the terrain's coordinates. Empty without one.
    #[func]
    fn cable(&self, terrain: Gd<Terrain>) -> PackedVector3Array {
        let Some(flight) = &self.flight else { return PackedVector3Array::new() };
        let frame = terrain.bind().frame();
        let send = |p: DVec3| {
            let p = frame.to_local(p);
            Vector3::new(p.x as f32, p.y as f32, p.z as f32)
        };
        if let Some(launch) = &flight.launch {
            // Of a rope, once the glider has left, only the aeroplane is worth a look.
            let gone = launch.tug().is_some() && !launch.holds();
            return if gone {
                PackedVector3Array::new()
            } else {
                launch.cable.places().iter().copied().map(send).collect()
            };
        }
        let Some(moment) = self.replay.as_ref().and_then(|r| r.now()) else {
            return PackedVector3Array::new();
        };
        let Some(far) = moment.cable else { return PackedVector3Array::new() };
        let hook = launch::hook(&flight.airframe.glider, moment.tug.is_some());
        [moment.position + moment.attitude * hook, far].map(send).into_iter().collect()
    }

    /// Where the aeroplane is, in the terrain's coordinates: its middle, looking along -z. Nothing without one.
    #[func]
    fn tug(&self, terrain: Gd<Terrain>) -> Variant {
        let live =
            self.flight.as_ref().and_then(|f| f.launch.as_ref()?.tug()).map(|t| (t.position, t.attitude));
        let shown = || self.replay.as_ref()?.now()?.tug;
        let Some((origin, attitude)) = live.or_else(shown) else { return Variant::nil() };
        placement(&terrain.bind().frame(), &Frame { origin, axes: DMat3::from_quat(attitude) }).to_variant()
    }

    /// Where the winch stands, its cable drawn along +z, level. Nothing without one.
    #[func]
    fn winch(&self, terrain: Gd<Terrain>) -> Variant {
        let Some(flight) = &self.flight else { return Variant::nil() };
        let live = flight.launch.as_ref().and_then(|l| l.winch_place());
        let shown = || self.replay.as_ref()?.winch;
        let Some(origin) = live.or_else(shown) else { return Variant::nil() };
        let here = Frame::at(Geodetic::from_ecef(origin));
        let to = here.to_local(flight.state.position);
        let level = DVec3::new(to.x, 0.0, to.z).normalize_or(DVec3::Z);
        let axes = here.axes * DMat3::from_cols(DVec3::Y.cross(level), DVec3::Y, level);
        placement(&terrain.bind().frame(), &Frame { origin, axes }).to_variant()
    }
}

/// The ground at a place, in degrees.
fn on(ground: &dyn Ground, latitude: f64, longitude: f64) -> Geodetic {
    let place = Geodetic::from_degrees(latitude, longitude, 0.0);
    Geodetic { height: ground.height(place, 0.0, 0.0), ..place }
}

impl GliderFlight {
    pub(crate) fn ground(&self) -> Option<TerrainGround> {
        let (tiles, runways) = self.world.as_ref()?;
        Some(TerrainGround::new(tiles.clone(), runways.clone()))
    }

    fn hook(&mut self, made: impl Fn(&soaring_core::flight::Flight, Geodetic, f64, &dyn Ground) -> Launch) {
        let Some(ground) = self.ground() else { return };
        let Some(flight) = &mut self.flight else { return };
        let place = Geodetic::from_ecef(flight.state.position);
        let start = Geodetic { height: ground.height(place, 0.0, 0.0), ..place };
        let nose = Frame::at(place).axes.transpose() * (flight.state.attitude * DVec3::NEG_Z);
        let launch = made(flight, start, nose.x.atan2(-nose.z), &ground);
        flight.launch = Some(launch);
    }
}
