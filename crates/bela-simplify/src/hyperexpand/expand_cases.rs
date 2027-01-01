//! `try_polynomial` and `try_shifted_sum` of
//! `sympy/simplify/hyperexpand.py`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Special};
use crate::number::Number;

use super::{HyperFn, Op};
use crate::build::summation_support::unsupported;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandExpandCasesContext {
    /// `try_polynomial(func, z)`: `None`, or the polynomial (`oo` for the
    /// degenerate case).
    fn hx_try_polynomial(&self, func: &HyperFn, z: &Expr) -> Result<Option<Expr>>;
    /// `try_shifted_sum(func, z)`.
    fn hx_try_shifted(
        &self,
        func: &HyperFn,
        z: &Expr,
        x: &Expr,
    ) -> Result<Option<(HyperFn, Vec<Op>, Expr)>>;
}

impl HyperexpandExpandCasesContext for crate::Context {
    fn hx_try_polynomial(&self, func: &HyperFn, z: &Expr) -> Result<Option<Expr>> {
        let zero = self.zero();
        let mut a0 = Self::hx_bucket(&self.hx_sift(&func.ap), &zero);
        let mut b0 = Self::hx_bucket(&self.hx_sift(&func.bq), &zero);
        self.hx_sort_values(&mut a0)?;
        self.hx_sort_values(&mut b0)?;
        let mut al0 = Vec::new();
        for x in &a0 {
            if self.hx_le(x, &zero)? {
                al0.push(x.clone());
            }
        }
        let mut bl0 = Vec::new();
        for x in &b0 {
            if self.hx_le(x, &zero)? {
                bl0.push(x.clone());
            }
        }
        if let Some(last) = bl0.last() {
            let mut all = true;
            for a in &al0 {
                if !self.hx_lt(a, last)? {
                    all = false;
                    break;
                }
            }
            if all {
                return Ok(Some(self.special(Special::Infinity)));
            }
        }
        let Some(a) = al0.last() else {
            return Ok(None);
        };
        let Some(Number::Integer(av)) = a.as_number() else {
            return Err(unsupported("try_polynomial"));
        };
        let na = -av
            .to_i64()
            .ok_or_else(|| unsupported("a huge polynomial"))?;
        let mut fac = self.one();
        let mut res = self.one();
        for n in 0..na {
            let nn = self.int(n);
            fac = self.mul_(vec![fac, z.clone()]);
            fac = self.div_(&fac, &self.add_(vec![nn.clone(), self.one()]));
            fac = self.mul_(vec![
                fac,
                self.mul_(
                    func.ap
                        .iter()
                        .map(|a| self.add_(vec![a.clone(), nn.clone()]))
                        .collect(),
                ),
            ]);
            fac = self.div_(
                &fac,
                &self.mul_(
                    func.bq
                        .iter()
                        .map(|b| self.add_(vec![b.clone(), nn.clone()]))
                        .collect(),
                ),
            );
            res = self.add_(vec![res, fac.clone()]);
        }
        Ok(Some(res))
    }
    fn hx_try_shifted(
        &self,
        func: &HyperFn,
        z: &Expr,
        x: &Expr,
    ) -> Result<Option<(HyperFn, Vec<Op>, Expr)>> {
        let zero = self.zero();
        let ab = self.hx_sift(&func.ap);
        let bb = self.hx_sift(&func.bq);
        let a0 = Self::hx_bucket(&ab, &zero);
        if a0.len() != 1 {
            return Ok(None);
        }
        let r = a0[0].clone();
        if self.hx_le(&r, &zero)? {
            return Ok(None);
        }
        if !bb.iter().any(|(m, _)| *m == zero) {
            return Ok(None);
        }
        let mut l = Self::hx_bucket(&bb, &zero);
        self.hx_sort_values(&mut l)?;
        let k = l[0].clone();
        if self.hx_le(&k, &zero)? {
            return Ok(None);
        }
        let mut nap = func.ap.clone();
        let pos = nap.iter().position(|v| *v == r).expect("present");
        nap.remove(pos);
        let mut nbq = func.bq.clone();
        let pos = nbq.iter().position(|v| *v == k).expect("present");
        nbq.remove(pos);
        let k = self.sub_(&k, &self.one());
        let nap: Vec<Expr> = nap.iter().map(|v| self.sub_(v, &k)).collect();
        let nbq: Vec<Expr> = nbq.iter().map(|v| self.sub_(v, &k)).collect();
        // `range(r - 1)` and `range(k)` need Python integers (a Float or
        // symbolic bound raises TypeError).
        for bound in [self.sub_(&r, &self.one()), k.clone()] {
            if !matches!(bound.as_number(), Some(Number::Integer(_))) {
                return Err(Error::Type(format!(
                    "'{}' object cannot be interpreted as an integer",
                    crate::order::class_name(&bound)
                )));
            }
        }
        let (Some(Number::Integer(rv)), Some(Number::Integer(kv))) = (r.as_number(), k.as_number())
        else {
            return Err(unsupported("try_shifted_sum"));
        };
        let (rv, kv) = (rv.to_i64().unwrap_or(0), kv.to_i64().unwrap_or(0));
        let mut ops = Vec::new();
        for n in 0..(rv - 1) {
            ops.push(self.hx_shift_a(&self.int(n + 1), x)?);
        }
        ops.reverse();
        let rf = |a: &Expr, n: &Expr| self.func_(Func::RisingFactorial, vec![a.clone(), n.clone()]);
        let mut fac = self.div_(
            &self.func_(Func::Factorial, vec![k.clone()]),
            &self.pow_(z, &k),
        );
        fac = self.mul_(vec![
            fac,
            self.mul_(nbq.iter().map(|b| rf(b, &k)).collect()),
        ]);
        fac = self.div_(&fac, &self.mul_(nap.iter().map(|a| rf(a, &k)).collect()));
        ops.push(self.hx_op(&fac, x)?);
        let mut p = self.zero();
        for n in 0..kv {
            let nn = self.int(n);
            let mut m = self.div_(
                &self.pow_(z, &nn),
                &self.func_(Func::Factorial, vec![nn.clone()]),
            );
            m = self.mul_(vec![m, self.mul_(nap.iter().map(|a| rf(a, &nn)).collect())]);
            m = self.div_(&m, &self.mul_(nbq.iter().map(|b| rf(b, &nn)).collect()));
            p = self.add_(vec![p, m]);
        }
        Ok(Some((self.hx_fn(nap, nbq), ops, self.neg_(&p))))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandExpandCasesContextInternal {
    /// The scalar derivative operator `z0*f.diff(z0)` as a row operator.
    fn hx_zd(&self, z0: &Expr) -> impl Fn(&[Expr]) -> Result<Vec<Expr>> + '_;
}

impl HyperexpandExpandCasesContextInternal for crate::Context {
    fn hx_zd(&self, z0: &Expr) -> impl Fn(&[Expr]) -> Result<Vec<Expr>> + '_ {
        let z0 = z0.clone();
        move |v: &[Expr]| {
            v.iter()
                .map(|f| Ok(self.mul_(vec![z0.clone(), self.diff1(f, &z0)?])))
                .collect()
        }
    }
}
