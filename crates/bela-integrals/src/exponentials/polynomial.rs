//! Laurent polynomials over the Gaussian rational numbers in the variables of
//! an antiderivative ([`super::Variable`]), and their conjugation: `I` to `-I`
//! and a phase `exp(I*u)` to its reciprocal.
use std::collections::BTreeMap;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};

use super::{Kind, Variable};
use crate::expr::{Context, Expr, Special};
use crate::prde::rational;
#[allow(unused_imports)]
use crate::prelude::*;

/// `re + im*I`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Gaussian {
    pub(super) re: BigRational,
    pub(super) im: BigRational,
}

impl Gaussian {
    pub(super) fn new(re: BigRational, im: BigRational) -> Self {
        Self { re, im }
    }

    pub(super) fn real(re: BigRational) -> Self {
        Self::new(re, BigRational::zero())
    }

    pub(super) fn one() -> Self {
        Self::real(BigRational::one())
    }

    pub(super) fn is_zero(&self) -> bool {
        self.re.is_zero() && self.im.is_zero()
    }

    pub(super) fn conjugate(&self) -> Self {
        Self::new(self.re.clone(), -&self.im)
    }

    pub(super) fn times(&self, other: &Self) -> Self {
        Self::new(
            &self.re * &other.re - &self.im * &other.im,
            &self.re * &other.im + &self.im * &other.re,
        )
    }

    pub(super) fn plus(&self, other: &Self) -> Self {
        Self::new(&self.re + &other.re, &self.im + &other.im)
    }

    /// The inverse of a number that isn't 0.
    pub(super) fn inverse(&self) -> Self {
        let norm = &self.re * &self.re + &self.im * &self.im;
        Self::new(&self.re / &norm, -&self.im / &norm)
    }

    /// The square root of a real number with a rational one, or `I` times one.
    pub(super) fn square_root(&self, c: &Context) -> Option<Expr> {
        let size = self.re.abs();
        let (n, d) = (size.numer().sqrt(), size.denom().sqrt());
        if !self.im.is_zero() || &n * &n != *size.numer() || &d * &d != *size.denom() {
            return None;
        }
        let root = rational(c, &BigRational::new(n, d));
        Some(if self.re.is_negative() {
            c.mul_(vec![root, c.special(Special::ImaginaryUnit)])
        } else {
            root
        })
    }

    pub(super) fn power(&self, n: i64) -> Self {
        let base = if n < 0 { self.inverse() } else { self.clone() };
        (0..n.unsigned_abs()).fold(Self::one(), |p, _| p.times(&base))
    }
}

/// The nonzero terms by their exponents, one for each variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Laurent(pub(super) BTreeMap<Vec<i64>, Gaussian>);

/// `p = w**(shift/2)*t/unit`, where `t` is its own conjugate and `shift` has
/// only phases, or `t` is even or (`odd`) odd in growths and `shift` has only
/// those.
pub(super) struct Symmetric {
    pub(super) unit: Gaussian,
    pub(super) shift: Vec<i64>,
    pub(super) odd: bool,
}

impl Laurent {
    pub(super) fn from_terms(terms: impl IntoIterator<Item = (Vec<i64>, Gaussian)>) -> Self {
        let mut sums: BTreeMap<Vec<i64>, Gaussian> = BTreeMap::new();
        for (exponents, k) in terms {
            match sums.get_mut(&exponents) {
                Some(sum) => *sum = sum.plus(&k),
                None => {
                    sums.insert(exponents, k);
                }
            }
        }
        sums.retain(|_, k| !k.is_zero());
        Self(sums)
    }

    pub(super) fn times(&self, other: &Self) -> Self {
        bela_par::work::charge(self.0.len() * other.0.len());
        Self::from_terms(self.0.iter().flat_map(|(a, k)| {
            other.0.iter().map(move |(b, l)| {
                let exponents = a.iter().zip(b).map(|(a, b)| a + b).collect();
                (exponents, k.times(l))
            })
        }))
    }

    pub(super) fn plus(&self, other: &Self) -> Self {
        let terms = self.0.iter().chain(&other.0);
        Self::from_terms(terms.map(|(a, k)| (a.clone(), k.clone())))
    }

    /// `k*w**shift` times this.
    pub(super) fn times_term(&self, shift: &[i64], k: &Gaussian) -> Self {
        let terms = self.0.iter().map(|(a, l)| {
            let exponents = a.iter().zip(shift).map(|(a, b)| a + b).collect();
            (exponents, k.times(l))
        });
        Self(terms.collect())
    }

    pub(super) fn conjugate(&self, variables: &[Variable]) -> Self {
        let terms = self.0.iter().map(|(a, k)| {
            let exponents = a.iter().zip(variables).map(|(&n, v)| match v.kind {
                Kind::Phase => -n,
                _ => n,
            });
            (exponents.collect(), k.conjugate())
        });
        Self(terms.collect())
    }

    pub(super) fn has(&self, wanted: impl Fn(usize) -> bool) -> bool {
        let any = |a: &Vec<i64>| a.iter().enumerate().any(|(i, n)| *n != 0 && wanted(i));
        self.0.keys().any(any)
    }

    /// Whether a phase or `I` occurs.
    pub(super) fn is_complex(&self, variables: &[Variable]) -> bool {
        self.has(|i| variables[i].kind == Kind::Phase) || self.0.values().any(|k| !k.im.is_zero())
    }

    /// The number `k` and the exponents `s` with `self = k*w**s*other`.
    pub(super) fn ratio(&self, other: &Self) -> Option<(Gaussian, Vec<i64>)> {
        if self.0.len() != other.0.len() {
            return None;
        }
        let ((a, k), (b, l)) = (self.0.iter().next()?, other.0.iter().next()?);
        let shift: Vec<i64> = a.iter().zip(b).map(|(a, b)| a - b).collect();
        let k = k.times(&l.inverse());
        (other.times_term(&shift, &k) == *self).then_some((k, shift))
    }

    /// How this is symmetric: under conjugation if it is complex, and else in
    /// the growths.
    pub(super) fn symmetric(&self, variables: &[Variable]) -> Option<Symmetric> {
        let complex = self.is_complex(variables);
        let kind = if complex { Kind::Phase } else { Kind::Growth };
        if !complex && !self.has(|i| variables[i].kind == Kind::Growth) {
            return None;
        }
        let mut shift = vec![0; variables.len()];
        for (i, v) in variables.iter().enumerate() {
            if v.kind == kind {
                let least = self.0.keys().map(|a| a[i]).min()?;
                shift[i] = least + self.0.keys().map(|a| a[i]).max()?;
            }
        }
        let mirrored = |a: &[i64]| -> Vec<i64> {
            let each = a.iter().zip(&shift).zip(variables);
            each.map(|((n, s), v)| if v.kind == kind { s - n } else { *n })
                .collect()
        };
        let mut ratio = None;
        for (a, k) in &self.0 {
            let u = self.0.get(&mirrored(a))?.times(&k.conjugate().inverse());
            if *ratio.get_or_insert_with(|| u.clone()) != u {
                return None;
            }
        }
        let ratio = ratio?;
        if !complex {
            let odd = ratio.re.is_negative();
            let unit = Gaussian::one();
            return Some(Symmetric { unit, shift, odd });
        }
        // The one with unit*ratio = conjugate(unit).
        let mut unit = Gaussian::one().plus(&ratio.conjugate());
        if unit.is_zero() {
            unit = Gaussian::new(BigRational::zero(), BigRational::one());
        }
        Some(Symmetric {
            unit,
            shift,
            odd: false,
        })
    }
}

/// The largest rational number that leaves integers when all `numbers` are
/// divided by it, with the sign of the first.
pub(super) fn content(numbers: &[BigRational]) -> BigRational {
    let mut numerator = BigInt::zero();
    let mut denominator = BigInt::one();
    for k in numbers {
        numerator = numerator.gcd(k.numer());
        denominator = denominator.lcm(k.denom());
    }
    let content = BigRational::new(numerator, denominator);
    match numbers.first() {
        Some(k) if k.is_negative() => -content,
        _ => content,
    }
}
