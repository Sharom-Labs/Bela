//! Adaptive ordinary-ring series, retaining the public polynomial family.
//! Nonnegative machine exponents keep SPoly's existing fast paths; Laurent
//! results use genuine signed sparse polynomial storage, not Puiseux proxies.
#[allow(unused_imports)]
use crate::prelude::*;

use super::series::{Series, ring_with};
use crate::bridge::{big_poly_as_expr, gen_expr, poly_as_expr, ring_from_expr};
use crate::expr::Expr;
use num_bigint::BigInt;
use num_traits::ToPrimitive as _;
use std::borrow::Cow;
use std::sync::Arc;
use bela_polys::domain::{Coef, PResult, PolyError, wide};
use bela_polys::puiseux::{Q, QMonom};
use bela_polys::rings::big::BigPoly;
use bela_polys::rings::{Gen, PolyRing, SPoly};

#[derive(Clone, Debug, PartialEq)]
pub enum PolynomialSeries {
    Small(SPoly),
    Signed(BigPoly),
}
impl From<SPoly> for PolynomialSeries {
    fn from(p: SPoly) -> Self {
        Self::Small(p)
    }
}
impl PolynomialSeries {
    pub fn from_coefficient(p: Coef) -> PResult<Self> {
        match p {
            Coef::Poly(p) => Ok(Self::Small(Arc::unwrap_or_clone(p))),
            Coef::BigPoly(p) => Ok(Self::Signed(Arc::unwrap_or_clone(p))),
            _ => Err(PolyError::Value("expected a polynomial coefficient".into())),
        }
    }
    pub fn into_coefficient(self) -> Coef {
        match self {
            Self::Small(p) => Coef::Poly(Arc::new(p)),
            Self::Signed(p) => wide::pack_polynomial(p),
        }
    }
    fn big(&self) -> Cow<'_, BigPoly> {
        match self {
            Self::Small(p) => Cow::Owned(BigPoly::from_small(p)),
            Self::Signed(p) => Cow::Borrowed(p),
        }
    }
    /// Compare an integer cutoff without narrowing it to the fast rational type.
    pub fn trunc_wide_integer(&self, i: usize, cutoff: &BigInt) -> Self {
        let p = self.big();
        Self::packed(BigPoly::from_terms(
            &p.ring,
            p.terms
                .in_order()
                .filter(|(m, _)| &m[i] < cutoff)
                .map(|(m, c)| (m.clone(), c.clone())),
        ))
    }
    fn packed(p: BigPoly) -> Self {
        match p.to_machine() {
            Some(s) => Self::Small(s),
            None => Self::Signed(p),
        }
    }
}
macro_rules! unary {
    ($s:expr, $f:ident $(, $arg:expr)*) => {
        match $s {
            PolynomialSeries::Small(p) => PolynomialSeries::Small(p.$f($($arg),*)),
            PolynomialSeries::Signed(p) => PolynomialSeries::packed(p.$f($($arg),*)),
        }
    };
}
impl Series for PolynomialSeries {
    fn ring(&self) -> &Arc<PolyRing> {
        match self {
            Self::Small(p) => &p.ring,
            Self::Signed(p) => &p.ring,
        }
    }
    fn from_qterms(&self, terms: Vec<(QMonom, Coef)>) -> PResult<Self> {
        if terms.iter().all(|(m, _)| {
            m.iter()
                .all(|e| e.is_integer() && e.to_integer().to_usize().is_some())
        }) {
            return Ok(Self::Small(SPoly::from_terms(
                self.ring(),
                terms.into_iter().map(|(m, c)| {
                    (
                        m.into_iter()
                            .map(|e| e.to_integer().to_usize().expect("checked integer monomial"))
                            .collect(),
                        c,
                    )
                }),
            )));
        }
        let terms = terms
            .into_iter()
            .map(|(m, c)| {
                let m = m
                    .into_iter()
                    .map(|e| {
                        if e.is_integer() {
                            Ok(BigInt::from(e.to_integer()))
                        } else {
                            Err(PolyError::NotImplemented(
                                "fractional ordinary-ring series exponents (use puiseux_ring)"
                                    .into(),
                            ))
                        }
                    })
                    .collect::<PResult<Vec<_>>>()?;
                Ok((m, c))
            })
            .collect::<PResult<Vec<_>>>()?;
        Ok(Self::packed(BigPoly::from_terms(self.ring(), terms)))
    }
    fn qterms(&self) -> PResult<Vec<(QMonom, Coef)>> {
        match self {
            Self::Small(p) => p.qterms(),
            Self::Signed(p) => p
                .terms
                .iter()
                .map(|(m, c)| {
                    let m = m
                        .iter()
                        .map(|e| {
                            e.to_i64().map(Q::from_integer).ok_or_else(|| {
                                PolyError::NotImplemented(
                                    "series exponent exceeds Rational64".into(),
                                )
                            })
                        })
                        .collect::<PResult<Vec<_>>>()?;
                    Ok((m, c.clone()))
                })
                .collect(),
        }
    }
    fn zero(&self) -> Self {
        Self::Small(SPoly::zero(self.ring()))
    }
    fn one(&self) -> Self {
        Self::Small(SPoly::one(self.ring()))
    }
    fn ground(&self, c: Coef) -> Self {
        Self::Small(SPoly::ground(self.ring(), c))
    }
    fn generator(&self, i: usize) -> Self {
        Self::Small(SPoly::generator(self.ring(), i))
    }
    fn len(&self) -> usize {
        match self {
            Self::Small(p) => p.terms.len(),
            Self::Signed(p) => p.terms.len(),
        }
    }
    fn is_zero(&self) -> bool {
        match self {
            Self::Small(p) => p.is_zero(),
            Self::Signed(p) => p.is_zero(),
        }
    }
    fn is_one(&self) -> bool {
        match self {
            Self::Small(p) => p.is_one(),
            Self::Signed(p) => p.is_one(),
        }
    }
    fn zm_coeff(&self) -> Option<Coef> {
        match self {
            Self::Small(p) => p.zm_coeff(),
            Self::Signed(p) => p.terms.get(&vec![BigInt::from(0); p.ring.ngens()]).cloned(),
        }
    }
    fn neg(&self) -> Self {
        unary!(self, neg)
    }
    fn add(&self, o: &Self) -> Self {
        match (self, o) {
            (Self::Small(a), Self::Small(b)) => Self::Small(a.add(b)),
            _ => Self::packed(self.big().add(&o.big())),
        }
    }
    fn sub(&self, o: &Self) -> Self {
        match (self, o) {
            (Self::Small(a), Self::Small(b)) => Self::Small(a.sub(b)),
            _ => Self::packed(self.big().sub(&o.big())),
        }
    }
    fn mul(&self, o: &Self) -> Self {
        match (self, o) {
            (Self::Small(a), Self::Small(b)) => Self::Small(a.mul(b)),
            _ => Self::packed(self.big().mul(&o.big())),
        }
    }
    fn mul_ground(&self, c: &Coef) -> Self {
        match self {
            Self::Small(p) => Self::Small(p.mul_ground(c)),
            Self::Signed(p) => Self::packed(p.mul(&BigPoly::ground(self.ring(), c.clone()))),
        }
    }
    fn quo_ground(&self, c: &Coef) -> PResult<Self> {
        match self {
            Self::Small(p) => p.quo_ground(c).map(Self::Small),
            Self::Signed(p) => p.quo_ground(c).map(Self::packed),
        }
    }
    fn pow(&self, n: usize) -> Self {
        unary!(self, pow, n)
    }
    fn diff_in(&self, i: usize) -> PResult<Self> {
        super::basic::rs_diff(self, i)
    }
    fn as_expr(&self) -> Expr {
        let gens = self.ring().symbols.iter().map(gen_expr).collect::<Vec<_>>();
        match self {
            Self::Small(p) => poly_as_expr(p, &gens),
            Self::Signed(p) => big_poly_as_expr(p, &gens),
        }
    }
    fn from_expr(&self, e: &Expr) -> PResult<Self> {
        ring_from_expr(e, self.ring())
            .map(Self::Small)
            .map_err(|_| PolyError::Value("not in the ring".into()))
    }
    fn add_gens(&self, gens: &[Gen]) -> PResult<Self> {
        let ring = ring_with(self.ring(), gens);
        match self {
            Self::Small(p) => p.set_ring(&ring).map(Self::Small),
            Self::Signed(p) => p.set_ring(&ring).map(Self::packed),
        }
    }
    fn mul_trunc_fast(&self, o: &Self, i: usize, prec: Q) -> Option<Self> {
        match (self, o) {
            (Self::Small(a), Self::Small(b)) => a.mul_trunc_fast(b, i, prec).map(Self::Small),
            _ => None,
        }
    }
    fn square_trunc_fast(&self, i: usize, prec: Q) -> Option<Self> {
        match self {
            Self::Small(p) => p.square_trunc_fast(i, prec).map(Self::Small),
            _ => None,
        }
    }
    fn trunc(&self, i: usize, prec: Q) -> PResult<Self> {
        match self {
            Self::Small(p) => p.trunc(i, prec).map(Self::Small),
            Self::Signed(p) => Ok(Self::packed(BigPoly::from_terms(
                &p.ring,
                p.terms
                    .in_order()
                    .filter(|(m, _)| &m[i] * *prec.denom() < BigInt::from(*prec.numer()))
                    .map(|(m, c)| (m.clone(), c.clone())),
            ))),
        }
    }
}

#[cfg(test)]
#[path = "polynomial/tests.rs"]
mod tests;
