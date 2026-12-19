//! Checked assumption proofs, split from `bela-assumptions` so that their
//! frequent edits rebuild only the crates that ask for them, not every
//! dependent of the assumptions engine.
//!
//! - [`native_conditions`] and [`native_holes`]: side conditions of the
//!   native API, proved by bounded, replayable certificates.
//! - [`rewrite_guards`]: the obligations of guarded rewrite rules.
//! - [`ask_justified`]: the opt-in query that returns its justification.

// The kernel's items keep their `crate::` paths in the moved code.
#[cfg(all(test, feature = "shadow-reference"))]
use bela_assumptions::shadow_reference;
#[allow(unused_imports)]
use bela_assumptions::{ask, cnf, decision, memo, prelude};
#[allow(unused_imports)]
use bela_core::*;

// The checked machinery is used only by the opt-in justified query path.
#[allow(dead_code)] // Structured domains and the shadow migration are not yet dispatched.
mod checked_kernel;
pub mod justified;
pub use justified::ask_justified;

#[allow(dead_code)]
mod native;
pub use native::holes as native_holes;
pub use native::scope as native_conditions;

/// Checked native rewrite obligations.
pub mod rewrite_guards;

#[cfg(test)]
mod test_support;
