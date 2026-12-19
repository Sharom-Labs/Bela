//! `Formula` and `FormulaCollection.lookup_origin` of
//! `sympy/simplify/hyperexpand.py`: a formula's basis, the
//! instantiations of its symbols, and the nearest suitable origin.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;

use crate::error::{Error, Result};
use crate::expr::Func;
use crate::expr::{Expr, Node, Special};
use crate::number::Number;
use crate::traverse::post_order;

use super::{Coll, Formula, HyperFn, Mat, Rep, product};
use crate::build::summation_support::unsupported;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandLookupContext {
    /// `Formula._compute_basis(closed_form)`.
    fn hx_basis(
        &self,
        func: &HyperFn,
        z: &Expr,
        closed: &Expr,
    ) -> Result<(Vec<Expr>, Vec<Expr>, Mat)>;
    /// `Formula.find_instantiations(func)`.
    fn hx_instantiations(&self, f: &Formula, func: &HyperFn) -> Result<Vec<Vec<(Expr, Expr)>>>;
    /// `FormulaCollection.lookup_origin(func)`: the formula and its
    /// function, `Ok(None)` when there is none.
    fn hx_lookup(
        &self,
        coll: &Coll,
        func: &HyperFn,
    ) -> Result<Option<(HyperFn, Vec<Expr>, Vec<Expr>, Mat)>>;
}

impl HyperexpandLookupContext for crate::Context {
    fn hx_basis(
        &self,
        func: &HyperFn,
        z: &Expr,
        closed: &Expr,
    ) -> Result<(Vec<Expr>, Vec<Expr>, Mat)> {
        let x = self.dummy(Some("x"), &[], None)?;
        let one = self.one();
        let mut af = Vec::new();
        for a in &func.ap {
            af.push(self.add_(vec![x.clone(), a.clone()]));
        }
        let mut bf = Vec::new();
        for b in &func.bq {
            bf.push(self.sub_(&self.add_(vec![x.clone(), b.clone()]), &one));
        }
        let expr = self.sub_(
            &self.mul_(vec![x.clone(), self.mul_(bf)]),
            &self.mul_(vec![z.clone(), self.mul_(af)]),
        );
        let all = crate::ext::polys::polys().all_coeffs(self, &expr, std::slice::from_ref(&x))?;
        let n = all.len() - 2;
        let mut b = vec![closed.clone()];
        for _ in 0..n {
            let last = b.last().expect("nonempty").clone();
            b.push(self.mul_(vec![z.clone(), self.diff1(&last, z)?]));
        }
        let mut c = vec![one.clone()];
        c.extend(std::iter::repeat_n(self.zero(), n));
        let mut m: Mat = vec![vec![self.zero(); n + 1]; n + 1];
        for i in 0..n {
            m[i][i + 1] = one.clone();
        }
        let mut l: Vec<Expr> = all[1..].to_vec();
        l.reverse();
        for (j, lj) in l.iter().enumerate() {
            m[n][j] = self.div_(&self.neg_(lj), &all[0]);
        }
        Ok((b, c, m))
    }
    fn hx_instantiations(&self, f: &Formula, func: &HyperFn) -> Result<Vec<Vec<(Expr, Expr)>>> {
        let (ap, bq) = (&func.ap, &func.bq);
        let mut symbol_values: Vec<&Vec<Expr>> = Vec::new();
        for s in &f.symbols {
            if f.func.ap.contains(s) {
                symbol_values.push(ap);
            } else if f.func.bq.contains(s) {
                symbol_values.push(bq);
            } else {
                return Err(Error::InvalidArgument(format!(
                    "At least one of the parameters of the formula must be equal to {s}"
                )));
            }
        }
        let base_repl = product(&symbol_values);
        let abuckets = self.hx_sift(ap);
        let bbuckets = self.hx_sift(bq);
        let mut critical: Vec<Vec<Expr>> = vec![vec![self.zero()]; f.symbols.len()];
        let mut result = Vec::new();
        let n_ = self.dummy(None, &[], None)?;
        for vals in base_repl {
            let repl: Vec<(Expr, Expr)> = f.symbols.iter().cloned().zip(vals).collect();
            let map: crate::hash::ExprMap<Expr> = repl.iter().cloned().collect();
            let key = |x: &Expr| self.hx_mod1(&self.xreplace_one(x, &map));
            let symb_a = self.hx_sift_by(&f.func.ap, key);
            let symb_b = self.hx_sift_by(&f.func.bq, key);
            for (bucket, obucket) in [(&abuckets, &symb_a), (&bbuckets, &symb_b)] {
                for m in Self::hx_key_union(bucket, obucket) {
                    let bm = Self::hx_bucket(bucket, &m);
                    let om = Self::hx_bucket(obucket, &m);
                    if bm.is_empty() || om.is_empty() || bm.len() != om.len() {
                        break;
                    }
                    for (si, s) in f.symbols.iter().enumerate() {
                        let v = &repl[si].1;
                        if !self.free_symbols(v).is_empty() {
                            continue;
                        }
                        let exprs: Vec<&Expr> = om
                            .iter()
                            .filter(|e| post_order(std::slice::from_ref(e)).contains(s))
                            .collect();
                        let mut map0 = map.clone();
                        map0.insert(s.clone(), self.add_(vec![v.clone(), n_.clone()]));
                        for e in exprs {
                            for target in &bm {
                                let eq = self.sub_(&self.xreplace_one(e, &map0), target);
                                let cs = self.hx_coeffs(&eq, &n_)?;
                                if cs.len() != 2 {
                                    return Err(unsupported("find_instantiations"));
                                }
                                let n0 = self.div_(&self.neg_(&cs[0]), &cs[1]);
                                if !self.free_symbols(&n0).is_empty() {
                                    return Err(Error::InvalidArgument(
                                        "Value should not be true".into(),
                                    ));
                                }
                                critical[si].push(n0);
                            }
                        }
                    }
                }
            }
            // The `for ... else` always runs: every symbol's critical range.
            let mut values: Vec<Vec<Expr>> = Vec::new();
            for (si, _) in f.symbols.iter().enumerate() {
                let a0 = &repl[si].1;
                let mut lo = critical[si][0].clone();
                let mut hi = critical[si][0].clone();
                for v in &critical[si][1..] {
                    if self.hx_lt(v, &lo)? {
                        lo = v.clone();
                    }
                    if self.hx_lt(&hi, v)? {
                        hi = v.clone();
                    }
                }
                let lo = self.func_(Func::Floor, vec![lo]);
                let hi = self.func_(Func::Ceiling, vec![hi]);
                let (Some(Number::Integer(l)), Some(Number::Integer(h))) =
                    (lo.as_number(), hi.as_number())
                else {
                    return Err(unsupported("find_instantiations bounds"));
                };
                let (l, h) = (l.to_i64().unwrap_or(0), h.to_i64().unwrap_or(0));
                values.push(
                    (l..=h)
                        .map(|k| self.add_(vec![a0.clone(), self.int(k)]))
                        .collect(),
                );
            }
            let refs: Vec<&Vec<Expr>> = values.iter().collect();
            for l in product(&refs) {
                result.push(f.symbols.iter().cloned().zip(l).collect());
            }
        }
        Ok(result)
    }
    fn hx_lookup(
        &self,
        coll: &Coll,
        func: &HyperFn,
    ) -> Result<Option<(HyperFn, Vec<Expr>, Vec<Expr>, Mat)>> {
        let inv = self.hx_invariants(func);
        let sizes = (func.ap.len(), func.bq.len());
        // concrete formulas: the last one with these invariants
        let mut concrete: Option<&Formula> = None;
        let mut any_symbolic = false;
        for f in &coll.formulas {
            if (f.func.ap.len(), f.func.bq.len()) != sizes {
                continue;
            }
            if f.symbols.is_empty() {
                if self.hx_invariants(&f.func) == inv {
                    concrete = Some(f);
                }
            } else {
                any_symbolic = true;
            }
        }
        if let Some(f) = concrete {
            let Some((b, c, m)) = f.bcm.clone() else {
                return Err(unsupported("hyperexpand with a non-elementary formula"));
            };
            return Ok(Some((f.func.clone(), b, c, m)));
        }
        if !any_symbolic {
            return Ok(None);
        }
        let mut possible: Vec<(Expr, Vec<(Expr, Expr)>, &Formula, HyperFn)> = Vec::new();
        for f in &coll.formulas {
            if (f.func.ap.len(), f.func.bq.len()) != sizes || f.symbols.is_empty() {
                continue;
            }
            for repl in self.hx_instantiations(f, func)? {
                let map: crate::hash::ExprMap<Expr> = repl.iter().cloned().collect();
                let func2 = self.hx_fn(
                    f.func
                        .ap
                        .iter()
                        .map(|x| self.xreplace_one(x, &map))
                        .collect(),
                    f.func
                        .bq
                        .iter()
                        .map(|x| self.xreplace_one(x, &map))
                        .collect(),
                );
                if !self.hx_suitable(&func2) {
                    continue;
                }
                let Some(diff) = self.hx_difficulty(&func2, func)? else {
                    continue;
                };
                possible.push((diff, repl, f, func2));
            }
        }
        // stable sort by difficulty
        let mut err = None;
        possible.sort_by(|x, y| {
            if x.0 == y.0 {
                return Ordering::Equal;
            }
            match self.hx_lt(&x.0, &y.0) {
                Ok(true) => Ordering::Less,
                Ok(false) => Ordering::Greater,
                Err(e) => {
                    err.get_or_insert(e);
                    Ordering::Equal
                }
            }
        });
        if let Some(e) = err {
            return Err(e);
        }
        for (_, repl, f, func2) in possible {
            let Some((b, c, m)) = &f.bcm else {
                return Err(unsupported("hyperexpand with a non-elementary formula"));
            };
            let sub = |e: &Expr| -> Result<Expr> {
                let mut e = e.clone();
                for (k, v) in &repl {
                    e = self.subs_(&e, k, v)?;
                }
                Ok(e)
            };
            let b2 = b.iter().map(sub).collect::<Result<Vec<_>>>()?;
            let c2 = c.iter().map(sub).collect::<Result<Vec<_>>>()?;
            let m2 = m
                .iter()
                .map(|r| r.iter().map(sub).collect::<Result<Vec<_>>>())
                .collect::<Result<Vec<_>>>()?;
            let bad = |e: &Expr| {
                post_order(std::slice::from_ref(e)).iter().any(|n| {
                    matches!(
                        n.node(),
                        Node::Special(
                            Special::NaN
                                | Special::Infinity
                                | Special::NegativeInfinity
                                | Special::ComplexInfinity
                        )
                    )
                })
            };
            if !(b2.iter().any(bad) || c2.iter().any(bad) || m2.iter().flatten().any(bad)) {
                return Ok(Some((func2, b2, c2, m2)));
            }
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandLookupContextInternal {
    fn hx_rep(&self, r: Rep, args: Vec<Expr>) -> Result<Expr>;
}

impl HyperexpandLookupContextInternal for crate::Context {
    fn hx_rep(&self, r: Rep, args: Vec<Expr>) -> Result<Expr> {
        Ok(self.apply_(&r.head()?, args))
    }
}
