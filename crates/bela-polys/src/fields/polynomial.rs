//! Storage-independent polynomial operations used by fraction normalization.

use std::cmp::Ordering;
use std::sync::Arc;

use crate::domain::{Coef, PResult, PolyError};
use crate::rings::big::BigPoly;
use crate::rings::{PolyRing, SPoly};

/// Sparse polynomial arithmetic with either machine-word or arbitrary exponents.
/// Both representations use the same rational-function normalization algorithm.
pub trait FractionPolynomial: Clone + Eq {
    fn ring(&self) -> &Arc<PolyRing>;
    fn coefficients(&self) -> impl Iterator<Item = &Coef>;
    fn zero(ring: &Arc<PolyRing>) -> Self;
    fn one(ring: &Arc<PolyRing>) -> Self;
    fn ground(ring: &Arc<PolyRing>, coefficient: Coef) -> Self;
    fn is_zero(&self) -> bool;
    fn is_one(&self) -> bool;
    fn lc(&self) -> Coef;
    fn mul_ground(&self, coefficient: &Coef) -> Self;
    fn neg(&self) -> Self;
    fn add(&self, other: &Self) -> Self;
    fn sub(&self, other: &Self) -> Self;
    fn mul(&self, other: &Self) -> Self;
    fn pow(&self, exponent: usize) -> Self;
    fn cmp_key(&self, other: &Self) -> Ordering;
    fn set_ring(&self, ring: &Arc<PolyRing>) -> PResult<Self>;
    fn cancel(&self, other: &Self) -> PResult<(Self, Self)>;
    fn cofactors(&self, other: &Self) -> PResult<(Self, Self, Self)>;
}

macro_rules! common_operations {
    ($poly:ty) => {
        fn ring(&self) -> &Arc<PolyRing> {
            &self.ring
        }
        fn coefficients(&self) -> impl Iterator<Item = &Coef> {
            self.terms.values()
        }
        fn zero(ring: &Arc<PolyRing>) -> Self {
            <$poly>::zero(ring)
        }
        fn one(ring: &Arc<PolyRing>) -> Self {
            <$poly>::one(ring)
        }
        fn ground(ring: &Arc<PolyRing>, coefficient: Coef) -> Self {
            <$poly>::ground(ring, coefficient)
        }
        fn is_zero(&self) -> bool {
            <$poly>::is_zero(self)
        }
        fn is_one(&self) -> bool {
            <$poly>::is_one(self)
        }
        fn lc(&self) -> Coef {
            <$poly>::lc(self)
        }
        fn mul_ground(&self, coefficient: &Coef) -> Self {
            <$poly>::mul_ground(self, coefficient)
        }
        fn neg(&self) -> Self {
            <$poly>::neg(self)
        }
        fn add(&self, other: &Self) -> Self {
            <$poly>::add(self, other)
        }
        fn sub(&self, other: &Self) -> Self {
            <$poly>::sub(self, other)
        }
        fn mul(&self, other: &Self) -> Self {
            <$poly>::mul(self, other)
        }
        fn pow(&self, exponent: usize) -> Self {
            <$poly>::pow(self, exponent)
        }
        fn cmp_key(&self, other: &Self) -> Ordering {
            <$poly>::cmp_key(self, other)
        }
        fn set_ring(&self, ring: &Arc<PolyRing>) -> PResult<Self> {
            <$poly>::set_ring(self, ring)
        }
    };
}

impl FractionPolynomial for SPoly {
    common_operations!(SPoly);

    fn cancel(&self, other: &Self) -> PResult<(Self, Self)> {
        SPoly::cancel(self, other)
    }

    fn cofactors(&self, other: &Self) -> PResult<(Self, Self, Self)> {
        SPoly::cofactors(self, other)
    }
}

fn unbounded_gcd() -> PolyError {
    PolyError::NotImplemented("polynomial GCD requires an unbounded dense degree".into())
}

impl FractionPolynomial for BigPoly {
    common_operations!(BigPoly);

    fn cancel(&self, other: &Self) -> PResult<(Self, Self)> {
        BigPoly::cancel(self, other)?.ok_or_else(unbounded_gcd)
    }

    fn cofactors(&self, other: &Self) -> PResult<(Self, Self, Self)> {
        BigPoly::cofactors(self, other)?.ok_or_else(unbounded_gcd)
    }
}
