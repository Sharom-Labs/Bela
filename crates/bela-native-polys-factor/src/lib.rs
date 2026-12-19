//! Dense factorization operations (`sympy.polys.factortools`). They call the
//! algorithms of `bela-polys-factor` directly, so they live apart from the
//! other polynomial operations: an edit to an algorithm rebuilds this crate
//! and the final libraries, not every crate that shares polynomial values.

pub use bela_native_polys::*;

pub mod ops;
