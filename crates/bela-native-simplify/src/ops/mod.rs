//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

pub(crate) use bela_native_core_ops::ops::{exprtools, ordered_set20, patterns};
pub(crate) use bela_native_polys::ops::polys;

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));

// prep-N14: shared transport and surviving kernel operation helpers.
use bela_native_base::value_readers as solver_helpers;
use bela_native_concrete_support::slim_ca1_support;

// prep-N14: limits construction without importing the calculus operation graph.
use bela_native_concrete_support::limits as concrete;
