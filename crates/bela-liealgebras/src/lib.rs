//! SymPy's `sympy.liealgebras`: the Cartan types of the simple Lie algebras
//! (A–G), their root systems and Weyl groups.
//!
//! Everything here reproduces SymPy's own computations, quirks included:
//! the same roots in the same order (keyed from 1, as SymPy's dicts are),
//! the same Cartan matrices and Dynkin diagrams, and the same errors where
//! SymPy indexes a list or a matrix out of range. The Python classes in
//! `sympy_bela.liealgebras` are thin wrappers over these functions.
//!
//! - [`cartan_type`]: the series, rank validation and the per-type counts
//!   (dimension, number of roots, basis, Lie algebra name).
//! - [`roots`]: basic, simple, positive and highest roots.
//! - [`cartan_matrix`]: the Cartan matrices.
//! - [`diagram`]: Dynkin and Coxeter diagrams.
//! - [`root_system`]: the whole root system.
//! - [`weyl_group`]: generators, order and name of the Weyl group.
//! - [`weyl_matrix`]: matrix forms and orders of Weyl group elements.

pub mod cartan_matrix;
pub mod cartan_type;
pub mod diagram;
mod error;
mod grid;
pub mod root_system;
pub mod roots;
mod scalar;
pub mod weyl_group;
pub mod weyl_matrix;

pub use cartan_type::{CartanType, Series};
pub use error::{Error, Result};
pub use grid::Grid;
pub use scalar::{Root, Scalar};
