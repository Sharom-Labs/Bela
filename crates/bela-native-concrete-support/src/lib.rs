//! Shared limits codecs/constructor; no operation graph dependency.
pub use bela_native_poly_values::*;
pub mod limits;
pub use limits::{construct, integral_new, limits_new, process_limits};

pub mod slim_ca1_support;
