//! Operation crate of the shared native API (`bela-native`): codegen, vector, geometry, categories.
//!
//! Split from bela-native by `just/native/split_native.py`; the layout is
//! `crates/bela-native/op_crates.toml`. The base crate is re-exported at
//! the root, so `crate::object`, `crate::op`, `crate::Value`, ... resolve as
//! they did in the single crate.

#[allow(unused_imports)]
pub use bela_native_base::{
    register_class_attrs, register_classes, register_node_kinds, register_ops, register_shapes,
    register_value_attrs,
};
pub use bela_native_matrix_support::{MatrixClass, MatrixHost};
pub use bela_native_polys::*;

pub mod ops;

pub use bela_native_matrix_support::matrix_support;

#[doc(hidden)]
pub mod regression;
