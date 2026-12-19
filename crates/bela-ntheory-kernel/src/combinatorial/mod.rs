//! Exact counting kernels and integer/rational sequence coefficients.
//!
//! Expression construction and argument validation stay above this crate.
//! Factorial and floating-point arithmetic use bela-mp, never the reverse.

pub mod count;
pub mod gamma;
pub mod seq;
