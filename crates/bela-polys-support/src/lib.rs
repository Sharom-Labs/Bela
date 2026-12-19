//! The small part of polynomial support that the expression kernel needs.
//!
//! Keep algorithms that operate on polynomials in `bela-polys`: a change
//! there should not have to rebuild the kernel. Both crates share the same
//! integer GCD and thread-local settings, without a runtime installation step.

pub mod hensel;
pub mod intgcd;
pub mod polyconfig;
