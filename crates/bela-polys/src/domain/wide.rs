//! Storage promotion for composite-domain elements with large exponents.

use std::borrow::Cow;
use std::sync::Arc;

use super::{Coef, PResult};
use crate::fields::{BigFrac, SFrac};
use crate::rings::big::BigPoly;

pub fn is_wide(value: &Coef) -> bool {
    matches!(value, Coef::BigPoly(_) | Coef::BigFrac(_))
}

pub fn polynomial(value: &Coef) -> Cow<'_, BigPoly> {
    match value {
        Coef::BigPoly(poly) => Cow::Borrowed(poly),
        Coef::Poly(poly) => Cow::Owned(BigPoly::from_small(poly)),
        _ => panic!("expected a polynomial-ring element"),
    }
}

pub fn fraction(value: &Coef) -> Cow<'_, BigFrac> {
    match value {
        Coef::BigFrac(frac) => Cow::Borrowed(frac),
        Coef::Frac(frac) => Cow::Owned(BigFrac::raw(
            BigPoly::from_small(&frac.numer),
            BigPoly::from_small(&frac.denom),
        )),
        _ => panic!("expected a fraction-field element"),
    }
}

/// Assemble raw fraction storage without changing its normalization.
pub fn raw_fraction_from_polynomials(numer: Coef, denom: Coef) -> Coef {
    if is_wide(&numer) || is_wide(&denom) {
        Coef::BigFrac(Arc::new(BigFrac::raw(
            polynomial(&numer).into_owned(),
            polynomial(&denom).into_owned(),
        )))
    } else {
        match (numer, denom) {
            (Coef::Poly(n), Coef::Poly(d)) => Coef::Frac(Arc::new(SFrac::raw(
                Arc::unwrap_or_clone(n),
                Arc::unwrap_or_clone(d),
            ))),
            _ => unreachable!("fraction storage requires polynomial operands"),
        }
    }
}

/// Normalize a fraction from either polynomial storage representation.
pub fn fraction_from_polynomials(numer: Coef, denom: Coef) -> PResult<Coef> {
    if is_wide(&numer) || is_wide(&denom) {
        BigFrac::new(
            polynomial(&numer).into_owned(),
            polynomial(&denom).into_owned(),
        )
        .map(pack_fraction)
    } else {
        match (numer, denom) {
            (Coef::Poly(n), Coef::Poly(d)) => {
                SFrac::new(Arc::unwrap_or_clone(n), Arc::unwrap_or_clone(d))
                    .map(|f| Coef::Frac(Arc::new(f)))
            }
            _ => unreachable!("fraction normalization requires polynomial operands"),
        }
    }
}

/// Use a single canonical storage variant whenever exponents fit a word.
/// Conversion changes storage only, not normalization or coefficient order.
pub fn pack_polynomial(poly: BigPoly) -> Coef {
    match poly.to_machine() {
        Some(small) => Coef::Poly(Arc::new(small)),
        None => Coef::BigPoly(Arc::new(poly)),
    }
}

pub fn pack_fraction(frac: BigFrac) -> Coef {
    match (frac.numer.to_machine(), frac.denom.to_machine()) {
        (Some(numer), Some(denom)) => Coef::Frac(Arc::new(SFrac::raw(numer, denom))),
        _ => Coef::BigFrac(Arc::new(frac)),
    }
}
