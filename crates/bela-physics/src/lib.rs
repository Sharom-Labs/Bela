//! Physics algorithms, ported from SymPy 1.14 (BSD-3-Clause).

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod biomechanics;
pub mod constants;
pub mod recognition;

pub mod continuum;
mod families;
pub mod prelude;
mod print;
pub use families::install;
pub mod hep;
mod matrices;
pub mod mechanics;
pub mod units;

pub mod control;
mod models;
pub(crate) use models::clear_wave_memo;
mod pauli;
pub mod quantum;
pub use pauli::pauli_parts;
pub mod optics;
pub mod secondquant;
pub mod vector;
mod wigner;

pub mod kinematic_equations;
#[cfg(test)]
mod test_support;
