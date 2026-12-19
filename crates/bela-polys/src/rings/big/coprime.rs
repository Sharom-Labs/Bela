//! Bounded, exact coprimality certificates without degree-sized allocation.

use super::{BigPoly, PolyRing, SPoly};
use crate::domain::{Coef, Dom, PResult};
use num_bigint::BigInt;
use num_traits::{One as _, Signed as _, Zero as _};

impl BigPoly {
    /// True is a certificate. False means unknown, not a nontrivial GCD.
    pub(super) fn proven_coprime(&self, other: &Self) -> PResult<bool> {
        if self.ring.ngens() != 1
            || self.terms.len() > 128
            || other.terms.len() > 128
            || self
                .terms
                .keys()
                .chain(other.terms.keys())
                .flatten()
                .any(|e| e.is_negative())
        {
            return Ok(false);
        }
        // Match the exact-domain conversion used by dense inexact GCD.
        let exact = self.ring.dom.get_exact().get_field();
        if !matches!(exact, Dom::QQ | Dom::QQ_I | Dom::FF(_)) {
            return Ok(false);
        }
        let ring = PolyRing::with_order(self.ring.symbols.clone(), exact, self.ring.order);
        let (Ok(mut a), Ok(mut b)) = (self.set_ring(&ring), other.set_ring(&ring)) else {
            return Ok(false);
        };
        // Neither the number of Euclidean steps nor a sparse quotient may
        // grow with an enormous degree. Unknown cases keep the old fallback.
        for _ in 0..16 {
            if b.is_zero() {
                return Ok(a.is_ground());
            }
            if b.is_ground() {
                return Ok(true);
            }
            let remainder = if let Some(small) = b
                .to_machine()
                .filter(|p| p.degree_in(0).is_some_and(|degree| degree <= 64))
            {
                match a.rem_small(&small)? {
                    Some(r) => r,
                    None => return Ok(false),
                }
            } else if let Some((_, r)) = a.div_with_limit(&b, Some(32))? {
                r
            } else {
                return Ok(false);
            };
            a = b;
            b = remainder;
        }
        Ok(false)
    }

    /// Reduce x**N by binary modular powering, never constructing N terms.
    fn rem_small(&self, divisor: &SPoly) -> PResult<Option<Self>> {
        if !self.terms.values().all(coefficient_bounded)
            || !divisor.terms.values().all(coefficient_bounded)
        {
            return Ok(None);
        }
        let ring = &divisor.ring;
        let x = SPoly::generator(ring, 0).rem(divisor)?;
        let mut result = SPoly::zero(ring);
        for (monom, coefficient) in self.terms.in_order() {
            let mut exponent = monom[0].clone();
            let mut power = SPoly::one(ring).rem(divisor)?;
            let mut base = x.clone();
            while !exponent.is_zero() {
                if !base.terms.values().all(coefficient_bounded)
                    || !power.terms.values().all(coefficient_bounded)
                {
                    return Ok(None);
                }
                if (&exponent & BigInt::one()).is_one() {
                    power = power.mul(&base).rem(divisor)?;
                }
                exponent >>= 1usize;
                if !exponent.is_zero() {
                    base = base.square().rem(divisor)?;
                }
            }
            if !power.terms.values().all(coefficient_bounded) {
                return Ok(None);
            }
            result = result.add(&power.mul_ground(coefficient));
            if !result.terms.values().all(coefficient_bounded) {
                return Ok(None);
            }
        }
        Ok(Some(Self::from_small(&result)))
    }
}

// Bound coefficient height too: x**N modulo x-2 must not construct 2**N.
pub(super) fn coefficient_bounded(c: &Coef) -> bool {
    let rational =
        |q: &num_rational::BigRational| q.numer().bits() <= 4096 && q.denom().bits() <= 4096;
    match c {
        Coef::Int(n) | Coef::Mod(n) => n.bits() <= 4096,
        Coef::Rat(q) => rational(q),
        Coef::GInt(z) => z.0.bits() <= 4096 && z.1.bits() <= 4096,
        Coef::GRat(z) => rational(&z.0) && rational(&z.1),
        _ => false,
    }
}

#[cfg(test)]
#[path = "coprime/tests.rs"]
mod tests;
