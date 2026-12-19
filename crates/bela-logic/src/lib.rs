//! `sympy.logic`: algorithms above the kernel's Boolean constructors.
//! Phase-2 prep merges `boolean_algorithms::boolalg` into this crate:
//!
//! - [`boolmap`]: `bool_map`, matching the variables of two functions.
//! - [`cnf`]: the `CNF` clauses of `sympy.assumptions.cnf`.
//! - [`sat`]: the DPLL solvers of `sympy.logic.algorithms`.
//! - [`lra`]: the linear real arithmetic theory solver of dpll2.
//!
//! CPython's set iteration order (`pyset`) moved down to the kernel
//! (`crate::python_hash`): construction and ordering follow it too. The
//! algebraic normal form (`anf`: `to_anf`, `ANFform`) is part of
//! `boolalg` (`crate::boolalg::anf`), which `Xor._eval_simplify` uses.
//!
//! Step-A staging for normal forms, minimization and Boolean simplification.
//! `core-peel boolean_algorithms` merges this module into bela-logic.
//!
//! Step-A staging: NNF joins bela-logic beside the boolalg prep.

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

mod install;
pub use install::install;

pub mod boolmap;
pub mod cnf;
pub mod lra;
pub mod sat;

/// Old path of [`crate::python_hash`] (moved down to the kernel), for code not
/// yet migrated (the integrals heuristics, lanes).
pub use bela_sets::pyset;

/// Stable ANF path while the Boolean algorithms merge into this crate.
pub use crate::boolalg::anf;

pub mod normal_forms;
pub mod slim_sv1_lra;

// From the kernel's `boolean_algorithms` module.
pub mod boolalg;

// From the kernel's `rewrite_nnf` module.
pub mod nnf;

#[cfg(test)]
mod test_support;
