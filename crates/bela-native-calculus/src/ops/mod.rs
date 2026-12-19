//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

pub(crate) use bela_native_base::ops::find;
pub(crate) use bela_native_concrete::ops::concrete;
pub(crate) use bela_native_core_ops::ops::{class_identity7, expr_methods};

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));

// prep-N15: remaining generic readers need no solver-area dependency.
#[path = "../compat/solver_args.rs"]
pub mod solver_helpers;

pub(crate) use bela_native_core_ops::ops::foreign_receiver;
