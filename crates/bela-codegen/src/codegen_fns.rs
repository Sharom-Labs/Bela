//! The functions of `sympy.codegen`: the C99 math functions of
//! `cfunctions.py` (`expm1`, `log1p`, `exp2`, `log2`, `fma`, `log10`,
//! `Sqrt`, `Cbrt`, `hypot`, `isnan`, `isinf`), `logaddexp`, `logaddexp2`,
//! `minimum` and `maximum` (`numpy_nodes.py`), `cosm1` and `powm1`
//! (`scipy_nodes.py`) and the Fortran functions of `fnodes.py`: their
//! `eval`, `fdiff`, `_eval_expand_func`, rewrites, assumptions,
//! `_eval_evalf` and `_eval_simplify`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::rewrite::Target;

fn is(e: &Expr, f: Fact) -> Option<bool> {
    ask(e, f)
}

/// `arg.is_number`.
fn is_number(e: &Expr) -> bool {
    crate::assume::is_number(e)
}

/// The `_eval_is_<fact>` handlers of the functions of `sympy.codegen`:
/// `None` where the class has no handler for the fact.
pub(crate) fn fact(c: &Context, func: Func, args: &[Expr], f: Fact) -> Option<Option<bool>> {
    use Func::*;
    let a = &args[0];
    match (func, f) {
        // BooleanFunctions: no facts.
        (Isnan | Isinf, _) => Some(None),
        (Expm1, Fact::Real) => Some(is(a, Fact::Real)),
        (Expm1, Fact::Finite) => Some(is(a, Fact::Finite)),
        (Log1p, Fact::Real) => Some(is(&c.add_(vec![a.clone(), c.one()]), Fact::Nonnegative)),
        (Log1p, Fact::Finite) => {
            if is(&c.add_(vec![a.clone(), c.one()]), Fact::Zero) == Some(true) {
                return Some(Some(false));
            }
            Some(is(a, Fact::Finite))
        }
        (Log1p, Fact::Positive) => Some(is(a, Fact::Positive)),
        (Log1p, Fact::Zero) => Some(is(a, Fact::Zero)),
        (Log1p, Fact::Nonnegative) => Some(is(a, Fact::Nonnegative)),
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CodegenFnsContext {
    /// `_eval_simplify` of `logaddexp`, `logaddexp2`, `cosm1` and `powm1`:
    /// the rewrite of the simplified arguments, if it evaluates to
    /// something else than its unevaluated form, else the function.
    fn codegen_simplify(
        &self,
        f: Func,
        a: &[Expr],
        opts: crate::build::simplify_settings::SimplifyOpts,
    ) -> Result<Expr>;
}

impl CodegenFnsContext for crate::Context {
    fn codegen_simplify(
        &self,
        f: Func,
        a: &[Expr],
        opts: crate::build::simplify_settings::SimplifyOpts,
    ) -> Result<Expr> {
        use Func::*;
        let simp = |x: &Expr| self.simplify(x, opts);
        Ok(match f {
            Logaddexp => {
                let (x, y) = (simp(&a[0])?, simp(&a[1])?);
                let c = self.logaddexp_log(&x, &y, true);
                if c != self.logaddexp_log(&x, &y, false) {
                    c
                } else {
                    self.func_(f, vec![x, y])
                }
            }
            Logaddexp2 => {
                let (x, y) = (simp(&a[0])?, simp(&a[1])?);
                let p = crate::ext::polys::polys();
                let (x, y) = (p.factor(self, &x, &[])?, p.factor(self, &y, &[])?);
                let c = self.logaddexp2_log(&x, &y, true);
                if c != self.logaddexp2_log(&x, &y, false) {
                    c
                } else {
                    self.func_(f, vec![x, y])
                }
            }
            Cosm1 => {
                let c = self.cosm1_cos(&simp(&a[0])?, true);
                if c != self.cosm1_cos(&a[0], false) {
                    c
                } else {
                    self.func_(f, a.to_vec())
                }
            }
            Powm1 => {
                let c = self.powm1_pow(&simp(&a[0])?, &simp(&a[1])?, true);
                if c != self.powm1_pow(&a[0], &a[1], false) {
                    c
                } else {
                    self.func_(f, a.to_vec())
                }
            }
            _ => self.func_(f, a.to_vec()),
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CodegenFnsContextInternal {
    /// `2**x` (`_exp2`).
    fn cg_exp2(&self, x: &Expr) -> Expr;
    /// `log(x)/log(b)`.
    fn cg_log_over(&self, x: &Expr, b: i64) -> Expr;
    /// `cls.eval(*args)` of a function of `sympy.codegen`.
    fn eval_codegen_fn(&self, f: Func, args: &[Expr]) -> Option<Expr>;
    /// `e.fdiff(i + 1)` of a function of `sympy.codegen`, or `None` where
    /// SymPy raises `ArgumentIndexError` or has no `fdiff`.
    fn codegen_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr>;
    /// `f(*args)._eval_expand_func()` of a function of `sympy.codegen`.
    fn codegen_expand_func(&self, f: Func, a: &[Expr]) -> Option<Expr>;
    /// `f(*args)._eval_rewrite_as_<t>(*args)` of a function of
    /// `sympy.codegen`.
    fn codegen_rewrite(&self, f: Func, a: &[Expr], t: Target) -> Result<Option<Expr>>;
    /// `_logaddexp(x1, x2, evaluate=...)`: `log(exp(x1) + exp(x2))`.
    fn logaddexp_log(&self, x1: &Expr, x2: &Expr, evaluate: bool) -> Expr;
    /// `_logaddexp2(x1, x2, evaluate=...)`: `log(2**x1 + 2**x2)/log(2)`
    /// (`_lb` of the sum).
    fn logaddexp2_log(&self, x1: &Expr, x2: &Expr, evaluate: bool) -> Expr;
    /// `_cosm1(x, evaluate=...)`: `cos(x) - 1`.
    fn cosm1_cos(&self, x: &Expr, evaluate: bool) -> Expr;
    /// `_powm1(x, y, evaluate=...)`: `x**y - 1`.
    fn powm1_pow(&self, x: &Expr, y: &Expr, evaluate: bool) -> Expr;
    /// `_eval_evalf(prec)` of the functions that evaluate through a
    /// rewrite (`log2`, `logaddexp`, `logaddexp2`, `cosm1`, `powm1`):
    /// `self.rewrite(...).evalf(prec)`, `prec` taken as digits as SymPy
    /// does.
    fn codegen_rewrite_for_evalf(&self, f: Func, a: &[Expr]) -> Option<Expr>;
}

impl CodegenFnsContextInternal for crate::Context {
    fn cg_exp2(&self, x: &Expr) -> Expr {
        self.pow_(&self.int(2), x)
    }
    fn cg_log_over(&self, x: &Expr, b: i64) -> Expr {
        self.div_(
            &self.func_(Func::Log, vec![x.clone()]),
            &self.func_(Func::Log, vec![self.int(b)]),
        )
    }
    fn eval_codegen_fn(&self, f: Func, args: &[Expr]) -> Option<Expr> {
        use Func::*;
        let a = &args[0];
        match f {
            // exp.eval(arg) - 1
            Expm1 => {
                let e = self.eval_exp(a)?;
                Some(self.sub_(&e, &self.one()))
            }
            Log1p => {
                let num = a.as_number();
                if matches!(num, Some(Number::Integer(_) | Number::Rational(_))) {
                    return Some(self.func_(Log, vec![self.add_(vec![a.clone(), self.one()])]));
                }
                if !matches!(num, Some(Number::Float(_))) {
                    return self.eval_log(&self.add_(vec![a.clone(), self.one()]));
                }
                // A Float: log(Rational(arg) + 1), as adding 1 isn't safe.
                let q = num.expect("a Float").exact_value()?;
                let r = self.rat(
                    Integer::from_big(q.numer().clone()),
                    Integer::from_big(q.denom().clone()),
                );
                Some(self.func_(Log, vec![self.add_(vec![r, self.one()])]))
            }
            Exp2 => is_number(a).then(|| self.cg_exp2(a)),
            Log2 | Log10 => {
                let b = if f == Log2 { 2 } else { 10 };
                if let Node::Pow([base, e]) = a.node()
                    && base.as_number() == Some(&Number::int(b))
                {
                    if is(e, Fact::Real) == Some(true) {
                        return Some(e.clone());
                    }
                    if is_number(e) {
                        // A full turn of the argument has no effect on the
                        // power. Divide the principal logarithm back by log(b).
                        let angle =
                            self.mul_(vec![self.im_(e), self.func_(Log, vec![self.int(b)])]);
                        let full_turns =
                            self.div_(&angle, &self.mul_(vec![self.int(2), self.pi()]));
                        if is(&full_turns, Fact::Integer) == Some(true) {
                            return Some(self.re_(e));
                        }
                    }
                    return None;
                }
                if is_number(a) {
                    let r = self.log_base(a, &self.int(b)).ok()?;
                    return crate::order::sympy_args(&r).is_empty().then_some(r);
                }
                None
            }
            Isnan => {
                if matches!(a.node(), Node::Special(Special::NaN)) {
                    Some(self.boolean(true))
                } else if is_number(a) {
                    Some(self.boolean(false))
                } else {
                    None
                }
            }
            Isinf => match is(a, Fact::Infinite) {
                Some(true) => Some(self.boolean(true)),
                _ if is(a, Fact::Finite) == Some(true) => Some(self.boolean(false)),
                _ => None,
            },
            // `__new__` sorts the arguments.
            Logaddexp | Logaddexp2 => {
                let mut s = args.to_vec();
                s.sort_by_cached_key(crate::order::sort_key);
                (s != args).then(|| self.intern(Node::Func(f, s.into())))
            }
            _ => None,
        }
    }
    fn codegen_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr> {
        use Func::*;
        let x = &a[0];
        let log_of = |n: i64| self.func_(Log, vec![self.int(n)]);
        Some(match (f, i) {
            (Expm1, 0) => self.func_(Exp, vec![x.clone()]),
            (Log1p, 0) => self.div_(&self.one(), &self.add_(vec![x.clone(), self.one()])),
            (Exp2, 0) => self.mul_(vec![e.clone(), log_of(2)]),
            (Log2, 0) => self.div_(&self.one(), &self.mul_(vec![log_of(2), x.clone()])),
            (Log10, 0) => self.div_(&self.one(), &self.mul_(vec![log_of(10), x.clone()])),
            (Fma, 0 | 1) => a[1 - i].clone(),
            (Fma, 2) => self.one(),
            (CSqrt, 0) => self.div_(
                &self.pow_(x, &self.rat(Integer::from(-1i64), Integer::from(2i64))),
                &self.int(2),
            ),
            (CCbrt, 0) => self.div_(
                &self.pow_(x, &self.rat(Integer::from(-2i64), Integer::from(3i64))),
                &self.int(3),
            ),
            // 2*self.args[argindex-1]/(_Two*self.func(*self.args))
            (Hypot, 0 | 1) => self.div_(
                &self.mul_(vec![self.int(2), a[i].clone()]),
                &self.mul_(vec![self.int(2), e.clone()]),
            ),
            (Logaddexp | Logaddexp2, 0 | 1) => {
                let (wrt, other) = if i == 0 {
                    (&a[0], &a[1])
                } else {
                    (&a[1], &a[0])
                };
                let d = self.sub_(other, wrt);
                let t = if f == Logaddexp {
                    self.func_(Exp, vec![d])
                } else {
                    self.cg_exp2(&d)
                };
                self.div_(&self.one(), &self.add_(vec![self.one(), t]))
            }
            (Cosm1, 0) => self.neg_(&self.func_(Sin, vec![x.clone()])),
            (Powm1, 0) => self.div_(
                &self.mul_(vec![self.pow_(&a[0], &a[1]), a[1].clone()]),
                &a[0],
            ),
            (Powm1, 1) => self.mul_(vec![
                self.func_(Log, vec![a[0].clone()]),
                self.pow_(&a[0], &a[1]),
            ]),
            _ => return None,
        })
    }
    fn codegen_expand_func(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        use Func::*;
        let x = &a[0];
        Some(match f {
            Expm1 => self.sub_(&self.func_(Exp, vec![x.clone()]), &self.one()),
            Log1p => self.func_(Log, vec![self.add_(vec![x.clone(), self.one()])]),
            Exp2 => self.cg_exp2(x),
            Log2 => self.cg_log_over(x, 2),
            Log10 => self.cg_log_over(x, 10),
            Fma => self.add_(vec![
                self.mul_(vec![a[0].clone(), a[1].clone()]),
                a[2].clone(),
            ]),
            CSqrt => self.pow_(x, &self.half()),
            CCbrt => self.pow_(x, &self.rat(Integer::ONE, Integer::from(3i64))),
            Hypot => {
                let s = self.add_(vec![
                    self.pow_(&a[0], &self.int(2)),
                    self.pow_(&a[1], &self.int(2)),
                ]);
                self.pow_(&s, &self.half())
            }
            _ => return None,
        })
    }
    fn codegen_rewrite(&self, f: Func, a: &[Expr], t: Target) -> Result<Option<Expr>> {
        use Func::*;
        let x = &a[0];
        let tractable = t == Target::Tractable;
        // `_eval_rewrite_as_X(self, arg, **kwargs)` called with more than
        // one argument.
        let too_many = |name: &str, given: usize| {
            Err(Error::Type(format!(
                "{}._eval_rewrite_as_{name}() takes from 2 to 3 positional arguments but {} were given",
                f.name(),
                given + 1
            )))
        };
        Ok(Some(match f {
            Expm1 if tractable || t == Target::Exp => {
                self.sub_(&self.func_(Exp, vec![x.clone()]), &self.one())
            }
            Log1p if tractable || t == Target::Log => {
                self.func_(Log, vec![self.add_(vec![x.clone(), self.one()])])
            }
            Exp2 if tractable || t == Target::Pow => self.cg_exp2(x),
            Log2 if tractable || t == Target::Log => self.cg_log_over(x, 2),
            Log10 if tractable || t == Target::Log => self.cg_log_over(x, 10),
            Fma if tractable => return too_many("tractable", 3),
            CSqrt if tractable || t == Target::Pow => self.pow_(x, &self.half()),
            CCbrt if tractable || t == Target::Pow => {
                self.pow_(x, &self.rat(Integer::ONE, Integer::from(3i64)))
            }
            Hypot if tractable => {
                return Err(Error::Type(format!(
                    "{}._eval_rewrite_as_Pow() takes 2 positional arguments but 3 were given",
                    f.name()
                )));
            }
            Hypot if t == Target::Pow => {
                return Err(Error::Type(format!(
                    "{}._eval_rewrite_as_Pow() takes 2 positional arguments but 3 were given",
                    f.name()
                )));
            }
            Logaddexp if t == Target::Log => self.logaddexp_log(&a[0], &a[1], true),
            Logaddexp2 if t == Target::Log => self.logaddexp2_log(&a[0], &a[1], true),
            NpMinimum if t == Target::Fn(Min) => self.func_(Min, a.to_vec()),
            NpMaximum if t == Target::Fn(Max) => self.func_(Max, a.to_vec()),
            Cosm1 if t == Target::Cos => self.cosm1_cos(x, true),
            Powm1 if t == Target::Pow => self.powm1_pow(&a[0], &a[1], true),
            _ => return Ok(None),
        }))
    }
    fn logaddexp_log(&self, x1: &Expr, x2: &Expr, evaluate: bool) -> Expr {
        if evaluate {
            let s = self.add_(vec![
                self.func_(Func::Exp, vec![x1.clone()]),
                self.func_(Func::Exp, vec![x2.clone()]),
            ]);
            return self.func_(Func::Log, vec![s]);
        }
        let s = self.add_unevaluated(vec![
            self.intern(Node::Func(Func::Exp, vec![x1.clone()].into())),
            self.intern(Node::Func(Func::Exp, vec![x2.clone()].into())),
        ]);
        let s = s.unwrap_or_else(|_| self.zero());
        self.intern(Node::Func(Func::Log, vec![s].into()))
    }
    fn logaddexp2_log(&self, x1: &Expr, x2: &Expr, evaluate: bool) -> Expr {
        let ln2 = self.func_(Func::Log, vec![self.int(2)]);
        if evaluate {
            let s = self.add_(vec![self.cg_exp2(x1), self.cg_exp2(x2)]);
            return self.div_(&self.func_(Func::Log, vec![s]), &ln2);
        }
        let p = |x: &Expr| {
            self.pow_unevaluated(&self.int(2), x)
                .unwrap_or_else(|_| self.zero())
        };
        let s = self
            .add_unevaluated(vec![p(x1), p(x2)])
            .unwrap_or_else(|_| self.zero());
        let l = self.intern(Node::Func(Func::Log, vec![s].into()));
        self.div_(&l, &ln2)
    }
    fn cosm1_cos(&self, x: &Expr, evaluate: bool) -> Expr {
        if evaluate {
            return self.add_(vec![self.func_(Func::Cos, vec![x.clone()]), self.int(-1)]);
        }
        self.add_unevaluated(vec![
            self.intern(Node::Func(Func::Cos, vec![x.clone()].into())),
            self.int(-1),
        ])
        .unwrap_or_else(|_| self.zero())
    }
    fn powm1_pow(&self, x: &Expr, y: &Expr, evaluate: bool) -> Expr {
        if evaluate {
            return self.add_(vec![self.pow_(x, y), self.int(-1)]);
        }
        let p = self.pow_unevaluated(x, y).unwrap_or_else(|_| self.zero());
        self.add_unevaluated(vec![p, self.int(-1)])
            .unwrap_or_else(|_| self.zero())
    }
    fn codegen_rewrite_for_evalf(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        use Func::*;
        match f {
            Log2 => Some(self.cg_log_over(&a[0], 2)),
            Logaddexp => Some(self.logaddexp_log(&a[0], &a[1], true)),
            Logaddexp2 => Some(self.logaddexp2_log(&a[0], &a[1], true)),
            Cosm1 => Some(self.cosm1_cos(&a[0], true)),
            Powm1 => Some(self.powm1_pow(&a[0], &a[1], true)),
            _ => None,
        }
    }
}
