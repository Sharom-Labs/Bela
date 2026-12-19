//! SymPy's `sympy.categories`: abstract categories, their objects and
//! morphisms, diagrams, and the layout and Xy-pic drawing of diagrams.
//!
//! The classes are user classes to the core (opaque nodes, see
//! [`crate::opaque`]); the Python package registers them once and the
//! [`Classes`] registry tells the core which class plays which part. Every
//! computation follows SymPy's own, order of iteration included, so the
//! diagrams, grids and Xy-pic strings are SymPy's.
//!
//! - [`classes`]: the registry and [`Cat`], the context the operations run
//!   in.
//! - [`morphism`]: identities, named and composite morphisms.
//! - [`category`]: categories and classes of objects.
//! - [`diagram`]: diagrams, the closure of their premises under
//!   composition.
//! - [`grid`]: `DiagramGrid`, the fitting of a diagram into a grid.
//! - [`xypic`]: `XypicDiagramDrawer`, the Xy-pic picture of a laid out
//!   diagram.
//! - [`print`]: the `str` forms.

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;

pub mod category;
pub mod classes;
pub mod diagram;
pub mod grid;
mod keys;
pub mod morphism;
mod ordmap;
pub mod print;
pub mod xypic;

#[cfg(test)]
mod tests;

pub use classes::{Cat, Classes, Role};
pub use diagram::{Diagram, Morphisms};
pub use ordmap::OrdMap;
