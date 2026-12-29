use crate::blocks::{Block, Blocks, Coming};
use crate::glider::GliderFlight;
use crate::terrain::Terrain;
use glam::DVec3;
use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture};
use godot::prelude::*;
use soaring_core::atmosphere::storms::{BENDS, LEVELS, Lightning, Storms, THICK, rain_for};
use soaring_core::geo::{EQUATOR, Frame, Geodetic, square};
use std::sync::Arc;

/// Sends the showers and storms of the country to the graphics card, and tells where lightning strikes.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct StormView {
    /// Those on show, and those on their way.
    shown: Vec<Shown>,
    coming: Option<(Arc<Storms>, Coming)>,
    blocks: Blocks,
    lightning: Lightning,
}

#[derive(Clone)]
struct Shown {
    storms: Arc<Storms>,
    block: Block,
    map: Gd<ImageTexture>,
}

#[godot_api]
impl StormView {
    /// What the shaders need to draw them as seen from `camera`: blocks and maps `before` and `after`, how far the time is
    /// from one to the other as `part`, `place` of the camera on both, parts of a map per `metre`, the width of a `cell`,
    /// metres, where the camera is among the `shapes` of storms, cells, and what `bends` them, `low`, `high` and `top`
    /// for heights, the camera's `height`, `east`, `north` and `up`, and where it is: light stopped per metre as `here`,
    /// `rain`, mm/h, and the part of the sunlight that is left. Empty without any.
    #[func]
    fn update(&mut self, flight: Gd<GliderFlight>, terrain: Gd<Terrain>, camera: Vector3) -> VarDictionary {
        let Some((stormy, hour)) = flight.bind().storms() else {
            (self.shown, self.coming) = (Vec::new(), None);
            return VarDictionary::new();
        };
        let [a, b] = &stormy.0;
        // Kept from one frame to the next, and not all copied at once, which would delay one.
        self.shown.retain(|s| Arc::ptr_eq(&s.storms, a) || Arc::ptr_eq(&s.storms, b));
        if a.is_any() && self.known(a).is_none() {
            self.coming = None;
            self.copy(a, usize::MAX);
        }
        if b.is_any() && self.known(b).is_none() {
            // Nothing else to show yet: at once.
            self.copy(b, if a.is_any() { 6 } else { usize::MAX });
        }
        let known = [a, b].map(|s| self.known(s));
        let (mut part, moved) = stormy.moved(hour);
        let (before, after) = match known {
            [Some(a), Some(b)] => (a, b),
            [Some(a), None] => {
                part = 0.0;
                (a.clone(), a)
            }
            [None, Some(b)] => {
                part = 1.0;
                (b.clone(), b)
            }
            [None, None] => return VarDictionary::new(),
        };
        // Those that begin or end grow out of nothing, or shrink to it.
        let grown = match [a.is_any(), b.is_any()] {
            [false, true] => stormy.moved(hour).0,
            [true, false] => 1.0 - stormy.moved(hour).0,
            _ => 1.0,
        };
        let world = terrain.bind().frame();
        let to_world = |v: Vector3| DVec3::new(v.x as f64, v.y as f64, v.z as f64);
        let eye = Geodetic::from_ecef(world.to_ecef(to_world(camera)));
        let turn = Frame::at(eye).axes.transpose() * world.axes;
        let row = |i: usize, sign: f64| {
            let r = turn.row(i) * sign;
            Vector3::new(r.x as f32, r.y as f32, r.z as f32)
        };
        let place = square(eye.lat, eye.lon);
        let on = |s: &Storms, moved: [f64; 2]| {
            let cells = s.cells_at(place);
            [0, 1].map(|i| ((cells[i] + moved[i]) / s.n as f64) as f32)
        };
        let at = [on(&before.storms, moved[0]), on(&after.storms, moved[1])];
        let metre = 1.0 / (EQUATOR * eye.lat.cos() * before.storms.wide());
        let shapes = stormy.shapes(place, hour).map(|a| a as f32);
        let [cloud, falls, light] = stormy.look(place, eye.height as f32, hour);
        let (low, high) = (
            before.storms.extent.0.min(after.storms.extent.0),
            before.storms.extent.1.max(after.storms.extent.1),
        );
        vdict! {
            "before" => &before.block.texture,
            "after" => &after.block.texture,
            "map_before" => &before.map,
            "map_after" => &after.map,
            "part" => part,
            "grown" => grown,
            "place" => Vector4::new(at[0][0], at[0][1], at[1][0], at[1][1]),
            "metre" => metre,
            "cell" => 1.0 / (metre * before.storms.n as f64),
            "shapes" => Vector2::new(shapes[0], shapes[1]),
            "bends" => &BENDS.iter().map(|b| Vector4::from_array(*b)).collect::<PackedVector4Array>(),
            "low" => low as f64,
            "high" => high as f64,
            "top" => LEVELS as f64 * THICK as f64,
            "height" => eye.height,
            "east" => row(0, 1.0),
            "north" => row(2, -1.0),
            "up" => row(1, 1.0),
            "here" => (cloud + falls) as f64,
            "rain" => rain_for(falls) as f64,
            "light" => light as f64,
        }
    }

    /// The part of the sunlight that storms let through to a place.
    #[func]
    fn sunlight(&self, flight: Gd<GliderFlight>, terrain: Gd<Terrain>, position: Vector3) -> f64 {
        let Some((stormy, hour)) = flight.bind().storms() else { return 1.0 };
        let p = DVec3::new(position.x as f64, position.y as f64, position.z as f64);
        let place = Geodetic::from_ecef(terrain.bind().frame().to_ecef(p));
        stormy.look(square(place.lat, place.lon), place.height as f32, hour)[2] as f64
    }

    /// Lightning that begins within the next `seconds`, seen from `eye`. For each flash: the points of its `channel` one after
    /// the other; `ways`, its channel and its branches; `seen`, the part of their light that clouds and rain let through to
    /// the eye; its middle `from` the eye, eastwards and northwards, and its height above sea level; and whether it is
    /// `grounded`.
    #[func]
    fn strikes(
        &mut self,
        flight: Gd<GliderFlight>,
        terrain: Gd<Terrain>,
        eye: Vector3,
        seconds: f64,
    ) -> Array<VarDictionary> {
        let bound = flight.bind();
        let Some((stormy, hour)) = bound.storms() else { return Array::new() };
        let world = terrain.bind().frame();
        let ground = |place: Geodetic| bound.ground_height(place.lat.to_degrees(), place.lon.to_degrees());
        let strikes = self.lightning.strike(&stormy, hour, seconds, ground);
        let eye = DVec3::new(eye.x as f64, eye.y as f64, eye.z as f64);
        let here = Frame::at(Geodetic::from_ecef(world.to_ecef(eye)));
        let points = |way: &[Geodetic]| -> PackedVector3Array {
            let point = |place: &Geodetic| {
                let p = world.to_local(place.to_ecef());
                Vector3::new(p.x as f32, p.y as f32, p.z as f32)
            };
            way.iter().map(point).collect()
        };
        // Clouds hide most of it.
        let seen = |place: &Geodetic| {
            const LOOKS: usize = 24;
            let to = place.to_ecef();
            let way = to - here.origin;
            let stops: f32 = (0..LOOKS)
                .map(|i| {
                    let at = here.origin + way * ((i as f64 + 0.5) / LOOKS as f64);
                    let at = Geodetic::from_ecef(at);
                    let [cloud, falls, _] = stormy.look(square(at.lat, at.lon), at.height as f32, hour);
                    cloud + falls
                })
                .sum();
            (-stops * way.length() as f32 / LOOKS as f32).exp()
        };
        strikes
            .into_iter()
            .map(|strike| {
                let ways = || std::iter::once(&strike.channel).chain(&strike.branches);
                let middle = strike.channel[strike.channel.len() / 4];
                let away = here.to_local(middle.to_ecef());
                let seen = |way: &Vec<Geodetic>| way.iter().map(seen).collect::<PackedFloat32Array>();
                vdict! {
                    "channel" => &points(&strike.channel),
                    "ways" => &ways().map(|w| points(w)).collect::<Array<PackedVector3Array>>(),
                    "seen" => &ways().map(seen).collect::<Array<PackedFloat32Array>>(),
                    "from" => Vector3::new(away.x as f32, -away.z as f32, middle.height as f32),
                    "grounded" => strike.grounded,
                }
            })
            .collect()
    }
}

impl StormView {
    fn known(&self, storms: &Arc<Storms>) -> Option<Shown> {
        self.shown.iter().find(|s| Arc::ptr_eq(&s.storms, storms)).cloned()
    }

    /// Copies some levels to the graphics card, and shows them once all are there.
    fn copy(&mut self, storms: &Arc<Storms>, some: usize) {
        let coming = self.coming.take().filter(|(coming, _)| Arc::ptr_eq(coming, storms));
        let coming = coming.map_or_else(|| self.blocks.begin(storms.n, LEVELS), |(_, coming)| coming);
        let block = match self.blocks.send(coming, &storms.cells, some) {
            Ok(block) => block,
            Err(_) if some == usize::MAX => self.blocks.whole(storms.n, LEVELS, &storms.cells),
            Err(coming) => {
                self.coming = Some((storms.clone(), coming));
                return;
            }
        };
        let n = storms.n as i32;
        // Sunlight on the ground, columns to the nearest cloud, and rain on the ground, up to 100 mm/h.
        let bytes: Vec<u8> = (0..storms.shade.len())
            .flat_map(|c| {
                let rain = (storms.ground[c][0] / 100.0).sqrt();
                let [light, rain] = [storms.shade[c], rain].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
                [light, storms.empty[c], rain, 255]
            })
            .collect();
        let map = Image::create_from_data(n, n, false, Format::RGBA8, &PackedByteArray::from(bytes))
            .and_then(|image| ImageTexture::create_from_image(&image));
        if let Some(map) = map {
            self.shown.push(Shown { storms: storms.clone(), block, map });
        }
    }
}
