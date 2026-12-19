//! The number-theory API, including standalone algorithms not needed by
//! the expression kernel. Engine crates depend on `bela-ntheory-kernel`
//! directly so edits to standalone routines do not rebuild those crates.

pub mod bbp;
pub use bela_ntheory_kernel::*;
