//! Simulates the air itself: wind over the relief, thermals, and the turbulence between them.
//!
//! Nothing here places lift. The air obeys its equations of motion, the sun heats the ground, and
//! ridge lift, thermals and sink follow. It is a large-eddy simulation, the method used to study
//! the convective boundary layer: eddies larger than a few cells are computed, the effect of
//! smaller ones is modelled.
//!
//! - Equations: anelastic (Lipps and Hemler 1982), so rising air expands as it should.
//! - Advection: fifth-order upwind with third-order Runge-Kutta (Wicker and Skamarock 2002), as in WRF.
//! - Small eddies: Smagorinsky's model with Lilly's correction for stability.
//! - Relief: cells are cut by the ground, with open fractions of faces and volumes, so slopes are
//!   smooth and not steps (Ng, Min and Gibou 2009 for the pressure).
//!
//! The grid is horizontal squares, stored column by column, and wraps around at its sides.

pub mod flow;
pub mod grid;
pub mod gusts;
pub mod live;
pub mod pressure;
pub mod region;
pub mod surface;
