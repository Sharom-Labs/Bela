//! Reduced Groebner bases by the F4 algorithm (Faugere,
//! "A new efficient algorithm for computing Groebner bases (F4)", J. Pure
//! Appl. Algebra 139, 1999).
//!
//! All critical pairs of the least degree are reduced at once: the multiples
//! of the basis polynomials that their reduction needs are the rows of a
//! sparse matrix, whose echelon form gives the new polynomials. The reduced
//! basis of an ideal is unique, so the result is that of Buchberger's
//! algorithm.
//!
//! Over a prime field that is all. Over the rational numbers the bases modulo
//! several primes give a candidate (`rational`), and that is proved (`proof`).

mod engine;
mod field;
mod hilbert;
mod matrix;
mod monomials;
mod pairs;
mod proof;
mod rational;

use std::sync::Arc;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One as _, ToPrimitive as _};

use crate::domain::{Coef, Dom, PResult};
use crate::orderings::MonomialOrder;
use crate::rings::{PolyRing, SPoly};

/// Terms with distinct monomials and nonzero coefficients.
pub(crate) type Terms = Vec<(Vec<usize>, u64)>;

/// The reduced, monic basis over `GF(p)` of polynomials given by terms with
/// distinct monomials and coefficients in `1..p`, for a prime `p`. The basis
/// is sorted by decreasing leading monomial, and so are its terms. `None`
/// when the order isn't global or an exponent is too large.
pub(crate) fn groebner(
    polys: &[Terms],
    variables: usize,
    p: u64,
    order: MonomialOrder,
) -> PResult<Option<Vec<Terms>>> {
    for bits in [8, 16, 32] {
        let Some(layout) = monomials::Layout::new(variables, bits, order) else {
            return Ok(None);
        };
        let result = if p >> 32 == 0 {
            engine::basis(field::Half::new(p), &layout, polys)
        } else {
            engine::basis(field::Word::new(p), &layout, polys)
        };
        match result {
            Ok(basis) => return Ok(Some(basis)),
            Err(failure) => failure.stopped()?,
        }
    }
    Ok(None)
}

/// The modulus of a prime field whose elements fit a machine word.
pub(crate) fn word_prime(dom: &Dom) -> Option<u64> {
    match dom {
        Dom::FF(field) if field.is_field() => field.p.to_u64(),
        _ => None,
    }
}

/// The terms of a polynomial with coefficients in some domain.
pub(crate) type DomainTerms = Vec<(Vec<usize>, Coef)>;

/// [`groebner`] for polynomials as terms with coefficients in `dom`; also
/// `None` for another domain than a word-size prime field.
pub(crate) fn groebner_terms<'a, T>(
    polys: impl Iterator<Item = T>,
    variables: usize,
    dom: &Dom,
    order: MonomialOrder,
) -> PResult<Option<Vec<DomainTerms>>>
where
    T: Iterator<Item = (Vec<usize>, &'a Coef)>,
{
    if *dom == Dom::QQ {
        return over_rationals(polys, variables, order, is_tiny);
    }
    let Some(p) = word_prime(dom) else {
        return Ok(None);
    };
    let residue = |c: &Coef| match c {
        Coef::Mod(c) => c.to_u64(),
        _ => None,
    };
    let input: Option<Vec<Terms>> = polys
        .map(|f| f.map(|(m, c)| Some((m, residue(c)?))).collect())
        .collect();
    let Some(input) = input else {
        return Ok(None);
    };
    let basis = groebner(&input, variables, p, order)?;
    let coefficient = |(m, c)| (m, Coef::Mod(BigInt::from(c)));
    Ok(basis.map(|basis| {
        basis
            .into_iter()
            .map(|f| f.into_iter().map(coefficient).collect())
            .collect()
    }))
}

/// [`groebner_terms`] over the rational numbers, `None` for a system to `skip`.
fn over_rationals<'a, T>(
    polys: impl Iterator<Item = T>,
    variables: usize,
    order: MonomialOrder,
    skip: impl Fn(&[rational::IntegralTerms]) -> bool,
) -> PResult<Option<Vec<DomainTerms>>>
where
    T: Iterator<Item = (Vec<usize>, &'a Coef)>,
{
    let mut input: Vec<rational::IntegralTerms> = vec![];
    for f in polys {
        let f: Vec<(Vec<usize>, &Coef)> = f.collect();
        let one = BigInt::one();
        let common = f
            .iter()
            .fold(one, |l, (_, c)| crate::intgcd::lcm(&l, c.as_rat().denom()));
        let terms = f.into_iter().map(|(m, c)| {
            let c = c.as_rat();
            (m, c.numer() * (&common / c.denom()))
        });
        input.push(terms.collect());
    }
    if skip(&input) {
        return Ok(None);
    }
    let basis = rational::groebner(&input, variables, order)?;
    Ok(basis.map(|basis| {
        basis
            .into_iter()
            .map(|f| {
                let lead = f[0].1.clone();
                f.into_iter()
                    .map(|(m, c)| (m, Coef::Rat(BigRational::new(c, lead.clone()))))
                    .collect()
            })
            .collect()
    }))
}

/// Whether Buchberger's algorithm takes less time than the preparations here:
/// a few tens of microseconds. The product of the degrees bounds the number of
/// solutions where that is finite. The limit is measured: two conics or
/// cyclic-3 are faster there, two cubics or katsura-3 here.
fn is_tiny(polys: &[rational::IntegralTerms]) -> bool {
    let degree = |f: &rational::IntegralTerms| {
        let degrees = f.iter().map(|(m, _)| m.iter().sum::<usize>());
        degrees.max().unwrap_or(0).max(1)
    };
    let solutions = polys
        .iter()
        .fold(1usize, |n, f| n.saturating_mul(degree(f)));
    solutions <= 6 && polys.iter().map(Vec::len).sum::<usize>() <= 32
}

/// [`groebner_terms`] for polynomials of `ring`.
pub(crate) fn groebner_in(ring: &Arc<PolyRing>, polys: &[SPoly]) -> PResult<Option<Vec<SPoly>>> {
    let terms = polys
        .iter()
        .map(|f| f.terms.iter().map(|(m, c)| (m.clone(), c)));
    let basis = groebner_terms(terms, ring.ngens(), &ring.dom, ring.order)?;
    Ok(basis.map(|basis| {
        basis
            .into_iter()
            .map(|f| SPoly::from_terms(ring, f))
            .collect()
    }))
}

#[cfg(test)]
mod tests;
