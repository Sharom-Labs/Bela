//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));

// Cache only the canonical descriptor; keep the area independent of its owner.
pub(crate) static SYMPIFY: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("sympify");
