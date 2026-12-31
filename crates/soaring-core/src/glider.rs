//! What makes one glider different from another.
//!
//! Body axes: x to the right, y up, z to the rear. Distances "aft" are measured
//! from the datum, the wing's leading edge at the root.

use crate::gear::{Skid, Wheel};
use crate::gliders;
use crate::looks::Look;

/// A point along the half wing, from the root outwards.
#[derive(Clone, Debug)]
pub struct Station {
    pub span: f64,
    pub chord: f64,
    /// Leading edge, metres aft of the datum.
    pub leading_edge: f64,
    /// Angle between the chord and the fuselage axis, degrees.
    pub incidence: f64,
}

/// How a slice of wing turns airflow into lift and drag.
#[derive(Clone, Debug)]
pub struct Section {
    /// Angle of attack without lift, radians.
    pub zero_lift: f64,
    /// Lift coefficient gained per radian.
    pub lift_slope: f64,
    /// Angle above `zero_lift` where half of the flow has separated, and how gradual that is, radians.
    pub stall: f64,
    pub stall_width: f64,
    /// How much later the aerofoil of the wing tip lets go than that of the root, radians.
    pub tip: f64,
    /// Lowest drag coefficient, inside the laminar range and at `aero::USUAL_FLOW`.
    pub drag: f64,
    /// Lift coefficients bounding the laminar range, and drag added outside it, per squared lift coefficient.
    pub laminar_low: f64,
    pub laminar_high: f64,
    pub drag_below: f64,
    pub drag_above: f64,
    /// Pitching moment coefficient about the quarter chord.
    pub moment: f64,
}

#[derive(Clone, Debug)]
pub struct Tail {
    pub area: f64,
    pub span: f64,
    /// Quarter chord, metres aft of the datum, and height above it.
    pub aft: f64,
    pub height: f64,
    /// Aspect ratio that matters for lift. More than span²/area for a fin capped by a tailplane.
    pub effective_aspect: f64,
    /// Angle of the fixed part to the fuselage axis, degrees.
    pub incidence: f64,
    /// Change in angle of attack per degree of control movement: 1 when the whole of it turns.
    pub effect: f64,
    /// Control travel, degrees: towards nose up (or right), then nose down (or left).
    pub travel: (f64, f64),
}

/// What the hull looks like, for drawing it and for finding what touches first.
#[derive(Clone, Copy, Debug)]
pub struct Hull {
    /// Tips of the nose and of the tail, metres aft of the datum.
    pub nose: f64,
    pub tail: f64,
    /// Middle of the hull above the datum, metres: about 0 for a wing in the middle, negative under a high wing.
    pub middle: f64,
    /// Half width and half height at the widest, metres.
    pub wide: f64,
    pub high: f64,
}

/// What it is made of, which mostly tells how old it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    Wood,
    Metal,
    Glass,
    Late,
}

/// How the tail surfaces are arranged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Tailplane on top of the fin.
    T,
    /// Tailplane on the hull or partway up the fin.
    Cross,
    V,
}

#[derive(Clone, Debug)]
pub struct Glider {
    pub id: &'static str,
    pub name: &'static str,
    pub seats: usize,
    pub build: Build,
    pub shape: Shape,
    pub hull: Hull,
    pub look: Look,
    /// Mass in flight, kg.
    pub mass: f64,
    /// Without anybody, and at most, kg.
    pub empty: f64,
    pub most: f64,
    /// Centre of gravity, metres aft of the datum, and below it.
    pub cg_aft: f64,
    pub cg_below: f64,
    /// Mass of both wings, and of the water in them, which `mass` includes, kg.
    pub wing_mass: f64,
    pub water: f64,
    /// How often both tips swing up and down together in flight without water, Hz. None for wings that a strut holds.
    pub wing_swings: Option<f64>,
    /// Moments of inertia about the x (pitch), y (yaw) and z (roll) axes, kg·m².
    pub inertia: [f64; 3],
    pub wing: Vec<Station>,
    pub section: Section,
    /// Dihedral: from this distance out on, this many degrees.
    pub rise: Vec<[f64; 2]>,
    pub aileron_span: (f64, f64),
    pub aileron_effect: f64,
    /// Upward and downward travel, degrees.
    pub aileron_travel: (f64, f64),
    pub airbrake_span: (f64, f64),
    /// Lift coefficient lost and drag coefficient gained where the airbrakes stand, fully open.
    pub airbrake_lift: f64,
    pub airbrake_drag: f64,
    pub tailplane: Tail,
    pub fin: Tail,
    /// Elevator angle the trim lever can hold, degrees nose up, then nose down.
    pub trim_travel: (f64, f64),
    /// Drag area of the hull and of all gaps, m², when the root of the wing is at `aero::USUAL_FLOW`.
    pub body_drag: f64,
    /// Volume, m³, and side area, m², of the fuselage.
    pub body_volume: f64,
    pub body_side: f64,
    pub wheels: Vec<Wheel>,
    pub skids: Vec<Skid>,
    /// Drag area of the main wheel when it is down and could be up, m². None if it is fixed.
    pub wheel_drag: Option<f64>,
    /// Flap settings, degrees down, from the fastest to the one for landing. Empty without flaps.
    pub flaps: Vec<f64>,
    /// Position of the airbrake lever, from 0 to 1, where it starts to pull the wheel brake.
    pub brake_from: f64,
    /// Slowest steady flight at the present mass, and never-exceed and manoeuvring speeds, km/h.
    pub stall: f64,
    pub never_exceed: f64,
    pub manoeuvring: f64,
}

/// Grob G 103 C Twin III, two people on board.
///
/// Sources:
/// - \[E\] EASA type certificate data sheet A.250, issue 4, section M
/// - \[F\] FAA type certificate data sheet G39EU
/// - \[T\] Flight manual of the Twin II, assumed to share its fuselage and wheels: weighing drawing, tyres
/// - \[C\] CS-22 certification rules, 22.473 and 22.725: the gear takes a descent at 1.77 m/s
/// - \[J\] R. H. Johnson, "A Flight Test Evaluation of the Grob 103C Twin III", Soaring, March 1990,
///   which reprints the flight manual's polar and a three-view drawing
///
/// "Estimated" values have no published source. They were chosen from the
/// drawing or from usual values, and need the opinion of pilots who fly it.
pub fn twin_iii() -> Glider {
    Glider {
        id: "twin3",
        name: "Grob G 103 C Twin III",
        seats: 2,
        build: Build::Late,
        shape: Shape::T,
        hull: Hull { nose: -2.42, tail: 5.60, middle: 0.03, wide: 0.36, high: 0.51 }, // Drawing in [J].
        look: Look::of("twin3", None).expect("its shape"),
        mass: 579.0,      // [J], mass of the published polar.
        empty: 421.0,     // [J]
        most: 600.0,      // [E]
        cg_aft: 0.375,    // Middle of the allowed range, 0.270 to 0.480 m [E].
        cg_below: -0.06,  // Estimated from the masses of wings, pilots and hull, see `gliders::cg_below`.
        wing_mass: 206.0, // [J]
        water: 0.0,
        wing_swings: Some(gliders::swings(Build::Late, false, 18.0)),
        inertia: [1200.0, 4200.0, 3100.0], // Estimated from [J]: 103 kg per wing, 421 kg empty.
        // Shape from the drawing in [J], scaled to 18 m [E] and to the 17.5 m² implied by the
        // wing loading printed on the polar. Washout estimated.
        wing: vec![
            Station { span: 0.0, chord: 1.220, leading_edge: 0.0, incidence: 2.5 },
            Station { span: 4.6, chord: 1.064, leading_edge: 0.03, incidence: 2.5 },
            Station { span: 7.2, chord: 0.793, leading_edge: 0.16, incidence: 2.0 },
            Station { span: 8.5, chord: 0.542, leading_edge: 0.38, incidence: 1.5 },
            Station { span: 9.0, chord: 0.313, leading_edge: 0.60, incidence: 1.0 },
        ],
        // Drag and laminar range fitted by the `fit` example to the polar that Johnson measured [J], and the stall to
        // the published slowest speed. The rest is usual for a 17% thick laminar section.
        section: Section {
            zero_lift: -4.0f64.to_radians(),
            lift_slope: 6.1,
            stall: 18.0f64.to_radians(),
            stall_width: gliders::STALL_WIDTH.to_radians(),
            tip: gliders::TIP_LATER.to_radians(),
            drag: 0.00627,
            laminar_low: 0.630,
            laminar_high: 0.712,
            drag_below: gliders::DRAG_BELOW,
            drag_above: gliders::DRAG_ABOVE,
            moment: -0.09,
        },
        rise: vec![[0.0, 3.5]],   // Drawing in [J].
        aileron_span: (4.6, 8.7), // Drawing in [J].
        // Thin aerofoil theory gives 0.56 for the hinge radius [F] and chord. The gliders whose rolling was measured
        // (data/handling.csv) get 30% less than that from theirs.
        aileron_effect: 0.39,
        aileron_travel: (20.1, 13.4), // [F], converted from distance and radius.
        airbrake_span: (2.3, 4.0),    // [J]: 1.70 m each.
        airbrake_lift: 0.5,           // Estimated, like the drag below, to give a steep but usual approach.
        airbrake_drag: 0.48,
        tailplane: Tail {
            area: 1.85, // Drawing in [J], like the other sizes below.
            span: 3.35,
            aft: 5.05,
            height: 1.15,
            effective_aspect: 6.1,
            incidence: 0.0,       // Estimated.
            effect: 0.55,         // As for the ailerons.
            travel: (24.6, 17.7), // [F]
        },
        fin: Tail {
            area: 1.35,
            span: 1.3,
            aft: 4.80,
            height: 0.55,
            effective_aspect: 2.2,
            incidence: 0.0,
            effect: 0.72, // Thin aerofoil theory for 40% of the chord, less 15%, plus 12% for a short fin.
            travel: (30.0, 30.0), // [F]
        },
        trim_travel: (14.0, 10.0), // Estimated.
        body_drag: 0.0548,         // Fitted with the section's drag.
        body_volume: 2.3,          // Drawing in [J].
        body_side: 4.5,
        // Places and sizes measured on the drawing in [T]. The main wheel is stiff enough to stop a
        // descent at 1.77 m/s, with the weight carried by the wings, within 11 cm and 4 g [C]. It
        // breaks at one and a half times that load. The others are estimated.
        wheels: vec![
            Wheel {
                name: "main wheel",
                height: -0.41,
                aft: 0.48,
                radius: 0.22,
                stiffness: 160_000.0,
                damping: 4_000.0,
                strength: 26_000.0,
                steering: 0.0,
                brake: 0.35, // Estimated: "strong effect" [T].
            },
            Wheel {
                name: "nose wheel",
                height: -0.42,
                aft: -1.66,
                radius: 0.13,
                stiffness: 70_000.0,
                damping: 1_500.0,
                strength: 12_000.0,
                steering: 12.0, // Steerable [E], angle estimated.
                brake: 0.0,
            },
            Wheel {
                name: "tail wheel",
                height: -0.045,
                aft: 4.86,
                radius: 0.105,
                stiffness: 60_000.0,
                damping: 900.0,
                strength: 7_000.0,
                steering: 0.0,
                brake: 0.0,
            },
        ],
        // Points of the outline that touch first when something goes wrong. Strengths estimated.
        skids: vec![
            Skid { name: "left wing", at: [-8.95, 0.47, 0.75], strength: 4_000.0 },
            Skid { name: "right wing", at: [8.95, 0.47, 0.75], strength: 4_000.0 },
            Skid { name: "nose", at: [0.0, -0.25, -2.30], strength: 9_000.0 },
            Skid { name: "belly", at: [0.0, -0.46, -0.60], strength: 20_000.0 },
            Skid { name: "canopy", at: [0.0, 0.54, -0.60], strength: 1_000.0 },
            Skid { name: "tail", at: [0.0, 1.15, 5.30], strength: 2_000.0 },
        ],
        wheel_drag: None,
        flaps: vec![],
        brake_from: 0.9,     // The brake is at the end of the lever's travel [T].
        stall: 70.0,         // [J]
        never_exceed: 260.0, // [E]
        manoeuvring: 175.0,  // [E]
    }
}

/// Height above its root, this far out, of a wing that rises so many degrees from each distance on.
pub fn height_of(rise: &[[f64; 2]], out: f64) -> f64 {
    let ends = rise.iter().skip(1).map(|r| r[0]).chain([f64::INFINITY]);
    rise.iter().zip(ends).map(|(r, end)| (out.min(end) - r[0]).max(0.0) * r[1].to_radians().tan()).sum()
}

impl Glider {
    /// Height of the wing above its root at this distance out, metres.
    pub fn height_at(&self, out: f64) -> f64 {
        height_of(&self.rise, out)
    }

    /// How far the nose points up when the glider stands on its first two wheels, or on one and its skid, radians.
    pub fn stance(&self) -> f64 {
        let skid = || self.skids.iter().find(|s| s.name == "nose skid").map(|s| (s.at[1], s.at[2]));
        let main = (self.wheels[0].height - self.wheels[0].radius, self.wheels[0].aft);
        let other = self.wheels.get(1).map(|w| (w.height - w.radius, w.aft)).or_else(skid);
        other.map_or(0.0, |other| ((main.0 - other.0) / (main.1 - other.1)).atan())
    }

    /// Hook for the winch, under the hull and a little ahead of the middle of gravity, and hook for the tow, near the
    /// nose: height above the datum and distance aft of it, metres. Estimated, as makers place them.
    pub fn hooks(&self) -> [[f64; 2]; 2] {
        let wheel = &self.wheels[0];
        let ahead = (self.cg_aft - (wheel.aft - wheel.radius)).clamp(0.08, 0.30);
        [self.cg_aft - ahead, self.hull.nose + 0.45].map(|aft| [self.look.ring(aft)[1], aft])
    }

    /// Pull that breaks the weak link of a launch, N: the makers' choice among those that Tost sells, 1000 to 300 daN.
    /// For the winch, the British Gliding Association lists brown (850) for the Twin III and mostly 1.3 to 1.5 times
    /// the weight for others. Behind an aeroplane, a weaker one.
    pub fn weak_link(&self, winch: bool) -> f64 {
        let least = self.most * 0.981 * if winch { 1.36 } else { 0.9 };
        let sold = [300.0, 400.0, 500.0, 600.0, 750.0, 850.0, 1000.0];
        sold.into_iter().find(|link| *link >= least).unwrap_or(1000.0) * 10.0
    }

    /// Its dihedral there, degrees.
    pub fn rise_at(&self, out: f64) -> f64 {
        self.rise.iter().rev().find(|r| r[0] <= out).map_or(0.0, |r| r[1])
    }
}
