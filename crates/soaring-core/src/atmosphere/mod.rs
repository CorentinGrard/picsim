//! Simulates the air itself: wind over the relief, thermals, cumulus, and the turbulence between them.
//!
//! Nothing here places lift or clouds. The air obeys its equations of motion, the sun heats the
//! ground, and ridge lift, thermals, cumulus and sink follow. It is a large-eddy simulation, the method used to study
//! the convective boundary layer: eddies larger than a few cells are computed, the effect of
//! smaller ones is modelled.
//!
//! - Equations: anelastic (Lipps and Hemler 1982), so rising air expands as it should.
//! - Advection: fifth-order upwind with third-order Runge-Kutta (Wicker and Skamarock 2002), as in WRF.
//! - Small eddies: Smagorinsky's model with Lilly's correction for stability.
//! - Water: vapour from the ground condenses where the air is saturated, warms it, and shades the ground
//!   below (`vapour`, `clouds`). There is no rain or ice.
//! - Relief: cells are cut by the ground, with open fractions of faces and volumes, so slopes are
//!   smooth and not steps (Ng, Min and Gibou 2009 for the pressure).
//!
//! The grid is horizontal squares, stored column by column, and wraps around at its sides.

pub mod climate;
pub mod clouds;
pub mod country;
pub mod course;
mod elsewhere;
mod fast;
pub mod flow;
pub mod fog;
pub mod fronts;
pub mod grid;
pub mod gusts;
pub mod layers;
pub mod live;
pub mod local;
pub mod mixing;
pub mod pressure;
pub mod rain;
pub mod real_day;
pub mod region;
pub mod sheets;
pub mod shelter;
pub mod storms;
pub mod surface;
pub mod swell;
pub mod threads;
pub mod vapour;
pub mod wave;
pub mod weather;
