//! `expand(e, diracdelta=True, wrt=x)`: `DiracDelta._eval_expand_diracdelta`
//! (`sympy/functions/special/delta_functions.py`) applied through the tree
//! as `Expr._expand_hint` does.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node};
use crate::order::sympy_args;

/// `DiracDelta(a, k).args`: `(a,)` for `k = 0`, as SymPy stores it.
pub fn delta_args(e: &Expr) -> Vec<Expr> {
    let a = e.args();
    if a.len() > 1 && !a[1].is_zero() {
        a.to_vec()
    } else {
        vec![a[0].clone()]
    }
}

impl Context {
    /// `Expr._expand_hint(e, '_eval_expand_diracdelta', deep, wrt=wrt)`:
    /// the expanded expression.
    pub fn expand_diracdelta_hint(&self, e: &Expr, wrt: Option<&Expr>, deep: bool) -> Result<Expr> {
        self.check(e)?;
        Ok(self.expand_diracdelta_(e, wrt, deep)?.0)
    }

    fn expand_diracdelta_(&self, e: &Expr, wrt: Option<&Expr>, deep: bool) -> Result<(Expr, bool)> {
        let mut e = e.clone();
        let mut hit = false;
        let args = sympy_args(&e);
        if deep && !args.is_empty() {
            let mut sargs = Vec::with_capacity(args.len());
            for a in &args {
                let (a, h) = self.expand_diracdelta_(a, wrt, true)?;
                hit |= h;
                sargs.push(a);
            }
            if hit {
                e = self.rebuild(e.node(), sargs)?;
            }
        }
        if let Node::Func(Func::DiracDelta, _) = e.node() {
            let new = self.diracdelta_expand_node(&e, wrt)?;
            if new != e {
                return Ok((new, true));
            }
        }
        Ok((e, hit))
    }

    /// `DiracDelta._eval_expand_diracdelta(wrt=wrt)`, without `wrt` the
    /// one free symbol of the delta.
    fn diracdelta_expand_node(&self, e: &Expr, wrt: Option<&Expr>) -> Result<Expr> {
        let wrt = match wrt {
            Some(w) => w.clone(),
            None => {
                let free = self.free_symbols(e);
                if free.len() != 1 {
                    return Err(Error::Type(crate::error_text::filldedent(
                        "When there is more than 1 free symbol or variable in the expression, the 'wrt' keyword is required as a hint to expand when using the DiracDelta hint.",
                    )));
                }
                free.iter().next().unwrap().clone()
            }
        };
        self.delta_expand_rule(e, &wrt)
    }

    pub fn delta_expand_rule(&self, d: &Expr, x: &Expr) -> Result<Expr> {
        match crate::ext::special_functions::get() {
            Some(rules) => rules.expand_delta(self, d, x),
            None => Err(crate::ext::required::missing(
                "bela-special",
                "DiracDelta expansion",
            )),
        }
    }
}
