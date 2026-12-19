//! The `_eval_rewrite_as_*` rules of the trigonometric and hyperbolic
//! functions (`sympy/functions/elementary/trigonometric.py`,
//! `hyperbolic.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node, Special};

use super::{Target, is_trig_or_hyperbolic, log_arg};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RewriteRecipesTrigContextInternal {
    /// The `_eval_rewrite_as_besselj` rules of `sin`, `cos`, `tan`, `cot`,
    /// `sec` and `csc`.
    fn trig_as_besselj(&self, f: Func, x: &Expr) -> Result<Option<Expr>>;
    /// The rules of the trigonometric and hyperbolic functions.
    fn trig_rule(&self, e: &Expr, f: Func, x: &Expr, t: Target) -> Result<Option<Expr>>;
    /// `sin`, `cos`, `tan` and `cot` `._eval_rewrite_as_exp`, after the
    /// pre-step on the argument.
    fn trig_as_exp(&self, f: Func, x: &Expr) -> Expr;
    /// `sinh`, `cosh`, `tanh` and `coth` `._eval_rewrite_as_exp`.
    fn hyperbolic_as_exp(&self, f: Func, x: &Expr) -> Expr;
}

impl RewriteRecipesTrigContextInternal for crate::Context {
    fn trig_as_besselj(&self, f: Func, x: &Expr) -> Result<Option<Expr>> {
        let half = self.rw_half();
        let pi = self.special(Special::Pi);
        let j = |nu: &Expr| self.func_(Func::Besselj, vec![nu.clone(), x.clone()]);
        let jp = j(&half);
        let jm = j(&self.neg_(&half));
        // Piecewise((v, Ne(arg, 0)), (1, True))
        let ne_zero = |v: Expr| -> Result<Expr> {
            let ne = self.relational(Compound::Unequality, x, &self.zero())?;
            self.rw_piecewise(vec![(v, ne), (self.one(), self.boolean(true))], true)
        };
        Ok(Some(match f {
            // sqrt(pi*arg/2)*besselj(S.Half, arg)
            Func::Sin => self.rw_mul(
                &self.rw_sqrt(&self.div_(&self.rw_mul(&pi, x), &self.int(2))),
                &jp,
            ),
            // Piecewise((sqrt(pi*arg/2)*besselj(-S.Half, arg), Ne(arg, 0)), (1, True))
            Func::Cos => {
                let s = self.rw_sqrt(&self.div_(&self.rw_mul(&pi, x), &self.int(2)));
                ne_zero(self.rw_mul(&s, &jm))?
            }
            Func::Tan => self.div_(&jp, &jm),
            Func::Cot => self.div_(&jm, &jp),
            // Piecewise((1/(sqrt(pi*arg)/(sqrt(2))*besselj(-S.Half, arg)), Ne(arg, 0)), (1, True))
            Func::Sec => {
                let s = self.div_(
                    &self.rw_sqrt(&self.rw_mul(&pi, x)),
                    &self.rw_sqrt(&self.int(2)),
                );
                ne_zero(self.rw_recip(&self.rw_mul(&s, &jm)))?
            }
            // sqrt(2/pi)*(1/(sqrt(arg)*besselj(S.Half, arg)))
            Func::Csc => {
                let c = self.rw_sqrt(&self.div_(&self.int(2), &pi));
                self.rw_mul(&c, &self.rw_recip(&self.rw_mul(&self.rw_sqrt(x), &jp)))
            }
            _ => return Ok(None),
        }))
    }
    fn trig_rule(&self, e: &Expr, f: Func, x: &Expr, t: Target) -> Result<Option<Expr>> {
        let i = self.imaginary_unit();
        let one = self.one();
        let two = self.int(2);
        let neg = |a: &Expr| self.neg_(a);
        let sub = |a: &Expr, b: &Expr| self.sub_(a, b);
        let div = |a: &Expr, b: &Expr| self.div_(a, b);
        let mul = |a: &Expr, b: &Expr| self.rw_mul(a, b);
        let add = |a: &Expr, b: &Expr| self.rw_add(a, b);
        let func = |g: Func, a: &Expr| self.rw_func(g, a);
        let raw = |g: Func, a: &Expr| self.rw_func_raw(g, a);
        let recip = |a: &Expr| self.rw_recip(a);
        let sq = |a: &Expr| self.rw_sq(a);
        let ix = mul(&i, x);
        let ni = neg(&i);
        let pi2 = self.rw_pi_half();
        let half_x = mul(&self.rw_half(), x);
        let rw = |g: Func, t: Target| self.rewrite_(&func(g, x), t);
        // The pre-step of the trigonometric `_eval_rewrite_as_exp`.
        let exp_arg = |x: &Expr| -> Result<Expr> {
            if is_trig_or_hyperbolic(x) {
                let Node::Func(g, a) = x.node() else {
                    unreachable!()
                };
                let y = self.rw_func(*g, &a[0]);
                self.rewrite_(&y, Target::Exp)
            } else {
                Ok(x.clone())
            }
        };
        // `self.rewrite(cos).rewrite(pow)`, for `sin`, `tan` and `cot`.
        let via_cos = |t: Target| -> Result<Expr> {
            let c = self.rewrite_(e, Target::Cos)?;
            self.rewrite_(&c, t)
        };
        let out = match (f, t) {
            (_, Target::Fn(Func::Besselj)) => return self.trig_as_besselj(f, x),
            // sin._eval_rewrite_as_sinc
            (Func::Sin, Target::Fn(Func::Sinc)) => mul(x, &func(Func::Sinc, x)),
            // -- sin --
            (Func::Sin, Target::Exp) => self.trig_as_exp(f, &exp_arg(x)?),
            (Func::Sin, Target::Pow) => {
                let Some(b) = log_arg(x) else { return Ok(None) };
                let a = div(&mul(&i, &self.pow_(b, &ni)), &two);
                sub(&a, &div(&mul(&i, &self.pow_(b, &i)), &two))
            }
            (Func::Sin, Target::Cos) => raw(Func::Cos, &sub(x, &pi2)),
            (Func::Sin, Target::Tan) => {
                let th = func(Func::Tan, &half_x);
                div(&mul(&two, &th), &add(&one, &sq(&th)))
            }
            (Func::Sin, Target::Sincos) => div(
                &mul(&func(Func::Sin, x), &func(Func::Cos, x)),
                &func(Func::Cos, x),
            ),
            (Func::Sin, Target::Cot) => {
                let ch = func(Func::Cot, &half_x);
                let c = self.and_or(
                    true,
                    vec![
                        self.relational(Compound::Equality, &func(Func::Im, x), &self.zero())?,
                        self.relational(
                            Compound::Equality,
                            &self.func_(Func::Mod, vec![x.clone(), self.special(Special::Pi)]),
                            &self.zero(),
                        )?,
                    ],
                )?;
                self.rw_piecewise(
                    vec![
                        (self.zero(), c),
                        (
                            div(&mul(&two, &ch), &add(&one, &sq(&ch))),
                            self.boolean(true),
                        ),
                    ],
                    true,
                )?
            }
            (Func::Sin, Target::PowFn | Target::Sqrt) => via_cos(t)?,
            (Func::Sin, Target::Csc) => recip(&func(Func::Csc, x)),
            (Func::Sin, Target::Sec) => recip(&raw(Func::Sec, &sub(x, &pi2))),
            // -- cos --
            (Func::Cos, Target::Exp) => self.trig_as_exp(f, &exp_arg(x)?),
            (Func::Cos, Target::Pow) => {
                let Some(b) = log_arg(x) else { return Ok(None) };
                add(
                    &div(&self.pow_(b, &i), &two),
                    &div(&self.pow_(b, &ni), &two),
                )
            }
            (Func::Cos, Target::Sin) => raw(Func::Sin, &add(x, &pi2)),
            (Func::Cos, Target::Tan) => {
                let th = sq(&func(Func::Tan, &half_x));
                div(&sub(&one, &th), &add(&one, &th))
            }
            (Func::Cos, Target::Sincos) => div(
                &mul(&func(Func::Sin, x), &func(Func::Cos, x)),
                &func(Func::Sin, x),
            ),
            (Func::Cos, Target::Cot) => {
                let ch = sq(&func(Func::Cot, &half_x));
                let c = self.and_or(
                    true,
                    vec![
                        self.relational(Compound::Equality, &func(Func::Im, x), &self.zero())?,
                        self.relational(
                            Compound::Equality,
                            &self.func_(
                                Func::Mod,
                                vec![x.clone(), mul(&two, &self.special(Special::Pi))],
                            ),
                            &self.zero(),
                        )?,
                    ],
                )?;
                self.rw_piecewise(
                    vec![
                        (one.clone(), c),
                        (div(&sub(&ch, &one), &add(&ch, &one)), self.boolean(true)),
                    ],
                    true,
                )?
            }
            (Func::Cos, Target::PowFn | Target::Sqrt) => return self.cos_as_sqrt(x),
            (Func::Cos, Target::Sec) => recip(&func(Func::Sec, x)),
            (Func::Cos, Target::Csc) => recip(&self.rewrite_(&func(Func::Sec, x), Target::Csc)?),
            // -- tan --
            (Func::Tan, Target::Pow) => {
                let Some(b) = log_arg(x) else { return Ok(None) };
                let (m, p) = (self.pow_(b, &ni), self.pow_(b, &i));
                div(&mul(&i, &sub(&m, &p)), &add(&m, &p))
            }
            (Func::Tan, Target::Exp) => self.trig_as_exp(f, &exp_arg(x)?),
            (Func::Tan, Target::Sin) => div(
                &mul(&two, &sq(&func(Func::Sin, x))),
                &func(Func::Sin, &mul(&two, x)),
            ),
            (Func::Tan, Target::Cos) => div(&raw(Func::Cos, &sub(x, &pi2)), &func(Func::Cos, x)),
            (Func::Tan, Target::Sincos) => div(&func(Func::Sin, x), &func(Func::Cos, x)),
            (Func::Tan, Target::Cot) => recip(&func(Func::Cot, x)),
            (Func::Tan, Target::Sec | Target::Csc) => div(&rw(Func::Sin, t)?, &rw(Func::Cos, t)?),
            (Func::Tan | Func::Cot, Target::PowFn | Target::Sqrt) => {
                let y = via_cos(t)?;
                if self.rw_has(&y, Func::Cos) {
                    return Ok(None);
                }
                y
            }
            // -- cot --
            (Func::Cot, Target::Exp) => self.trig_as_exp(f, &exp_arg(x)?),
            (Func::Cot, Target::Pow) => {
                let Some(b) = log_arg(x) else { return Ok(None) };
                let (m, p) = (self.pow_(b, &ni), self.pow_(b, &i));
                div(&mul(&ni, &add(&m, &p)), &sub(&m, &p))
            }
            (Func::Cot, Target::Sin) => div(
                &func(Func::Sin, &mul(&two, x)),
                &mul(&two, &sq(&func(Func::Sin, x))),
            ),
            (Func::Cot, Target::Cos) => div(&func(Func::Cos, x), &raw(Func::Cos, &sub(x, &pi2))),
            (Func::Cot, Target::Sincos) => div(&func(Func::Cos, x), &func(Func::Sin, x)),
            (Func::Cot, Target::Tan) => recip(&func(Func::Tan, x)),
            (Func::Cot, Target::Sec | Target::Csc) => div(&rw(Func::Cos, t)?, &rw(Func::Sin, t)?),
            // -- sec --
            (Func::Sec, Target::Cot) => {
                let c = sq(&func(Func::Cot, &div(x, &two)));
                div(&add(&c, &one), &sub(&c, &one))
            }
            (Func::Sec, Target::Cos) => recip(&func(Func::Cos, x)),
            (Func::Sec, Target::Sincos) => div(
                &func(Func::Sin, x),
                &mul(&func(Func::Cos, x), &func(Func::Sin, x)),
            ),
            (Func::Sec, Target::Sin | Target::Tan) => recip(&rw(Func::Cos, t)?),
            (Func::Sec, Target::Csc) => raw(Func::Csc, &sub(&pi2, x)),
            (Func::Sec, Target::Exp | Target::Pow | Target::PowFn | Target::Sqrt) => {
                return self.rewrite_reciprocal(e, Func::Cos, x, t);
            }
            // -- csc --
            (Func::Csc, Target::Sin) => recip(&func(Func::Sin, x)),
            (Func::Csc, Target::Sincos) => div(
                &func(Func::Cos, x),
                &mul(&func(Func::Sin, x), &func(Func::Cos, x)),
            ),
            (Func::Csc, Target::Cot) => {
                let c = func(Func::Cot, &div(x, &two));
                div(&add(&one, &sq(&c)), &mul(&two, &c))
            }
            (Func::Csc, Target::Cos | Target::Tan) => recip(&rw(Func::Sin, t)?),
            (Func::Csc, Target::Sec) => raw(Func::Sec, &sub(&pi2, x)),
            (Func::Csc, Target::Exp | Target::Pow | Target::PowFn | Target::Sqrt) => {
                return self.rewrite_reciprocal(e, Func::Sin, x, t);
            }
            // -- sinh --
            (Func::Sinh, Target::Tractable | Target::Exp) => self.hyperbolic_as_exp(f, x),
            (Func::Sinh, Target::Sin) => mul(&ni, &func(Func::Sin, &ix)),
            (Func::Sinh, Target::Csc) => div(&ni, &func(Func::Csc, &ix)),
            (Func::Sinh, Target::Cosh) => mul(&ni, &func(Func::Cosh, &add(x, &self.rw_ipi_half()))),
            (Func::Sinh, Target::Tanh) => {
                let th = func(Func::Tanh, &half_x);
                div(&mul(&two, &th), &sub(&one, &sq(&th)))
            }
            (Func::Sinh, Target::Coth) => {
                let ch = func(Func::Coth, &half_x);
                div(&mul(&two, &ch), &sub(&sq(&ch), &one))
            }
            (Func::Sinh, Target::Csch) => recip(&func(Func::Csch, x)),
            // -- cosh --
            (Func::Cosh, Target::Tractable | Target::Exp) => self.hyperbolic_as_exp(f, x),
            (Func::Cosh, Target::Cos) => raw(Func::Cos, &ix),
            (Func::Cosh, Target::Sec) => recip(&raw(Func::Sec, &ix)),
            (Func::Cosh, Target::Sinh) => mul(&ni, &raw(Func::Sinh, &add(x, &self.rw_ipi_half()))),
            (Func::Cosh, Target::Tanh) => {
                let th = sq(&func(Func::Tanh, &half_x));
                div(&add(&one, &th), &sub(&one, &th))
            }
            (Func::Cosh, Target::Coth) => {
                let ch = sq(&func(Func::Coth, &half_x));
                div(&add(&ch, &one), &sub(&ch, &one))
            }
            (Func::Cosh, Target::Sech) => recip(&func(Func::Sech, x)),
            // -- tanh --
            (Func::Tanh, Target::Tractable | Target::Exp) => self.hyperbolic_as_exp(f, x),
            (Func::Tanh, Target::Tan) => mul(&ni, &raw(Func::Tan, &ix)),
            (Func::Tanh, Target::Cot) => div(&ni, &raw(Func::Cot, &ix)),
            (Func::Tanh, Target::Sinh) => div(
                &mul(&i, &func(Func::Sinh, x)),
                &raw(Func::Sinh, &sub(&self.rw_ipi_half(), x)),
            ),
            (Func::Tanh, Target::Cosh) => div(
                &mul(&i, &raw(Func::Cosh, &sub(&self.rw_ipi_half(), x))),
                &func(Func::Cosh, x),
            ),
            (Func::Tanh, Target::Coth) => recip(&func(Func::Coth, x)),
            // -- coth --
            (Func::Coth, Target::Tractable | Target::Exp) => self.hyperbolic_as_exp(f, x),
            (Func::Coth, Target::Sinh) => div(
                &mul(&ni, &raw(Func::Sinh, &sub(&self.rw_ipi_half(), x))),
                &func(Func::Sinh, x),
            ),
            (Func::Coth, Target::Cosh) => div(
                &mul(&ni, &func(Func::Cosh, x)),
                &raw(Func::Cosh, &sub(&self.rw_ipi_half(), x)),
            ),
            (Func::Coth, Target::Tanh) => recip(&func(Func::Tanh, x)),
            // -- csch --
            (Func::Csch, Target::Sin) => div(&i, &raw(Func::Sin, &ix)),
            (Func::Csch, Target::Csc) => mul(&i, &raw(Func::Csc, &ix)),
            (Func::Csch, Target::Cosh) => div(
                &i,
                &raw(
                    Func::Cosh,
                    &add(x, &div(&mul(&i, &self.special(Special::Pi)), &two)),
                ),
            ),
            (Func::Csch, Target::Sinh) => recip(&func(Func::Sinh, x)),
            (Func::Csch, Target::Exp | Target::Tractable | Target::Tanh | Target::Coth) => {
                return self.rewrite_reciprocal(e, Func::Sinh, x, t);
            }
            // -- sech --
            (Func::Sech, Target::Cos) => recip(&raw(Func::Cos, &ix)),
            (Func::Sech, Target::Sec) => raw(Func::Sec, &ix),
            (Func::Sech, Target::Sinh) => div(
                &i,
                &raw(
                    Func::Sinh,
                    &add(x, &div(&mul(&i, &self.special(Special::Pi)), &two)),
                ),
            ),
            (Func::Sech, Target::Cosh) => recip(&func(Func::Cosh, x)),
            (Func::Sech, Target::Exp | Target::Tractable | Target::Tanh | Target::Coth) => {
                return self.rewrite_reciprocal(e, Func::Cosh, x, t);
            }
            _ => return Ok(None),
        };
        Ok(Some(out))
    }
    fn trig_as_exp(&self, f: Func, x: &Expr) -> Expr {
        let i = self.imaginary_unit();
        // `exp(arg*I)` and `exp(-arg*I)`, which is `(-arg)*I`.
        let pos = self.rw_func(Func::Exp, &self.rw_mul(x, &i));
        let neg = self.rw_func(Func::Exp, &self.rw_mul(&self.neg_(x), &i));
        match f {
            Func::Sin => self.div_(&self.sub_(&pos, &neg), &self.rw_mul(&self.int(2), &i)),
            Func::Cos => self.div_(&self.rw_add(&pos, &neg), &self.int(2)),
            Func::Tan => self.div_(
                &self.rw_mul(&i, &self.sub_(&neg, &pos)),
                &self.rw_add(&neg, &pos),
            ),
            _ => self.div_(
                &self.rw_mul(&i, &self.rw_add(&pos, &neg)),
                &self.sub_(&pos, &neg),
            ),
        }
    }
    fn hyperbolic_as_exp(&self, f: Func, x: &Expr) -> Expr {
        let pos = self.rw_func(Func::Exp, x);
        let neg = self.rw_func(Func::Exp, &self.neg_(x));
        match f {
            Func::Sinh => self.div_(&self.sub_(&pos, &neg), &self.int(2)),
            Func::Cosh => self.div_(&self.rw_add(&pos, &neg), &self.int(2)),
            Func::Tanh => self.div_(&self.sub_(&pos, &neg), &self.rw_add(&pos, &neg)),
            _ => self.div_(&self.rw_add(&pos, &neg), &self.sub_(&pos, &neg)),
        }
    }
}
