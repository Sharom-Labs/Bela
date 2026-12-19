//! `sympy/discrete/convolutions.py`: linear, cyclic, dyadic and subset
//! convolutions. The dispatch of `convolution` itself (which of these to
//! use, and the cyclic folding) is Python glue.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed, Zero};

use super::padded;
use super::transforms::number_theoretic_transform;
use crate::Result;
use crate::expr::Expr;

/// `convolution_ntt(a, b, prime)`.
pub fn convolution_ntt(a: &[BigInt], b: &[BigInt], p: &BigInt) -> Result<Vec<BigInt>> {
    let m = (a.len() + b.len()).saturating_sub(1);
    let n = if m > 0 { padded(m).0 } else { m };
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.resize(n.max(a.len()), BigInt::zero());
    b.resize(n.max(b.len()), BigInt::zero());
    let fa = number_theoretic_transform(&a, p, false)?;
    let fb = number_theoretic_transform(&b, p, false)?;
    let prod: Vec<BigInt> = fa
        .iter()
        .zip(&fb)
        .map(|(x, y)| (x * y).mod_floor(p))
        .collect();
    let mut c = number_theoretic_transform(&prod, p, true)?;
    c.truncate(m);
    Ok(c)
}

/// `convolution_int(a, b)`: the convolution of integer sequences by
/// Kronecker substitution (packing each sequence into one big integer).
pub fn convolution_int(a: &[BigInt], b: &[BigInt]) -> Vec<BigInt> {
    let max_abs = |v: &[BigInt]| v.iter().map(|c| c.abs()).max().unwrap_or_default();
    let bound = max_abs(a) * max_abs(b) * BigInt::from(1 + (a.len() - 1).min(b.len() - 1));
    let mut x = BigInt::from(1);
    let mut power = 0usize;
    while x <= &bound * 2 {
        x <<= 1;
        power += 1;
    }
    let to_integer = |poly: &[BigInt]| -> (i32, BigInt) {
        let (mut n, mut mul) = (BigInt::zero(), 0i32);
        for c in poly.iter().rev() {
            if !c.is_zero() && mul == 0 {
                mul = if c.is_negative() { -1 } else { 1 };
            }
            n <<= power;
            n += c * mul;
        }
        (mul, n)
    };
    let ((am, ap), (bm, bp)) = (to_integer(a), to_integer(b));
    let mut result = ap * bp;
    let mul = am * bm;
    let mask = &x - 1;
    let half = &x >> 1;
    let mut borrow = BigInt::zero();
    let mut poly = vec![];
    while !result.is_zero() || !borrow.is_zero() {
        let coeff = (&result & &mask) + &borrow;
        result >>= power;
        borrow = BigInt::from(u8::from(coeff >= half));
        let v = if coeff < half { coeff } else { coeff - &x };
        poly.push(v * mul);
    }
    if poly.is_empty() {
        poly.push(BigInt::zero());
    }
    poly
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DiscreteConvolutionsContext {
    /// `convolution_fft(a, b, dps)`.
    fn convolution_fft(&self, a: &[Expr], b: &[Expr], dps: Option<i64>) -> Result<Vec<Expr>>;
    /// `convolution_fwht(a, b)`: the dyadic (XOR) convolution.
    fn convolution_fwht(&self, a: &[Expr], b: &[Expr]) -> Vec<Expr>;
    /// `convolution_subset(a, b)`.
    fn convolution_subset(&self, a: &[Expr], b: &[Expr]) -> Vec<Expr>;
    /// `covering_product(a, b)` (`subset`) or `intersecting_product(a, b)`.
    fn mobius_product(&self, a: &[Expr], b: &[Expr], subset: bool) -> Vec<Expr>;
}

impl DiscreteConvolutionsContext for crate::Context {
    fn convolution_fft(&self, a: &[Expr], b: &[Expr], dps: Option<i64>) -> Result<Vec<Expr>> {
        let m = (a.len() + b.len()).saturating_sub(1);
        let n = if m > 0 { padded(m).0 } else { m };
        let (mut a, mut b) = (a.to_vec(), b.to_vec());
        a.resize(n.max(a.len()), self.zero());
        b.resize(n.max(b.len()), self.zero());
        let fa = self.fourier_transform(&a, dps, false)?;
        let fb = self.fourier_transform(&b, dps, false)?;
        let mut c = self.fourier_transform(&self.pointwise(&fa, &fb), dps, true)?;
        c.truncate(m);
        Ok(c)
    }
    fn convolution_fwht(&self, a: &[Expr], b: &[Expr]) -> Vec<Expr> {
        if a.is_empty() || b.is_empty() {
            return vec![];
        }
        let (a, b) = self.pad_pair(a, b);
        let (fa, fb) = (
            self.walsh_hadamard_transform(&a, false),
            self.walsh_hadamard_transform(&b, false),
        );
        self.walsh_hadamard_transform(&self.pointwise(&fa, &fb), true)
    }
    fn convolution_subset(&self, a: &[Expr], b: &[Expr]) -> Vec<Expr> {
        if a.is_empty() || b.is_empty() {
            return vec![];
        }
        let (a, b) = self.pad_pair(a, b);
        let n = a.len();
        let mut c = vec![self.zero(); n];
        let term = |s: usize, mask: usize| {
            self.expand_mul_deep(&self.mul_(vec![a[s].clone(), b[mask ^ s].clone()]))
        };
        for (mask, cm) in c.iter_mut().enumerate() {
            let mut smask = mask;
            while smask > 0 {
                *cm = self.add_(vec![cm.clone(), term(smask, mask)]);
                smask = (smask - 1) & mask;
            }
            *cm = self.add_(vec![cm.clone(), term(smask, mask)]);
        }
        c
    }
    fn mobius_product(&self, a: &[Expr], b: &[Expr], subset: bool) -> Vec<Expr> {
        if a.is_empty() || b.is_empty() {
            return vec![];
        }
        let (a, b) = self.pad_pair(a, b);
        let (fa, fb) = (
            self.mobius_transform(&a, 1, subset),
            self.mobius_transform(&b, 1, subset),
        );
        self.mobius_transform(&self.pointwise(&fa, &fb), -1, subset)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DiscreteConvolutionsContextInternal {
    /// The elementwise products of two transformed sequences, expanded.
    fn pointwise(&self, a: &[Expr], b: &[Expr]) -> Vec<Expr>;
    /// Pad two sequences to a common power-of-two length `max(len)`.
    fn pad_pair(&self, a: &[Expr], b: &[Expr]) -> (Vec<Expr>, Vec<Expr>);
}

impl DiscreteConvolutionsContextInternal for crate::Context {
    fn pointwise(&self, a: &[Expr], b: &[Expr]) -> Vec<Expr> {
        a.iter()
            .zip(b)
            .map(|(x, y)| self.expand_mul_deep(&self.mul_(vec![x.clone(), y.clone()])))
            .collect()
    }
    fn pad_pair(&self, a: &[Expr], b: &[Expr]) -> (Vec<Expr>, Vec<Expr>) {
        let (n, _) = padded(a.len().max(b.len()));
        let (mut a, mut b) = (a.to_vec(), b.to_vec());
        a.resize(n, self.zero());
        b.resize(n, self.zero());
        (a, b)
    }
}
