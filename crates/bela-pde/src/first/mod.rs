//! Equations of the first order.

mod characteristics;
mod combinations;
mod nonlinear;
pub(crate) mod pair;
mod quasilinear;

pub use characteristics::first_integrals;
pub use nonlinear::solve_nonlinear;
pub use quasilinear::{Quasilinear, solve_quasilinear};
