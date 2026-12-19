//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

pub(crate) use bela_native_core_ops::ops::{
    assumptions_more7, dict_accessors, exprtools, fact_kb9,
};
pub(crate) use bela_native_polys::ops::polys;

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));

// prep-N8: codegen pyutils consumes the printing owner, not its base codec view.
pub use bela_native_printing::ops::printing;
// prep-N9: preserve the borrowed codec's existing call sites.
pub use bela_native_geometry::ops::slim_vc1_geometry;
