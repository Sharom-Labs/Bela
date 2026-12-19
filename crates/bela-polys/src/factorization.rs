//! The factorization service: the few entry points the expression layer
//! calls (factor lists, irreducibility, cyclotomic polynomials, algebraic
//! norms), served by the algorithms in `bela-polys-factor`.
//!
//! Those algorithms change often and almost every engine crate builds on
//! polynomials, so the callers depend on this interface instead of the
//! implementation. `bela_polys_factor::install()` registers it;
//! `bela_engine::install_all()` does so for every front end. One static
//! function pointer per whole factorization is the only indirection.

use std::sync::{Arc, OnceLock};

use num_rational::BigRational;

use crate::anp::AlgDom;
use crate::densebasic::Dmp;
use crate::domain::{Coef, Dom, PResult};
use crate::matrices::charpoly::Factors as CharpolyFactors;
use crate::matrices::{DMResult, DMat, Rep};

/// Factors with multiplicities.
pub type Factors<P> = Vec<(P, usize)>;

type DupFactor = fn(&[Coef], &Dom) -> PResult<(Coef, Factors<Vec<Coef>>)>;
type DupSquareFreeNorm = fn(&[Coef], &Arc<AlgDom>) -> PResult<(i64, Vec<Coef>, Vec<Coef>)>;
type DmpSquareFreeNorm = fn(&Dmp, usize, &Arc<AlgDom>) -> PResult<(Vec<i64>, Dmp, Dmp)>;
type AlgInject = fn(&Dmp, usize, &Dom) -> PResult<(Dmp, usize, Dom)>;
type Lll = fn(&DMat, &BigRational, bool) -> DMResult<(DMat, Option<DMat>)>;

type DmpFactor =
    fn(&Dmp, usize, &Dom, &mut dyn FnMut() -> PResult<()>) -> PResult<(Coef, Factors<Dmp>)>;

/// The implementation's entry points, each the function of the same name in
/// `bela_polys_factor::factortools` or `bela_polys_factor::algfactor`.
pub struct FactorKernel {
    pub dup_factor_list: DupFactor,
    pub dmp_factor_list: DmpFactor,
    pub dmp_factor_list_include: fn(&Dmp, usize, &Dom) -> PResult<Factors<Dmp>>,
    pub dup_irreducible_p: fn(&[Coef], &Dom) -> PResult<bool>,
    pub dmp_irreducible_p: fn(&Dmp, usize, &Dom) -> PResult<bool>,
    pub dup_cyclotomic_p: fn(&[Coef], &Dom, bool) -> PResult<bool>,
    pub dup_zz_cyclotomic_poly: fn(u64) -> PResult<Vec<Coef>>,
    pub dup_sqf_norm: DupSquareFreeNorm,
    pub dmp_sqf_norm: DmpSquareFreeNorm,
    pub dmp_norm: fn(&Dmp, usize, &Arc<AlgDom>) -> PResult<Dmp>,
    pub dmp_lift: fn(&Dmp, usize, &Dom) -> PResult<Dmp>,
    pub dmp_alg_inject: AlgInject,
    pub charpoly_factor_list: fn(&Rep) -> DMResult<CharpolyFactors>,
    pub lll: Lll,
}

static KERNEL: OnceLock<FactorKernel> = OnceLock::new();

/// Register the implementation; the first registration wins.
pub fn register(kernel: FactorKernel) {
    let _ = KERNEL.set(kernel);
}

fn kernel() -> &'static FactorKernel {
    KERNEL.get().unwrap_or_else(|| missing())
}

/// A missing implementation is a configuration error, never an "irreducible"
/// or "unsupported" answer an algorithm could swallow.
#[cold]
fn missing() -> ! {
    panic!(
        "polynomial factorization is not installed; call bela_polys_factor::install() or \
         bela_engine::install_all() before evaluation"
    )
}

/// `dup_factor_list(f, K)`.
pub fn dup_factor_list(f: &[Coef], k: &Dom) -> PResult<(Coef, Factors<Vec<Coef>>)> {
    (kernel().dup_factor_list)(f, k)
}

/// `dmp_factor_list(f, u, K)`.
pub fn dmp_factor_list(f: &Dmp, u: usize, k: &Dom) -> PResult<(Coef, Factors<Dmp>)> {
    dmp_factor_list_polling(f, u, k, &mut || Ok(()))
}

/// Factor with a caller-owned cancellation checkpoint.
pub fn dmp_factor_list_polling(
    f: &Dmp,
    u: usize,
    k: &Dom,
    check: &mut dyn FnMut() -> PResult<()>,
) -> PResult<(Coef, Factors<Dmp>)> {
    (kernel().dmp_factor_list)(f, u, k, check)
}

/// `dmp_factor_list_include(f, u, K)`.
pub fn dmp_factor_list_include(f: &Dmp, u: usize, k: &Dom) -> PResult<Factors<Dmp>> {
    (kernel().dmp_factor_list_include)(f, u, k)
}

/// `dup_irreducible_p(f, K)`.
pub fn dup_irreducible_p(f: &[Coef], k: &Dom) -> PResult<bool> {
    (kernel().dup_irreducible_p)(f, k)
}

/// `dmp_irreducible_p(f, u, K)`.
pub fn dmp_irreducible_p(f: &Dmp, u: usize, k: &Dom) -> PResult<bool> {
    (kernel().dmp_irreducible_p)(f, u, k)
}

/// `dup_cyclotomic_p(f, K, irreducible)`.
pub fn dup_cyclotomic_p(f: &[Coef], k: &Dom, irreducible: bool) -> PResult<bool> {
    (kernel().dup_cyclotomic_p)(f, k, irreducible)
}

/// `dup_zz_cyclotomic_poly(n, ZZ)`.
pub fn dup_zz_cyclotomic_poly(n: u64) -> PResult<Vec<Coef>> {
    (kernel().dup_zz_cyclotomic_poly)(n)
}

/// `dup_sqf_norm(f, K)` over an algebraic field.
pub fn dup_sqf_norm(f: &[Coef], k: &Arc<AlgDom>) -> PResult<(i64, Vec<Coef>, Vec<Coef>)> {
    (kernel().dup_sqf_norm)(f, k)
}

/// `dmp_sqf_norm(f, u, K)` over an algebraic field.
pub fn dmp_sqf_norm(f: &Dmp, u: usize, k: &Arc<AlgDom>) -> PResult<(Vec<i64>, Dmp, Dmp)> {
    (kernel().dmp_sqf_norm)(f, u, k)
}

/// `dmp_norm(f, u, K)` over an algebraic field.
pub fn dmp_norm(f: &Dmp, u: usize, k: &Arc<AlgDom>) -> PResult<Dmp> {
    (kernel().dmp_norm)(f, u, k)
}

/// `dmp_lift(f, u, K)`.
pub fn dmp_lift(f: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    (kernel().dmp_lift)(f, u, k)
}

/// `dmp_alg_inject(f, u, K)`.
pub fn dmp_alg_inject(f: &Dmp, u: usize, k: &Dom) -> PResult<(Dmp, usize, Dom)> {
    (kernel().dmp_alg_inject)(f, u, k)
}

/// `DomainMatrix.charpoly_factor_list`.
pub fn charpoly_factor_list(m: &Rep) -> DMResult<CharpolyFactors> {
    (kernel().charpoly_factor_list)(m)
}

/// `_ddm_lll(x, delta, return_transform)`.
pub fn lll(x: &DMat, delta: &BigRational, transform: bool) -> DMResult<(DMat, Option<DMat>)> {
    (kernel().lll)(x, delta, transform)
}
