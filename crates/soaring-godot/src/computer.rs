use crate::glider::GliderFlight;
use crate::program::{self, Plan, Program, State};
use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture};
use godot::prelude::*;
use soaring_core::computer::Feed;
use soaring_core::igc::Date;
use std::ffi::OsString;
use std::path::PathBuf;

/// The flight computer XCSoar, which runs beside the game (see `program`), and what it hears from the glider.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct ComputerLink {
    program: Option<Program>,
    feed: Option<Feed>,
}

fn pairs(settings: &VarDictionary) -> Vec<(String, String)> {
    settings.iter_shared().map(|(key, value)| (key.to_string(), value.to_string())).collect()
}

#[godot_api]
impl ComputerLink {
    /// Starts it with a `screen` in pixels, of which `dots` make an inch. It keeps its files in `folder`. The settings `always`
    /// are written each time, those that are `wished` only until the player changes them there.
    #[func]
    fn start(
        &mut self,
        path: GString,
        folder: GString,
        screen: Vector2i,
        dots: i64,
        always: VarDictionary,
        wished: VarDictionary,
    ) {
        self.stop();
        let folder = PathBuf::from(folder.to_string());
        let settings = "picsim.prf";
        let mut place = OsString::from("-datapath=");
        place.push(&folder);
        // With its folder, or it would look into another one.
        let mut own = OsString::from("-profile=");
        own.push(folder.join(settings));
        let mut options = vec![OsString::from("-fly"), place, own];
        options.extend(
            [format!("-{}x{}", screen.x, screen.y), format!("-dpi={dots}"), "-touchscreen".to_string()]
                .map(OsString::from),
        );
        self.program = Some(Program::start(Plan {
            program: PathBuf::from(path.to_string()),
            options,
            folder,
            settings: settings.to_string(),
            size: [screen.x.max(1) as u32, screen.y.max(1) as u32],
            always: pairs(&always),
            wished: pairs(&wished),
        }));
    }

    /// Lets it save its settings and end, without waiting for that.
    #[func]
    fn stop(&mut self) {
        self.program = None;
    }

    /// Waits until it has ended.
    #[func]
    fn finish(&mut self) {
        self.stop();
        program::wait();
    }

    /// Plugs it in at the start of a flight: `date` is year, month and day, `hour` that of the start, UTC, and `sea_level` the
    /// pressure there, hPa.
    #[func]
    fn plug_in(&mut self, date: PackedInt64Array, hour: f64, sea_level: f64) {
        let date: Date = [0, 1, 2].map(|i| date.get(i).unwrap_or(1));
        self.feed = Some(Feed::new(date, hour, sea_level));
    }

    /// Passes on what the instruments say now. Call it in every frame.
    #[func]
    fn hear(&mut self, flight: Gd<GliderFlight>) {
        let flight = flight.bind();
        let (Some(program), Some(feed), Some(flight)) = (&self.program, &mut self.feed, &flight.flight)
        else {
            return;
        };
        let said = feed.listen(flight);
        if !said.is_empty() {
            program.hear(said);
        }
    }

    /// Tells it everything again with the next `hear`, although no time has passed: see `Feed::repeat`.
    #[func]
    fn repeat(&mut self) {
        if let Some(feed) = &mut self.feed {
            feed.repeat();
        }
    }

    /// Passes on a line about fingers or keys, see `tools/xcsoar`: "d 10 20" puts a finger there, in pixels, "m 12 20" moves it and
    /// "u 12 20" lifts it, and "e Zoom in" does the same as that event in its files of inputs.
    #[func]
    fn enter(&self, line: GString) {
        if let Some(program) = &self.program {
            program.enter(line.to_string());
        }
    }

    /// Its picture, if there is a new one since the last call.
    #[func]
    fn picture(&self) -> Option<Gd<Image>> {
        let picture = self.program.as_ref()?.picture()?;
        let bytes = PackedByteArray::from(picture.pixels);
        Image::create_from_data(picture.width as i32, picture.height as i32, true, Format::RGBA8, &bytes)
    }

    /// Puts its picture into a texture, if there is a new one, and returns whether there was.
    #[func]
    fn draw(&self, mut texture: Gd<ImageTexture>) -> bool {
        let Some(picture) = self.picture() else { return false };
        if texture.get_size() == Vector2::new(picture.get_width() as f32, picture.get_height() as f32) {
            texture.update(&picture);
        } else {
            texture.set_image(&picture);
        }
        true
    }

    /// Whether it "starts", "runs" or has "ended". Nothing if it was never started, or stopped.
    #[func]
    fn state(&self) -> GString {
        GString::from(match self.program.as_ref().map(Program::state) {
            None => "",
            Some(State::Starts) => "starts",
            Some(State::Runs) => "runs",
            Some(State::Ended(_)) => "ended",
        })
    }

    /// Why it has ended by itself, for fault reports.
    #[func]
    fn fault(&self) -> GString {
        match self.program.as_ref().map(Program::state) {
            Some(State::Ended(why)) => GString::from(&why),
            _ => GString::new(),
        }
    }
}
