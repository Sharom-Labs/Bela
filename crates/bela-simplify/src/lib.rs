//! Simplification (`sympy/simplify/`): `simplify` (`simplify.py`, with
//! `besselsimp`, `nfloat`, `inversecombine`, `Expr.normal`), the Fu
//! transformations (`fu.py`), `trigsimp` (`trigsimp.py`, also the old and
//! Groebner algorithms), and the steps only `simplify` runs
//! (`piecewise_simplify`, `KroneckerDelta` simplification, `nc_simplify`).
//!
//! The kernel reaches `simplify` and `trigsimp` through
//! `crate::ext::simplify` (`Context::simplify`, `Context::trigsimp`), which
//! [`install`] registers; their options and per-thread settings, `_mexpand`,
//! the bottom-up replace and `Expr.coeff` are the kernel's
//! (`crate::build::{simplify_settings, mexpand, bottom_up, expr_coeff}`).
//!
//! Residual simplification algorithms staged for bela-simplify.
//! Root declarations merge into the existing crate; no new crate is created.
//!
//! Hypergeometric simplification, staged for merging into `bela-simplify`.
//! The wrapper keeps the implementation under `bela_simplify::hyperexpand`
//! without flattening its helper names or inner lint attributes into lib.rs.

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod native_expand;
pub mod native_split;
pub mod prelude;
pub mod settings;

pub mod fu;
#[cfg(feature = "fu-profile")]
mod fu_profile;
mod install;
mod kroneckersimp;
mod nc_simplify;
#[cfg(feature = "profile-stages")]
mod profile_stages;
#[cfg(test)]
mod pure_walk_tests;
mod pwsimp;
#[allow(clippy::module_inception)] // SymPy's simplify.simplify
pub mod simplify;
pub(crate) mod trigsimp;
pub mod trigsimp_groebner;
pub mod trigsimp_old;

pub use install::install;

pub mod slim_ca1;

// From the kernel's `simpr` module.
pub mod collect;
pub mod equals;
#[path = "factorization/factor.rs"]
pub mod factor;
#[path = "factorization/factor_nc.rs"]
pub mod factor_nc;
#[path = "factorization/gammasimp.rs"]
pub mod gammasimp;
pub mod logcombine;
pub mod nsimplify;
pub mod powsimp;
mod pwcells;
pub mod pwintervals;
pub mod radsimp;
pub mod relsimp;
mod residual_install;
pub mod separatevars;
pub mod sumsimp;
pub mod wider;
pub use residual_install::install_residual;

// From the kernel's `hyperexpand_impl` module.
pub mod hyperexpand;

#[cfg(test)]
mod test_support;

#[cfg(test)]
mod opaque_tests;

mod trace_dispatch {
    include!(concat!(env!("OUT_DIR"), "/trace_dispatch.rs"));
}
pub mod traces;
