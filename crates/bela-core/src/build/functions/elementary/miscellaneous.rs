//! `real_root` and `Rem` of `sympy/functions/elementary/miscellaneous.py`
//! (`Min` and `Max` are `build/minmax.rs`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::number::Number;
use crate::order::sympy_args;

impl Context {
    /// `real_root(arg, n, evaluate)`: with `n`, the real `n`-th root of
    /// `arg` where there is one (a `Piecewise` on `n` and `arg`);
    /// without, `arg` with each `(-b)**(1/odd)` of a negative `-b` made
    /// `-b**(1/odd)`.
    pub fn real_root(&self, arg: &Expr, n: Option<&Expr>, evaluate: bool) -> Result<Expr> {
        let Some(n) = n else {
            return self.real_root_xreplace(arg);
        };
        // root(arg, n, evaluate=evaluate): Pow(arg, 1/n, evaluate=evaluate)
        let root = |a: &Expr| -> Expr {
            let e = self.div_(&self.one(), n);
            if evaluate {
                self.pow_(a, &e)
            } else {
                self.raw_pow(a, &e)
            }
        };
        let eq = |a: &Expr, b: &Expr| self.relational(Compound::Equality, a, b);
        let one = self.one();
        let is_unit = self.and_or(false, vec![eq(n, &one)?, eq(n, &self.int(-1))?])?;
        let sign = self.func_(Func::Sign, vec![arg.clone()]);
        let abs_root = root(&self.func_(Func::Abs, vec![arg.clone()]));
        let signed = if evaluate {
            self.mul_(vec![sign, abs_root])
        } else {
            self.raw_mul(vec![sign, abs_root])
        };
        let im = self.func_(Func::Im, vec![arg.clone()]);
        let odd = self.and_or(
            true,
            vec![
                eq(&im, &self.zero())?,
                eq(&self.func_(Func::Mod, vec![n.clone(), self.int(2)]), &one)?,
            ],
        )?;
        self.piecewise_new(
            vec![
                (root(arg), is_unit),
                (signed, odd),
                (root(arg), self.boolean(true)),
            ],
            true,
        )
    }

    /// `arg.xreplace(n1pow)`: a `Pow` with a negative base and an exponent
    /// `1/q`, `q` odd, becomes `-(-base)**exp`; the replacement is top
    /// down, and rebuilt nodes are evaluated.
    fn real_root_xreplace(&self, e: &Expr) -> Result<Expr> {
        if let Node::Pow([b, x]) = e.node() {
            let odd_root = match x.as_number() {
                Some(r @ Number::Rational(_)) => r
                    .as_fraction()
                    .is_some_and(|(p, q)| p.is_one() && !q.is_even()),
                _ => false,
            };
            if odd_root && facts(b).negative() == Some(true) {
                return Ok(self.neg_(&self.pow_(&self.neg_(b), x)));
            }
        }
        let args = sympy_args(e);
        if args.is_empty() {
            return Ok(e.clone());
        }
        let new = args
            .iter()
            .map(|a| self.real_root_xreplace(a))
            .collect::<Result<Vec<_>>>()?;
        if new == args {
            return Ok(e.clone());
        }
        self.rebuild(e.node(), new)
    }

    /// `Rem.eval(p, q)`: `p - int(p/q)*q` for numbers.
    pub(crate) fn eval_rem(&self, p: &Expr, q: &Expr) -> Result<Option<Expr>> {
        let fq = facts(q);
        if fq.zero() == Some(true) {
            return Err(Error::ZeroDivision("Division by zero".into()));
        }
        let nan = |e: &Expr| matches!(e.node(), Node::Special(Special::NaN));
        if nan(p) || nan(q) || facts(p).finite() == Some(false) || fq.finite() == Some(false) {
            return Ok(Some(self.nan()));
        }
        if p.is_zero()
            || p == q
            || *p == self.neg_(q)
            || (facts(p).integer() == Some(true) && q.is_one())
        {
            return Ok(Some(self.zero()));
        }
        if let (Some(_), Some(_)) = (q.as_number(), p.as_number()) {
            // Integer(p/q): truncated toward zero
            let r = self.div_(p, q);
            let t = match r.as_number() {
                Some(Number::Float(f)) => f.to_big_rational().trunc().to_integer(),
                Some(n) => n.to_big_rational().expect("exact").trunc().to_integer(),
                None => return Ok(None),
            };
            let m = self.mul_(vec![self.big(t), q.clone()]);
            return Ok(Some(self.sub_(p, &m)));
        }
        Ok(None)
    }
}
