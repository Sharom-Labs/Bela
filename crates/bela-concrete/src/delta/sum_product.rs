//! `deltaproduct` and `deltasummation` of `sympy/concrete/delta.py`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::has_delta;
use crate::assume::Fact;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};
use crate::ext::solve::{SolveFlags, SolveOutput};
use crate::order::{sort_key, sympy_args};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DeltaSumProductContext {
    /// `deltaproduct(f, (x, a, b))`. `int_limits` says that `a` and `b`
    /// are Python ints, for which SymPy multiplies out the sum over the
    /// position of the delta instead of summing it symbolically.
    fn deltaproduct(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
        int_limits: bool,
    ) -> Result<Expr>;
    /// `deltasummation(f, (x, a, b), no_piecewise)`.
    fn deltasummation(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
        no_piecewise: bool,
    ) -> Result<Expr>;
}

impl DeltaSumProductContext for crate::Context {
    fn deltaproduct(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
        int_limits: bool,
    ) -> Result<Expr> {
        if self.delta_true(Compound::StrictLessThan, &self.sub_(b, a)) {
            return Ok(self.one());
        }
        if !has_delta(f) {
            return self.delta_plain_product(f, x, a, b);
        }
        if let Node::Add(_) = f.node() {
            // the term of the sum with a simple delta
            let mut args = sympy_args(f);
            args.sort_by_cached_key(sort_key);
            let mut delta = None;
            let mut terms = vec![];
            for arg in args {
                if delta.is_none() && self.has_simple_delta(&arg, x)? {
                    delta = Some(arg);
                } else {
                    terms.push(arg);
                }
            }
            // No term has a simple delta in `x`: SymPy rebuilds the same sum
            // and recurses until RecursionError (SymPy bug 23,
            // docs/known-differences-index.md); its deltas do not split the product, which
            // is the plain product.
            let Some(delta) = delta else {
                return self.delta_plain_product(f, x, a, b);
            };
            let newexpr = self.add_(terms);
            let one = self.one();
            let first = self.deltaproduct(&newexpr, x, a, b, int_limits)?;
            let result = if int_limits {
                let (Some(lo), Some(hi)) = (
                    a.as_number().and_then(|n| n.as_integer()?.to_i64()),
                    b.as_number().and_then(|n| n.as_integer()?.to_i64()),
                ) else {
                    unreachable!("int limits")
                };
                let mut sum = vec![first];
                for ik in lo..=hi {
                    let ike = self.int(ik);
                    let left = self.deltaproduct(&newexpr, x, a, &self.int(ik - 1), true)?;
                    let right = self.deltaproduct(&newexpr, x, &self.int(ik + 1), b, true)?;
                    sum.push(self.mul_(vec![left, self.subs_(&delta, x, &ike)?, right]));
                }
                self.add_(sum)
            } else {
                let k = self.dummy(Some("kprime"), &[(Fact::Integer, true)], None)?;
                let left = self.deltaproduct(&newexpr, x, a, &self.sub_(&k, &one), false)?;
                let right = self.deltaproduct(
                    &newexpr,
                    x,
                    &self.add_(vec![k.clone(), one.clone()]),
                    b,
                    false,
                )?;
                let term = self.mul_(vec![left, self.subs_(&delta, x, &k)?, right]);
                let no_piecewise = self.has_simple_delta(&newexpr, x)?;
                let s = self.deltasummation(&term, &k, a, b, no_piecewise)?;
                self.add_(vec![first, s])
            };
            return self.remove_multiple_delta(&result);
        }
        let (delta, _) = self.extract_delta(f, x)?;
        if delta.is_none() {
            let g = self.expand_delta(f, x)?;
            if *f != g {
                let p = self.deltaproduct(&g, x, a, b, int_limits)?;
                return self.factor(&p, &[]);
            }
            return self.delta_plain_product(f, x, a, b);
        }
        let at_a = self.subs_(f, x, a)?;
        let first = self.mul_(vec![at_a, self.kronecker_delta(b, a, None)?]);
        let empty = self.kronecker_delta(b, &self.sub_(a, &self.one()), None)?;
        Ok(self.add_(vec![
            self.remove_multiple_delta(&first)?,
            self.simplify_delta(&empty)?,
        ]))
    }
    fn deltasummation(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
        no_piecewise: bool,
    ) -> Result<Expr> {
        if self.delta_true(Compound::StrictLessThan, &self.sub_(b, a)) {
            return Ok(self.zero());
        }
        if !has_delta(f) {
            return self.summation1(f, x, a, b);
        }
        let g = self.expand_delta(f, x)?;
        if let Node::Add(_) = g.node() {
            let terms = sympy_args(&g)
                .iter()
                .map(|h| self.deltasummation(h, x, a, b, no_piecewise))
                .collect::<Result<Vec<_>>>()?;
            return self.piecewise_fold(&self.add_(terms), Some(true));
        }
        // try to extract a simple KroneckerDelta term
        let (delta, expr) = self.extract_delta(&g, x)?;
        let Some(delta) = delta else {
            return self.summation1(f, x, a, b);
        };
        let mut no_piecewise = no_piecewise;
        if let Some(range) = delta.args().get(2) {
            let (dinf, dsup) = (&range.args()[0], &range.args()[1]);
            if self.delta_true(Compound::LessThan, &self.sub_(a, dinf))
                && self.delta_true(Compound::GreaterThan, &self.sub_(b, dsup))
            {
                no_piecewise = true;
            }
        }
        let eq = self.sub_(&delta.args()[0], &delta.args()[1]);
        let solns = match crate::ext::solve::solve(
            self,
            vec![eq],
            true,
            vec![x.clone()],
            false,
            SolveFlags::default(),
        ) {
            Ok(SolveOutput::Exprs(v)) => v,
            Ok(_) => vec![],
            // The sum stays where it isn't known which term is not 0.
            Err(Error::NotImplemented(_)) => return self.sum1(f, x, a, b),
            Err(error) => return Err(error),
        };
        match solns.len() {
            0 => return Ok(self.zero()),
            1 => {}
            _ => return self.sum1(f, x, a, b),
        }
        let value = &solns[0];
        let term = self.subs_(&expr, x, value)?;
        if no_piecewise {
            return Ok(term);
        }
        let interval = self.interval(a, b, false, false)?;
        let cond = self.set_as_relational(&interval, value)?;
        self.piecewise_new(vec![(term, cond), (self.zero(), self.boolean(true))], true)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DeltaSumProductContextInternal {
    /// Whether `rel(lhs, 0)` evaluates to `True`.
    fn delta_true(&self, rel: Compound, lhs: &Expr) -> bool;
    /// `product(f, (x, a, b))`: `Product(f, (x, a, b)).doit(deep=False)`.
    fn delta_plain_product(&self, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Expr>;
    /// The `KroneckerDelta` step of `eval_sum`: the summand with its `Sum`s
    /// factored, and the sum when it has a simple delta in `x`.
    fn eval_sum_delta(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<(Expr, Option<Expr>)>;
    /// The `KroneckerDelta` step of `Product._eval_product`.
    fn eval_product_delta(&self, term: &Expr, k: &Expr, a: &Expr, n: &Expr)
    -> Result<Option<Expr>>;
}

impl DeltaSumProductContextInternal for crate::Context {
    fn delta_true(&self, rel: Compound, lhs: &Expr) -> bool {
        matches!(
            self.relational(rel, lhs, &self.zero())
                .map(|r| r.node().clone()),
            Ok(Node::Special(Special::True))
        )
    }
    fn delta_plain_product(&self, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Expr> {
        let p = self.product1(f, x, a, b)?;
        if crate::build::concrete::is_product(&p) {
            self.product_doit(&p, false)
        } else {
            Ok(p)
        }
    }
    fn eval_sum_delta(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<(Expr, Option<Expr>)> {
        if !has_delta(f) {
            return Ok((f.clone(), None));
        }
        let f = self.replace_bottom_up(f, &mut |n| {
            Ok(match n.node() {
                Node::Compound(Compound::Sum, _) => Some(self.factor(n, &[])?),
                _ => None,
            })
        })?;
        if self.has_simple_delta(&f, x)? {
            let r = self.deltasummation(&f, x, a, b, false)?;
            return Ok((f, Some(r)));
        }
        Ok((f, None))
    }
    fn eval_product_delta(
        &self,
        term: &Expr,
        k: &Expr,
        a: &Expr,
        n: &Expr,
    ) -> Result<Option<Expr>> {
        if has_delta(term) && self.has_simple_delta(term, k)? {
            return self.deltaproduct(term, k, a, n, false).map(Some);
        }
        Ok(None)
    }
}
