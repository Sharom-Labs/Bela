//! Algebraic number fields `QQ<a>` (SymPy's `AlgebraicField`): elements are
//! polynomials in the primitive element over `QQ`, reduced modulo its
//! minimal polynomial (SymPy's `ANP`), as dense coefficient lists, highest
//! degree first, without leading zeros.

use std::hash::{Hash, Hasher};

use num_rational::BigRational;
use num_traits::Zero as _;

use crate::densearith::{dup_add, dup_mul, dup_neg, dup_rem, dup_sub};
use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::euclidtools::dup_invert;
use crate::ex::ExElem;

/// `QQ<ext>`: the generator `ext` (an `AlgebraicNumber`, opaque here) and its
/// minimal polynomial `modulus` over `QQ`.
#[derive(Clone, Debug)]
pub struct AlgDom {
    /// The coefficients of the minimal polynomial, highest degree first.
    pub modulus: Vec<BigRational>,
    /// The primitive element (an `AlgebraicNumber`'s arguments), as an
    /// expression of the host: two fields are equal when these are.
    pub ext: ExElem,
    /// The generator as an expression (`K.ext.as_expr()`), for converting
    /// elements back to expressions.
    pub generator: ExElem,
    /// The elements given to make the field (`K.orig_ext`, a tuple).
    pub orig: ExElem,
    /// The domain's name, `QQ<sqrt(2)>`.
    pub name: String,
}

impl PartialEq for AlgDom {
    fn eq(&self, o: &AlgDom) -> bool {
        // The generator too: the field of an `AlgebraicNumber` has it as
        // its generator, a different `K.ext` from its root's field's.
        self.ext == o.ext && self.generator == o.generator
    }
}

impl Eq for AlgDom {}

impl Hash for AlgDom {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.ext.hash(h);
    }
}

/// An element of an algebraic field.
pub type Anp = Vec<BigRational>;

fn q(v: &[BigRational]) -> Vec<Coef> {
    v.iter().map(|x| Coef::Rat(x.clone())).collect()
}

fn unq(v: Vec<Coef>) -> Anp {
    v.into_iter()
        .map(|c| match c {
            Coef::Rat(r) => r,
            Coef::Int(i) => BigRational::from_integer(i),
            _ => unreachable!("a rational coefficient"),
        })
        .collect()
}

impl AlgDom {
    pub fn degree(&self) -> usize {
        self.modulus.len() - 1
    }

    fn reduce(&self, f: Vec<Coef>) -> Anp {
        let m = q(&self.modulus);
        unq(remainder(&f, &m))
    }

    pub fn add(&self, a: &Anp, b: &Anp) -> Anp {
        unq(dup_add(&q(a), &q(b), &Dom::QQ))
    }

    pub fn sub(&self, a: &Anp, b: &Anp) -> Anp {
        unq(dup_sub(&q(a), &q(b), &Dom::QQ))
    }

    pub fn neg(&self, a: &Anp) -> Anp {
        unq(dup_neg(&q(a), &Dom::QQ))
    }

    pub fn mul(&self, a: &Anp, b: &Anp) -> Anp {
        product(a, b, &self.modulus)
    }

    /// The inverse of a nonzero element.
    pub fn inv(&self, a: &Anp) -> PResult<Anp> {
        inverse(a, &self.modulus)
    }

    /// `a` times the inverse of `b`: as SymPy's `ANP`, a zero `b` raises
    /// `NotInvertible`.
    pub fn div(&self, a: &Anp, b: &Anp) -> PResult<Anp> {
        Ok(self.mul(a, &self.inv(b)?))
    }

    pub fn pow(&self, a: &Anp, n: usize) -> Anp {
        let mut r: Anp = vec![BigRational::from_integer(1.into())];
        let mut b = a.clone();
        let mut n = n;
        while n > 0 {
            if n & 1 == 1 {
                r = self.mul(&r, &b);
            }
            n >>= 1;
            if n > 0 {
                b = self.mul(&b, &b);
            }
        }
        r
    }

    /// `K(rep)`: the element of a list of rationals, reduced modulo the
    /// minimal polynomial.
    pub fn from_list(&self, rep: Anp) -> Anp {
        self.reduce(q(&rep))
    }

    /// The element of a rational number.
    pub fn from_rat(r: BigRational) -> Anp {
        if r.is_zero() { vec![] } else { vec![r] }
    }
}

fn inverse(a: &Anp, modulus: &[BigRational]) -> PResult<Anp> {
    if a.is_empty() {
        return Err(PolyError::NotInvertible);
    }
    if a.len() == 1 && !a[0].is_zero() && modulus.len() > 1 && !modulus[0].is_zero() {
        // A nonzero rational is a unit modulo any positive-degree rational
        // polynomial. No polynomial Euclid or modulus materialization is
        // needed. Normalize even a caller-supplied noncanonical rational.
        return Ok(vec![BigRational::new(
            a[0].denom().clone(),
            a[0].numer().clone(),
        )]);
    }
    Ok(unq(dup_invert(&q(a), &q(modulus), &Dom::QQ)?))
}

#[cfg(test)]
mod inverse_tests;

fn product(a: &Anp, b: &Anp, modulus: &[BigRational]) -> Anp {
    if modulus.len() > 1 && !modulus[0].is_zero() {
        let constant = if a.len() == 1 && b.len() < modulus.len() {
            Some((&a[0], b))
        } else if b.len() == 1 && a.len() < modulus.len() {
            Some((&b[0], a))
        } else {
            None
        };
        if let Some((scalar, coefficients)) = constant {
            // Scaling cannot increase degree. A polynomial already below the
            // modulus needs no remainder, but retain rational multiplication
            // and leading-zero normalization rather than returning an alias.
            return coefficients
                .iter()
                .map(|coefficient| crate::domain::q_mul(scalar, coefficient))
                .skip_while(|coefficient| coefficient.is_zero())
                .collect();
        }
    }
    unq(remainder(&dup_mul(&q(a), &q(b), &Dom::QQ), &q(modulus)))
}

fn remainder(f: &[Coef], modulus: &[Coef]) -> Vec<Coef> {
    bela_par::work::finished(|| dup_rem(f, modulus, &Dom::QQ)).expect("nonzero modulus")
}

#[cfg(test)]
mod product_tests;
