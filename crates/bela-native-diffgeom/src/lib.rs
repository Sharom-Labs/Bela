//! Differential-geometry operations and canonical class policy (N10 owner).

pub use bela_native_base::*;
#[allow(unused_imports)]
pub use bela_native_base::{
    register_class_attrs, register_classes, register_node_kinds, register_ops,
    register_runtime_object_reprs, register_shapes, register_value_attrs,
};

pub mod ops;

// Combine: owner access for the moved array consumer.
pub use bela_native_tensor_support::arrays;

pub use bela_native_matrix_support::{MatrixClass, MatrixHost};
