//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

// MA1's existing portable-kind codec stays at its CO1 owner (not a new model).
pub(crate) use bela_native_core_ops::ops::{
    basic, expand, expr_equals, expr_methods, slim_co1_kind,
};

pub(crate) use bela_native_base::ops::find;
pub(crate) use bela_native_polys::ops::polys;

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));
