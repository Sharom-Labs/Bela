//! `periodicity(f, symbol, check)`, `_periodicity` and `lcim` from
//! `sympy/calculus/util.py`, with `TrigonometricFunction._period`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask};
use crate::build::simplify_settings::SimplifyOpts;
use crate::error::{Error, Result};
use crate::error_text::filldedent;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::traverse::post_order;

fn has(e: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).contains(x)
}

/// A `TrigonometricFunction`, with its general period in units of `pi`.
fn trig_period(e: &Expr) -> Option<i64> {
    match e.node() {
        Node::Func(Func::Sin | Func::Cos | Func::Sec | Func::Csc, _) => Some(2),
        Node::Func(Func::Tan | Func::Cot, _) => Some(1),
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CalculusUtilPeriodicityContext {
    /// `periodicity(f, symbol, check)`: the period of `f` in `symbol`,
    /// `0` for a constant and `None` for an aperiodic function.
    fn periodicity(&self, f: &Expr, symbol: &Expr, check: bool) -> Result<Option<Expr>>;
    /// `TrigonometricFunction._period(general_period, symbol)`.
    /// `f.period(symbol)` of a `TrigonometricFunction` `f`
    /// (`TrigonometricFunction._period`; `sec` and `csc` take the period of
    /// `cos` and `sin`, the same general period). Without `symbol` it is
    /// the first free symbol of the expanded argument.
    fn trig_function_period(&self, f: &Expr, symbol: Option<&Expr>) -> Result<Expr>;
    /// `lcim(numbers)`: the least common integral multiple, or `None`.
    fn lcim(&self, numbers: &[Expr]) -> Result<Option<Expr>>;
}

impl CalculusUtilPeriodicityContext for crate::Context {
    fn periodicity(&self, f: &Expr, symbol: &Expr, check: bool) -> Result<Option<Expr>> {
        crate::recursion::nested(|| {
            let temp = self.dummy(Some("x"), &[(Fact::Real, true)], None)?;
            let f = self.subs_(f, symbol, &temp)?;
            self.periodicity_(&f, &temp, check)
        })?
    }
    fn trig_function_period(&self, f: &Expr, symbol: Option<&Expr>) -> Result<Expr> {
        let Some(units) = trig_period(f) else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'period'",
                crate::order::class_name(f)
            )));
        };
        let symbol = match symbol {
            Some(s) => s.clone(),
            None => {
                let a = self.expand_mul_deep(&f.args()[0]);
                // The default is the first element of the public Python
                // free_symbols set, not the kernel's hash-table order.
                let fs = self.free_symbols(&a);
                let first = if fs.len() <= 1 {
                    fs.into_iter().next()
                } else {
                    crate::python_hash::with_fixed_string_hash(|| {
                        crate::python_hash::expr_set_order(fs.into_iter().collect())
                            .into_iter()
                            .next()
                    })
                };
                first.ok_or_else(|| Error::Index("tuple index out of range".into()))?
            }
        };
        self.trig_func_period(f, units, &symbol)?
            .ok_or_else(|| Error::NotImplemented("Use the periodicity function instead.".into()))
    }
    fn lcim(&self, numbers: &[Expr]) -> Result<Option<Expr>> {
        let all = |f: Fact| numbers.iter().all(|n| ask(n, f) == Some(true));
        if numbers.is_empty() {
            // `all(...)` of nothing is true; then `factors_num[0]`.
            return Err(Error::Index("list index out of range".into()));
        }
        if all(Fact::Irrational) {
            let mut coeffs = vec![];
            let mut term: Option<Expr> = None;
            for n in numbers {
                let fa = crate::ext::polys::polys().factor(self, n, &[])?;
                let (c, t) = self.as_coeff_mul(&fa);
                match &term {
                    None => term = Some(t),
                    Some(t0) if *t0 == t => {}
                    Some(_) => return Ok(None),
                }
                coeffs.push(c.expr(self));
            }
            let l = self.rational_lcm(&coeffs);
            return Ok(l.map(|l| self.mul_(vec![l, term.unwrap()])));
        }
        if all(Fact::Rational) {
            return Ok(self.rational_lcm(numbers));
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CalculusUtilPeriodicityContextInternal {
    fn periodicity_(&self, f: &Expr, symbol: &Expr, check: bool) -> Result<Option<Expr>>;
    /// `_periodicity(args, symbol)`.
    fn periodicity_args(&self, args: &[Expr], symbol: &Expr) -> Result<Option<Expr>>;
    fn trig_func_period(&self, f: &Expr, units: i64, symbol: &Expr) -> Result<Option<Expr>>;
    /// `_check(orig_f, period)`.
    fn period_check(&self, orig_f: &Expr, period: &Expr, symbol: &Expr) -> Result<Expr>;
    /// `lcm_list` of rationals (over `QQ`): the lcm of the numerators
    /// over the gcd of the denominators.
    fn rational_lcm(&self, ns: &[Expr]) -> Option<Expr>;
}

impl CalculusUtilPeriodicityContextInternal for crate::Context {
    fn periodicity_(&self, f: &Expr, symbol: &Expr, check: bool) -> Result<Option<Expr>> {
        let mut orig_f = f.clone();
        let mut period: Option<Expr> = None;
        let mut f = f.clone();
        if let Node::Compound(k, a) = f.node()
            && k.is_relational()
        {
            f = self.py_sub(&a[0], &a[1])?;
        }
        let f = self.simplify(&f, SimplifyOpts::default())?;
        if !self.free_symbols(&f).contains(symbol) {
            return Ok(Some(self.zero()));
        }
        if let Some(p) = trig_period(&f) {
            period = self.trig_func_period(&f, p, symbol)?;
        }
        if let Node::Func(Func::Abs, a) = f.node() {
            let mut arg = a[0].clone();
            if let Node::Func(Func::Sec | Func::Csc | Func::Cos, b) = arg.node() {
                arg = self.func_(Func::Sin, vec![b[0].clone()]);
            }
            period = self.periodicity(&arg, symbol, false)?;
            if let Some(p) = &period
                && matches!(arg.node(), Node::Func(Func::Sin, _))
            {
                orig_f = self.func_(Func::Abs, vec![arg.clone()]);
                let half = self.div_(p, &self.int(2));
                match self.period_check(&orig_f, &half, symbol) {
                    Ok(r) => return Ok(Some(r)),
                    Err(e @ Error::NotImplemented(_)) => {
                        if check {
                            return Err(e);
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        let mut f = f;
        if let Some(a) = crate::build::exp::exp_arg(&f) {
            f = self.pow_(&self.special(Special::E), &self.expand_mul_deep(a));
            if !self.im_(&f).is_zero() {
                let pr = self.periodicity(&self.re_(&f), symbol, false)?;
                let pi = self.periodicity(&self.im_(&f), symbol, false)?;
                if let (Some(a), Some(b)) = (pr, pi) {
                    period = self.lcim(&[a, b])?;
                }
            }
        }
        match f.node() {
            Node::Pow([base, expo]) if !matches!(base.node(), Node::Special(Special::E)) => {
                period = match (has(base, symbol), has(expo, symbol)) {
                    (true, false) => self.periodicity(base, symbol, false)?,
                    (false, true) => self.periodicity(expo, symbol, false)?,
                    _ => self.periodicity_args(&[base.clone(), expo.clone()], symbol)?,
                };
            }
            Node::Mul(_) => {
                let (coeff, g) = self.indep_mul(&f, symbol);
                period = if trig_period(&g).is_some() || !coeff.is_one() {
                    self.periodicity(&g, symbol, false)?
                } else {
                    self.periodicity_args(&crate::order::sympy_args(&g), symbol)?
                };
            }
            Node::Add(_) => {
                let (k, g) = self.indep_add(&f, symbol);
                if !k.is_zero() {
                    return self.periodicity(&g, symbol, false);
                }
                period = self.periodicity_args(&crate::order::sympy_args(&g), symbol)?;
            }
            Node::Func(Func::Mod, a) => {
                let (a, n) = (&a[0], &a[1]);
                if a == symbol {
                    period = Some(n.clone());
                } else if trig_period(a).is_some() {
                    period = self.periodicity(a, symbol, false)?;
                } else if self.is_polynomial_in(a, symbol) && !has(n, symbol) {
                    let d = self.diff1(a, symbol)?;
                    if !d.is_zero() && !has(&d, symbol) {
                        period = Some(self.func_(Func::Abs, vec![self.div_(n, &d)]));
                    }
                }
            }
            Node::Func(Func::Piecewise, _) => {}
            _ if period.is_none() => {
                // The compositions of the innermost functions first,
                // recomposed (and so reevaluated) by compogen.
                let g_s = self.decompogen(&f, symbol)?;
                let n = g_s.len();
                if n > 1 {
                    for start in (0..n).rev() {
                        let g = self.compogen(&g_s[start..], symbol)?;
                        if g == orig_f || g == f {
                            continue;
                        }
                        period = self.periodicity(&g, symbol, false)?;
                        if period.is_some() {
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
        match period {
            Some(p) if check => self.period_check(&orig_f, &p, symbol).map(Some),
            p => Ok(p),
        }
    }
    fn periodicity_args(&self, args: &[Expr], symbol: &Expr) -> Result<Option<Expr>> {
        let mut periods = vec![];
        for f in args {
            let Some(p) = self.periodicity(f, symbol, false)? else {
                return Ok(None);
            };
            if !p.is_zero() {
                periods.push(p);
            }
        }
        match periods.len() {
            0 => Ok(None),
            1 => Ok(periods.pop()),
            _ => self.lcim(&periods),
        }
    }
    fn trig_func_period(&self, f: &Expr, units: i64, symbol: &Expr) -> Result<Option<Expr>> {
        let general = self.mul_(vec![self.int(units), self.special(Special::Pi)]);
        let a = self.expand_mul_deep(&f.args()[0]);
        if !has(&a, symbol) {
            return Ok(Some(self.zero()));
        }
        if a == *symbol {
            return Ok(Some(general));
        }
        let over = |g: &Expr| self.div_(&general, &self.func_(Func::Abs, vec![g.clone()]));
        match a.node() {
            Node::Mul(_) => {
                let (g, h) = self.indep_mul(&a, symbol);
                if h == *symbol {
                    return Ok(Some(over(&g)));
                }
            }
            Node::Add(_) => {
                let (_, h) = self.indep_add(&a, symbol);
                let (g, h) = self.indep_mul(&h, symbol);
                if h == *symbol {
                    return Ok(Some(over(&g)));
                }
            }
            _ => {}
        }
        Ok(None)
    }
    fn period_check(&self, orig_f: &Expr, period: &Expr, symbol: &Expr) -> Result<Expr> {
        let shifted = self.add_(vec![symbol.clone(), period.clone()]);
        let new_f = self.subs_(orig_f, symbol, &shifted)?;
        if self.equals(&new_f, orig_f)? == Some(true) {
            return Ok(period.clone());
        }
        Err(Error::NotImplemented(filldedent(&format!(
            "The period of the given function cannot be verified. When `{symbol}` was replaced with `{symbol} + {period}` in `{orig_f}`, the result was `{new_f}` which was not recognized as being the same as the original function. So either the period was wrong or the two forms were not recognized as being equal. Set check=False to obtain the value."
        ))))
    }
    fn rational_lcm(&self, ns: &[Expr]) -> Option<Expr> {
        // `lcm_list` starts from the first number as it is (its sign kept);
        // only `domain.lcm` with a further one is nonnegative.
        if let [n] = ns {
            n.as_number()?.as_fraction()?;
            return Some(n.clone());
        }
        let mut num = Integer::ONE;
        let mut den = Integer::ZERO;
        for n in ns {
            let (p, q) = n.as_number()?.as_fraction()?;
            let g = num.gcd(&p);
            num = if g.is_zero() {
                Integer::ZERO
            } else {
                num.mul(&p.abs()).div_mod_floor(&g).0
            };
            den = den.gcd(&q);
        }
        Some(self.div_(
            &self.number(Number::Integer(num)),
            &self.number(Number::Integer(den)),
        ))
    }
}
