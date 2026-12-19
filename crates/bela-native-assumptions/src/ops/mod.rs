//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

pub(crate) use bela_native_base::ops::find;

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));

// prep-N11: SAT is an operation-owner dependency, never a base backedge.
pub use bela_native_logic::ops::logic_sat;
