//! `SingularityFunction(x, a, n)`, Macaulay's `<x - a>**n`
//! (`sympy/functions/special/singularity_functions.py`), and the
//! `_eval_rewrite_as_SingularityFunction` methods of `DiracDelta` and
//! `Heaviside` (`delta_functions.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::util::*;
use crate::assume::{facts, fuzzy_not};
use crate::build::asymptotic::Logx;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Special};
use bela_core::rewrite::Target;

const F: Func = Func::SingularityFunction;

/// `n in (S.NegativeOne, -2, -3, -4)`.
fn is_impulse(n: &Expr) -> bool {
    (-4..=-1).any(|k| is_int(n, k))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SingularityContextInternal {
    /// `SingularityFunction.eval(variable, offset, exponent)`.
    fn eval_singularity(&self, x: &Expr, a: &Expr, n: &Expr) -> Result<Option<Expr>>;
    /// `SingularityFunction(x, a, n).fdiff(i + 1)`: only in `x`, and `None`
    /// (as SymPy's `None`) for an exponent neither positive nor `0, -1, -2,
    /// -3`.
    fn singularity_fdiff(&self, args: &[Expr], i: usize) -> Option<Expr>;
    /// The rewrites of `SingularityFunction(x, a, n)` as a `Piecewise` and
    /// in terms of `Heaviside` and `DiracDelta`.
    fn singularity_rewrite(&self, args: &[Expr], t: Target) -> Result<Option<Expr>>;
    /// `n < 0` for the exponent of a `SingularityFunction`, as Python's
    /// truth value of the relational.
    fn singularity_negative(&self, n: &Expr) -> Result<bool>;
    /// `SingularityFunction._eval_as_leading_term` (`series` false) and
    /// `_eval_nseries` (expand `(z - a)**n` to the requested order).
    fn singularity_series(
        &self,
        args: &[Expr],
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
        order: Option<&Expr>,
    ) -> Result<Expr>;
    /// `DiracDelta(*args)` or `Heaviside(arg, H0)` rewritten as a
    /// `SingularityFunction` (`e` the function, `args` its rewritten
    /// arguments).
    fn delta_as_singularity(&self, e: &Expr, args: &[Expr]) -> Result<Option<Expr>>;
}

impl SingularityContextInternal for crate::Context {
    fn eval_singularity(&self, x: &Expr, a: &Expr, n: &Expr) -> Result<Option<Expr>> {
        let shift = self.sub_(x, a);
        let im_zero = |e: &Expr| facts(&self.sf1(Func::Im, e)).zero();
        if fuzzy_not(im_zero(&shift)) == Some(true) {
            return Err(Error::InvalidArgument(
                "Singularity Functions are defined only for Real Numbers.".into(),
            ));
        }
        if fuzzy_not(im_zero(n)) == Some(true) {
            return Err(Error::InvalidArgument(
                "Singularity Functions are not defined for imaginary exponents.".into(),
            ));
        }
        if is_nan(&shift) || is_nan(n) {
            return Ok(Some(self.nan()));
        }
        if facts(&self.a2(n, &self.int(4))).negative() == Some(true) {
            return Err(Error::InvalidArgument(
                "Singularity Functions are not defined for exponents less than -4.".into(),
            ));
        }
        let fs = facts(&shift);
        if fs.extended_negative() == Some(true) {
            return Ok(Some(self.zero()));
        }
        if facts(n).nonnegative() == Some(true) {
            if fs.zero() == Some(true) {
                return Ok(Some(self.pow_(&self.zero(), n)));
            }
            if fs.extended_nonnegative() == Some(true) {
                return Ok(Some(self.pow_(&shift, n)));
            }
        }
        if is_impulse(n) {
            if fs.negative() == Some(true) || fs.extended_positive() == Some(true) {
                return Ok(Some(self.zero()));
            }
            if fs.zero() == Some(true) {
                return Ok(Some(self.special(Special::Infinity)));
            }
        }
        Ok(None)
    }
    fn singularity_fdiff(&self, args: &[Expr], i: usize) -> Option<Expr> {
        if i != 0 {
            return None;
        }
        let (x, a, n) = (&args[0], &args[1], &args[2]);
        let lower = || self.sfn(F, &[x.clone(), a.clone(), self.sub_(n, &self.one())]);
        if (-3..=0).any(|k| is_int(n, k)) {
            return Some(lower());
        }
        if facts(n).positive() == Some(true) {
            return Some(self.m2(n, &lower()));
        }
        None
    }
    fn singularity_rewrite(&self, args: &[Expr], t: Target) -> Result<Option<Expr>> {
        let (x, a, n) = (&args[0], &args[1], &args[2]);
        let shift = self.sub_(x, a);
        Ok(match t {
            Target::Piecewise => {
                let tt = self.boolean(true);
                if is_impulse(n) {
                    // Piecewise((oo, Eq(x - a, 0)), (0, True))
                    let c = self.relational(Compound::Equality, &shift, &self.zero())?;
                    let oo = self.special(Special::Infinity);
                    Some(self.piecewise_new(vec![(oo, c), (self.zero(), tt)], true)?)
                } else if facts(n).nonnegative() == Some(true) {
                    // Piecewise(((x - a)**n, x - a >= 0), (0, True))
                    let c = self.relational(Compound::GreaterThan, &shift, &self.zero())?;
                    let v = self.pow_(&shift, n);
                    Some(self.piecewise_new(vec![(v, c), (self.zero(), tt)], true)?)
                } else {
                    None
                }
            }
            Target::Heaviside | Target::DiracDelta | Target::HeavisideDiracDelta => {
                if let Some(k) = (-4..=-1).find(|k| is_int(n, *k)) {
                    // diff(Heaviside(x - a), x.free_symbols.pop(), -n)
                    let Some(s) = self.free_symbols(x).iter().next().cloned() else {
                        return Err(Error::Key("'pop from an empty set'".into()));
                    };
                    let h = self.sf2(Func::Heaviside, &shift, &self.half());
                    Some(self.derivative_(&h, vec![(s, self.int(-k))], true)?)
                } else if facts(n).nonnegative() == Some(true) {
                    // (x - a)**n*Heaviside(x - a, 1)
                    let h = self.sf2(Func::Heaviside, &shift, &self.one());
                    Some(self.m2(&self.pow_(&shift, n), &h))
                } else {
                    None
                }
            }
            _ => None,
        })
    }
    fn singularity_negative(&self, n: &Expr) -> Result<bool> {
        facts(n)
            .extended_negative()
            .ok_or_else(|| Error::Type("cannot determine truth value of Relational".into()))
    }
    fn singularity_series(
        &self,
        args: &[Expr],
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
        order: Option<&Expr>,
    ) -> Result<Expr> {
        let (z, a, n) = (&args[0], &args[1], &args[2]);
        let za = self.sub_(z, a);
        let shift = self.subs1(&za, x, &self.zero())?;
        if self.singularity_negative(n)? {
            return Ok(self.zero());
        }
        let fs = facts(&shift);
        if facts(n).zero() == Some(true) && fs.zero() == Some(true) {
            return Ok(if is_int(cdir, -1) {
                self.zero()
            } else {
                self.one()
            });
        }
        if fs.positive() == Some(true) {
            if let Some(order) = order {
                return self.eval_nseries(&self.pow_(&za, n), x, order, logx, cdir);
            }
            return Ok(self.pow_(&shift, n));
        }
        Ok(self.zero())
    }
    fn delta_as_singularity(&self, e: &Expr, args: &[Expr]) -> Result<Option<Expr>> {
        let dirac = matches!(e.node(), crate::expr::Node::Func(Func::DiracDelta, _));
        let zero = self.zero();
        if dirac {
            // DiracDelta(0) and DiracDelta(0, 1)
            if args[0].is_zero() && args.len() == 1 {
                return Ok(Some(self.sfn(F, &[zero.clone(), zero, self.int(-1)])));
            }
            if args[0].is_zero() && args.len() == 2 && is_int(&args[1], 1) {
                return Ok(Some(self.sfn(F, &[zero.clone(), zero, self.int(-2)])));
            }
        }
        let free = self.free_symbols(e);
        if free.len() != 1 {
            return Err(Error::Type(crate::error_text::filldedent(
                "rewrite(SingularityFunction) does not support arguments with more that one variable.",
            )));
        }
        let x = free.iter().next().unwrap().clone();
        let flags = crate::ext::solve::SolveFlags::default();
        let eq = vec![args[0].clone()];
        let a = match crate::ext::solve::solve(self, eq, true, vec![x.clone()], false, flags) {
            Ok(crate::ext::solve::SolveOutput::Exprs(v)) if !v.is_empty() => v[0].clone(),
            // Nothing tells where the singularity is.
            Err(Error::NotImplemented(_)) => return Ok(None),
            Err(e) => return Err(e),
            _ => return Err(Error::Index("list index out of range".into())),
        };
        let n = if !dirac {
            zero
        } else if args.len() == 1 {
            self.int(-1)
        } else {
            self.sub_(&self.neg_(&args[1]), &self.one())
        };
        Ok(Some(self.sfn(F, &[x, a, n])))
    }
}
