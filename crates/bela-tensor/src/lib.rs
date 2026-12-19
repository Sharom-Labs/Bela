//! `sympy.tensor`: N-dimensional arrays, array expressions and tensors in
//! abstract index notation (the indexed objects are the kernel's
//! [`bela_core::indexed`]).
//!
//! Copyright (c) 2006-2023 SymPy Development Team. BSD-3-Clause;
//! see LICENSE-SYMPY in this directory.
//!
//! Indexed contraction analysis staged for the existing bela-tensor crate.

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod array;
pub mod array_expr;
mod families;
mod install;
pub mod prelude;
mod print;
pub mod tens;
#[cfg(test)]
mod test_support;

pub use install::{install, is_installed};

// From the kernel's `indexed_analysis` module.
pub mod index_methods;
#[cfg(test)]
mod provider_tests;

/// Install only indexed analysis, independently of tensor classes/printers.
pub fn install_index_analysis() {
    crate::indexed::index_methods::register(&IndexedContractionAnalysis);
}

struct IndexedContractionAnalysis;

impl crate::indexed::index_methods::IndexAnalysis for IndexedContractionAnalysis {
    fn get_indices(&self, e: &crate::Expr) -> crate::Result<Vec<crate::Expr>> {
        index_methods::get_indices(e)
    }

    fn contraction_with_order(
        &self,
        e: &crate::Expr,
        set_order: &mut dyn FnMut(Vec<crate::Expr>) -> crate::Result<Vec<crate::Expr>>,
    ) -> crate::Result<crate::indexed::index_methods::Structure> {
        index_methods::contraction_with_order(e, set_order)
    }
}
