//! `Piecewise._eval_rewrite_as_KroneckerDelta`
//! (`sympy/functions/elementary/piecewise.py`): a `Piecewise` of
//! equalities and their combinations as a sum of `KroneckerDelta`s.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).

use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

impl Context {
    /// `rewrite(cond)` of `_eval_rewrite_as_KroneckerDelta`: `None` for an
    /// unrecognized condition.
    fn cond_as_kronecker(&self, cond: &Expr) -> Option<Expr> {
        let one = self.one();
        let Node::Compound(k, a) = cond.node() else {
            return None;
        };
        let kd = || self.func_(Func::KroneckerDelta, vec![a[0].clone(), a[1].clone()]);
        // rules: (b1, b2) of And, Or and Not
        let (b1, b2) = match k {
            Compound::Equality => return Some(kd()),
            Compound::Unequality => return Some(self.sub_(&one, &kd())),
            Compound::And => (false, false),
            Compound::Or => (true, true),
            Compound::Not => (true, false),
            _ => return None,
        };
        let mut factors = Vec::with_capacity(a.len());
        for c in a.iter() {
            let r = self.cond_as_kronecker(c)?;
            factors.push(if b1 { self.sub_(&one, &r) } else { r });
        }
        let k = self.mul_(factors);
        Some(if b2 { self.sub_(&one, &k) } else { k })
    }

    /// `Piecewise(*args)._eval_rewrite_as_KroneckerDelta()`, `args` the
    /// (rewritten) pairs; `None` when a condition isn't an equality, an
    /// inequality, their `And`, `Or` or `Not`, or `True`.
    pub(super) fn piecewise_as_kronecker(&self, args: &[Expr]) -> Result<Option<Expr>> {
        let mut conditions = vec![];
        let mut true_value = None;
        for p in args {
            let (value, cond) = (&p.args()[0], &p.args()[1]);
            match cond.node() {
                Node::Compound(
                    Compound::And
                    | Compound::Or
                    | Compound::Not
                    | Compound::Equality
                    | Compound::Unequality,
                    _,
                ) => conditions.push((value.clone(), cond.clone())),
                Node::Special(Special::True) => {
                    if true_value.is_none() {
                        true_value = Some(value.clone());
                    }
                }
                _ => return Ok(None),
            }
        }
        let Some(mut result) = true_value else {
            return Ok(None);
        };
        let one = self.one();
        for (value, cond) in conditions.iter().rev() {
            let Some(k) = self.cond_as_kronecker(cond) else {
                return Ok(None);
            };
            // k * value + (1 - k) * result
            let t = self.mul_(vec![k.clone(), value.clone()]);
            let u = self.mul_(vec![self.sub_(&one, &k), result]);
            result = self.add_(vec![t, u]);
        }
        Ok(Some(result))
    }
}
