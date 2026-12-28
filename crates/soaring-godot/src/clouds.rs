use crate::blocks::{Block, Blocks, Coming};
use crate::glider::GliderFlight;
use crate::terrain::Terrain;
use glam::DVec3;
use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture, ImageTexture3D};
use godot::prelude::*;
use soaring_core::atmosphere::clouds::{
    BILLOWS, DRIEST, EXTINCTION, FORWARD, Picture, SPREAD, WETTEST, billows,
};
use soaring_core::atmosphere::local::Sky;
use soaring_core::atmosphere::wave::WaveClouds;
use soaring_core::geo::{EQUATOR, Frame, Geodetic, square};
use std::sync::Arc;

/// Speed at which small eddies climb inside a cloud, m/s. Estimated from films of cumulus.
const CHURN: f64 = 1.0;

/// Sends the simulated clouds to the graphics card, and tells the shaders where they are.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct CloudView {
    /// The clouds just before now and just after.
    states: [Option<State>; 2],
    /// Those that come next, copied a little at each frame, because all at once would delay one.
    coming: Option<(Arc<Picture>, Coming)>,
    ready: Option<State>,
    /// For each column: sunlight on the ground before and after, and columns to the nearest cloud.
    map: Option<Gd<ImageTexture>>,
    /// Where cumulus stand over the country, and the same on the graphics card.
    country: Option<(Arc<Sky>, Gd<ImageTexture>)>,
    /// The wave clouds in use, now and next, and their maps on the graphics card.
    waves: Vec<(Arc<WaveClouds>, Gd<ImageTexture>)>,
    blocks: Blocks,
}

#[derive(Clone)]
struct State {
    picture: Arc<Picture>,
    block: Block,
}

#[godot_api]
impl CloudView {
    /// Small eddies for the edges of clouds, as a block that repeats.
    #[func]
    fn billows(&self) -> Option<Gd<ImageTexture3D>> {
        const SIDE: usize = 128;
        let numbers = billows(SIDE);
        // Smaller copies for clouds far away: averages of eight neighbours.
        let (mut images, mut side, mut block) = (Array::new(), SIDE, numbers);
        while side > 0 {
            for sheet in block.chunks_exact(side * side) {
                let bytes = PackedByteArray::from(sheet);
                images.push(&Image::create_from_data(side as i32, side as i32, false, Format::R8, &bytes)?);
            }
            let half = side / 2;
            block = (0..half * half * half)
                .map(|a| {
                    let [x, y, z] = [a % half, a / half % half, a / half / half].map(|x| 2 * x);
                    let of = |b: usize| block[x + b % 2 + side * (y + b / 2 % 2 + side * (z + b / 4))] as u32;
                    ((0..8).map(of).sum::<u32>() / 8) as u8
                })
                .collect();
            side = half;
        }
        let mut texture = ImageTexture3D::new_gd();
        let size = SIDE as i32;
        let done = texture.create(Format::R8, size, size, size, true, &images);
        (done == godot::global::Error::OK).then_some(texture)
    }

    /// What the shaders need to draw the clouds as seen from `camera`. Empty under a blue sky.
    #[func]
    fn update(&mut self, flight: Gd<GliderFlight>, terrain: Gd<Terrain>, camera: Vector3) -> VarDictionary {
        let flight = flight.bind();
        let Some((time, pictures, [drift, gone])) = flight.clouds() else {
            *self = Self {
                waves: std::mem::take(&mut self.waves),
                country: self.country.take(),
                blocks: std::mem::take(&mut self.blocks),
                ..Self::default_view()
            };
            return VarDictionary::new();
        };
        // One side may still be blue: the other then stands for both.
        let [before, after] = pictures;
        let Some((before, after)) = (match (before, after) {
            (Some(a), Some(b)) => Some((a, b)),
            (Some(a), None) | (None, Some(a)) => Some((a.clone(), a)),
            (None, None) => None,
        }) else {
            *self = Self {
                waves: std::mem::take(&mut self.waves),
                country: self.country.take(),
                blocks: std::mem::take(&mut self.blocks),
                ..Self::default_view()
            };
            return VarDictionary::new();
        };
        let known =
            |s: &Option<State>, p: &Arc<Picture>| s.as_ref().is_some_and(|s| Arc::ptr_eq(&s.picture, p));
        // If the simulated air is late, the next clouds are wanted at once. Those on show then stay a few frames longer,
        // and drift on, until the next ones have been copied.
        let late = known(&self.states[1], &before)
            && !Arc::ptr_eq(&before, &after)
            && !self.states.iter().chain([&self.ready]).any(|s| known(s, &after));
        if late {
            self.prepare(Some(after.clone()));
        }
        if !(late && self.ready.is_none()) {
            if !self.show([before, after]) {
                return VarDictionary::new();
            }
            self.prepare(flight.coming_clouds());
        }
        let sky = flight.sky();
        if let Some((sky, _)) = &sky {
            self.see(sky);
        }
        let [Some(before), Some(after)] = &self.states else { return VarDictionary::new() };
        let (a, b) = (&before.picture, &after.picture);

        let world = terrain.bind().frame();
        let eye =
            Geodetic::from_ecef(world.to_ecef(DVec3::new(camera.x as f64, camera.y as f64, camera.z as f64)));
        // Columns of `turn` are Godot's axes seen from the camera's own east, up and south.
        let turn = Frame::at(eye).axes.transpose() * world.axes;
        let [x, y] = b.cells_at(eye);
        let square = b.square_at(eye);
        let length = b.time - a.time;
        let part = if length > 1e-3 { ((time - a.time) / length).clamp(0.0, 1.0) } else { 1.0 };
        let moved = |p: &Picture| {
            let cells = drift.map(|d| -d * (time - p.time) / p.width as f64);
            Vector2::new(cells[0] as f32, cells[1] as f32)
        };
        let row = |i: usize, sign: f64| {
            let r = turn.row(i) * sign;
            Vector3::new(r.x as f32, r.y as f32, r.z as f32)
        };
        // Where the eye is on the map of the country, what clouds are like around the glider, and how much lower and higher
        // they are elsewhere.
        let (mut country_eye, mut here, mut heights) = (Vector3::ZERO, Vector2::ZERO, Vector2::ZERO);
        if let (Some((sky, place)), Some(_)) = (&sky, &self.country) {
            let ([x, y], scale) = sky.at(eye);
            let of = sky.look(*place);
            let other = sky.cells.iter().filter(|c| c[1] > 0.0).map(|c| c[0] - of[0]);
            let range = other.fold((0.0f32, 0.0f32), |(low, high), rise| (low.min(rise), high.max(rise)));
            country_eye = Vector3::new(x as f32, y as f32, (scale * b.part_of_world()) as f32);
            (here, heights) = (Vector2::new(of[0], of[1]), Vector2::new(range.0, range.1));
        }
        let shift = |gone: f64| (-gone / BILLOWS).rem_euclid(1.0) as f32;
        let ((wet, _), (wet_after, _)) = (a.at([x, y], eye.height as f32), b.at([x, y], eye.height as f32));
        let wet = wet + (wet_after - wet) * part as f32;
        vdict! {
            "before" => &before.block.texture,
            "after" => &after.block.texture,
            "map" => &self.map.clone().unwrap(),
            "part" => part,
            "moved" => Vector4::new(moved(a).x, moved(a).y, moved(b).x, moved(b).y),
            // Lower side and height of each block of cloud, metres.
            "blocks" => Vector4::new(
                a.base, a.levels as f32 * a.thickness, b.base, b.levels as f32 * b.thickness,
            ),
            // How many levels of both textures are in use.
            "filled" => Vector2::new(a.levels as f32, b.levels as f32),
            "cells" => b.n as f64,
            "width" => b.width as f64,
            "eye" => Vector3::new(x as f32, y as f32, eye.height as f32),
            "square" => Vector2::new(square[0] as f32, square[1] as f32),
            "east" => row(0, 1.0),
            "north" => row(2, -1.0),
            "up" => row(1, 1.0),
            "country" => &self.country.as_ref().map(|(_, map)| map.clone()).to_variant(),
            "country_eye" => country_eye,
            "country_here" => here,
            "country_heights" => heights,
            "eddies" => Vector3::new(shift(gone[0]), shift(gone[1]), shift(CHURN * time)),
            "eddy_width" => BILLOWS,
            "range" => Vector3::new(DRIEST, WETTEST, SPREAD),
            "extinction" => EXTINCTION as f64,
            "forward" => FORWARD as f64,
            // Light stopped per metre right here, for what is between the camera and the glider.
            "here" => (wet * EXTINCTION) as f64,
        }
    }

    /// The smooth clouds in the crests of mountain waves, seen from `camera`: a `map` of them and that of the `next`
    /// ones, how far they are from the first to the second as `part`, `place` of the camera in them, parts of the map
    /// per `metre`, `low` and `high` for their heights, and the camera's `height`, `east`, `north` and `up`. Empty
    /// without any.
    #[func]
    fn wave_clouds(
        &mut self,
        flight: Gd<GliderFlight>,
        terrain: Gd<Terrain>,
        camera: Vector3,
    ) -> VarDictionary {
        let Some((waves, part)) = flight.bind().waves() else {
            self.waves.clear();
            return VarDictionary::new();
        };
        let Some(clouds) = &waves.clouds else { return VarDictionary::new() };
        let known: Vec<_> = clouds.iter().filter_map(|c| self.lenses(c)).collect();
        // Those that are no longer shown.
        self.waves.retain(|(kept, _)| clouds.iter().any(|c| Arc::ptr_eq(kept, c)));
        let [map, next] = &known[..] else { return VarDictionary::new() };
        let [low, high] = [clouds[0].low.min(clouds[1].low), clouds[0].high.max(clouds[1].high)];
        let clouds = &clouds[0];
        let world = terrain.bind().frame();
        let eye =
            Geodetic::from_ecef(world.to_ecef(DVec3::new(camera.x as f64, camera.y as f64, camera.z as f64)));
        let turn = Frame::at(eye).axes.transpose() * world.axes;
        let row = |i: usize, sign: f64| {
            let r = turn.row(i) * sign;
            Vector3::new(r.x as f32, r.y as f32, r.z as f32)
        };
        let (x, y) = square(eye.lat, eye.lon);
        let whole = clouds.cell * clouds.side as f64;
        vdict! {
            "map" => map,
            "next" => next,
            "part" => part,
            "place" => Vector2::new(((x - clouds.corner.0) / whole) as f32, ((y - clouds.corner.1) / whole) as f32),
            "metre" => 1.0 / (EQUATOR * eye.lat.cos() * whole),
            "low" => low as f64,
            "high" => high as f64,
            "height" => eye.height,
            "east" => row(0, 1.0),
            "north" => row(2, -1.0),
            "up" => row(1, 1.0),
        }
    }

    /// Part of the sunlight that reaches a place through the clouds, from 0 to 1.
    #[func]
    fn sunlight(&self, terrain: Gd<Terrain>, position: Vector3) -> f64 {
        let Some(state) = &self.states[1] else { return 1.0 };
        let world = terrain.bind().frame();
        let p = DVec3::new(position.x as f64, position.y as f64, position.z as f64);
        let place = Geodetic::from_ecef(world.to_ecef(p));
        state.picture.at(state.picture.cells_at(place), place.height as f32).1 as f64
    }
}

impl CloudView {
    /// The map of these smooth clouds on the graphics card.
    fn lenses(&mut self, clouds: &Arc<WaveClouds>) -> Option<Gd<ImageTexture>> {
        if let Some((_, texture)) = self.waves.iter().find(|(shown, _)| Arc::ptr_eq(shown, clouds)) {
            return Some(texture.clone());
        }
        let bytes: Vec<u8> = clouds.columns.as_flattened().iter().flat_map(|v| v.to_le_bytes()).collect();
        let (side, bytes) = (clouds.side as i32, PackedByteArray::from(bytes));
        let mut image = Image::create_from_data(side, side, false, Format::RGBAF, &bytes)?;
        // Cards smooth between half numbers, not always between full ones.
        image.convert(Format::RGBAH);
        let texture = ImageTexture::create_from_image(&image)?;
        self.waves.push((clouds.clone(), texture.clone()));
        Some(texture)
    }

    /// Puts where cumulus stand over the country on the graphics card.
    fn see(&mut self, sky: &Arc<Sky>) {
        if self.country.as_ref().is_some_and(|(shown, _)| Arc::ptr_eq(shown, sky)) {
            return;
        }
        let bytes: Vec<u8> = sky.cells.as_flattened().iter().flat_map(|v| v.to_le_bytes()).collect();
        let (n, bytes) = (sky.n as i32, PackedByteArray::from(bytes));
        let Some(mut image) = Image::create_from_data(n, n, false, Format::RGF, &bytes) else { return };
        // Cards smooth between half numbers, not always between full ones.
        image.convert(Format::RGH);
        let texture = match self.country.take() {
            // The same one, or the engine would prepare every material again.
            Some((_, mut map)) if map.get_width() == n => {
                map.update(&image);
                Some(map)
            }
            _ => ImageTexture::create_from_image(&image),
        };
        self.country = texture.map(|texture| (sky.clone(), texture));
    }

    fn default_view() -> Self {
        Self {
            states: [None, None],
            coming: None,
            ready: None,
            map: None,
            country: None,
            waves: Vec::new(),
            blocks: Blocks::default(),
        }
    }

    /// Does a small part of the work needed to show the next clouds.
    fn prepare(&mut self, next: Option<Arc<Picture>>) {
        /// Levels copied at each frame.
        const SOME: usize = 4;
        let Some(next) = next else { return };
        let known = |s: &Option<State>| s.as_ref().is_some_and(|s| Arc::ptr_eq(&s.picture, &next));
        if self.states.iter().chain([&self.ready]).any(known) {
            return;
        }
        let coming = self.coming.take().filter(|(picture, _)| Arc::ptr_eq(picture, &next));
        let (picture, coming) = coming.unwrap_or_else(|| {
            let coming = self.blocks.begin(next.n, next.levels);
            (next, coming)
        });
        match self.blocks.send(coming, &picture.cells, SOME) {
            Ok(block) => self.ready = Some(State { picture, block }),
            Err(coming) => self.coming = Some((picture, coming)),
        }
    }

    /// Makes these the clouds on show. Returns false if the graphics card refuses.
    fn show(&mut self, pictures: [Arc<Picture>; 2]) -> bool {
        let same = |state: &Option<State>, p: &Arc<Picture>| {
            state.as_ref().is_some_and(|s| Arc::ptr_eq(&s.picture, p))
        };
        if same(&self.states[0], &pictures[0]) && same(&self.states[1], &pictures[1]) {
            return true;
        }
        let [a, b] = self.states.clone();
        let old = [a, b, self.ready.take()];
        self.states = [None, None];
        for (i, picture) in pictures.iter().enumerate() {
            let known = old.iter().chain(&self.states).find(|s| same(s, picture)).cloned().flatten();
            self.states[i] = known.or_else(|| {
                let block = self.blocks.whole(picture.n, picture.levels, &picture.cells);
                Some(State { picture: picture.clone(), block })
            });
        }
        let [a, b] = &pictures;
        let bytes: Vec<u8> = (0..b.shade.len())
            .flat_map(|c| [a.shade[c], b.shade[c], a.empty[c].min(b.empty[c]), 255])
            .collect();
        let size = b.n as i32;
        let bytes = PackedByteArray::from(bytes);
        let Some(image) = Image::create_from_data(size, size, false, Format::RGBA8, &bytes) else {
            return false;
        };
        match &mut self.map {
            Some(map) if map.get_width() == size => map.update(&image),
            _ => self.map = ImageTexture::create_from_image(&image),
        }
        self.map.is_some() && self.states.iter().all(|s| s.is_some())
    }
}
