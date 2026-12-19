//! ntheory operations of the shared native API.
//! N7 owner; operation module paths retain the original registration order.

#[allow(unused_imports)]
pub use bela_native_base::{
    register_class_attrs, register_classes, register_node_kinds, register_ops,
    register_runtime_object_reprs, register_shapes, register_value_attrs,
};
pub use bela_native_poly_values::*;

pub mod ops;

// prep-N7: the owner is outside the runtime base.
pub use bela_native_ntheory_support::sieve;

// prep-N7: direct typed owner access for consumers already at the facade.
pub use bela_native_ntheory_support::random;
