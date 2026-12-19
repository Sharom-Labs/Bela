//! Single backend boundary for factorization and GCD over ZZ. The QQ callers
//! clear denominators before entering it and restore monic/content conventions
//! afterwards. FLINT never receives a non-integer coefficient domain.

use crate::densebasic::Dmp;
use crate::domain::{Coef, PResult};
use crate::euclidtools::{self, Gcd};
use crate::rings::{self, SPoly};

#[cfg(bela_flint)]
mod flint;
#[cfg(all(test, bela_flint))]
mod tests;

#[derive(Clone, Copy)]
pub enum IntegerPoly<'a> {
    Uni(&'a [Coef]),
    Multi(&'a Dmp, usize),
}

impl IntegerPoly<'_> {
    pub fn level(self) -> usize {
        match self {
            Self::Uni(_) => 0,
            Self::Multi(_, u) => u,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum GcdMode {
    OnlyGcd,
    Cofactors,
    HeuristicCofactors,
}

fn rust_gcd(a: IntegerPoly<'_>, b: IntegerPoly<'_>, mode: GcdMode) -> PResult<Gcd<Dmp>> {
    let heuristic = mode == GcdMode::HeuristicCofactors;
    match (a, b) {
        (IntegerPoly::Uni(a), IntegerPoly::Uni(b)) => {
            let (h, a, b) = euclidtools::dup_zz_cofactors_rust(a, b, heuristic)?;
            Ok((Dmp::L(h), Dmp::L(a), Dmp::L(b)))
        }
        (IntegerPoly::Multi(a, level), IntegerPoly::Multi(b, _))
            if mode == GcdMode::OnlyGcd =>
        {
            // Callers in this mode read only the gcd; skip the cofactors.
            let h = euclidtools::dmp_gcd_rust(a, b, level, &crate::domain::Dom::ZZ)?;
            Ok((h, Dmp::N(vec![]), Dmp::N(vec![])))
        }
        (IntegerPoly::Multi(a, level), IntegerPoly::Multi(b, _)) => {
            euclidtools::dmp_zz_cofactors_rust(a, b, level, heuristic)
        }
        _ => unreachable!("integer GCD inputs have the same polynomial representation"),
    }
}

#[cfg(any(all(test, bela_flint), feature = "factor-test-support"))]
thread_local! {
    // Keep the backend override local to one test, including parallel runs.
    static FORCE_RUST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether FLINT is linked and not disabled by a differential test.
#[inline]
pub fn external_backend_selected() -> bool {
    #[cfg(any(all(test, bela_flint), feature = "factor-test-support"))]
    if FORCE_RUST.get() {
        return false;
    }
    cfg!(bela_flint)
}

#[cfg(any(all(test, bela_flint), feature = "factor-test-support"))]
pub fn with_rust<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            FORCE_RUST.set(self.0);
        }
    }
    let _restore = Restore(FORCE_RUST.replace(true));
    f()
}

pub type FlintFactorization = (Coef, Vec<(Dmp, usize)>);

/// The raw FLINT result, in FLINT's original factor order. The factoring
/// owner applies the public ordering and any algorithm-specific fallback.
#[inline]
pub fn try_flint_factor(f: IntegerPoly<'_>) -> Option<FlintFactorization> {
    #[cfg(bela_flint)]
    if external_backend_selected() {
        return flint::Flint::factor_flint(f);
    }
    let _ = f;
    None
}

pub(crate) fn gcd(a: IntegerPoly<'_>, b: IntegerPoly<'_>, mode: GcdMode) -> PResult<Gcd<Dmp>> {
    #[cfg(bela_flint)]
    if external_backend_selected() {
        return flint::Flint::gcd(a, b, mode);
    }
    rust_gcd(a, b, mode)
}

pub(crate) fn sparse_gcd(a: &SPoly, b: &SPoly) -> PResult<Gcd<SPoly>> {
    #[cfg(bela_flint)]
    if external_backend_selected() {
        return flint::Flint::sparse_gcd(a, b);
    }
    rings::heugcd(a, b)
}
