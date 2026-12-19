//! Typed assumption refinements, split from `bela-assumptions` so that
//! their frequent edits rebuild only the crates that declare or query typed
//! facts, not every dependent of the assumptions engine.
//!
//! - [`typed`]: ordered sets, exact bounds, and symbol and function
//!   declarations (re-exported at the crate root).
//! - [`real_algebraic`]: exact ordering of real algebraic bounds.

pub mod real_algebraic;
pub mod typed;

pub use typed::*;
