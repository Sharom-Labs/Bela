//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

pub use control_state7::native_class_name as control_state_native_class_name;
pub(crate) use bela_native_base::ops::find;
pub(crate) use bela_native_concrete::ops::concrete_finish4;
pub(crate) use bela_native_core_ops::ops::{
    basic, core_finish4, default_sort_key, fact_kb9, ordered, symbols,
};
pub(crate) use bela_native_polys::ops::polys;
pub(crate) use bela_native_special::ops::elementary;

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));

pub(crate) use bela_native_calculus::ops::calculus;
pub(crate) use bela_native_solvers::ops::{linsolve, solver_helpers, solver_systems};
pub(crate) use bela_native_vector::ops::vector5;

pub(crate) use bela_native_simplify::ops::simplify;
