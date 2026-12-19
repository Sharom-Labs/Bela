//! Operation crate of the shared native API (`bela-native`): physics.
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

// prep-N5: owner layout/record compatibility exports.
pub mod physics_data;
pub mod record;

// prep-N5: registry names/global handles are owned with the unit operations.
pub mod unit_maps;
pub use bela_native_matrix_support::matrix_support;

#[doc(hidden)]
pub mod legacy_control;

#[doc(hidden)]
pub mod legacy_mechanics;
