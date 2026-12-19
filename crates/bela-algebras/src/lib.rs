//! `sympy.algebras`: the quaternions.

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub mod quaternion;

pub use quaternion::{Operand, Quaternion};

#[cfg(test)]
mod test_support;
