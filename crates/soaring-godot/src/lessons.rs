use crate::glider::GliderFlight;
use godot::prelude::*;
use soaring_core::fields;
use soaring_core::geo::Geodetic;
use soaring_core::ground::Ground;
use soaring_core::lessons::{Coach, LESSONS, Runway, Said, State};

/// Lessons with an instructor.
#[godot_api(secondary)]
impl GliderFlight {
    /// Every lesson, in the order in which they are best taken: `id`, `title`, `aim`, how it begins ("high", "winch",
    /// "tow", "circuit" or "fields"), whether the air is `calm`, and whether the cable `breaks`.
    #[func]
    fn lessons() -> Array<VarDictionary> {
        let one = |l: &soaring_core::lessons::Lesson| {
            vdict! {
                "id" => l.id,
                "title" => l.title,
                "aim" => l.aim,
                "begin" => l.begin,
                "calm" => l.calm,
                "breaks" => l.breaks,
            }
        };
        LESSONS.iter().map(one).collect()
    }

    /// Latitude and longitude of open country some kilometres away, far from any airfield, with fields that are long
    /// enough. Empty if there is none. `chance`, from 0 to 1, chooses one among several.
    #[func]
    fn open_country(&self, latitude: f64, longitude: f64, chance: f64) -> PackedFloat64Array {
        let (Some(ground), Some((tiles, runways))) = (self.ground(), &self.world) else {
            return PackedFloat64Array::new();
        };
        let known = tiles.landmarks.runways.iter().map(|(_, r)| r);
        let airfields: Vec<_> = runways.iter().chain(known).flat_map(|r| r.ends).collect();
        let place = Geodetic::from_degrees(latitude, longitude, 0.0);
        let home = Geodetic { height: ground.height(place, 0.0, 0.0), ..place };
        let knows = |p| ground.knows(p);
        match fields::country(&ground, knows, home, &airfields, chance) {
            Some(place) => PackedFloat64Array::from([place.lat.to_degrees(), place.lon.to_degrees()]),
            None => PackedFloat64Array::new(),
        }
    }

    /// Begins a lesson with the glider where it is now. `ends` holds the latitudes and longitudes of both ends of the
    /// runway to land on. It may be empty.
    #[func]
    fn teach(&mut self, id: GString, ends: PackedFloat64Array, width: f64) {
        let ends = ends.as_slice();
        let runway = (ends.len() == 4).then(|| Runway {
            ends: [
                Geodetic::from_degrees(ends[0], ends[1], 0.0),
                Geodetic::from_degrees(ends[2], ends[3], 0.0),
            ],
            width,
        });
        self.coach = self.flight.as_ref().and_then(|f| Coach::new(&id.to_string(), f, runway));
    }

    /// The lesson so far: `state` is "flying", "passed" or "failed", then `why`. `says` holds what to do, as pairs of
    /// words and of numbers for them, `done` how much of that is done, from 0 to 1, or less than 0 if nobody can tell, `reached`
    /// the same in figures, like `says`, and `marks` what was judged: `what`, `found` like `says`, `good` and `advice`.
    /// Empty without a lesson.
    #[func]
    fn lesson(&self) -> VarDictionary {
        let Some(coach) = &self.coach else { return VarDictionary::new() };
        let said = |s: &Said| varray![s.words, &PackedFloat64Array::from(s.numbers.as_slice())];
        let (state, why) = match coach.state {
            State::Flying => ("flying", ""),
            State::Passed => ("passed", ""),
            State::Failed(why) => ("failed", why),
        };
        let marks: Array<VarDictionary> = coach
            .marks
            .iter()
            .map(|m| {
                vdict! {
                    "what" => m.what,
                    "found" => &said(&m.found),
                    "good" => m.good,
                    "advice" => m.advice,
                }
            })
            .collect();
        // How much of what it says is done, and that in figures. Less than 0 where nobody can tell.
        let (done, reached) = coach.done().unwrap_or((-1.0, Said { words: "", numbers: Vec::new() }));
        vdict! {
            "id" => coach.lesson.id,
            "state" => state,
            "why" => why,
            "part" => coach.part(),
            "done" => done.min(1.0),
            "reached" => &said(&reached),
            "says" => &coach.says().iter().map(|s| said(s).to_variant()).collect::<VarArray>(),
            "marks" => &marks,
        }
    }
}
