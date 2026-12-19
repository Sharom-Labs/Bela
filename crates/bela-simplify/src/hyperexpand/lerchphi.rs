//! `try_lerchphi(func)` of `sympy/simplify/hyperexpand.py`: a formula in
//! terms of Lerch transcendents for a `pFq` whose parameters pair up
//! (modulo 1) with integer differences, from the partial fractions of its
//! term ratio.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node};

use super::{HyperFn, Mat};

/// `(B, C, M, z)` of a formula.
pub type Bcmz = (Vec<Expr>, Vec<Expr>, Mat, Expr);

fn not_implemented(m: &str) -> Error {
    Error::NotImplemented(m.into())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandLerchphiContext {
    /// `try_lerchphi(func)`: `None` when the parameters don't pair up.
    fn hx_try_lerchphi(&self, func: &HyperFn) -> Result<Option<Bcmz>>;
}

impl HyperexpandLerchphiContext for crate::Context {
    fn hx_try_lerchphi(&self, func: &HyperFn) -> Result<Option<Bcmz>> {
        let abuckets = self.hx_sift(&func.ap);
        let mut bbuckets = self.hx_sift(&func.bq);
        let mut paired: Vec<(Expr, Vec<Expr>, Vec<Expr>)> = vec![];
        for (key, value) in &abuckets {
            let pos = bbuckets.iter().position(|(k, _)| k == key);
            if !key.is_zero() && pos.is_none() {
                return Ok(None);
            }
            let bvalue = pos.map(|i| bbuckets.remove(i).1).unwrap_or_default();
            paired.push((key.clone(), value.clone(), bvalue));
        }
        if !bbuckets.is_empty() {
            return Ok(None);
        }
        let Some(zero) = paired.iter_mut().find(|(k, _, _)| k.is_zero()) else {
            return Ok(None);
        };
        zero.2.push(self.one());
        let t = self.dummy(Some("t"), &[], None)?;
        let rf = |x: Expr, k: &Expr| self.func_(Func::RisingFactorial, vec![x, k.clone()]);
        let mut numer = vec![];
        let mut denom = vec![];
        for (_, avalue, bvalue) in &paired {
            if avalue.len() != bvalue.len() {
                return Ok(None);
            }
            for (a, b) in avalue.iter().zip(bvalue) {
                let d = self.sub_(a, b);
                if facts(&d).positive() == Some(true) {
                    numer.push(rf(self.add_(vec![b.clone(), t.clone()]), &d));
                    denom.push(rf(b.clone(), &d));
                } else {
                    let k = self.sub_(b, a);
                    numer.push(rf(a.clone(), &k));
                    denom.push(rf(self.add_(vec![a.clone(), t.clone()]), &k));
                }
            }
        }
        let part = crate::ext::polys::polys().apart(
            self,
            &self.div_(&self.mul_(numer), &self.mul_(denom)),
            Some(&t),
            false,
        )?;
        let mut monomials: Vec<(Expr, i64)> = vec![];
        let mut terms: Vec<(Expr, Vec<(Expr, i64)>)> = vec![];
        for arg in self.make_add_args(&part) {
            let (numer, denom) = self.as_numer_denom(&arg);
            let ts = std::slice::from_ref(&t);
            if !crate::build::summation_support::has(&denom, &t) {
                let lt = crate::ext::polys::polys().polynomial_terms(self, &numer, ts)?;
                if lt.len() != 1 {
                    return Err(Error::Type("p should be monomial".into()));
                }
                let (m, a) = &lt[0];
                monomials.push((self.div_(a, &denom), m[0] as i64));
                continue;
            }
            if crate::build::summation_support::has(&numer, &t) {
                return Err(not_implemented(
                    "Need partial fraction decomposition with linear denominators",
                ));
            }
            let (mut indep, mut dep) = self.as_independent(&denom, ts, Some(false));
            if matches!(dep.node(), Node::Mul(_)) {
                return Err(Error::InvalidArgument(
                    "too many values to unpack (expected 1)".into(),
                ));
            }
            let mut n = 1i64;
            if let Node::Pow([b, e]) = dep.node() {
                n = e
                    .as_number()
                    .and_then(|v| v.as_integer()?.to_i64())
                    .ok_or_else(|| not_implemented("unrecognised form of partial fraction"))?;
                dep = b.clone();
            }
            let a = if dep == t {
                self.zero()
            } else if let Node::Add(_) = dep.node() {
                let (a, tmp) = self.as_independent(&dep, ts, Some(true));
                let b = if tmp != t {
                    self.as_independent(&tmp, ts, Some(false)).0
                } else {
                    self.one()
                };
                if dep != self.add_(vec![self.mul_(vec![b.clone(), t.clone()]), a.clone()]) {
                    return Err(not_implemented(&format!(
                        "unrecognised form {}",
                        crate::display::to_str(&dep)
                    )));
                }
                indep = self.mul_(vec![indep, self.pow_(&b, &self.int(n))]);
                self.div_(&a, &b)
            } else {
                return Err(not_implemented("unrecognised form of partial fraction"));
            };
            let entry = (self.div_(&numer, &indep), n);
            match terms.iter_mut().find(|(k, _)| *k == a) {
                Some((_, v)) => v.push(entry),
                None => terms.push((a, vec![entry])),
            }
        }
        let z = self.dummy(Some("z"), &[], None)?;
        let one = self.one();
        let lerch =
            |k: i64, a: &Expr| self.func_(Func::Lerchphi, vec![z.clone(), self.int(k), a.clone()]);
        let mut deriv: Vec<(Expr, Vec<(Expr, Expr)>)> = vec![];
        let mut coeffs: Vec<(Expr, Vec<Expr>)> = vec![];
        let push = |coeffs: &mut Vec<(Expr, Vec<Expr>)>, k: Expr, v: Expr| match coeffs
            .iter_mut()
            .find(|(b, _)| *b == k)
        {
            Some((_, l)) => l.push(v),
            None => coeffs.push((k, vec![v])),
        };
        monomials.sort_by_key(|m| m.1);
        let mut mon = vec![self.div_(&one, &self.sub_(&one, &z))];
        if let Some(top) = monomials.last().map(|m| m.1) {
            for k in 0..top.max(0) as usize {
                let d = self.mul_(vec![z.clone(), self.diff1(&mon[k], &z)?]);
                mon.push(d);
            }
        }
        for (a, n) in &monomials {
            push(
                &mut coeffs,
                one.clone(),
                self.mul_(vec![a.clone(), mon[*n as usize].clone()]),
            );
        }
        let set =
            |deriv: &mut Vec<(Expr, Vec<(Expr, Expr)>)>, k: Expr, v: Vec<(Expr, Expr)>| match deriv
                .iter_mut()
                .find(|(b, _)| *b == k)
            {
                Some((_, l)) => *l = v,
                None => deriv.push((k, v)),
            };
        for (a, l) in &mut terms {
            for (c, k) in l.iter() {
                push(&mut coeffs, lerch(*k, a), c.clone());
            }
            l.sort_by_key(|e| e.1);
            let top = l.last().expect("nonempty").1;
            for k in 2..=top {
                set(
                    &mut deriv,
                    lerch(k, a),
                    vec![(self.neg_(a), lerch(k, a)), (one.clone(), lerch(k - 1, a))],
                );
            }
            set(
                &mut deriv,
                lerch(1, a),
                vec![
                    (self.neg_(a), lerch(1, a)),
                    (self.div_(&one, &self.sub_(&one, &z)), one.clone()),
                ],
            );
        }
        let mut trans: Vec<Expr> = vec![one.clone()];
        for (b, _) in &deriv {
            if !trans.contains(b) {
                trans.push(b.clone());
            }
        }
        let index = |b: &Expr| -> Result<usize> {
            trans
                .iter()
                .position(|x| x == b)
                .ok_or_else(|| Error::Key(crate::display::to_str(b)))
        };
        let basis = trans
            .iter()
            .map(|b| self.expand_func(b, true))
            .collect::<Result<Vec<_>>>()?;
        let mut c = vec![self.zero(); trans.len()];
        for (b, l) in coeffs {
            c[index(&b)?] = self.add_(l);
        }
        let mut m: Mat = vec![vec![self.zero(); trans.len()]; trans.len()];
        for (b, l) in &deriv {
            for (coef, b2) in l {
                m[index(b)?][index(b2)?] = coef.clone();
            }
        }
        Ok(Some((basis, c, m, z)))
    }
}
