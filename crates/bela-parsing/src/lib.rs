//! Parsers, as `sympy.parsing`: SymPy-syntax strings (`sympify`) and Mathematica
//! source to full-form lists and expressions. The Python bindings and the
//! C API are thin layers over this crate.
//!
//! Native parsing shared by engine kernels and foreign front ends.

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod mathematica;
pub mod sympy;

#[cfg(test)]
mod test_support;
