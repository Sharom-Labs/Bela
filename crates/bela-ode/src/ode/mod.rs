//! Ordinary differential equations, after SymPy 1.14's
//! `sympy/solvers/ode/` (`dsolve`, `classify_ode`, `checkodesol`, the
//! single-ODE solvers, constant simplification) and
//! `sympy/solvers/deutils.py`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

mod branches;
pub mod constants;
mod cse;
pub mod deutils;
pub mod dsolve;
mod first_order;
pub mod hints;
pub mod hypergeometric;
#[doc(hidden)]
pub mod impulse_native;
#[doc(hidden)]
pub mod initial_data;
mod kovacic;
mod lagrange;
pub mod lie_group;
pub mod nonhomogeneous;
pub mod problem;
mod reduction;
mod residual;
pub mod riccati;
#[doc(hidden)]
pub mod separable_native;
pub mod series;
pub mod simp;
pub mod single;
pub mod subscheck;
mod symmetry;
pub mod systems;
pub mod util;

pub use constants::{constant_renumber, constantsimp};
pub use deutils::{ode_order, preprocess};
pub use dsolve::{
    AllValue, Classification, DsolveOut, HintMatch, OdeOpts, classify_ode, dsolve, dsolve_sympy,
    solve_ics,
};
pub use hints::{ALLHINTS, Hint, SOLVER_MAP};
pub use simp::{ode_sol_simplicity, odesimp};
pub use single::homogeneous_order;
pub use subscheck::{CheckOut, checkodesol_one, sub_func_doit};

#[cfg(test)]
mod tests;
