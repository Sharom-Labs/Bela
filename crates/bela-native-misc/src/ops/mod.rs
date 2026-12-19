//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

pub(crate) use bela_native_calculus::ops::codecs;
pub(crate) use bela_native_concrete::ops::concrete;
pub(crate) use bela_native_core_ops::ops::{basic, evalf_mixin10};
pub(crate) use bela_native_physics::ops::quantum;

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));

pub(crate) use bela_native_calculus::ops::calculus;
