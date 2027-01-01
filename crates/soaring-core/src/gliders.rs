//! All the gliders one can fly.
//!
//! Drawings and weights of each part are known for the Twin III only. The others are built from the
//! figures that their makers publish (`data/gliders.csv`): span, area, length, masses, best glide, lowest
//! sink and speeds. Their shape comes from `data/shapes.csv`, measured on drawings or estimated from
//! photographs, and so does the size of their tail. The rest follows from what gliders have in common, such as
//! how mass is spread. The `fit` example finds the drag that gives each one its measured polar, or else its published
//! glide and sink, and `data/fitted.csv` keeps it; `tests/polars.rs` and `tests/gliders.rs` check the result.
//!
//! How fast some of them roll, how they stall and how far their controls move was measured or reported
//! (`data/handling.csv`), and `fit` makes the model agree. The others get the middle of those. See
//! `handling.rs` for the test flights, and `tests/handling.rs` for the comparison.

use crate::aero::{Airframe, Controls, FOLLOWED, Hinged, Load, Wake};
use crate::flight::{self, Trim};
use crate::gear::{Skid, Wheel};
use crate::glider::{Build, Glider, Hull, Marks, Section, Shape, Station, Tail, twin_iii};
use crate::looks::{Look, Rests};

/// One line of `data/gliders.csv`.
#[derive(Clone, Debug)]
pub struct Published {
    pub id: &'static str,
    pub name: &'static str,
    pub seats: usize,
    pub span: f64,
    pub area: f64,
    pub length: Option<f64>,
    pub empty: f64,
    pub most: f64,
    /// Mass of the performance figures, kg.
    pub at: Option<f64>,
    /// Best glide and lowest sink, m/s, each with its speed in km/h.
    pub glide: f64,
    pub glide_speed: Option<f64>,
    pub sink: Option<f64>,
    pub sink_speed: Option<f64>,
    pub stall: Option<f64>,
    pub never_exceed: Option<f64>,
    /// Greatest speed in rough air, where the green arc of the airspeed indicator ends, and its other marks.
    pub rough_air: Option<f64>,
    pub marks: Marks,
    /// Foremost and rearmost centre of gravity allowed, metres behind the leading edge of the root of the wing.
    pub balance: Option<(f64, f64)>,
    pub build: Build,
    pub flaps: bool,
    pub shape: Shape,
    pub high_wing: bool,
    pub folding_wheel: bool,
    /// What else touches the ground: "nose", "skid" or "tail".
    pub other: &'static str,
}

/// What the `fit` example finds.
#[derive(Clone, Copy, Debug)]
pub struct Fitted {
    /// Lowest drag coefficient of the wing's section.
    pub drag: f64,
    /// Lift coefficients below and above which the flow is no longer laminar.
    pub laminar_low: f64,
    pub laminar_high: f64,
    /// Angle above zero lift where the wing stalls, degrees.
    pub stall: f64,
    /// How far the stick pulls the elevator, degrees.
    pub pull: f64,
    /// Angle of the tailplane to the hull, degrees. Makers rarely publish it. It is found where they do say how far the
    /// elevator goes, and a pilot told how the glider stalls. The others have 0, and what is found is how far it goes.
    pub setting: f64,
    /// `Glider::aileron_strength`.
    pub aileron: f64,
}

/// What happens to a glider whose stick is held fully back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stalls {
    /// It goes on nearly level, sinking faster, and still obeys.
    Sinks,
    /// It does, but a wing may drop.
    Either,
    /// The nose or a wing falls.
    Drops,
}

impl Stalls {
    /// How far past its greatest lift the elevator can hold the wing, degrees; below zero, how far short of it. What
    /// makes the difference between gliders is mostly there: a wing cannot stall for good if the tail cannot take it
    /// that far. The ASG 29's flight manual explains its own gentle stall, with the weight at the front, in this way.
    /// These three were chosen so that the test flights end as the pilots reported.
    pub fn reach(self) -> f64 {
        match self {
            Stalls::Sinks => -1.9,
            Stalls::Either => -0.6,
            Stalls::Drops => 2.0,
        }
    }
}

/// One line of `data/handling.csv`.
#[derive(Clone, Copy, Debug)]
pub struct Handling {
    pub id: &'static str,
    /// Seconds from 45 degrees of bank to 45 on the other side, at this speed, km/h, and mass, kg.
    pub roll: Option<f64>,
    pub speed: Option<f64>,
    pub mass: Option<f64>,
    pub stalls: Option<Stalls>,
    /// How long before the slowest speed it shakes, km/h.
    pub warning: Option<f64>,
    /// Travel of the controls, degrees: elevator and ailerons up, then down, and rudder to each side.
    pub elevator: Option<(f64, f64)>,
    pub aileron: Option<(f64, f64)>,
    pub rudder: Option<f64>,
    /// How much less the tailplane is turned up than the root of the wing, degrees.
    pub tailplane: Option<f64>,
    pub source: &'static str,
}

/// Usual for the thick laminar sections of gliders, whose flow lets go little by little from the rear, and for wings
/// whose tips are drawn to stall last, degrees. Both estimated.
pub const STALL_WIDTH: f64 = 2.0;
pub const TIP_LATER: f64 = 2.0;
/// Strength of the ailerons where nobody measured how it rolls: the middle of what the measured gliders need.
pub const AILERONS: f64 = 0.78;
/// How fast drag grows outside the laminar range, below and above it, per squared lift coefficient: what agrees best
/// with all measured polars together.
pub const DRAG_BELOW: f64 = 0.02;
pub const DRAG_ABOVE: f64 = 0.03;

const PUBLISHED: &str = include_str!("../data/gliders.csv");
const FITTED: &str = include_str!("../data/fitted.csv");
const HANDLING: &str = include_str!("../data/handling.csv");

/// Lines of a table, without its comments and its title.
fn rows(table: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    table
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .skip(1)
        .map(|l| l.split(',').map(str::trim).collect())
}

/// Two numbers, written with a slash between them.
fn both(text: &str) -> Option<(f64, f64)> {
    let (one, other) = text.split_once('/')?;
    Some((one.parse().ok()?, other.parse().ok()?))
}

pub fn published() -> impl Iterator<Item = Published> {
    rows(PUBLISHED).map(|f| {
        let maybe = |i: usize| f[i].parse::<f64>().ok();
        let number = |i: usize| maybe(i).unwrap_or_else(|| panic!("{}: field {i} is missing", f[0]));
        let (wheel, other) = f[19].split_once(' ').expect("two words about the gear");
        Published {
            id: f[0],
            name: f[1],
            seats: number(2) as usize,
            span: number(3),
            area: number(4),
            length: maybe(5),
            empty: number(6),
            most: number(7),
            at: maybe(8),
            glide: number(9),
            glide_speed: maybe(10),
            sink: maybe(11),
            sink_speed: maybe(12),
            stall: maybe(13),
            never_exceed: maybe(14),
            rough_air: f[20].split_once('/').map(|(_, top)| top.parse().expect("the end of the green arc")),
            marks: Marks { slow: both(f[20]).map(|g| g.0), approach: maybe(21), flaps: both(f[22]) },
            balance: both(f[23]).map(|(front, rear)| (front / 1e3, rear / 1e3)),
            build: match f[15] {
                "wood" => Build::Wood,
                "metal" => Build::Metal,
                "glass" => Build::Glass,
                _ => Build::Late,
            },
            flaps: f[16] == "yes",
            shape: match f[17] {
                "T" => Shape::T,
                "V" => Shape::V,
                _ => Shape::Cross,
            },
            high_wing: f[18] == "high",
            folding_wheel: wheel == "up",
            other,
        }
    })
}

fn fitted(id: &str) -> Option<Fitted> {
    let f = rows(FITTED).find(|f| f[0] == id)?;
    let number = |i: usize| f[i].parse().expect("a number in fitted.csv");
    let [drag, laminar_low, laminar_high, stall, pull, setting, aileron] = [1, 2, 3, 4, 5, 6, 7].map(number);
    Some(Fitted { drag, laminar_low, laminar_high, stall, pull, setting, aileron })
}

/// What test pilots measured, for the gliders where it was found.
pub fn handling() -> impl Iterator<Item = Handling> {
    rows(HANDLING).map(|f| {
        let maybe = |i: usize| f[i].parse::<f64>().ok();
        Handling {
            id: f[0],
            roll: maybe(1),
            speed: maybe(2),
            mass: maybe(3),
            stalls: match f[4] {
                "sinks" => Some(Stalls::Sinks),
                "either" => Some(Stalls::Either),
                "drops" => Some(Stalls::Drops),
                "" => None,
                other => panic!("{}: \"{other}\" is no way to stall", f[0]),
            },
            warning: maybe(5),
            elevator: both(f[6]),
            aileron: both(f[7]),
            rudder: maybe(8),
            tailplane: maybe(9),
            source: f[10],
        }
    })
}

/// Every glider, as `id` and name, the Twin III first.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    let twin = twin_iii();
    std::iter::once((twin.id, twin.name)).chain(published().map(|p| (p.id, p.name)))
}

/// A glider ready to fly, at the mass of its published figures.
pub fn glider(id: &str) -> Option<Glider> {
    if id == twin_iii().id {
        return Some(twin_iii());
    }
    let p = published().find(|p| p.id == id)?;
    let fitted = fitted(id)?;
    Some(p.design(&fitted))
}

/// A pilot with a parachute, kg (90 kg is what certification rules count, CS 22.25 with 7 kg more).
pub const PILOT: f64 = 90.0;

impl Published {
    /// Mass of the performance figures, kg. Rarely given: then with pilots on board and no water.
    pub fn polar_mass(&self) -> f64 {
        self.at.unwrap_or((self.empty + PILOT * self.seats as f64).min(self.most))
    }

    pub fn old(&self) -> bool {
        matches!(self.build, Build::Wood | Build::Metal)
    }

    /// Where nothing is said about where a number comes from, it is estimated from the Twin III or
    /// from usual values.
    pub fn design(&self, fitted: &Fitted) -> Glider {
        let look = Look::of(self.id, self.length).unwrap_or_else(|| panic!("{} has no shape", self.id));
        let half = self.span / 2.0;
        let plan = &look.plan;
        let covered: f64 = plan.windows(2).map(|w| (w[0][1] + w[1][1]) * (w[1][0] - w[0][0])).sum();
        let root = self.area / (covered * half);
        let wing: Vec<Station> = plan
            .iter()
            .map(|&[out, chord, back]| Station {
                span: out * half,
                chord: chord * root,
                leading_edge: back * root,
                incidence: look.incidence - 1.5 * out * out,
            })
            .collect();
        // Mean aerodynamic chord and its leading edge, which place the centre of gravity and the tail.
        let (mut chord, mut edge, mut area) = (0.0, 0.0, 0.0);
        for w in wing.windows(2) {
            for i in 0..20 {
                let t = (i as f64 + 0.5) / 20.0;
                let c = w[0].chord + (w[1].chord - w[0].chord) * t;
                let part = c * (w[1].span - w[0].span) / 20.0;
                chord += c * part;
                edge += (w[0].leading_edge + (w[1].leading_edge - w[0].leading_edge) * t) * part;
                area += part;
            }
        }
        let (chord, edge) = (chord / area, edge / area);
        // In the middle of what is allowed: 30 to 36% of the chord, on the six types whose certificates were read.
        let cg_aft = self.balance.map_or(edge + 0.29 * chord, |(front, rear)| (front + rear) / 2.0);

        let hull = {
            let over =
                |pick: fn(f64, f64) -> f64, k: usize| look.outline.iter().map(|r| r[k]).reduce(pick).unwrap();
            let (top, bottom) = (over(f64::max, 1), over(f64::min, 2));
            Hull {
                nose: look.nose(),
                tail: look.tail(),
                middle: (top + bottom) / 2.0,
                wide: over(f64::max, 3),
                high: (top - bottom) / 2.0,
            }
        };
        let length = hull.tail - hull.nose;
        let rise: Vec<[f64; 2]> = look.rise.iter().map(|r| [r[0] * half, r[1]]).collect();
        let cg_below = cg_below(self.polar_mass(), self.empty, self.seats, half, &rise, hull.middle);

        let known = handling().find(|h| h.id == self.id);
        let whole = look.stabiliser.elevator == 1.0;
        // The usual travel is the middle of those in handling.csv. A whole tailplane needs less.
        let push = known.and_then(|h| h.elevator).map_or(if whole { 8.0 } else { 19.0 }, |e| e.1);
        let [tailplane, fin] =
            tails(&look, self.shape, (fitted.pull, push), known.and_then(|h| h.rudder).unwrap_or(29.0));
        let above = look.fin.map_or(tailplane.height + 0.4, |f| f[1][1].max(f[2][1]));

        // Wings are about half of the empty mass, and turn like those of the Twin III.
        let mass = self.polar_mass();
        let roll = 0.186 * 0.49 * self.empty * half * half;
        let pitch = mass * (0.176 * length).powi(2);
        let heavy = self.most / 600.0;

        let up = self.folding_wheel;
        let braced = look.strut.is_some();
        let rests = look.rests;
        let radius = rests.map_or(if self.seats > 1 || heavy > 0.9 { 0.20 } else { 0.17 }, |r| r.main[1]);
        // Wheels that fold away hang further below the hull: 0.24 m on the drawing of the Discus, against 0.12 m
        // for the fixed one of the ASK 21, below its fairing.
        let usual_aft = if self.other == "tail" { cg_aft - 0.28 } else { cg_aft + 0.10 };
        let main_aft = rests.map_or(usual_aft, |r| r.main[0]);
        let hangs = if up { 0.24 } else { look.fairings[0] + look.wheel_shows };
        let below = rests.map_or(look.ring(main_aft)[1] - hangs, |r| r.main[2]);
        let main = Wheel {
            name: "main wheel",
            height: below + radius,
            aft: main_aft,
            radius,
            stiffness: 160_000.0 * heavy,
            damping: 4_000.0 * heavy,
            strength: 26_000.0 * heavy,
            steering: 0.0,
            brake: 0.35,
        };
        // Below the fin: where the hull ends with the hinge of the rudder, nothing carries a wheel further back.
        let hinge = look
            .fin
            .filter(|_| !look.rudder_above)
            .map_or(f64::MAX, |[front, _, _, rear]| rear[0] - look.rudder * (rear[0] - front[0]));
        let last = rests.and_then(|r| r.tail);
        let last_aft = last.map_or((hull.tail - 0.55).min(hinge - 0.15), |t| t[0]);
        let boom = look.ring(last_aft)[1];
        let tail_wheel = |height: f64, turns: f64| Wheel {
            name: "tail wheel",
            height,
            aft: last_aft,
            radius: 0.10,
            stiffness: 60_000.0,
            damping: 900.0,
            strength: 7_000.0 * heavy.max(0.7),
            steering: turns,
            brake: 0.0,
        };
        let mut wheels = vec![main];
        if self.other == "nose" {
            let aft = hull.nose + 0.75;
            // The usual one shows 0.14 m below the hull.
            let usual = [aft, 0.13, (look.ring(aft)[1] - 0.14).max(below - 0.02)];
            let [aft, radius, low] = rests.and_then(|r| r.nose).unwrap_or(usual);
            wheels.push(Wheel {
                name: "nose wheel",
                height: low + radius,
                aft,
                radius,
                stiffness: 70_000.0,
                damping: 1_500.0,
                strength: 12_000.0,
                steering: 0.0,
                brake: 0.0,
            });
        }
        // Behind the glider, it turns against the pedals, as the rudder does.
        let turns = if self.other == "tail" { -25.0 } else { 0.0 };
        match last {
            Some([_, radius, low]) => {
                if !rests.is_some_and(|r| r.tail_skid) {
                    wheels.push(Wheel { radius, ..tail_wheel(low + radius, turns) });
                }
            }
            // Sits on it, so it must not be too low, or the wing would lift too soon.
            None if self.other == "tail" => wheels.push(tail_wheel((boom + 0.04).max(below + 0.30), turns)),
            None => wheels.push(tail_wheel(boom + 0.03, turns)),
        }

        let tip = half - 0.05;
        let mut skids = vec![
            Skid { name: "left wing", at: [-tip, 0.0, 0.4 * root], strength: 4_000.0 },
            Skid { name: "right wing", at: [tip, 0.0, 0.4 * root], strength: 4_000.0 },
            Skid {
                name: "nose",
                at: [0.0, look.ring(hull.nose + 0.15)[1], hull.nose + 0.15],
                strength: 9_000.0,
            },
            Skid { name: "belly", at: [0.0, look.ring(0.0)[1], 0.0], strength: 20_000.0 },
            Skid {
                name: "canopy",
                at: [0.0, look.ring(0.3 * hull.nose)[0], 0.3 * hull.nose],
                strength: 1_000.0,
            },
            Skid { name: "tail", at: [0.0, above, hull.tail - 0.1], strength: 2_000.0 },
        ];
        if self.other == "skid" {
            // Made to slide on, unlike the rest of the hull. Where it touches first, tipped over the main wheel.
            let slope = |p: &[f64; 2]| (p[1] - below) / (main_aft - p[0]);
            let first = look.runner.iter().copied().filter(|p| p[0] < main_aft - radius);
            let [aft, low] =
                first.min_by(|a, b| slope(a).total_cmp(&slope(b))).unwrap_or([hull.nose + 0.9, below + 0.02]);
            skids.push(Skid { name: "nose skid", at: [0.0, low, aft], strength: 15_000.0 });
        }

        if let Some(Rests { tail: Some([aft, _, low]), tail_skid: true, .. }) = rests {
            skids.push(Skid { name: "tail skid", at: [0.0, low, aft], strength: 7_000.0 });
        }

        let (volume, side) = look.size();
        // The mean of those in handling.csv: 13 of wood or metal, and 8 of glass fibre.
        let usual_travel = match self.build {
            // Those along the whole wing turn less: with these, the LS3 and the Diana roll as measured.
            _ if look.moving.ailerons.0 < 0.1 => (14.0, 8.0),
            Build::Wood | Build::Metal => (30.0, 13.0),
            Build::Glass | Build::Late => (24.0, 13.0),
        };
        let flaps = look.moving.settings.iter().copied().chain(look.moving.landing.map(|l| l.0)).collect();
        let mut glider = Glider {
            id: self.id,
            name: self.name,
            seats: self.seats,
            build: self.build,
            shape: self.shape,
            hull,
            look,
            mass,
            empty: self.empty,
            most: self.most,
            cg_aft,
            cg_below,
            wing_mass: 0.49 * self.empty,
            water: 0.0,
            wing_swings: (!braced).then(|| swings(self.build, up, self.span)),
            // As NASA measured on a glider (TP-3022, table 2): 1633 = 641 + 0.978 * 1014.
            inertia: [pitch, pitch + 0.978 * roll, roll],
            wing,
            section: Section {
                zero_lift: -4.0f64.to_radians(),
                lift_slope: 6.1,
                stall: fitted.stall.to_radians(),
                stall_width: STALL_WIDTH.to_radians(),
                tip: TIP_LATER.to_radians(),
                drag: fitted.drag,
                laminar_low: fitted.laminar_low,
                laminar_high: fitted.laminar_high,
                drag_below: DRAG_BELOW,
                drag_above: DRAG_ABOVE,
                moment: -0.09,
            },
            rise,
            aileron_strength: fitted.aileron,
            aileron_travel: known.and_then(|h| h.aileron).unwrap_or(usual_travel),
            tailplane: Tail { incidence: fitted.setting, ..tailplane },
            fin,
            // The same part of the elevator's travel as on the Twin III.
            trim_travel: (0.57 * fitted.pull, if whole { 4.5 } else { 10.0 }),
            // The hull and the tail make about a third of the drag that does not come from lift.
            body_drag: 0.5 * fitted.drag * self.area,
            body_volume: volume,
            body_side: side,
            wheels,
            skids,
            wheel_drag: up.then_some(0.010),
            flaps,
            brake_from: 0.9,
            stall: self.stall.unwrap_or_else(|| {
                // From the greatest lift of the model's wing, with flaps set to climb or without any.
                let most = if self.flaps { 1.55 } else { 1.33 };
                (2.0 * mass * flight::GRAVITY / (1.225 * self.area * most)).sqrt() * 3.6
            }),
            never_exceed: self.never_exceed.unwrap_or(if self.old() { 190.0 } else { 250.0 }),
            manoeuvring: 0.0,
            marks: self.marks,
        };
        let up = glider.height_at(tip) - 0.03;
        glider.skids.iter_mut().filter(|s| s.name.ends_with("wing")).for_each(|s| s.at[1] = up);
        // Rules ask for at least 2.3 times the stall speed for gliders made for 5.3 g (CS 22.335).
        let usual = (2.3 * glider.stall).min(0.72 * glider.never_exceed);
        let manoeuvring = self.rough_air.unwrap_or(usual);
        Glider { manoeuvring, ..glider }
    }
}

/// Tailplane with its elevator, and fin with its rudder, of the size and at the place that are drawn. Travels in degrees:
/// elevator up and down, and rudder to each side.
pub fn tails(look: &Look, shape: Shape, elevator: (f64, f64), rudder: f64) -> [Tail; 2] {
    let effect = |part: f64| FOLLOWED * Hinged::at(part).turns;
    let s = &look.stabiliser;
    let [aft, height] = s.quarter();
    // Both halves of a V tail push up and to the side, and feel a part of each flow. What turns them pushes at right
    // angles to them, so its effect loses only once what their size loses twice.
    let part = |share: f64| Tail {
        area: s.area() * share * share,
        span: 2.0 * s.half * share,
        aft,
        height,
        effective_aspect: (2.0 * s.half).powi(2) / s.area(),
        incidence: 0.0,
        effect: if s.elevator < 1.0 { (effect(s.elevator) / share).min(0.99) } else { 1.0 },
        travel: elevator,
    };
    let (up, sideways) = (s.slope.to_radians().cos(), s.slope.to_radians().sin());
    let fin = match look.upright() {
        Some(fin) => Tail {
            area: fin.area,
            span: fin.height,
            aft: fin.quarter[0],
            height: fin.quarter[1],
            // The hull below it, and a tailplane on top, keep the air from flowing around its ends. Estimated.
            effective_aspect: if shape == Shape::T { 1.76 } else { 1.44 } * fin.height.powi(2) / fin.area,
            incidence: 0.0,
            // 12% more for a short fin. Estimated: NASA's measurements in `tests/spinning.rs` allow no more.
            effect: 1.12 * effect(look.rudder),
            travel: (rudder, rudder),
        },
        None => {
            // Estimated: as strong as usual rudders, since the elevator needs the same travel.
            let most = if s.elevator < 1.0 { 20.0 } else { 14.0 };
            Tail { travel: (most, most), ..part(sideways) }
        }
    };
    [part(up), fin]
}

/// How far the centre of gravity is below the wing root, metres, from where its parts are: the wings, which are half of
/// the empty mass and rise towards their tips, the pilots, who sit low, and the hull with its tail.
pub fn cg_below(mass: f64, empty: f64, seats: usize, half: f64, rise: &[[f64; 2]], middle: f64) -> f64 {
    let pilots = (PILOT * seats as f64).min(mass - empty);
    // The mass of a wing, which gets thinner and narrower, is on average at 38% of its length.
    let wings = 0.49 * empty * crate::glider::height_of(rise, 0.38 * half);
    -(wings + pilots * (middle - 0.12) + 0.51 * empty * middle) / (0.99 * empty + pilots)
}

/// How often the tips of a wing swing up and down together in flight, Hz. Measured on few types: 2.40 Hz on the JS1,
/// of 18 m, whose spar is made of carbon fibre (P. S. Rossouw, North-West University, Potchefstroom, 2007), and
/// about 2.5 Hz for usual gliders of 15 m (J. Schwochow, DLR Institute of Aeroelasticity, 2025), taken here for glass
/// fibre too. Others are estimated from those: longer wings swing more slowly, and those of wood are stiffer than glass
/// fibre. Of late gliders, those whose wheel doesn't fold are trainers, made of glass fibre.
pub fn swings(build: Build, wheel_folds: bool, span: f64) -> f64 {
    let (swings, at) = match build {
        Build::Late if wheel_folds && span > 15.5 => (2.4, 18.0f64),
        Build::Late | Build::Glass => (2.5, 15.0),
        Build::Wood | Build::Metal => (3.2, 15.0),
    };
    swings * (at / span).powf(1.5)
}

impl Glider {
    /// The same with this load of people and luggage, and water in the wings, both in kg.
    pub fn loaded(mut self, people: f64, water: f64) -> Self {
        let before = self.mass;
        self.mass = self.empty + people + water;
        self.water = water;
        let half = self.wing.last().unwrap().span;
        // Tanks reach from the hull to about half of each wing.
        let turning = water * (0.3 * half).powi(2);
        // People sit about as far from the middle as the rest of the hull weighs.
        let pitching = self.inertia[0] * ((self.empty + people) / before - 1.0);
        self.inertia[0] += pitching;
        self.inertia[1] += pitching + turning;
        self.inertia[2] += turning;
        self.stall *= (self.mass / before).sqrt();
        self
    }

    /// Room for water, kg. Only gliders with a wheel that folds, and none made of wood or metal, have
    /// tanks here; how much follows from the heaviest take-off.
    pub fn water_room(&self) -> f64 {
        let tanks = self.wheel_drag.is_some() && matches!(self.build, Build::Glass | Build::Late);
        let left = self.most - self.empty - PILOT * self.seats as f64;
        if tanks { left.max(0.0) } else { 0.0 }
    }

    /// Flap setting that keeps the flow laminar for this airspeed and load factor, degrees.
    /// `airspeed` is the indicated one, m/s.
    pub fn best_flaps(&self, airspeed: f64, load: f64) -> f64 {
        let usable = &self.look.moving.settings;
        if usable.is_empty() {
            return 0.0;
        }
        let area: f64 =
            self.wing.windows(2).map(|w| (w[0].chord + w[1].chord) * (w[1].span - w[0].span)).sum();
        // How far they move the laminar range, on average: at the middle of the half wing.
        let shifts = Hinged::at(self.look.moving.depth(0.5)).shifts;
        let lift = self.mass * flight::GRAVITY * load / (0.5 * 1.225 * airspeed.max(10.0).powi(2) * area);
        let s = &self.section;
        // A little above the middle: more is lost by leaving the range at its upper end.
        let wanted = s.laminar_low + 0.6 * (s.laminar_high - s.laminar_low).max(0.0);
        let angle = ((lift - wanted) / shifts).to_degrees();
        *usable.iter().min_by(|a, b| (*a - angle).abs().total_cmp(&(*b - angle).abs())).unwrap()
    }
}

/// Glide at an airspeed in km/h, in air of sea-level density, with the wheel up and the flaps as they should be.
pub fn glide_at(frame: &Airframe, kmh: f64) -> Option<Trim> {
    let speed = kmh / 3.6;
    let held = Controls { flaps: frame.glider.best_flaps(speed, 1.0), wheel_up: true, ..Default::default() };
    flight::trim_with(frame, speed, 1.225, held, &mut Wake::default())
}

/// The same at many airspeeds, on as many cores as there are.
pub fn glides_at(frame: &Airframe, speeds: &[f64]) -> Vec<Option<Trim>> {
    spread(speeds, |kmh| glide_at(frame, kmh))
}

/// What `find` says about each number, in the same order. On threads of its own: the usual ones may be busy with the air.
fn spread<T: Send>(numbers: &[f64], find: impl Fn(f64) -> T + Sync) -> Vec<T> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let share = numbers.len().div_ceil(cores).max(1);
    std::thread::scope(|scope| {
        let find = &find;
        let work: Vec<_> = numbers
            .chunks(share)
            .map(|part| scope.spawn(move || part.iter().map(|n| find(*n)).collect::<Vec<T>>()))
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    })
}

/// Performance found by flying the model: best glide and its speed, lowest sink and its speed, slowest
/// speed. Speeds in km/h, sink in m/s.
#[derive(Clone, Copy, Debug)]
pub struct Performance {
    pub glide: f64,
    pub glide_speed: f64,
    pub sink: f64,
    pub sink_speed: f64,
    pub slowest: f64,
}

pub fn performance(frame: &Airframe) -> Performance {
    let slowest = slowest(frame);
    let mut p = Performance { glide: 0.0, glide_speed: 0.0, sink: f64::MAX, sink_speed: 0.0, slowest };
    let speeds: Vec<f64> = (0..26).map(|i| slowest * (1.02 + 0.045 * i as f64)).collect();
    for (kmh, t) in speeds.iter().copied().zip(glides_at(frame, &speeds)) {
        let Some(t) = t else { continue };
        let glide = 1.0 / t.descent.tan();
        if glide > p.glide {
            (p.glide, p.glide_speed) = (glide, kmh);
        }
        if t.sink < p.sink {
            (p.sink, p.sink_speed) = (t.sink, kmh);
        }
    }
    p
}

/// Slowest steady flight, km/h, with flaps set for climbing. From the greatest lift of the wing, which is
/// quicker than looking for the last speed it can hold.
pub fn slowest(frame: &Airframe) -> f64 {
    20.0 * (frame.glider.mass * flight::GRAVITY / most_lift(frame).1).sqrt() * 3.6
}

/// Forces at 20 m/s with flaps set for climbing, for an angle of attack in degrees.
fn slow_load(frame: &Airframe, angle: f64, elevator: f64) -> Load {
    let flaps = frame.glider.look.moving.settings.last().copied().unwrap_or(0.0);
    let held = Controls { flaps, wheel_up: true, elevator, ..Default::default() };
    let (sine, cosine) = angle.to_radians().sin_cos();
    let flow = glam::DVec3::new(0.0, sine, cosine) * 20.0;
    frame.settled_load(&vec![flow; frame.sample_count()], 1.225, &held, &mut Wake::default())
}

/// Angle of attack of the greatest lift, degrees, and that lift.
fn most_lift(frame: &Airframe) -> (f64, f64) {
    let angles: Vec<f64> = (0..30).map(|i| 3.0 + 0.6 * i as f64).collect();
    let tried = spread(&angles, |a| (a, slow_load(frame, a, 0.0).force.y));
    tried.into_iter().fold((0.0, 0.0), |most, now| if now.1 > most.1 { now } else { most })
}

/// Part of the stick's way back that holds the wing this far past its greatest lift, degrees, in a straight glide.
/// More than 1 when it cannot.
pub fn stick_for(frame: &Airframe, reach: f64) -> f64 {
    let angle = most_lift(frame).0 + reach;
    let turns = |stick: f64| slow_load(frame, angle, stick).moment.x;
    let (at_rest, back) = (turns(0.0), turns(1.0));
    // Not quite in proportion: the tail levels off.
    let (mut low, mut high) = (0.0, 1.0);
    if (at_rest > 0.0) == (back > 0.0) {
        return if at_rest > 0.0 { 0.0 } else { f64::INFINITY };
    }
    for _ in 0..12 {
        let middle = (low + high) / 2.0;
        if turns(middle) < 0.0 { low = middle } else { high = middle }
    }
    high
}
