//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

pub(crate) use bela_native_base::ops::find;
pub(crate) use bela_native_polys::ops::{polys, polys_dm_apply75, tier1_poly_finish};

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));
