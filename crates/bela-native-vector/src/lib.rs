//! vector operations of the shared native API.
//! Destination reserved by N0; operations move in their owning N3–N17 unit.

pub use bela_native_base::*;
#[allow(unused_imports)]
pub use bela_native_base::{
    register_class_attrs, register_classes, register_node_kinds, register_ops,
    register_runtime_object_reprs, register_shapes, register_value_attrs,
};

pub(crate) use bela_native_matrix_support::formula_callback;
pub mod ops;

pub use bela_native_matrix_support::{MatrixClass, MatrixHost};
