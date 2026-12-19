//! polys operations of the shared native API.
//! Destination reserved by N0; operations move in their owning N3–N17 unit.

pub use bela_native_base::*;
#[allow(unused_imports)]
pub use bela_native_base::{
    register_class_attrs, register_classes, register_node_kinds, register_ops,
    register_runtime_object_reprs, register_shapes, register_value_attrs,
};

pub mod ops;
pub mod runtime;

pub use bela_native_poly_values::dense_polynomial;
pub use bela_native_poly_values::models::dense_fraction_format;
#[path = "models/elements.rs"]
pub mod elements;
pub mod models;

pub mod value;
pub use models::transport::ValueExt;
pub use value::{
    Element, GroebnerValue, IdealValue, ModuleElementKind, ModuleElementValue, PolyValue,
};

pub use runtime::context::CtxPolysExt;
pub use runtime::host_polynomials::HostPolysExt;

#[doc(hidden)]
pub mod borrowed_dense;
