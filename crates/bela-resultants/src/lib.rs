//! Matrix-dependent polynomial algorithms, above polynomial tools and
//! the matrix engine. Keeping these consumers separate breaks the cycle
//! between polynomial tools and the matrix engine's domain/eigen algorithms.

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub mod multivariate_resultants;
pub mod subresultants_qq_zz;

#[cfg(test)]
mod spectral_tests;
