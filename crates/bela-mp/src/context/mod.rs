//! Numeric-only mpmath context helpers above the libmp primitives.
//!
//! No expression tags, kernel errors or exact-sequence dependencies belong
//! here. Callers select operations and translate MpError at their boundary.

pub mod c99;
pub mod complex;
pub mod gamma;
mod num;

pub use num::{MpNum, wrapped};
