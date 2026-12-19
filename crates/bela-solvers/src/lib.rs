//! Equation solvers: `solveset` and its helpers (`sympy/solvers/solveset.py`),
//! `solve` (`sympy/solvers/solvers.py`), `linsolve`, `nonlinsolve` and the
//! utilities they share (`unrad`, `checksol`, `denoms`, `decompogen`).
//!
//! Errors follow the sets module: [`crate::Error::NotImplemented`] is
//! SymPy's own `NotImplementedError`, [`crate::Error::Unsupported`] a case
//! bela hasn't ported (it never answers differently from SymPy).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
//!
//! Step-A staging for the Euler-Lagrange equations in bela-solvers.

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub mod bivariate;
pub mod checksol;
pub mod diophantine;
mod install;
pub mod linsolve;
pub mod nonlinsolve;
#[doc(hidden)]
pub mod native_system;
pub mod nsolve;
#[doc(hidden)]
pub mod ode_contract;
#[doc(hidden)]
pub mod ode_helpers;
pub mod polysys;
mod power_products;
pub mod recurr;
pub mod sequence_guessing;
pub mod simplex;
pub(crate) mod simplified;
pub mod solve;
pub mod solveset;
#[cfg(test)]
mod test_support;
pub mod unrad;
pub mod util;

pub use install::install;

#[cfg(test)]
mod memo_tests;

/// Prefix of a `ValueError` message that SymPy raises as
/// `sympy.solvers.solveset.NonlinearError` (a `ValueError` subclass).
pub const NONLINEAR_ERROR: &str = "\u{0}NonlinearError: ";

pub mod slim_sv1;
pub mod slim_sv1_diophantine;

// From the kernel's `calculus_euler` module.
pub mod euler;
