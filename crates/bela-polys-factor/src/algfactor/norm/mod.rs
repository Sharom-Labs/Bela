//! The norm `res_a(minpoly(a), f(a, X))` of a polynomial over `QQ<a>`,
//! the heart of Trager's algorithm (`dmp_norm`, `dup_sqf_norm`,
//! `dmp_sqf_norm` and `dmp_lift` of `sympy/polys`).
//!
//! SymPy takes the resultant with the subresultant PRS in `QQ[X][a]`,
//! whose intermediate polynomials in `X` grow badly. The resultant is the
//! Sylvester determinant however it is computed, so two faster ways give
//! exactly what the PRS gives:
//!
//! - degree 2: `res(c2*a**2 + c1*a + c0, A + a*B) = c2*A**2 - c1*A*B +
//!   c0*B**2` ([`quadratic`]);
//! - any degree: images modulo word-size primes by evaluation at points,
//!   Euclid's algorithm in `GF(p)[a]` and interpolation, combined by the
//!   Chinese remainder theorem up to a Hadamard bound ([`modular`]).
//!
//! The modulus is the first argument: the ordered resultant is
//! `lc(minpoly)**deg_a(f) * prod f(a_i, X)` over the roots `a_i`.
//! In particular, reversing the arguments is not valid for two odd degrees.

mod modular;
mod quadratic;
#[cfg(test)]
mod tests;

use num_rational::BigRational;
use num_traits::Zero as _;

use crate::densebasic::{Dmp, dmp_from_dict, dmp_to_dict, dup_strip};
use crate::domain::{Coef, Dom, PResult};
use crate::euclidtools::dmp_resultant;

/// `dmp_inject(f, u, K, front=True)`: `f` over `QQ<a>` as a polynomial in
/// `(a, x_0, ..., x_u)` over `QQ`.
pub(super) fn dmp_inject(f: &Dmp, u: usize) -> Dmp {
    let mut terms = vec![];
    for (m, c) in dmp_to_dict(f, u) {
        if let Coef::Alg(v) = c {
            let k = v.len();
            for (i, q) in v.iter().enumerate() {
                if q.is_zero() {
                    continue;
                }
                let mut monom = vec![k - 1 - i];
                monom.extend(&m);
                terms.push((monom, Coef::Rat(q.clone())));
            }
        }
    }
    dmp_from_dict(&terms, u + 1, &Dom::QQ)
}

/// `dmp_raise(K.mod, u + 1, 0, QQ)`: the minimal polynomial (highest
/// degree first) in the first of `u + 2` variables.
pub(super) fn raised_modulus(modulus: &[BigRational], u: usize) -> Dmp {
    let n = modulus.len();
    let terms: Vec<_> = modulus
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.is_zero())
        .map(|(i, c)| {
            let mut monom = vec![0; u + 2];
            monom[0] = n - 1 - i;
            (monom, Coef::Rat(c.clone()))
        })
        .collect();
    dmp_from_dict(&terms, u + 1, &Dom::QQ)
}

/// The norm by SymPy's own route, the subresultant PRS.
pub(crate) fn prs_norm(f: &Dmp, u: usize, modulus: &[BigRational]) -> PResult<Dmp> {
    dmp_resultant(
        &raised_modulus(modulus, u),
        &dmp_inject(f, u),
        u + 1,
        &Dom::QQ,
    )
}

/// `res_a(minpoly(a), f)` over `QQ` for `f` over `QQ<a>` in `u + 1`
/// variables, `modulus` the minimal polynomial highest degree first.
pub(crate) fn norm(f: &Dmp, u: usize, modulus: &[BigRational]) -> PResult<Dmp> {
    match fast_norm(f, u, modulus) {
        Some(r) => Ok(r),
        None => prs_norm(f, u, modulus),
    }
}

/// The norm without the PRS, or `None` for an input it doesn't handle.
fn fast_norm(f: &Dmp, u: usize, modulus: &[BigRational]) -> Option<Dmp> {
    let n = modulus.len().checked_sub(1)?;
    if n == 0 || modulus[0].is_zero() {
        return None;
    }
    let parts = alg_parts(f, u, n)?;
    if n == 2 {
        return Some(quadratic::norm(&parts, u, modulus));
    }
    modular::norm(&parts, u, modulus)
}

/// The coefficients of `a**0, ..., a**(n - 1)` of `f` over `QQ<a>`, each
/// over `QQ`, or `None` if a coefficient is not a reduced element of
/// `QQ<a>` (of degree below `n`).
fn alg_parts(f: &Dmp, u: usize, n: usize) -> Option<Vec<Dmp>> {
    match f {
        Dmp::L(v) => {
            let mut parts = vec![Vec::with_capacity(v.len()); n];
            for c in v {
                let a: &[BigRational] = match c {
                    Coef::Alg(a) => a,
                    c if c.is_zero() => &[],
                    _ => return None,
                };
                let k = a.len();
                if k > n {
                    return None;
                }
                for (j, part) in parts.iter_mut().enumerate() {
                    part.push(Coef::Rat(if j < k {
                        a[k - 1 - j].clone()
                    } else {
                        BigRational::zero()
                    }));
                }
            }
            Some(parts.into_iter().map(|p| Dmp::L(dup_strip(p))).collect())
        }
        Dmp::N(v) => {
            let mut parts = vec![Vec::with_capacity(v.len()); n];
            for c in v {
                for (part, cp) in parts.iter_mut().zip(alg_parts(c, u - 1, n)?) {
                    part.push(cp);
                }
            }
            Some(
                parts
                    .into_iter()
                    .map(|p| crate::densebasic::dmp_strip(Dmp::N(p), u))
                    .collect(),
            )
        }
    }
}
