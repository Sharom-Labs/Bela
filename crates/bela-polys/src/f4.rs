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
//! Buchberger's algorithm takes turns with it there (`turns`).

mod engine;
mod field;
mod hilbert;
mod matrix;
mod monomials;
mod pairs;
mod proof;
mod rational;
mod turns;

use std::sync::Arc;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One as _, ToPrimitive as _};

use crate::domain::{Coef, Dom, PResult, within_work};
use crate::groebnertools::Completion;
use crate::orderings::MonomialOrder;
use crate::rings::{Gen, PolyRing, SPoly};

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
        let symbols = (0..variables).map(|i| Gen::named(&format!("x{i}")));
        let ring = PolyRing::with_order(symbols.collect(), Dom::QQ, order);
        let polys: Vec<SPoly> = polys
            .map(|f| SPoly::from_terms(&ring, f.map(|(m, c)| (m, c.clone()))))
            .filter(|f| !f.is_zero())
            .collect();
        let basis = groebner_in(&ring, &polys)?;
        return Ok(basis.map(|basis| basis.iter().map(SPoly::ordered_terms).collect()));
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

/// The basis over the rational numbers of polynomials other than 0, by F4.
fn over_rationals(ring: &Arc<PolyRing>, polys: &[SPoly]) -> PResult<Option<Vec<SPoly>>> {
    let integral = |f: &SPoly| {
        let one = BigInt::one();
        let common = f
            .terms
            .iter()
            .fold(one, |l, (_, c)| crate::intgcd::lcm(&l, c.as_rat().denom()));
        let term = |(m, c): (&Vec<usize>, &Coef)| {
            let c = c.as_rat();
            (m.clone(), c.numer() * (&common / c.denom()))
        };
        f.terms.iter().map(term).collect()
    };
    let input: Vec<rational::IntegralTerms> = polys.iter().map(integral).collect();
    let basis = rational::groebner(&input, ring.ngens(), ring.order)?;
    let monic = |f: rational::IntegralTerms| {
        let lead = f[0].1.clone();
        let quotient = |c| Coef::Rat(BigRational::new(c, lead.clone()));
        SPoly::from_terms(ring, f.into_iter().map(|(m, c)| (m, quotient(c))))
    };
    Ok(basis.map(|basis| basis.into_iter().map(monic).collect()))
}

/// The work that Buchberger's algorithm may do before F4 starts, 10_000 units
/// take 3 to 10 milliseconds.
///
/// Over the rational numbers F4 needs primes for each bit of the basis and of
/// the factors in its proof, and time that grows faster than their number. It
/// wins where the basis has short coefficients, as many systems with short ones
/// have. With long ones that depend on nothing it loses nearly always, by up to
/// a thousand times. So the budget grows with the coefficients: at least some
/// tenths of a second from 17 bits on, and a second or more from 65 bits on. The factor is
/// measured, with random systems of 3 to 1,300 bits.
fn budget(polys: &[SPoly]) -> u64 {
    let coefficients = polys.iter().flat_map(|f| f.terms.values());
    let bits = |c: &Coef| c.as_rat().numer().bits().max(c.as_rat().denom().bits());
    let longest = coefficients.map(bits).max().unwrap_or(0).min(400);
    let least = match longest {
        0..=16 => 10_000,
        17..=64 => 1_500_000,
        _ => 12_000_000,
    };
    least.max(10_000 + longest.pow(3) / 4)
}

/// The basis over the rational numbers, by Buchberger's algorithm if that takes
/// little work, or else by the faster one of the two. The work is counted, so
/// this goes the same way on every machine.
fn rational_basis(ring: &Arc<PolyRing>, polys: &[SPoly]) -> PResult<Vec<SPoly>> {
    let mut completion = Completion::new(polys, ring);
    let (basis, used) = bela_par::work::limited(budget(polys), || completion.go_on());
    if used.is_some() {
        return basis;
    }
    // The user or a caller's limit may have ended it, which holds from here on.
    if bela_par::work::stop_now() {
        within_work()?;
    }
    turns::against(completion, || over_rationals(ring, polys))
}

/// [`groebner_terms`] for polynomials of `ring`.
pub(crate) fn groebner_in(ring: &Arc<PolyRing>, polys: &[SPoly]) -> PResult<Option<Vec<SPoly>>> {
    if ring.dom == Dom::QQ {
        return rational_basis(ring, polys).map(Some);
    }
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
