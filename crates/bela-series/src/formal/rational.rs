//! The rational algorithm of formal power series (`rational_algorithm`)
//! and `rational_independent`.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::{has, special_illegal};
use crate::build::predicates::ExprKind;
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node};
use crate::rewrite::Target;

fn post_order_has_rootsum(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Compound(Compound::RootSum, _)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FormalRationalContext {
    /// `rational_algorithm(f, x, k, order, full)`: the coefficient formula
    /// in `k`, the independent terms and the index the formula holds from,
    /// for a function whose derivative of order up to `order` is rational.
    fn fps_rational_algorithm(
        &self,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        order: usize,
        full: bool,
    ) -> Result<Option<(Expr, Expr, Expr)>>;
    /// `rational_independent(terms, x)`: the terms grouped by their
    /// dependence on `x` up to a rational function of `x`.
    fn fps_rational_independent(&self, terms: &[Expr], x: &Expr) -> Result<Vec<Expr>>;
}

impl FormalRationalContext for crate::Context {
    fn fps_rational_algorithm(
        &self,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        order: usize,
        full: bool,
    ) -> Result<Option<(Expr, Expr, Expr)>> {
        let mut diff = f.clone();
        let mut ds: Vec<Expr> = vec![];
        for i in 0..=order {
            if i > 0 {
                diff = self.diff1(&diff, x)?;
            }
            if self.is_expr_kind(&diff, std::slice::from_ref(x), ExprKind::RationalFunction)
                != Some(true)
            {
                ds.push(diff.clone());
                continue;
            }
            let (mut coeff, mut sep) = (self.zero(), self.zero());
            let mut terms = self.apart(&diff, Some(x), full)?;
            if post_order_has_rootsum(&terms) {
                terms = self.doit(&terms)?;
            }
            for t in self.make_add_args(&terms) {
                let (mut num, den) = self.as_numer_denom(&t);
                if !has(&den, x) {
                    sep = self.add_(vec![sep, t.clone()]);
                    continue;
                }
                let mut den = den;
                if matches!(den.node(), Node::Mul(_)) {
                    let (ind0, ind1) = self.as_independent(&den, std::slice::from_ref(x), None);
                    den = ind1;
                    num = self.div_(&num, &ind0);
                }
                let (den, j) = self.as_base_exp(&den);
                let (mut a, xterm) = super::coeff_add_deps(self, &den, x);
                if !crate::truthy(&a) {
                    sep = self.add_(vec![sep, t.clone()]);
                    continue;
                }
                // Only a power of a linear factor has the binomial series. The
                // terms come from `apart`, which leaves an irreducible factor.
                let xc = self.expr_coeff(&xterm[0], x);
                if xterm.len() != 1
                    || has(&xc, x)
                    || xterm[0] != self.mul_(vec![xc.clone(), x.clone()])
                {
                    return Ok(None);
                }
                a = self.div_(&a, &self.neg_(&xc));
                num = self.div_(&num, &self.pow_(&xc, &j));
                let jk = self.add_(vec![j.clone(), k.clone()]);
                let binom = self.func_(
                    Func::Binomial,
                    vec![self.add_(vec![jk.clone(), self.int(-1)]), k.clone()],
                );
                let binom = self.rewrite(&binom, Target::Factorial)?;
                let sign = self.pow_(&self.int(-1), &j);
                let ak = self.div_(
                    &self.mul_(vec![self.mul_(vec![sign, num]), binom]),
                    &self.pow_(&a, &jk),
                );
                coeff = self.add_(vec![coeff, ak]);
            }
            if crate::assume::ask(&coeff, crate::assume::Fact::Zero) == Some(true) {
                return Ok(None);
            }
            if has(&coeff, x) || special_illegal(&coeff) {
                return Ok(None);
            }
            for j in 0..i {
                let d = self.add_(vec![k.clone(), self.int(j as i64 + 1)]);
                coeff = self.div_(&coeff, &d);
                sep = self.integrate_x(&sep, x)?;
                let prev = ds.pop().expect("one derivative per order");
                let c = self.limit(&self.sub_(&prev, &sep), x, &self.zero(), "+")?;
                sep = self.add_(vec![sep, c]);
            }
            let coeff = self.subs(&coeff, k, &self.sub_(k, &self.int(i as i64)))?;
            return Ok(Some((coeff, sep, self.int(i as i64))));
        }
        Ok(None)
    }
    fn fps_rational_independent(&self, terms: &[Expr], x: &Expr) -> Result<Vec<Expr>> {
        let Some(first) = terms.first() else {
            return Ok(vec![]);
        };
        let xs = std::slice::from_ref(x);
        let mut ind = vec![first.clone()];
        for t in &terms[1..] {
            let n = self.as_independent(t, xs, None).1;
            let mut placed = false;
            for slot in ind.iter_mut() {
                let d = self.as_independent(slot, xs, None).1;
                let q = self.cancel(&self.div_(&n, &d), &[])?;
                if self.is_expr_kind(&q, xs, ExprKind::RationalFunction) == Some(true) {
                    *slot = self.add_(vec![slot.clone(), t.clone()]);
                    placed = true;
                    break;
                }
            }
            if !placed {
                ind.push(t.clone());
            }
        }
        Ok(ind)
    }
}
