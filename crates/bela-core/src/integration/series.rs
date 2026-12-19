//! `Integral._eval_nseries` and `Integral._eval_as_leading_term`: the
//! integrand expanded, then integrated term by term.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};

use super::{IntegralHints, is_integral};

impl Context {
    /// `integrate(f, *limits)` (`deep=False`).
    pub fn integrate_limits(&self, f: &Expr, limits: &[Expr]) -> Result<Expr> {
        let i = self.integral_(f, limits.to_vec())?;
        if is_integral(&i) {
            let hints = IntegralHints {
                deep: false,
                ..Default::default()
            };
            super::doit(self, &i, &hints)
        } else {
            Ok(i)
        }
    }

    /// `Integral._eval_nseries(x, n, logx, cdir)`.
    pub fn integral_eval_nseries(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Option<&Expr>,
    ) -> Result<Expr> {
        let limits = &e.args()[1..];
        let symb = limits
            .iter()
            .find(|l| l.args()[1..].contains(x))
            .map_or_else(|| x.clone(), |l| l.args()[0].clone());
        let s = self.nser(&e.args()[0], &symb, n, logx, &self.zero())?;
        let (orders, terms): (Vec<Expr>, Vec<Expr>) =
            self.make_add_args(&s).into_iter().partition(|t| {
                crate::traverse::has_node(t, |n| {
                    matches!(n.node(), Node::Compound(Compound::Order, _))
                })
            });
        let terms = self.add_(terms);
        let mut order = vec![];
        for o in orders {
            order.push(self.subs_(&o, &symb, x)?);
        }
        let i = self.integrate_limits(&terms, limits)?;
        Ok(self.add_(vec![i, self.mul_(vec![self.add_(order), x.clone()])]))
    }

    /// `Integral._eval_as_leading_term(x, logx, cdir)`.
    pub fn integral_eval_as_leading_term(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        let mut it = self.lseries(&e.args()[0], Some(x), &self.zero(), "+", None, &self.zero())?;
        let mut lead = self.zero();
        for _ in 0..64 {
            match it.next_term()? {
                Some(t) => {
                    lead = t;
                    if !lead.is_zero() {
                        break;
                    }
                }
                None => break,
            }
        }
        if lead.is_zero() {
            return Err(Error::NotImplemented(
                "Integral leading term: no nonzero term found".into(),
            ));
        }
        self.integrate_limits(&lead, &e.args()[1..])
    }
}
