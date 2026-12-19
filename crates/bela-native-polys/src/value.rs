//! Owner-local compatibility paths for existing mathematical bodies.
pub use crate::models::value_protocols::domain_class_name;
pub use crate::models::{
    agca::{IdealValue, ModuleElementKind, ModuleElementValue},
    element::Element,
    groebner::GroebnerValue,
    poly::PolyValue,
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub use bela_native_base::value::*;
