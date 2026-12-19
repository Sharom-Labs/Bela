//! The terms of a Fourier series and the operations on it: `term`,
//! `truncate`, `sigma_approximation`, `shift`, `shiftx`, `scale`,
//! `scalex` and addition.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{SeriesClass, dict_get, dict_items, fourier_class, has};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func};

/// `truncate(n)`'s `n`: a number of terms, or `oo`.
#[derive(Clone, Copy, Debug)]
pub enum TruncateTo {
    Terms(usize),
    All,
}

/// The parts of a Fourier series.
pub(crate) struct Parts {
    class: SeriesClass,
    function: Expr,
    limits: Expr,
    a0: Expr,
    an: Expr,
    bn: Expr,
}

fn parts(e: &Expr) -> Result<Parts> {
    let class = fourier_class(e).ok_or_else(|| {
        Error::Type(format!(
            "{} is not a Fourier series",
            bela_core::display::to_str(e)
        ))
    })?;
    let a = e.args();
    let c = a[2].args();
    Ok(Parts {
        class,
        function: a[0].clone(),
        limits: a[1].clone(),
        a0: c[0].clone(),
        an: c[1].clone(),
        bn: c[2].clone(),
    })
}

impl Parts {
    fn x(&self) -> &Expr {
        &self.limits.args()[0]
    }

    fn period(&self) -> (&Expr, &Expr) {
        let l = self.limits.args();
        (&l[1], &l[2])
    }

    fn finite(&self) -> bool {
        self.class == SeriesClass::FiniteFourierSeries
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FourierOpsContext {
    /// `s.interval`.
    fn fourier_interval(&self, e: &Expr) -> Result<Expr>;
    /// `s.length`.
    fn fourier_length(&self, e: &Expr) -> Result<Expr>;
    /// `s.term(pt)`.
    fn fourier_term_at(&self, e: &Expr, pt: &Expr) -> Result<Expr>;
    /// `s.truncate(n)` for `n` not `None`: the sum of the first `n`
    /// nonzero terms.
    fn fourier_truncate(&self, e: &Expr, n: TruncateTo) -> Result<Expr>;
    /// `s.sigma_approximation(n)`.
    fn fourier_sigma_approximation(&self, e: &Expr, n: i64) -> Result<Expr>;
    /// `s.shift(s)`: the series of `f + s`.
    fn fourier_shift(&self, e: &Expr, s: &Expr) -> Result<Expr>;
    /// `s.shiftx(s)`: the series of `f(x + s)`.
    fn fourier_shiftx(&self, e: &Expr, s: &Expr) -> Result<Expr>;
    /// `s.scale(s)`: the series of `s*f`.
    fn fourier_scale(&self, e: &Expr, s: &Expr) -> Result<Expr>;
    /// `s.scalex(s)`: the series of `f(s*x)`.
    fn fourier_scalex(&self, e: &Expr, s: &Expr) -> Result<Expr>;
    /// `s + other` for a Fourier series `s`: `None` where SymPy's
    /// `FiniteFourierSeries.__add__` returns `None`.
    fn fourier_add(&self, e: &Expr, other: &Expr) -> Result<Option<Expr>>;
}

impl FourierOpsContext for crate::Context {
    fn fourier_interval(&self, e: &Expr) -> Result<Expr> {
        let p = parts(e)?;
        if !p.finite() {
            return self.interval(&self.zero(), &self.oo(), false, false);
        }
        let mut length: i64 = if crate::truthy(&p.a0) { 1 } else { 0 };
        let mut keys: Vec<Expr> = vec![];
        for d in [&p.an, &p.bn] {
            keys.extend(
                dict_items(d)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(k, _)| k),
            );
        }
        let max = keys
            .iter()
            .filter_map(|k| {
                k.as_number()
                    .and_then(|n| n.as_integer())
                    .and_then(|i| i.to_i64())
            })
            .max()
            .ok_or_else(|| Error::InvalidArgument("max() iterable argument is empty".into()))?;
        length += max + 1;
        self.interval(&self.zero(), &self.int(length), false, false)
    }
    fn fourier_length(&self, e: &Expr) -> Result<Expr> {
        let p = parts(e)?;
        if !p.finite() {
            return Ok(self.oo());
        }
        let i = self.fourier_interval(e)?;
        Ok(self.sub_(&self.set_sup(&i)?, &self.set_inf(&i)?))
    }
    fn fourier_term_at(&self, e: &Expr, pt: &Expr) -> Result<Expr> {
        let i = self.fourier_interval(e)?;
        let (start, stop) = (self.set_inf(&i)?, self.set_sup(&i)?);
        let below = self.rel_truth(&self.relational(Compound::StrictLessThan, pt, &start)?)?;
        if below || self.rel_truth(&self.relational(Compound::StrictGreaterThan, pt, &stop)?)? {
            return Err(Error::Index(format!(
                "Index {} out of bounds {}",
                bela_core::display::to_str(pt),
                bela_core::display::to_str(&i)
            )));
        }
        let p = parts(e)?;
        if pt.is_zero() {
            return Ok(p.a0);
        }
        if p.finite() {
            let arg = self.mul_(vec![
                pt.clone(),
                self.div_(&self.pi(), &self.fourier_l(&p)),
                p.x().clone(),
            ]);
            let c = self.mul_(vec![
                dict_get(self, &p.an, pt),
                self.func_(Func::Cos, vec![arg.clone()]),
            ]);
            let s = self.mul_(vec![
                dict_get(self, &p.bn, pt),
                self.func_(Func::Sin, vec![arg]),
            ]);
            return Ok(self.add_(vec![c, s]));
        }
        Ok(self.add_(vec![self.seq_coeff(&p.an, pt)?, self.seq_coeff(&p.bn, pt)?]))
    }
    fn fourier_truncate(&self, e: &Expr, n: TruncateTo) -> Result<Expr> {
        let length = self.fourier_length(e)?;
        let finite_len = length
            .as_number()
            .and_then(|n| n.as_integer())
            .and_then(|i| i.to_i64());
        if finite_len.is_none() && matches!(n, TruncateTo::All) {
            // Every term of an infinite series: SymPy never returns.
            return Err(Error::InvalidArgument(
                "an infinite Fourier series truncates only to a nonnegative integer number of terms"
                    .into(),
            ));
        }
        let mut terms = vec![];
        let mut i = 0;
        loop {
            if finite_len.is_some_and(|l| i >= l) {
                break;
            }
            if let TruncateTo::Terms(n) = n {
                if terms.len() == n {
                    break;
                }
            }
            let t = self.fourier_term_at(e, &self.int(i))?;
            i += 1;
            if !t.is_zero() {
                terms.push(t);
            }
        }
        Ok(self.add_(terms))
    }
    fn fourier_sigma_approximation(&self, e: &Expr, n: i64) -> Result<Expr> {
        let terms = self.fourier_terms(e, Some(n))?;
        let mut out = vec![];
        for (i, t) in terms.into_iter().enumerate() {
            if t.is_zero() {
                continue;
            }
            let arg = self.div_(
                &self.mul_(vec![self.pi(), self.int(i as i64)]),
                &self.int(n),
            );
            out.push(self.mul_(vec![self.func_(Func::Sinc, vec![arg]), t]));
        }
        Ok(self.add_(out))
    }
    fn fourier_shift(&self, e: &Expr, s: &Expr) -> Result<Expr> {
        let p = parts(e)?;
        self.check_independent(s, p.x())?;
        let a0 = self.add_(vec![p.a0.clone(), s.clone()]);
        let f = self.add_(vec![p.function.clone(), s.clone()]);
        Ok(self.fourier_rebuild(&p, f, a0, p.an.clone(), p.bn.clone()))
    }
    fn fourier_shiftx(&self, e: &Expr, s: &Expr) -> Result<Expr> {
        let p = parts(e)?;
        let x = p.x().clone();
        self.check_independent(s, &x)?;
        let xs = self.add_(vec![x.clone(), s.clone()]);
        let f = self.subs(&p.function, &x, &xs)?;
        if p.finite() {
            let t = self.subs(&self.fourier_truncate(e, TruncateTo::Terms(3))?, &x, &xs)?;
            return self.finite_fourier_series_new(&f, &p.limits, &t);
        }
        let an = self.subs(&p.an, &x, &xs)?;
        let bn = self.subs(&p.bn, &x, &xs)?;
        Ok(self.fourier_rebuild(&p, f, p.a0.clone(), an, bn))
    }
    fn fourier_scale(&self, e: &Expr, s: &Expr) -> Result<Expr> {
        let p = parts(e)?;
        self.check_independent(s, p.x())?;
        let f = self.mul_(vec![p.function.clone(), s.clone()]);
        if p.finite() {
            let t = self.mul_(vec![
                self.fourier_truncate(e, TruncateTo::Terms(3))?,
                s.clone(),
            ]);
            return self.finite_fourier_series_new(&f, &p.limits, &t);
        }
        let an = self.seq_coeff_mul(&p.an, s)?;
        let bn = self.seq_coeff_mul(&p.bn, s)?;
        let a0 = self.mul_(vec![p.a0.clone(), s.clone()]);
        Ok(self.fourier_rebuild(&p, f, a0, an, bn))
    }
    fn fourier_scalex(&self, e: &Expr, s: &Expr) -> Result<Expr> {
        let p = parts(e)?;
        let x = p.x().clone();
        self.check_independent(s, &x)?;
        let xs = self.mul_(vec![x.clone(), s.clone()]);
        let f = self.subs(&p.function, &x, &xs)?;
        if p.finite() {
            let t = self.subs(&self.fourier_truncate(e, TruncateTo::Terms(3))?, &x, &xs)?;
            return self.finite_fourier_series_new(&f, &p.limits, &t);
        }
        let an = self.subs(&p.an, &x, &xs)?;
        let bn = self.subs(&p.bn, &x, &xs)?;
        Ok(self.fourier_rebuild(&p, f, p.a0.clone(), an, bn))
    }
    fn fourier_add(&self, e: &Expr, other: &Expr) -> Result<Option<Expr>> {
        let p = parts(e)?;
        if p.finite() {
            if fourier_class(other).is_none() {
                return Ok(None);
            }
            let limits = super::LimitsArg::Seq(p.limits.args().to_vec());
            let full = self.fourier_series(&p.function, Some(&limits), false)?;
            return self.fourier_add(other, &full);
        }
        let Ok(q) = parts(other) else {
            return Ok(Some(self.add_(vec![e.clone(), other.clone()])));
        };
        if p.period() != q.period() {
            return Err(Error::InvalidArgument(
                "Both the series should have same periods".into(),
            ));
        }
        let x = p.x().clone();
        let function = self.add_(vec![p.function.clone(), self.subs(&q.function, q.x(), &x)?]);
        if !self.free_symbols(&function).contains(&x) {
            return Ok(Some(function));
        }
        let add = |a: &Expr, b: &Expr| {
            if super::super::sequences::seq_class(b).is_none() {
                return Err(Error::Type(format!(
                    "cannot add sequence and <class 'sympy.core.{}'>",
                    crate::order::class_name(b)
                )));
            }
            self.seq_add_new(vec![a.clone(), b.clone()], true)
        };
        let an = add(&p.an, &q.an)?;
        let bn = add(&p.bn, &q.bn)?;
        let a0 = self.add_(vec![p.a0.clone(), q.a0.clone()]);
        Ok(Some(self.fourier_rebuild(&p, function, a0, an, bn)))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FourierOpsContextInternal {
    /// `s.L`: half the period.
    fn fourier_l(&self, p: &Parts) -> Expr;
    /// The first `n` terms (`s[:n]`, `None` for all of a finite series).
    fn fourier_terms(&self, e: &Expr, n: Option<i64>) -> Result<Vec<Expr>>;
    /// The `ValueError` of the operations for `s` depending on `x`.
    fn check_independent(&self, s: &Expr, x: &Expr) -> Result<()>;
    fn fourier_rebuild(&self, p: &Parts, f: Expr, a0: Expr, an: Expr, bn: Expr) -> Expr;
    /// `s._eval_as_leading_term(x, logx, cdir)`: the first nonzero term.
    fn fourier_leading_term(&self, e: &Expr) -> Result<Expr>;
    /// `s._eval_subs(old, new)`: `s` itself when `old` has `x`.
    fn fourier_eval_subs(&self, e: &Expr, old: &Expr) -> Option<Expr>;
}

impl FourierOpsContextInternal for crate::Context {
    fn fourier_l(&self, p: &Parts) -> Expr {
        self.fourier_half_period(&p.limits)
    }
    fn fourier_terms(&self, e: &Expr, n: Option<i64>) -> Result<Vec<Expr>> {
        let n = match n {
            Some(n) => n,
            None => self
                .fourier_length(e)?
                .as_number()
                .and_then(|n| n.as_integer())
                .and_then(|i| i.to_i64())
                .ok_or_else(|| {
                    Error::Type("'Infinity' object cannot be interpreted as an integer".into())
                })?,
        };
        (0..n)
            .map(|i| self.fourier_term_at(e, &self.int(i)))
            .collect()
    }
    fn check_independent(&self, s: &Expr, x: &Expr) -> Result<()> {
        if self.free_symbols(s).contains(x) {
            return Err(Error::InvalidArgument(format!(
                "'{}' should be independent of {}",
                bela_core::display::to_str(s),
                bela_core::display::to_str(x)
            )));
        }
        Ok(())
    }
    fn fourier_rebuild(&self, p: &Parts, f: Expr, a0: Expr, an: Expr, bn: Expr) -> Expr {
        self.seq_raw(
            p.class,
            vec![f, p.limits.clone(), self.tuple_(vec![a0, an, bn])],
        )
    }
    fn fourier_leading_term(&self, e: &Expr) -> Result<Expr> {
        let mut i = 0;
        loop {
            let t = self.fourier_term_at(e, &self.int(i))?;
            if !t.is_zero() {
                return Ok(t);
            }
            i += 1;
        }
    }
    fn fourier_eval_subs(&self, e: &Expr, old: &Expr) -> Option<Expr> {
        let x = &e.args()[1].args()[0];
        has(old, x).then(|| e.clone())
    }
}
