//! Operation crate of the shared native API (`bela-native`): quantum, statistics, tensors, combinatorics, sets, logic.
//!
//! Split from bela-native by `just/native/split_native.py`; the layout is
//! `crates/bela-native/op_crates.toml`. The base crate is re-exported at
//! the root, so `crate::object`, `crate::op`, `crate::Value`, ... resolve as
//! they did in the single crate.

pub use bela_native_base::*;
#[allow(unused_imports)]
pub use bela_native_base::{
    register_class_attrs, register_classes, register_node_kinds, register_ops, register_shapes,
    register_value_attrs,
};
pub use bela_native_matrix_support::{MatrixClass, MatrixHost};

pub mod ops;

// prep-N6: owner support, not runtime backedges.
pub mod coset;
pub mod free_groups;
pub mod rewriting;

pub use bela_native_matrix_support::matrix_support;
