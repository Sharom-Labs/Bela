//! Typed polynomial storage shared by native operation owners and adapters.
//! The operation owner supplies its protocol policy through the existing registry.
pub use bela_native_base::*;

pub mod models;
pub mod value_policy;
#[path = "models/dense_polynomial.rs"]
pub mod dense_polynomial;
pub mod raw;

pub use models::agca::{IdealValue, ModuleElementKind, ModuleElementValue};
pub use models::{anp::AnpValue, element::Element, groebner::GroebnerValue, poly::PolyValue};
pub use models::{puiseux::PuiseuxValue, transport::ValueExt};
