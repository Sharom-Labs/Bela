//! `devise_plan(target, origin, z)` of `sympy/simplify/hyperexpand.py`:
//! the shift and unshift operators that turn `origin` into `target`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::Expr;

use super::{HyperFn, Op};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandPlanContext {
    /// `devise_plan(target, origin, z)`.
    fn hx_devise_plan(
        &self,
        target: &HyperFn,
        origin: &HyperFn,
        z: &Expr,
        x: &Expr,
    ) -> Result<Vec<Op>>;
}

impl HyperexpandPlanContext for crate::Context {
    fn hx_devise_plan(
        &self,
        target: &HyperFn,
        origin: &HyperFn,
        z: &Expr,
        x: &Expr,
    ) -> Result<Vec<Op>> {
        let ab = self.hx_sift(&target.ap);
        let bb = self.hx_sift(&target.bq);
        let mut nab = self.hx_sift(&origin.ap);
        let mut nbb = self.hx_sift(&origin.bq);
        let params = |xs: &[Expr]| {
            format!(
                "({}{})",
                xs.iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", "),
                if xs.len() == 1 { "," } else { "" }
            )
        };
        let repr = |f: &HyperFn| format!("Hyper_Function({}, {})", params(&f.ap), params(&f.bq));
        let not_reachable = || {
            Error::InvalidArgument(format!(
                "{} not reachable from {}",
                repr(target),
                repr(origin)
            ))
        };
        if ab.len() != nab.len() || bb.len() != nbb.len() {
            return Err(not_reachable());
        }
        let mut ops: Vec<Op> = Vec::new();
        let mut keys: Vec<Expr> = ab.iter().chain(&bb).map(|(k, _)| k.clone()).collect();
        Self::hx_sort_default(&mut keys);
        let set = |b: &mut Vec<(Expr, Vec<Expr>)>, k: &Expr, v: Vec<Expr>| match b
            .iter_mut()
            .find(|(m, _)| m == k)
        {
            Some(e) => e.1 = v,
            None => b.push((k.clone(), v)),
        };
        let others = |b: &[(Expr, Vec<Expr>)], k: &Expr| -> Vec<Expr> {
            b.iter()
                .filter(|(m, _)| m != k)
                .flat_map(|(_, v)| v.iter().cloned())
                .collect()
        };
        for r in keys {
            let mut al = Self::hx_bucket(&ab, &r);
            let mut nal = Self::hx_bucket(&nab, &r);
            let mut bk = Self::hx_bucket(&bb, &r);
            let mut nbk = Self::hx_bucket(&nbb, &r);
            if al.len() != nal.len() || bk.len() != nbk.len() {
                return Err(not_reachable());
            }
            for w in [&mut al, &mut nal, &mut bk, &mut nbk] {
                Self::hx_sort_default(w);
            }
            let aother = others(&nab, &r);
            let bother = others(&nbb, &r);
            if al.is_empty() {
                ops.extend(self.hx_shifts_b(&[], &mut nbk.clone(), &bk, &aother, &bother, z, x)?);
            } else if bk.is_empty() {
                ops.extend(self.hx_shifts_a(&mut nal.clone(), &[], &al, &aother, &bother, z, x)?);
            } else {
                let namax = nal.last().expect("nonempty").clone();
                let amax = al.last().expect("nonempty").clone();
                let zero = self.zero();
                if self.hx_le(&self.sub_(&nbk[0], &namax), &zero)?
                    || self.hx_le(&self.sub_(&bk[0], &amax), &zero)?
                {
                    return Err(Error::InvalidArgument("Non-suitable parameters.".into()));
                }
                if self.hx_lt(&zero, &self.sub_(&namax, &amax))? {
                    let mut nal2 = nal.clone();
                    ops.extend(self.hx_shifts_a(&mut nal2, &nbk, &al, &aother, &bother, z, x)?);
                    let mut nbk2 = nbk.clone();
                    ops.extend(self.hx_shifts_b(&al, &mut nbk2, &bk, &aother, &bother, z, x)?);
                } else {
                    let mut nbk2 = nbk.clone();
                    ops.extend(self.hx_shifts_b(&nal, &mut nbk2, &bk, &aother, &bother, z, x)?);
                    let mut nal2 = nal.clone();
                    ops.extend(self.hx_shifts_a(&mut nal2, &bk, &al, &aother, &bother, z, x)?);
                }
            }
            set(&mut nab, &r, al);
            set(&mut nbb, &r, bk);
        }
        ops.reverse();
        Ok(ops)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HyperexpandPlanContextInternal {
    /// `do_shifts_a(nal, nbk, al, aother, bother)`.
    fn hx_shifts_a(
        &self,
        fro: &mut Vec<Expr>,
        nbk: &[Expr],
        to: &[Expr],
        aother: &[Expr],
        bother: &[Expr],
        z: &Expr,
        x: &Expr,
    ) -> Result<Vec<Op>>;
    /// `do_shifts_b(nal, nbk, bk, aother, bother)`.
    fn hx_shifts_b(
        &self,
        nal: &[Expr],
        fro: &mut Vec<Expr>,
        to: &[Expr],
        aother: &[Expr],
        bother: &[Expr],
        z: &Expr,
        x: &Expr,
    ) -> Result<Vec<Op>>;
}

impl HyperexpandPlanContextInternal for crate::Context {
    fn hx_shifts_a(
        &self,
        fro: &mut Vec<Expr>,
        nbk: &[Expr],
        to: &[Expr],
        aother: &[Expr],
        bother: &[Expr],
        z: &Expr,
        x: &Expr,
    ) -> Result<Vec<Op>> {
        let mut ops = Vec::new();
        let zero = self.zero();
        for i in 0..fro.len() {
            let up = self.hx_lt(&zero, &self.sub_(&to[i], &fro[i]))?;
            while to[i] != fro[i] {
                // SymPy never leaves this loop for a Float target (`3.0 !=
                // 3`); it can still be interrupted.
                crate::interrupt::check()?;
                if up {
                    ops.push(self.hx_shift_a(&fro[i], x)?);
                    fro[i] = self.add_(vec![fro[i].clone(), self.one()]);
                } else {
                    let mut p = fro.clone();
                    p.extend_from_slice(aother);
                    let mut q = nbk.to_vec();
                    q.extend_from_slice(bother);
                    ops.push(self.hx_unshift_a(&p, &q, i, z, x)?);
                    fro[i] = self.sub_(&fro[i], &self.one());
                }
            }
        }
        Ok(ops)
    }
    fn hx_shifts_b(
        &self,
        nal: &[Expr],
        fro: &mut Vec<Expr>,
        to: &[Expr],
        aother: &[Expr],
        bother: &[Expr],
        z: &Expr,
        x: &Expr,
    ) -> Result<Vec<Op>> {
        let mut ops = Vec::new();
        let zero = self.zero();
        for i in 0..fro.len() {
            let up = self.hx_lt(&zero, &self.sub_(&to[i], &fro[i]))?;
            while to[i] != fro[i] {
                // SymPy never leaves this loop for a Float target (`3.0 !=
                // 3`); it can still be interrupted.
                crate::interrupt::check()?;
                if up {
                    let mut p = nal.to_vec();
                    p.extend_from_slice(aother);
                    let mut q = fro.clone();
                    q.extend_from_slice(bother);
                    ops.push(self.hx_unshift_b(&p, &q, i, z, x)?);
                    fro[i] = self.add_(vec![fro[i].clone(), self.one()]);
                } else {
                    ops.push(self.hx_shift_b(&fro[i], x)?);
                    fro[i] = self.sub_(&fro[i], &self.one());
                }
            }
        }
        Ok(ops)
    }
}
