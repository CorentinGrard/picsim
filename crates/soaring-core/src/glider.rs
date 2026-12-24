//! What makes one glider different from another.
//!
//! Body axes: x to the right, y up, z to the rear. Distances "aft" are measured
//! from the datum, the wing's leading edge at the root.

/// A point along the half wing, from the root outwards.
pub struct Station {
    pub span: f64,
    pub chord: f64,
    /// Leading edge, metres aft of the datum.
    pub leading_edge: f64,
    /// Angle between the chord and the fuselage axis, degrees.
    pub incidence: f64,
}

/// How a slice of wing turns airflow into lift and drag.
pub struct Section {
    /// Angle of attack without lift, radians.
    pub zero_lift: f64,
    /// Lift coefficient gained per radian.
    pub lift_slope: f64,
    /// Angle above `zero_lift` where half of the flow has separated, and how gradual that is, radians.
    pub stall: f64,
    pub stall_width: f64,
    /// Lowest drag coefficient, inside the laminar range.
    pub drag: f64,
    /// Lift coefficients bounding the laminar range, and drag added outside it, per squared lift coefficient.
    pub laminar_low: f64,
    pub laminar_high: f64,
    pub drag_below: f64,
    pub drag_above: f64,
    /// Pitching moment coefficient about the quarter chord.
    pub moment: f64,
}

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
    /// Change in angle of attack per degree of control movement.
    pub effect: f64,
    /// Control travel, degrees: towards nose up (or right), then nose down (or left).
    pub travel: (f64, f64),
}

pub struct Glider {
    pub name: &'static str,
    /// Mass in flight, kg.
    pub mass: f64,
    /// Centre of gravity, metres aft of the datum, and below it.
    pub cg_aft: f64,
    pub cg_below: f64,
    /// Moments of inertia about the x (pitch), y (yaw) and z (roll) axes, kg·m².
    pub inertia: [f64; 3],
    pub wing: &'static [Station],
    pub section: Section,
    /// Degrees, from the root to the tip.
    pub dihedral: f64,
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
    /// Drag area of everything but the wing's profile, m².
    pub body_drag: f64,
    /// Volume, m³, and side area, m², of the fuselage.
    pub body_volume: f64,
    pub body_side: f64,
    /// Never-exceed and manoeuvring speeds, km/h.
    pub never_exceed: f64,
    pub manoeuvring: f64,
}

/// Grob G 103 C Twin III, two people on board.
///
/// Sources:
/// - \[E\] EASA type certificate data sheet A.250, issue 4, section M
/// - \[F\] FAA type certificate data sheet G39EU
/// - \[J\] R. H. Johnson, "A Flight Test Evaluation of the Grob 103C Twin III", Soaring, March 1990,
///   which reprints the flight manual's polar and a three-view drawing
///
/// "Estimated" values have no published source. They were chosen from the
/// drawing or from usual values, and need the opinion of pilots who fly it.
pub fn twin_iii() -> Glider {
    Glider {
        name: "Grob G 103 C Twin III",
        mass: 579.0,                       // [J], mass of the published polar. Maximum 600 kg [E].
        cg_aft: 0.375,                     // Middle of the allowed range, 0.270 to 0.480 m [E].
        cg_below: 0.15,                    // Estimated.
        inertia: [1200.0, 4200.0, 3100.0], // Estimated from [J]: 103 kg per wing, 421 kg empty.
        // Shape from the drawing in [J], scaled to 18 m [E] and to the 17.5 m² implied by the
        // wing loading printed on the polar. Washout estimated.
        wing: &[
            Station { span: 0.0, chord: 1.220, leading_edge: 0.0, incidence: 2.5 },
            Station { span: 4.6, chord: 1.064, leading_edge: 0.03, incidence: 2.5 },
            Station { span: 7.2, chord: 0.793, leading_edge: 0.16, incidence: 2.0 },
            Station { span: 8.5, chord: 0.542, leading_edge: 0.38, incidence: 1.5 },
            Station { span: 9.0, chord: 0.313, leading_edge: 0.60, incidence: 1.0 },
        ],
        // Drag and stall fitted to the published polar, which tests/flight.rs checks. The rest is
        // usual for a 17% thick laminar section.
        section: Section {
            zero_lift: -4.0f64.to_radians(),
            lift_slope: 6.1,
            stall: 18.2f64.to_radians(),
            stall_width: 1.45f64.to_radians(),
            drag: 0.0058,
            laminar_low: 0.57,
            laminar_high: 1.15,
            drag_below: 0.0058,
            drag_above: 0.16,
            moment: -0.09,
        },
        dihedral: 3.5,                // Drawing in [J].
        aileron_span: (4.6, 8.7),     // Drawing in [J].
        aileron_effect: 0.48,         // From the hinge radius [F] and chord, thin aerofoil theory, less 15%.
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
            effect: 0.62,
            travel: (30.0, 30.0), // [F]
        },
        trim_travel: (14.0, 10.0), // Estimated.
        body_drag: 0.063,          // Fitted with the section's drag.
        body_volume: 2.3,          // Drawing in [J].
        body_side: 4.5,
        never_exceed: 260.0, // [E]
        manoeuvring: 175.0,  // [E]
    }
}
