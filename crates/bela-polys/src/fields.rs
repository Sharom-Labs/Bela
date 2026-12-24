//! Rational functions, from `sympy/polys/fields.py` (`FracField`,
//! `FracElement`): the elements of the fraction field domains `K(x, ...)`.
//!
//! An element is `numer/denom` over the polynomial ring with the field's
//! symbols and ground domain, kept in lowest terms by
//! [`SPoly::cancel`] (SymPy's `FracField.new`).

use std::cmp::Ordering;
use std::sync::Arc;

use num_traits::One as _;

use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::rings::{PolyRing, SPoly};

mod polynomial;
pub use polynomial::FractionPolynomial;

/// Fraction-field storage with arbitrary-size polynomial exponents.
pub type BigFrac = Fraction<crate::rings::big::BigPoly>;

/// The standard machine-word sparse fraction field element.
pub type SFrac = Fraction<SPoly>;

/// `FracElement`: `numer/denom` with both in `ring`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Fraction<P> {
    pub ring: Arc<PolyRing>,
    pub numer: P,
    pub denom: P,
}

impl<P: FractionPolynomial> Fraction<P> {
    /// `field.raw_new(numer, denom)`.
    pub fn raw(numer: P, denom: P) -> Self {
        Self {
            ring: numer.ring().clone(),
            numer,
            denom,
        }
    }

    /// `field.new(numer, denom)`: cancel to lowest terms.
    pub fn new(numer: P, denom: P) -> PResult<Self> {
        if denom.is_zero() {
            return Err(PolyError::ZeroDivision);
        }
        if numer == denom && numer.ring().dom.is_exact() {
            return Ok(Self::one(numer.ring()));
        }
        // An integral polynomial over 1 is already in canonical fraction
        // form. QQ needs the coefficient check: x/2 over 1 is normalized
        // by cancel() to x over 2, not left as a rational-coefficient poly.
        if denom.is_one()
            && numer.ring() == denom.ring()
            && match &numer.ring().dom {
                crate::domain::Dom::ZZ => true,
                crate::domain::Dom::QQ => numer
                    .coefficients()
                    .all(|c| matches!(c, Coef::Rat(q) if q.denom().is_one())),
                _ => false,
            }
        {
            return Ok(Self::raw(numer, denom));
        }
        let (p, q) = numer.cancel(&denom)?;
        // In a field without a ring of its integers cancel() leaves any
        // factor from the field: make the denominator monic.
        if let k @ (Dom::FF(_) | Dom::Alg(_)) = &p.ring().dom
            && k.is_field()
            && !k.is_one(&q.lc())
        {
            let unit = k.exquo(&k.one(), &q.lc())?;
            return Ok(Self::raw(p.mul_ground(&unit), q.mul_ground(&unit)));
        }
        Ok(Self::raw(p, q))
    }

    pub fn zero(ring: &Arc<PolyRing>) -> Self {
        Self::raw(P::zero(ring), P::one(ring))
    }

    pub fn one(ring: &Arc<PolyRing>) -> Self {
        Self::raw(P::one(ring), P::one(ring))
    }

    /// `field.ground_new(c)`.
    pub fn ground(ring: &Arc<PolyRing>, c: Coef) -> PResult<Self> {
        Self::new(P::ground(ring, c), P::one(ring))
    }

    /// The element `p/1` for a polynomial `p` of the field's ring.
    pub fn from_poly(p: P) -> PResult<Self> {
        let one = P::one(p.ring());
        Self::new(p, one)
    }

    pub fn is_zero(&self) -> bool {
        self.numer.is_zero()
    }

    pub fn is_one(&self) -> bool {
        self.numer.is_one() && self.denom.is_one()
    }

    pub fn neg(&self) -> Self {
        Self::raw(self.numer.neg(), self.denom.clone())
    }

    pub fn add(&self, g: &Self) -> PResult<Self> {
        if g.is_zero() {
            return Ok(self.clone());
        }
        if self.is_zero() {
            return Ok(g.clone());
        }
        if self.denom == g.denom {
            return Self::new(self.numer.add(&g.numer), self.denom.clone());
        }
        if !self.ring.dom.is_exact() {
            // `FracElement.__add__`: cross-multiply, then cancel (sharing
            // the denominators' gcd first rounds differently over RR/CC).
            return Self::new(
                self.numer.mul(&g.denom).add(&self.denom.mul(&g.numer)),
                self.denom.mul(&g.denom),
            );
        }
        let (_, a, b) = self.denom.cofactors(&g.denom)?;
        Self::new(self.numer.mul(&b).add(&a.mul(&g.numer)), self.denom.mul(&b))
    }

    pub fn sub(&self, g: &Self) -> PResult<Self> {
        if g.is_zero() {
            return Ok(self.clone());
        }
        if self.is_zero() {
            return Ok(g.neg());
        }
        if self.denom == g.denom {
            return Self::new(self.numer.sub(&g.numer), self.denom.clone());
        }
        if !self.ring.dom.is_exact() {
            return Self::new(
                self.numer.mul(&g.denom).sub(&self.denom.mul(&g.numer)),
                self.denom.mul(&g.denom),
            );
        }
        let (_, a, b) = self.denom.cofactors(&g.denom)?;
        Self::new(self.numer.mul(&b).sub(&a.mul(&g.numer)), self.denom.mul(&b))
    }

    pub fn mul(&self, g: &Self) -> PResult<Self> {
        if self.is_zero() || g.is_zero() {
            return Ok(Self::zero(&self.ring));
        }
        if !self.ring.dom.is_exact() {
            // Cross-cancellation changes rounding (and polynomial gcds)
            // over RR/CC. Follow FracElement's multiply-then-cancel order.
            return Self::new(self.numer.mul(&g.numer), self.denom.mul(&g.denom));
        }
        if self.is_one() {
            return Self::new(g.numer.clone(), g.denom.clone());
        }
        if g.is_one() {
            return Self::new(self.numer.clone(), self.denom.clone());
        }
        // Cancel cross-factors before multiplying: forming the expanded
        // products first can turn a small rational function into a costly
        // high-degree polynomial GCD (notably during square-free PRS).
        let (a, d) = self.numer.cancel(&g.denom)?;
        let (c, b) = g.numer.cancel(&self.denom)?;
        Self::new(a.mul(&c), b.mul(&d))
    }

    pub fn div(&self, g: &Self) -> PResult<Self> {
        if g.is_zero() {
            return Err(PolyError::ZeroDivision);
        }
        if !self.ring.dom.is_exact() {
            return Self::new(self.numer.mul(&g.denom), self.denom.mul(&g.numer));
        }
        if g.is_one() {
            return Self::new(self.numer.clone(), self.denom.clone());
        }
        if self == g {
            return Ok(Self::one(&self.ring));
        }
        let (a, c) = self.numer.cancel(&g.numer)?;
        let (d, b) = g.denom.cancel(&self.denom)?;
        Self::new(a.mul(&d), b.mul(&c))
    }

    /// `f**n` for `n >= 0` (no cancellation needed).
    pub fn pow(&self, n: usize) -> Self {
        Self::raw(self.numer.pow(n), self.denom.pow(n))
    }

    /// `f.sort_key()`: `(denom.sort_key(), numer.sort_key())`.
    pub fn cmp_key(&self, o: &Self) -> Ordering {
        self.denom
            .cmp_key(&o.denom)
            .then_with(|| self.numer.cmp_key(&o.numer))
    }

    /// `f.set_field(new)`.
    pub fn set_ring(&self, new: &Arc<PolyRing>) -> PResult<Self> {
        if *self.ring == **new {
            return Ok(self.clone());
        }
        Self::new(self.numer.set_ring(new)?, self.denom.set_ring(new)?)
    }
}

#[cfg(test)]
#[path = "fields/identity_tests.rs"]
mod identity_tests;
