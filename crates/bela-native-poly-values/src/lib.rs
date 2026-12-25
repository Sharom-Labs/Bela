//! Typed polynomial storage shared by native operation owners and adapters.
//! The operation owner supplies its protocol policy through the existing registry.
pub use bela_native_base::*;

#[path = "models/dense_polynomial.rs"]
pub mod dense_polynomial;
pub mod models;
pub mod raw;
pub mod value_policy;

pub use models::agca::{IdealValue, ModuleElementKind, ModuleElementValue};
pub use models::{anp::AnpValue, element::Element, groebner::GroebnerValue, poly::PolyValue};
pub use models::{puiseux::PuiseuxValue, transport::ValueExt};
