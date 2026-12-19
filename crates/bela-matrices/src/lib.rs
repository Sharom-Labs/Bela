//! Matrices as expressions (`sympy.matrices`): the explicit immutable
//! matrix node and the symbolic matrix expressions.
//!
//! - [`immutable`]: `ImmutableDenseMatrix` as a node, `(rows, cols,
//!   Tuple(*entries))`, and its conversion to and from the dense
//!   [`Matrix`](crate::matrix_data::Matrix) the linear algebra works on.
//! - [`expressions`]: `MatrixSymbol`, `MatAdd`, `MatMul`, ... and their
//!   canonicalization.
//!
//! The dense algorithms themselves are in [`bela_matrix`].

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;

mod display;
#[cfg(test)]
mod elementwise_tests;
pub mod expressions;
mod family;
pub mod immutable;
mod install;

pub use expressions::{MatClass, heads, is_matrix, shape};
pub use install::install;

#[cfg(test)]
mod test_support;
