//! Outer series algorithms and discrete transforms (`sympy.series` and
//! `sympy.discrete`). The asymptotic machinery remains in `build::series`.
//!
//! Step-A staging for finite differences in bela-series.
//!
//! Asymptotic series staged for merging into the existing bela-series crate.
#![allow(clippy::too_many_arguments)]

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;
pub mod print;

/// Install class behaviour, cache lifecycle and every series printer rule.
pub fn install() {
    crate::install_asymptotic();
    // PrintRules supply str/repr too (delegating to `display`), then the
    // family, its kernel display rules and the cache lifecycle.
    print::install();
    install_family();
}

// From the kernel's `seriesout` module.
mod acceleration;
mod approximants;
mod classes;
pub mod display;
mod family;
mod install;
pub use install::install_family;
pub mod differential_operator;
pub mod discrete;

pub mod formal;
pub mod fourier;
mod kauers;
mod limitseq;
pub mod sequences;
pub mod summation;

pub use approximants::Approximants;
pub use fourier::ops::TruncateTo;
pub use sequences::{LimitsArg, SeqItem, SeqTerms, SeriesClass};

// Shared kernel series arithmetic and scalar predicates, not outer algorithms.
use crate::build::power_options::Combine;
pub use crate::recursion::RECURSION_MSG;

// From the kernel's `calculus_finite_diff` module.
pub mod finite_diff;

// From the kernel's `seriescore` module.
pub mod asymptotic;
pub use asymptotic::install_asymptotic;

#[cfg(test)]
mod test_support;
