//! `sympy/discrete/transforms.py`: the fast Fourier, number theoretic,
//! Walsh–Hadamard and Möbius transforms. Validation of the inputs is done
//! by the callers (Python's `iterable`, `sympify` and `as_int`).
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Zero};

use super::{bit_reverse_permute, padded};
use crate::Result;
use crate::error::Error;
use crate::expr::{Expr, Func, Node, Special};
use crate::traverse::post_order;
use bela_ntheory::util::PowMod as _;

/// `_number_theoretic_transform(seq, prime, inverse)` on integers already
/// reduced modulo `p` (`ntt` and `intt`).
pub fn number_theoretic_transform(
    seq: &[BigInt],
    p: &BigInt,
    inverse: bool,
) -> Result<Vec<BigInt>> {
    if !bela_ntheory::isprime(p) {
        return Err(Error::InvalidArgument(
            "Expected prime modulus for Number Theoretic Transform".into(),
        ));
    }
    let mut a: Vec<BigInt> = seq.iter().map(|x| x.mod_floor(p)).collect();
    if a.is_empty() {
        return Ok(a);
    }
    let (n, b) = padded(a.len());
    if !((p - 1u32) % BigInt::from(n)).is_zero() {
        return Err(Error::InvalidArgument(
            "Expected prime modulus of the form (m*2**k + 1)".into(),
        ));
    }
    a.resize(n, BigInt::zero());
    bit_reverse_permute(&mut a, b);
    let pr = bela_ntheory::primitive_root(p)
        .map_err(Error::InvalidArgument)?
        .expect("a prime has a primitive root");
    let mut rt = pr.pow_mod(&((p - 1u32) / BigInt::from(n)), p);
    if inverse {
        rt = rt.pow_mod(&(p - 2u32), p);
    }
    let mut w = vec![BigInt::one(); n / 2];
    for i in 1..n / 2 {
        w[i] = (&w[i - 1] * &rt) % p;
    }
    let mut h = 2;
    while h <= n {
        let (hf, ut) = (h / 2, n / h);
        for i in (0..n).step_by(h) {
            for j in 0..hf {
                let u = a[i + j].clone();
                let v = &a[i + j + hf] * &w[ut * j];
                a[i + j] = (&u + &v).mod_floor(p);
                a[i + j + hf] = (&u - &v).mod_floor(p);
            }
        }
        h *= 2;
    }
    if inverse {
        let rv = BigInt::from(n).pow_mod(&(p - 2u32), p);
        a = a.iter().map(|x| (x * &rv) % p).collect();
    }
    Ok(a)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DiscreteTransformsContext {
    /// `_fourier_transform(seq, dps, inverse)`: `fft` and `ifft`.
    fn fourier_transform(&self, seq: &[Expr], dps: Option<i64>, inverse: bool)
    -> Result<Vec<Expr>>;
    /// `_walsh_hadamard_transform(seq, inverse)`: `fwht` and `ifwht`.
    fn walsh_hadamard_transform(&self, seq: &[Expr], inverse: bool) -> Vec<Expr>;
    /// `_mobius_transform(seq, sgn, subset)`: `mobius_transform` and
    /// `inverse_mobius_transform` (`sgn` -1).
    fn mobius_transform(&self, seq: &[Expr], sgn: i64, subset: bool) -> Vec<Expr>;
}

impl DiscreteTransformsContext for crate::Context {
    fn fourier_transform(
        &self,
        seq: &[Expr],
        dps: Option<i64>,
        inverse: bool,
    ) -> Result<Vec<Expr>> {
        if seq.iter().any(|x| {
            post_order(std::slice::from_ref(x))
                .iter()
                .any(|n| matches!(n.node(), Node::Symbol(_)))
        }) {
            return Err(Error::InvalidArgument(
                "Expected non-symbolic coefficients".into(),
            ));
        }
        let mut a = seq.to_vec();
        if a.len() < 2 {
            return Ok(a);
        }
        let (n, b) = padded(a.len());
        a.resize(n, self.zero());
        bit_reverse_permute(&mut a, b);
        let pi = self.special(Special::Pi);
        let two_pi = self.mul_(vec![self.int(2), pi]);
        let mut ang = self.div_(&two_pi, &self.int(n as i64));
        if inverse {
            ang = self.neg_(&ang);
        }
        if let Some(d) = dps {
            ang = self.evalf_n(&ang, d + 2)?;
        }
        let i_unit = self.imaginary_unit();
        let w: Vec<Expr> = (0..n / 2)
            .map(|i| {
                let t = self.mul_(vec![ang.clone(), self.int(i as i64)]);
                self.add_(vec![
                    self.func_(Func::Cos, vec![t.clone()]),
                    self.mul_(vec![i_unit.clone(), self.func_(Func::Sin, vec![t])]),
                ])
            })
            .collect();
        let mut h = 2;
        while h <= n {
            let (hf, ut) = (h / 2, n / h);
            for i in (0..n).step_by(h) {
                for j in 0..hf {
                    let u = a[i + j].clone();
                    let v = self.expand_mul_deep(
                        &self.mul_(vec![a[i + j + hf].clone(), w[ut * j].clone()]),
                    );
                    a[i + j] = self.add_(vec![u.clone(), v.clone()]);
                    a[i + j + hf] = self.sub_(&u, &v);
                }
            }
            h *= 2;
        }
        if inverse {
            let nn = self.int(n as i64);
            a = a
                .iter()
                .map(|x| {
                    let q = self.div_(x, &nn);
                    match dps {
                        Some(d) => self.evalf_n(&q, d),
                        None => Ok(q),
                    }
                })
                .collect::<Result<_>>()?;
        }
        Ok(a)
    }
    fn walsh_hadamard_transform(&self, seq: &[Expr], inverse: bool) -> Vec<Expr> {
        let mut a = seq.to_vec();
        if a.len() < 2 {
            return a;
        }
        let (n, _) = padded(a.len());
        a.resize(n, self.zero());
        let mut h = 2;
        while h <= n {
            let hf = h / 2;
            for i in (0..n).step_by(h) {
                for j in 0..hf {
                    let (u, v) = (a[i + j].clone(), a[i + j + hf].clone());
                    a[i + j] = self.add_(vec![u.clone(), v.clone()]);
                    a[i + j + hf] = self.sub_(&u, &v);
                }
            }
            h *= 2;
        }
        if inverse {
            let nn = self.int(n as i64);
            a = a.iter().map(|x| self.div_(x, &nn)).collect();
        }
        a
    }
    fn mobius_transform(&self, seq: &[Expr], sgn: i64, subset: bool) -> Vec<Expr> {
        let mut a = seq.to_vec();
        if a.len() < 2 {
            return a;
        }
        let (n, _) = padded(a.len());
        a.resize(n, self.zero());
        let s = self.int(sgn);
        let mut i = 1;
        while i < n {
            for j in 0..n {
                if (j & i != 0) == subset {
                    let t = self.mul_(vec![s.clone(), a[j ^ i].clone()]);
                    a[j] = self.add_(vec![a[j].clone(), t]);
                }
            }
            i *= 2;
        }
        a
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DiscreteTransformsContextInternal {
    /// `x.evalf(n)`, with evalf's errors as [`Error`]s.
    fn evalf_n(&self, x: &Expr, n: i64) -> Result<Expr>;
}

impl DiscreteTransformsContextInternal for crate::Context {
    fn evalf_n(&self, x: &Expr, n: i64) -> Result<Expr> {
        self.evalf(x, n, &crate::EvalfOptions::default())
            .map_err(|e| Error::Unsupported(format!("evalf: {e:?}")))
    }
}
