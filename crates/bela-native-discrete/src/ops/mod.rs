//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

pub(crate) use bela_native_calculus::ops::calculus;
pub(crate) use bela_native_core_ops::ops::symbols;
pub(crate) use bela_native_physics::ops::{
    qasm_circuit86, qasm_defbox77, qasm_index79, qasm_indices80, qasm_labels75, qasm_nop74,
    qasm_qubit78, quantum, quantum6,
};

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));
