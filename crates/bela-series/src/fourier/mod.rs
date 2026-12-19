//! Fourier series (`sympy/series/fourier.py`): `fourier_series`,
//! `FourierSeries` and `FiniteFourierSeries`.
//!
//! A Fourier series is a `Compound::Ext` node with SymPy's
//! arguments `(f, Tuple(x, a, b), Tuple(a0, an, bn))`: `an` and `bn` are
//! `SeqFormula`s for `FourierSeries`, and `Dict`s (from the multiple of
//! the frequency to the coefficient) for `FiniteFourierSeries`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod ops;

use std::sync::Arc;

use super::SeriesClass;
use super::sequences::LimitsArg;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special, WildProperty};
use crate::number::Number;
use crate::traverse::post_order;

pub use crate::build::dict_support::{build_dict, dict_items};

/// `d.get(key, 0)` of a `Dict` node.
pub(crate) fn dict_get(c: &Context, d: &Expr, key: &Expr) -> Expr {
    dict_items(d)
        .and_then(|v| v.into_iter().find(|(k, _)| k == key).map(|(_, v)| v))
        .unwrap_or_else(|| c.zero())
}

/// The class of a Fourier series node, if `e` is one.
pub fn fourier_class(e: &Expr) -> Option<SeriesClass> {
    match e.node() {
        Node::Compound(k, _) => SeriesClass::of(*k).filter(|c| c.is_fourier()),
        _ => None,
    }
}

pub(crate) fn has(e: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).contains(x)
}

/// `e.as_coeff_add()`: the numeric term and the others.
pub(crate) fn coeff_add_terms(c: &Context, e: &Expr) -> (Expr, Vec<Expr>) {
    match e.node() {
        Node::Number(_) => (e.clone(), vec![]),
        Node::Add(_) => {
            let args = crate::order::sympy_args(e);
            if args[0].as_number().is_some() {
                (args[0].clone(), args[1..].to_vec())
            } else {
                (c.zero(), args)
            }
        }
        _ => (c.zero(), vec![e.clone()]),
    }
}

/// `e.as_coeff_mul()[1]`: the factors other than the numeric one.
fn mul_factors(e: &Expr) -> Vec<Expr> {
    match e.node() {
        Node::Number(_) => vec![],
        Node::Mul(_) => {
            let args = crate::order::sympy_args(e);
            if args[0].as_number().is_some() {
                args[1..].to_vec()
            } else {
                args
            }
        }
        _ => vec![e.clone()],
    }
}

/// The Wild property `k.is_Integer and k != 0`.
#[derive(Debug)]
struct NonzeroInteger;

impl WildProperty for NonzeroInteger {
    fn id(&self) -> u64 {
        0x666f_7572_0000_0001
    }

    fn test(&self, e: &Expr) -> bool {
        matches!(e.as_number(), Some(Number::Integer(i)) if !i.is_zero())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// The Wild property `x not in k.free_symbols`.
#[derive(Debug)]
struct FreeOf(Expr);

impl WildProperty for FreeOf {
    fn id(&self) -> u64 {
        0x666f_7572_0000_0002 ^ self.0.structural_hash()
    }

    fn test(&self, e: &Expr) -> bool {
        !e.context().free_symbols(e).contains(&self.0)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FourierContext {
    /// `finite_check(f, x, L)`: whether `f` is a finite sum of sines and
    /// cosines of multiples of `pi*x/L`, and `f` as one.
    fn fourier_finite_check(&self, f: &Expr, x: &Expr, l: &Expr) -> Result<Option<Expr>>;
    /// `fourier_cos_seq(func, limits, n)`: `a0` and the `SeqFormula` of the
    /// cosine terms.
    fn fourier_cos_seq(&self, f: &Expr, limits: &Expr, n: &Expr) -> Result<(Expr, Expr)>;
    /// `fourier_sin_seq(func, limits, n)`.
    fn fourier_sin_seq(&self, f: &Expr, limits: &Expr, n: &Expr) -> Result<Expr>;
    /// `fourier_series(f, limits, finite)`.
    fn fourier_series(&self, f: &Expr, limits: Option<&LimitsArg>, finite: bool) -> Result<Expr>;
    /// `FiniteFourierSeries(f, limits, exprs)`, `exprs` either `(a0, an,
    /// bn)` or the sum of sines and cosines.
    fn finite_fourier_series_new(&self, f: &Expr, limits: &Expr, exprs: &Expr) -> Result<Expr>;
}

impl FourierContext for crate::Context {
    fn fourier_finite_check(&self, f: &Expr, x: &Expr, l: &Expr) -> Result<Option<Expr>> {
        let (a, b) = self.fourier_wilds(x)?;
        let pattern = self.add_(vec![
            self.mul_(vec![a.clone(), self.div_(&self.pi(), l), x.clone()]),
            b,
        ]);
        use crate::ext::simplify::{FuStep, fu_step};
        let e = fu_step(self, FuStep::Tr1, f)?;
        let e = fu_step(self, FuStep::Tr2, &e)?;
        let e = fu_step(self, FuStep::SincosToSum, &e)?;
        for s in coeff_add_terms(self, &e).1 {
            for t in mul_factors(&s) {
                if !self.free_symbols(&t).contains(x) {
                    continue;
                }
                let ok = match t.node() {
                    Node::Func(Func::Sin | Func::Cos, args) => {
                        self.pattern_match(&args[0], &pattern, false)?.is_some()
                    }
                    _ => false,
                };
                if !ok {
                    return Ok(None);
                }
            }
        }
        Ok(Some(e))
    }
    fn fourier_cos_seq(&self, f: &Expr, limits: &Expr, n: &Expr) -> Result<(Expr, Expr)> {
        // `integrate(func*term, limits)` checks the limits first.
        self.api_limits(f, std::slice::from_ref(limits))?;
        let l = limits.args();
        let (x, big_l) = (&l[0], self.sub_(&l[2], &l[1]));
        let cos_term = self.fourier_term(Func::Cos, n, x, &big_l);
        let int = self.integrate_limits(
            &self.mul_(vec![f.clone(), cos_term.clone()]),
            std::slice::from_ref(limits),
        )?;
        let formula = self.div_(&self.mul_(vec![self.int(2), cos_term, int]), &big_l);
        let a0 = self.div_(&self.subs(&formula, n, &self.zero())?, &self.int(2));
        let limits = LimitsArg::Seq(vec![n.clone(), self.one(), self.oo()]);
        Ok((a0, self.seq_formula_new(&formula, Some(&limits))?))
    }
    fn fourier_sin_seq(&self, f: &Expr, limits: &Expr, n: &Expr) -> Result<Expr> {
        // `integrate(func*term, limits)` checks the limits first.
        self.api_limits(f, std::slice::from_ref(limits))?;
        let l = limits.args();
        let (x, big_l) = (&l[0], self.sub_(&l[2], &l[1]));
        let sin_term = self.fourier_term(Func::Sin, n, x, &big_l);
        let int = self.integrate_limits(
            &self.mul_(vec![f.clone(), sin_term.clone()]),
            std::slice::from_ref(limits),
        )?;
        let formula = self.div_(&self.mul_(vec![self.int(2), sin_term, int]), &big_l);
        let limits = LimitsArg::Seq(vec![n.clone(), self.one(), self.oo()]);
        self.seq_formula_new(&formula, Some(&limits))
    }
    fn fourier_series(&self, f: &Expr, limits: Option<&LimitsArg>, finite: bool) -> Result<Expr> {
        let limits = self.fourier_limits(f, limits)?;
        let l = limits.args().to_vec();
        let x = &l[0];
        if !self.free_symbols(f).contains(x) {
            return Ok(f.clone());
        }
        if finite {
            let big_l = self.fourier_half_period(&limits);
            if let Some(res_f) = self.fourier_finite_check(f, x, &big_l)? {
                return self.finite_fourier_series_new(f, &limits, &res_f);
            }
        }
        let n = self.dummy(Some("n"), &[], None)?;
        let center = self.div_(&self.add_(vec![l[1].clone(), l[2].clone()]), &self.int(2));
        let fs = |a0: Expr, an: Expr, bn: Expr| {
            self.seq_raw(
                SeriesClass::FourierSeries,
                vec![f.clone(), limits.clone(), self.tuple_(vec![a0, an, bn])],
            )
        };
        if crate::assume::ask(&center, crate::assume::Fact::Zero) == Some(true) {
            let neg_f = self.subs(f, x, &self.neg_(x))?;
            if *f == neg_f {
                let (a0, an) = self.fourier_cos_seq(f, &limits, &n)?;
                return Ok(fs(a0, an, self.zero_seq()?));
            } else if *f == self.neg_(&neg_f) {
                let bn = self.fourier_sin_seq(f, &limits, &n)?;
                return Ok(fs(self.zero(), self.zero_seq()?, bn));
            }
        }
        let (a0, an) = self.fourier_cos_seq(f, &limits, &n)?;
        let bn = self.fourier_sin_seq(f, &limits, &n)?;
        Ok(fs(a0, an, bn))
    }
    fn finite_fourier_series_new(&self, f: &Expr, limits: &Expr, exprs: &Expr) -> Result<Expr> {
        let is_triple = matches!(exprs.node(), Node::Compound(Compound::Tuple, a) if a.len() == 3);
        let exprs = if is_triple {
            exprs.clone()
        } else {
            self.finite_fourier_coefficients(limits, exprs)?
        };
        Ok(self.seq_raw(
            SeriesClass::FiniteFourierSeries,
            vec![f.clone(), limits.clone(), exprs],
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FourierContextInternal {
    /// The wilds `a` (a nonzero integer) and `b` (free of `x`) of
    /// `finite_check` and `FiniteFourierSeries`.
    fn fourier_wilds(&self, x: &Expr) -> Result<(Expr, Expr)>;
    /// `abs(b - a)/2` of the limits `(x, a, b)`.
    fn fourier_half_period(&self, limits: &Expr) -> Expr;
    /// `_process_limits(func, limits)`: `Tuple(x, start, stop)`.
    fn fourier_limits(&self, f: &Expr, limits: Option<&LimitsArg>) -> Result<Expr>;
    /// `cos(2*n*pi*x/L)` or `sin(...)`.
    fn fourier_term(&self, f: Func, n: &Expr, x: &Expr, big_l: &Expr) -> Expr;
    /// `SeqFormula(0, (1, oo))`.
    fn zero_seq(&self) -> Result<Expr>;
    /// `Tuple(a0, an, bn)` of a sum of sines and cosines.
    fn finite_fourier_coefficients(&self, limits: &Expr, exprs: &Expr) -> Result<Expr>;
}

impl FourierContextInternal for crate::Context {
    fn fourier_wilds(&self, x: &Expr) -> Result<(Expr, Expr)> {
        let a = self.wild("a", &[], vec![], vec![Arc::new(NonzeroInteger)])?;
        let b = self.wild("b", &[], vec![], vec![Arc::new(FreeOf(x.clone()))])?;
        Ok((a, b))
    }
    fn fourier_half_period(&self, limits: &Expr) -> Expr {
        let l = limits.args();
        let d = self.sub_(&l[2], &l[1]);
        self.div_(&self.func_(Func::Abs, vec![d]), &self.int(2))
    }
    fn fourier_limits(&self, f: &Expr, limits: Option<&LimitsArg>) -> Result<Expr> {
        let find_x = || {
            let free = self.free_symbols(f);
            match free.len() {
                1 => Ok(free.into_iter().next().expect("one symbol")),
                0 => self.dummy(Some("k"), &[], None),
                _ => Err(Error::InvalidArgument(format!(
                    " specify dummy variables for {}. If the function contains more than one \
                     free symbol, a dummy variable should be supplied explicitly e.g. \
                     FourierSeries(m*n**2, (n, -pi, pi))",
                    bela_core::display::to_str(f)
                ))),
            }
        };
        let (mut x, mut start, mut stop) = (None, None, None);
        match limits {
            None => {
                x = Some(find_x()?);
                start = Some(self.neg_(&self.pi()));
                stop = Some(self.pi());
            }
            Some(LimitsArg::Seq(v)) if v.len() == 3 => {
                (x, start, stop) = (Some(v[0].clone()), Some(v[1].clone()), Some(v[2].clone()));
            }
            Some(LimitsArg::Seq(v)) if v.len() == 2 => {
                x = Some(find_x()?);
                (start, stop) = (Some(v[0].clone()), Some(v[1].clone()));
            }
            Some(_) => {}
        }
        let invalid = || {
            let given = limits.map_or_else(|| "None".to_string(), LimitsArg::describe);
            Error::InvalidArgument(format!("Invalid limits given: {given}"))
        };
        let (Some(x), Some(start), Some(stop)) = (x, start, stop) else {
            return Err(invalid());
        };
        if !matches!(x.node(), Node::Symbol(s) if s.wild().is_none()) {
            return Err(invalid());
        }
        let unbounded = |e: &Expr| {
            matches!(
                e.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity)
            )
        };
        if unbounded(&start) || unbounded(&stop) {
            return Err(Error::InvalidArgument(
                "Both the start and end value should be bounded".into(),
            ));
        }
        Ok(self.tuple_(vec![x, start, stop]))
    }
    fn fourier_term(&self, f: Func, n: &Expr, x: &Expr, big_l: &Expr) -> Expr {
        let arg = self.div_(
            &self.mul_(vec![self.int(2), n.clone(), self.pi(), x.clone()]),
            big_l,
        );
        self.func_(f, vec![arg])
    }
    fn zero_seq(&self) -> Result<Expr> {
        let limits = LimitsArg::Seq(vec![self.one(), self.oo()]);
        self.seq_formula_new(&self.zero(), Some(&limits))
    }
    fn finite_fourier_coefficients(&self, limits: &Expr, exprs: &Expr) -> Result<Expr> {
        let (c, e) = coeff_add_terms(self, exprs);
        let mut terms = vec![c];
        for i in e {
            terms.push(crate::ext::simplify::fu_step(
                self,
                crate::ext::simplify::FuStep::Tr10,
                &i,
            )?);
        }
        let rexpr = self.add_(terms);
        let hints = crate::Hints {
            trig: false,
            power_base: false,
            power_exp: false,
            log: false,
            ..Default::default()
        };
        let expanded = self.expand_hints(&rexpr, &hints)?;
        let (mut a0, exp_ls) = coeff_add_terms(self, &expanded);
        let x = &limits.args()[0];
        let big_l = self.fourier_half_period(limits);
        let (a, b) = self.fourier_wilds(x)?;
        let arg = self.mul_(vec![a.clone(), self.div_(&self.pi(), &big_l), x.clone()]);
        let cos_p = self.mul_(vec![b.clone(), self.func_(Func::Cos, vec![arg.clone()])]);
        let sin_p = self.mul_(vec![b.clone(), self.func_(Func::Sin, vec![arg])]);
        let mut an: Vec<(Expr, Expr)> = vec![];
        let mut bn: Vec<(Expr, Expr)> = vec![];
        let add_to = |d: &mut Vec<(Expr, Expr)>, k: Expr, v: Expr| match d
            .iter_mut()
            .find(|(kk, _)| *kk == k)
        {
            Some(slot) => slot.1 = self.add_(vec![v, slot.1.clone()]),
            None => d.push((k, v)),
        };
        for p in exp_ls {
            let t = self
                .pattern_match(&p, &cos_p, false)?
                .filter(|r| !r.0.is_empty());
            let q = self
                .pattern_match(&p, &sin_p, false)?
                .filter(|r| !r.0.is_empty());
            let get = |r: &crate::Repl, w: &Expr| {
                r.0.iter().find(|(k, _)| k == w).map(|(_, v)| v.clone())
            };
            if let Some(t) = t {
                let (ka, kb) = (get(&t, &a), get(&t, &b));
                add_to(&mut an, ka.expect("a matched"), kb.expect("b matched"));
            } else if let Some(q) = q {
                let (ka, kb) = (get(&q, &a), get(&q, &b));
                add_to(&mut bn, ka.expect("a matched"), kb.expect("b matched"));
            } else {
                a0 = self.add_(vec![a0, p]);
            }
        }
        Ok(self.tuple_(vec![a0, build_dict(self, an)?, build_dict(self, bn)?]))
    }
}
