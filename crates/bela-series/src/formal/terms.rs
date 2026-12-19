//! The terms of a formal power series: `term`, `polynomial`, `truncate`
//! and `infinite`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{SeriesClass, fps_class, has};
use crate::build::simplify_settings::SimplifyOpts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};

/// The arguments of a `FormalPowerSeries` node.
pub(crate) struct FpsArgs {
    pub function: Expr,
    pub x: Expr,
    pub x0: Expr,
    pub dir: Expr,
    pub ak: Expr,
    pub xk: Expr,
    pub ind: Expr,
}

/// The arguments of `e`, a `FormalPowerSeries`.
pub(crate) fn fps_args(e: &Expr) -> Result<FpsArgs> {
    if fps_class(e) != Some(SeriesClass::FormalPowerSeries) {
        return Err(Error::Type(format!(
            "{} is not a FormalPowerSeries",
            bela_core::display::to_str(e)
        )));
    }
    let a = e.args();
    let r = a[4].args();
    Ok(FpsArgs {
        function: a[0].clone(),
        x: a[1].clone(),
        x0: a[2].clone(),
        dir: a[3].clone(),
        ak: r[0].clone(),
        xk: r[1].clone(),
        ind: r[2].clone(),
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FormalTermsContext {
    /// `s._get_pow_x(term)`: the exponent of `x` in a term.
    fn fps_pow_x(&self, term: &Expr, x: &Expr) -> Expr;
    /// `FormalPowerSeries._eval_term(pt)`.
    fn fps_eval_term(&self, e: &Expr, pt: &Expr) -> Result<Expr>;
    /// `s.term(pt)` of a formal power series: an `IndexError` below 0.
    fn fps_term(&self, e: &Expr, pt: &Expr) -> Result<Expr>;
    /// `s.polynomial(n)`: the terms of the powers of `x` below `n`.
    fn fps_polynomial(&self, e: &Expr, n: i64) -> Result<Expr>;
    /// `s.truncate(n)` for `n` not `None`: the polynomial plus the order
    /// of `x**n`.
    fn fps_truncate(&self, e: &Expr, n: i64) -> Result<Expr>;
    /// `s.infinite`: `ind + Sum(ak*xk, (k, start, oo))`.
    fn fps_infinite(&self, e: &Expr) -> Result<Expr>;
}

impl FormalTermsContext for crate::Context {
    fn fps_pow_x(&self, term: &Expr, x: &Expr) -> Expr {
        let dep = self.as_independent(term, std::slice::from_ref(x), None).1;
        let (xterm, pow_x) = self.as_base_exp(&dep);
        if !has(&xterm, x) {
            return self.zero();
        }
        pow_x
    }
    fn fps_eval_term(&self, e: &Expr, pt: &Expr) -> Result<Expr> {
        let a = fps_args(e)?;
        let mut term = match self.seq_coeff(&a.xk, pt) {
            Ok(pt_xk) => match self.seq_coeff(&a.ak, pt) {
                Ok(c) => {
                    let pt_ak = self.simplify(&c, SimplifyOpts::default())?;
                    self.mul_(vec![pt_ak, pt_xk])
                }
                Err(Error::Index(_)) => self.zero(),
                Err(err) => return Err(err),
            },
            Err(Error::Index(_)) => self.zero(),
            Err(err) => return Err(err),
        };
        if crate::truthy(&a.ind) {
            let mut ind = self.zero();
            let syms = self.fps_syms(e);
            for t in self.make_add_args(&a.ind) {
                let pow_x = self.numeric_part(&self.fps_pow_x(&t, &a.x), &syms);
                let take = (pt.is_zero() && self.lt(&pow_x, &self.one())?)
                    || (self.ge(&pow_x, pt)?
                        && self.lt(&pow_x, &self.add_(vec![pt.clone(), self.one()]))?);
                if take {
                    ind = self.add_(vec![ind, t]);
                }
            }
            term = self.add_(vec![term, ind]);
        }
        Ok(
            match self.collect(&term, std::slice::from_ref(&a.x), true, None)? {
                Ok(r) => r,
                Err(_) => term,
            },
        )
    }
    fn fps_term(&self, e: &Expr, pt: &Expr) -> Result<Expr> {
        if fps_class(e).is_some_and(SeriesClass::is_finite_fps) {
            return Err(Error::NotImplemented(
                "By the current logic, one can get terms upto a certain order, instead of \
                 getting term by term."
                    .into(),
            ));
        }
        if self.lt(pt, &self.zero())? {
            return Err(Error::Index(format!(
                "Index {} out of bounds Interval(0, oo)",
                bela_core::display::to_str(pt)
            )));
        }
        self.fps_eval_term(e, pt)
    }
    fn fps_polynomial(&self, e: &Expr, n: i64) -> Result<Expr> {
        if fps_class(e).is_some_and(SeriesClass::is_finite_fps) {
            return self.fps_finite_terms(e, n);
        }
        let a = fps_args(e)?;
        let syms = self.fps_syms(e);
        let nn = self.int(n);
        let mut terms = vec![];
        let mut i = 0i64;
        loop {
            let t = self.fps_term(e, &self.int(i))?;
            let xp = self.numeric_part(&self.fps_pow_x(&t, &a.x), &syms);
            let stop = self.ge(&xp, &nn)?
                || (crate::assume::ask(&xp, crate::assume::Fact::Integer) == Some(true)
                    && i == n + 1);
            if stop {
                break;
            } else if !t.is_zero() {
                terms.push(t);
            }
            i += 1;
        }
        Ok(self.add_(terms))
    }
    fn fps_truncate(&self, e: &Expr, n: i64) -> Result<Expr> {
        let ffps = if fps_class(e).is_some_and(SeriesClass::is_finite_fps) {
            e.args()[0].clone()
        } else {
            e.clone()
        };
        let a = fps_args(&ffps)?;
        let pt_xk = self.seq_coeff(&a.xk, &self.int(n))?;
        let x0 = if a.x0 == self.neg_oo() && fps_class(e) == Some(SeriesClass::FormalPowerSeries) {
            self.oo()
        } else {
            a.x0.clone()
        };
        let poly = self.fps_polynomial(e, n)?;
        let o = self.order(&pt_xk, Some(&[(a.x.clone(), x0)]))?;
        Ok(self.add_(vec![poly, o]))
    }
    fn fps_infinite(&self, e: &Expr) -> Result<Expr> {
        if fps_class(e).is_some_and(SeriesClass::is_finite_fps) {
            return Err(Error::NotImplemented(
                "No infinite version for an object of FiniteFormalPowerSeries class.".into(),
            ));
        }
        let a = fps_args(e)?;
        let k = super::super::sequences::variables(&a.ak)
            .pop()
            .expect("a SeqFormula has a variable");
        let (fa, fx) = (&a.ak.args()[0], &a.xk.args()[0]);
        let lim = self.tuple_(vec![k, self.seq_start(&a.ak)?, self.seq_stop(&a.ak)?]);
        let s = self.limits_new(
            Compound::Sum,
            &self.mul_(vec![fa.clone(), fx.clone()]),
            &[lim],
            1,
        )?;
        Ok(self.add_(vec![a.ind, s]))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FormalTermsContextInternal {
    /// `pow_x.as_coeff_add(*sym)[0]` where `pow_x.has(*sym)`.
    fn numeric_part(&self, pow_x: &Expr, syms: &[Expr]) -> Expr;
    fn lt(&self, a: &Expr, b: &Expr) -> Result<bool>;
    fn ge(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `s.free_symbols` of a series, sorted.
    fn fps_syms(&self, e: &Expr) -> Vec<Expr>;
    /// `s._eval_as_leading_term(x, logx, cdir)`: the first nonzero term.
    fn fps_leading_term(&self, e: &Expr) -> Result<Expr>;
    /// `s._eval_subs(old, new)`: `s` itself when `old` has `x`.
    fn fps_eval_subs(&self, e: &Expr, old: &Expr) -> Option<Expr>;
}

impl FormalTermsContextInternal for crate::Context {
    fn numeric_part(&self, pow_x: &Expr, syms: &[Expr]) -> Expr {
        if !syms.iter().any(|s| has(pow_x, s)) {
            return pow_x.clone();
        }
        match pow_x.node() {
            Node::Add(_) => {
                let (ind, _): (Vec<Expr>, Vec<Expr>) =
                    crate::order::sympy_args(pow_x).into_iter().partition(|t| {
                        let fs = self.free_symbols(t);
                        !syms.iter().any(|s| fs.contains(s))
                    });
                self.add_(ind)
            }
            _ => {
                let fs = self.free_symbols(pow_x);
                if syms.iter().any(|s| fs.contains(s)) {
                    self.zero()
                } else {
                    pow_x.clone()
                }
            }
        }
    }
    fn lt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.rel_truth(&self.relational(Compound::StrictLessThan, a, b)?)
    }
    fn ge(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.rel_truth(&self.relational(Compound::GreaterThan, a, b)?)
    }
    fn fps_syms(&self, e: &Expr) -> Vec<Expr> {
        let mut s: Vec<Expr> = self.free_symbols(e).into_iter().collect();
        crate::order::ordered(&mut s);
        s
    }
    fn fps_leading_term(&self, e: &Expr) -> Result<Expr> {
        let mut i = 0;
        loop {
            let t = self.fps_term(e, &self.int(i))?;
            if !t.is_zero() {
                return Ok(t);
            }
            i += 1;
        }
    }
    fn fps_eval_subs(&self, e: &Expr, old: &Expr) -> Option<Expr> {
        let x = &e.args()[1];
        has(old, x).then(|| e.clone())
    }
}
