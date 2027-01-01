//! Partial differential equations beyond SymPy's `pdsolve`, which knows the
//! linear equations of the first order in two variables
//! ([`bela_ode::pde`]; their answers keep SymPy's form).
//!
//! - [`first`]: equations of the first order. Linear and quasilinear ones in
//!   any number of variables by the first integrals of the characteristic
//!   system, nonlinear ones by their complete integrals.
//! - [`constant`]: linear equations with constant coefficients of any order
//!   whose operator is a product of first-order factors.
//! - `reduction`: equations of the second order that are of the first order
//!   for a derivative of the function.
//! - `separation`: heat, wave, and Laplace equations with conditions at the
//!   two ends of an interval.
//!
//! Each answer is put into its equation at several points before it is
//! returned ([`check`]); one that does not hold is refused.

mod algebra;
pub mod check;
pub mod constant;
mod exact;
pub mod first;
pub mod hints;
pub mod initial;
mod numbers;
mod pieces;
mod problem;
mod reduction;
mod separation;
mod solve;
mod source;
mod work;

pub use solve::{PdeAnswer, Solutions, classify_pde, pdsolve};
