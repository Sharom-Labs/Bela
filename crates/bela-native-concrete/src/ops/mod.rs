//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

pub(crate) use bela_native_core_ops::ops::{core_poly4, fact_kb9};
pub(crate) use bela_native_polys::ops::polys;

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));

// prep-N14: shared transport and surviving kernel operation helpers.

// prep-N14: the codec is shared below integral/concrete operation graphs.
pub use bela_native_concrete_support::slim_ca1_support;
