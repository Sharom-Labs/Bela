//! `piecewise_simplify` from `sympy/functions/elementary/piecewise.py`
//! (`piecewise_simplify_arguments`, `_piecewise_simplify_eq_and`,
//! `_piecewise_simplify_equal_to_next_segment`).
//!
//! The interval-based path for conditions in a single symbol is
//! `pw_simplify_intervals` (`build/pwintervals.rs`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::simplify::SimplifyOpts;
use crate::Result;
use crate::error::Error;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::order::{ordered, sympy_args};
use crate::traverse::post_order;

fn is_eq(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Equality, _))
}

/// `_blessed(e)`: an `Eq` whose lhs acts as a symbol and whose rhs is a
/// symbol-like or a simple number.
fn blessed(e: &Expr) -> bool {
    let a = e.args();
    let diff_wrt = |x: &Expr| match x.node() {
        Node::Symbol(_) => true,
        Node::Apply(h, _) => h.is_undefined(),
        _ => false,
    };
    diff_wrt(&a[0])
        && (diff_wrt(&a[1])
            || matches!(
                a[1].node(),
                Node::Number(crate::Number::Integer(_) | crate::Number::Rational(_))
            )
            || matches!(
                a[1].node(),
                Node::Special(
                    Special::Pi
                        | Special::E
                        | Special::EulerGamma
                        | Special::Catalan
                        | Special::GoldenRatio
                        | Special::TribonacciConstant
                )
            ))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PwsimpContextInternal {
    fn pw_pairs(&self, pw: &Expr) -> Vec<(Expr, Expr)>;
    /// `piecewise_simplify(expr, **kwargs)`.
    fn piecewise_simplify(&self, pw: &Expr, opts: SimplifyOpts) -> Result<Expr>;
    fn piecewise_simplify_arguments(&self, pw: &Expr, opts: SimplifyOpts) -> Result<Expr>;
    /// `(e, Eq(a, b) & ...)`: substitute the blessed equalities.
    fn pw_simplify_eq_and(&self, args: Vec<(Expr, Expr)>) -> Result<Vec<(Expr, Expr)>>;
    fn pw_simplify_equal_to_next(&self, args: Vec<(Expr, Expr)>) -> Result<Vec<(Expr, Expr)>>;
}

impl PwsimpContextInternal for crate::Context {
    fn pw_pairs(&self, pw: &Expr) -> Vec<(Expr, Expr)> {
        sympy_args(pw)
            .iter()
            .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
            .collect()
    }
    fn piecewise_simplify(&self, pw: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        let Node::Func(Func::Piecewise, _) = pw.node() else {
            return Err(Error::Unsupported(
                "simplify: piecewise_simplify of a non-Piecewise".into(),
            ));
        };
        let expr = self.piecewise_simplify_arguments(pw, opts)?;
        let Node::Func(Func::Piecewise, _) = expr.node() else {
            return Ok(expr);
        };
        let args = self.pw_pairs(&expr);
        let args = self.pw_simplify_eq_and(args)?;
        let args = self.pw_simplify_equal_to_next(args)?;
        self.piecewise_new(args, true)
    }
    fn piecewise_simplify_arguments(&self, pw: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        let mut args = self.pw_pairs(pw);
        let f1: Vec<Expr> = self.free_symbols(&args[0].1).into_iter().collect();
        let nodes = post_order(std::slice::from_ref(pw));
        let mut done = false;
        // On the real line `x != 0` is `x < 0 or x > 0`. Neither side of that
        // has a value at a complex point, where `x != 0` still holds.
        let complex_point = f1.len() == 1
            && crate::assume::facts(&f1[0]).extended_real() != Some(true)
            && nodes
                .iter()
                .any(|n| matches!(n.node(), Node::Compound(Compound::Unequality, _)));
        if f1.len() == 1 && !complex_point && !nodes.iter().any(is_eq) {
            if let Some(new) = self.pw_simplify_intervals(&args, &f1[0])? {
                args = new;
                done = true;
            }
        }
        if !done {
            for (_, c) in args.iter_mut() {
                *c = self.simplify(c, opts)?;
            }
        }
        let no_doit = SimplifyOpts {
            doit: false,
            ..opts
        };
        for (e, _) in args.iter_mut() {
            *e = self.simplify(e, no_doit)?;
        }
        self.piecewise_new(args, true)
    }
    fn pw_simplify_eq_and(&self, mut args: Vec<(Expr, Expr)>) -> Result<Vec<(Expr, Expr)>> {
        for (expr, cond) in args.iter_mut() {
            let (mut eqs, mut other): (Vec<Expr>, Vec<Expr>) = match cond.node() {
                Node::Compound(Compound::And, _) => sympy_args(cond).into_iter().partition(is_eq),
                _ if is_eq(cond) => (vec![cond.clone()], vec![]),
                _ => (vec![], vec![]),
            };
            if eqs.is_empty() {
                continue;
            }
            ordered(&mut eqs);
            for j in 0..eqs.len() {
                let e = eqs[j].clone();
                if blessed(&e) {
                    let (a, b) = (e.args()[0].clone(), e.args()[1].clone());
                    *expr = self.subs(expr, &a, &b)?;
                    for ei in eqs[j + 1..].iter_mut() {
                        *ei = self.subs(ei, &a, &b)?;
                    }
                    for ei in other.iter_mut() {
                        *ei = self.subs(ei, &a, &b)?;
                    }
                }
            }
            let mut all = eqs;
            all.extend(other);
            *cond = self.and_or(true, all)?;
        }
        Ok(args)
    }
    fn pw_simplify_equal_to_next(&self, mut args: Vec<(Expr, Expr)>) -> Result<Vec<(Expr, Expr)>> {
        let mut prevexpr: Option<Expr> = None;
        let n = args.len();
        for i in (0..n).rev() {
            let (expr, cond) = args[i].clone();
            let Some(prev) = prevexpr.clone() else {
                prevexpr = Some(expr);
                continue;
            };
            let (mut eqs, other): (Vec<Expr>, Vec<Expr>) = match cond.node() {
                Node::Compound(Compound::And, _) => sympy_args(&cond).into_iter().partition(is_eq),
                _ if is_eq(&cond) => (vec![cond.clone()], vec![]),
                _ => (vec![], vec![]),
            };
            let mut p = prev.clone();
            let mut ex = expr.clone();
            if !eqs.is_empty() && other.is_empty() {
                ordered(&mut eqs);
                for e in &eqs {
                    if n == 2 || blessed(e) {
                        let (a, b) = (e.args()[0].clone(), e.args()[1].clone());
                        p = self.subs(&p, &a, &b)?;
                        ex = self.subs(&ex, &a, &b)?;
                    }
                }
            }
            if p == ex {
                args[i] = (args[i + 1].0.clone(), cond);
            } else {
                prevexpr = Some(expr);
            }
        }
        Ok(args)
    }
}
