//! Error propagation (`sympy/stats/error_prop.py`): `variance_prop`, the
//! variance of an expression from the variances of its symbols.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{StatsClass, is_random};
use crate::build::simplify_settings::SimplifyOpts;
use crate::error::Result;
use crate::expr::{Expr, Func, Node};
use crate::order::sympy_args;

/// `_arg0_or_var(var)`: a `Variance`'s argument.
fn arg0_or_var(v: &Expr) -> Expr {
    v.args().first().cloned().unwrap_or_else(|| v.clone())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ErrorPropContext {
    /// `variance_prop(expr, consts, include_covar)`.
    fn variance_prop(&self, expr: &Expr, consts: &[Expr], include_covar: bool) -> Result<Expr>;
}

impl ErrorPropContext for crate::Context {
    fn variance_prop(&self, expr: &Expr, consts: &[Expr], include_covar: bool) -> Result<Expr> {
        let args = sympy_args(expr);
        if args.is_empty() {
            if consts.contains(expr) {
                return Ok(self.zero());
            }
            if is_random(expr) {
                return self.variance_node(expr, None);
            }
            if matches!(expr.node(), Node::Symbol(_)) {
                let rv = self.stats_new(StatsClass::RandomSymbol, vec![expr.clone()])?;
                return self.variance_node(&rv, None);
            }
            return Ok(self.zero());
        }
        let var_args = args
            .iter()
            .map(|a| self.variance_prop(a, consts, include_covar))
            .collect::<Result<Vec<_>>>()?;
        let simplify = |e: &Expr| self.simplify(e, SimplifyOpts::default());
        let pairs = |n: usize| -> Vec<(usize, usize)> {
            (0..n)
                .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
                .collect()
        };
        let covar = |i: usize, j: usize| -> Result<Expr> {
            let c =
                self.covariance_node(&arg0_or_var(&var_args[i]), &arg0_or_var(&var_args[j]), None)?;
            self.stats_expand(&c)
        };
        Ok(match expr.node() {
            Node::Add(_) => {
                let mut e = self.add(var_args.clone())?;
                if include_covar {
                    let mut terms = vec![];
                    for (i, j) in pairs(var_args.len()) {
                        terms.push(self.mul([self.int(2), covar(i, j)?])?);
                    }
                    e = self.add([e, self.add(terms)?])?;
                }
                e
            }
            Node::Mul(_) => {
                let terms = args
                    .iter()
                    .zip(&var_args)
                    .map(|(a, v)| self.div(v, &self.pow(a, &self.int(2))?))
                    .collect::<Result<Vec<_>>>()?;
                let mut e =
                    simplify(&self.mul([self.pow(expr, &self.int(2))?, self.add(terms)?])?)?;
                if include_covar {
                    let mut terms = vec![];
                    for (i, j) in pairs(args.len()) {
                        let num = self.mul([self.int(2), covar(i, j)?])?;
                        terms.push(self.div(&num, &self.mul([args[i].clone(), args[j].clone()])?)?);
                    }
                    e = self.add([e, self.add(terms)?])?;
                }
                e
            }
            Node::Pow([_, b]) => {
                let r = self.div(&self.mul([expr.clone(), b.clone()])?, &args[0])?;
                simplify(&self.mul([var_args[0].clone(), self.pow(&r, &self.int(2))?])?)?
            }
            Node::Func(Func::Exp, _) => {
                simplify(&self.mul([var_args[0].clone(), self.pow(expr, &self.int(2))?])?)?
            }
            _ => self.variance_node(expr, None)?,
        })
    }
}
