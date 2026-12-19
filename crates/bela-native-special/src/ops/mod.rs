//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));

// prep-N14: shared transport and surviving kernel operation helpers.
use bela_native_concrete_support::slim_ca1_support;

// prep-N14: Piecewise integration delegates through the immutable shared table,
// not an operation-graph dependency back into concrete/integrals.
mod concrete {
    pub static INTEGRATE: crate::operation_ref::OperationRef =
        crate::operation_ref::OperationRef::new("integrate");
}
