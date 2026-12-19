//! The finite formal power series: `FormalPowerSeriesProduct`,
//! `FormalPowerSeriesCompose` and `FormalPowerSeriesInverse`, whose terms
//! are computed up to an order.
#[allow(unused_imports)]
use crate::prelude::*;

use super::terms::fps_args;
use super::{SeriesClass, fps_class};
use crate::error::{Error, Result};
use crate::expr::{Expr, Func};
use crate::number::Number;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FormalFiniteContext {
    /// `s.product(other)`.
    fn fps_product(&self, e: &Expr, other: &Expr) -> Result<Expr>;
    /// `s.compose(other)`.
    fn fps_compose(&self, e: &Expr, other: &Expr) -> Result<Expr>;
    /// `s.inverse()`.
    fn fps_inverse(&self, e: &Expr) -> Result<Expr>;
    /// The function of a finite series: `f*g`, `f(g)` or `1/f`.
    fn fps_finite_function(&self, e: &Expr) -> Result<Expr>;
    /// `s.coeff_bell(n)`: the sequence of the Bell polynomials of the
    /// coefficients.
    fn fps_coeff_bell(&self, s: &Expr, n: i64) -> Result<Expr>;
    /// `s._eval_terms(n)` of a finite series: its terms below `x**n`.
    fn fps_finite_terms(&self, e: &Expr, n: i64) -> Result<Expr>;
}

impl FormalFiniteContext for crate::Context {
    fn fps_product(&self, e: &Expr, other: &Expr) -> Result<Expr> {
        self.fps_check_pair(e, other)?;
        Ok(self.seq_raw(
            SeriesClass::FormalPowerSeriesProduct,
            vec![e.clone(), other.clone()],
        ))
    }
    fn fps_compose(&self, e: &Expr, other: &Expr) -> Result<Expr> {
        self.fps_check_pair(e, other)?;
        let b = fps_args(other)?;
        let t0 = self.fps_eval_term(other, &self.zero())?;
        let (c, _) = self.as_coeff_mul_deps(&t0, &b.x);
        if !c.is_zero() {
            return Err(Error::InvalidArgument(
                "The formal power series of the inner function should not have any constant \
                 coefficient term."
                    .into(),
            ));
        }
        Ok(self.seq_raw(
            SeriesClass::FormalPowerSeriesCompose,
            vec![e.clone(), other.clone()],
        ))
    }
    fn fps_inverse(&self, e: &Expr) -> Result<Expr> {
        let t0 = self.fps_eval_term(e, &self.zero())?;
        if crate::assume::ask(&t0, crate::assume::Fact::Zero) == Some(true) {
            return Err(Error::InvalidArgument(
                "Constant coefficient should exist for an inverse of a formal power series to \
                 exist."
                    .into(),
            ));
        }
        Ok(self.seq_raw(SeriesClass::FormalPowerSeriesInverse, vec![e.clone()]))
    }
    fn fps_finite_function(&self, e: &Expr) -> Result<Expr> {
        let a = fps_args(&e.args()[0])?;
        Ok(match fps_class(e) {
            Some(SeriesClass::FormalPowerSeriesProduct) => {
                let b = fps_args(&e.args()[1])?;
                self.mul_(vec![a.function, b.function])
            }
            Some(SeriesClass::FormalPowerSeriesCompose) => {
                let b = fps_args(&e.args()[1])?;
                self.subs(&a.function, &a.x, &b.function)?
            }
            Some(SeriesClass::FormalPowerSeriesInverse) => self.div_(&self.one(), &a.function),
            _ => {
                return Err(Error::Attribute(
                    "'FiniteFormalPowerSeries' object has no attribute 'function'".into(),
                ));
            }
        })
    }
    fn fps_coeff_bell(&self, s: &Expr, n: i64) -> Result<Expr> {
        let bc = self.bell_coeff_seq(s)?;
        let mut inner = vec![];
        for j in 1..=n {
            let syms = self.seq_slice(&bc, None, Some(n - j + 1), None)?;
            inner.push(self.func_(
                Func::Bell,
                vec![self.int(n), self.int(j), self.tuple_(syms)],
            ));
        }
        let k = self.dummy(Some("k"), &[], None)?;
        let limits = super::super::sequences::LimitsArg::Seq(vec![k, self.one(), self.oo()]);
        self.seq_per_new(&self.tuple_(inner), Some(&limits))
    }
    fn fps_finite_terms(&self, e: &Expr, n: i64) -> Result<Expr> {
        let ffps = &e.args()[0];
        let a = fps_args(ffps)?;
        let xk = |i: i64| self.seq_coeff(&a.xk, &self.int(i));
        match fps_class(e) {
            Some(SeriesClass::FormalPowerSeriesProduct) => {
                let b = fps_args(&e.args()[1])?;
                let c1 = self.ak_from(&a.ak, 0)?;
                let c2 = self.ak_from(&b.ak, 0)?;
                let s1 = self.seq_slice(&c1, None, Some(n), None)?;
                let s2 = self.seq_slice(&c2, None, Some(n), None)?;
                let aks = self.fps_convolution(&s1, &s2)?;
                let mut terms = vec![];
                for (i, ak) in aks.iter().enumerate().take(n as usize) {
                    terms.push(self.mul_(vec![ak.clone(), xk(i as i64)?]));
                }
                Ok(self.add_(terms))
            }
            Some(
                c @ (SeriesClass::FormalPowerSeriesCompose | SeriesClass::FormalPowerSeriesInverse),
            ) => {
                let mut terms = vec![self.fps_eval_term(ffps, &self.zero())?];
                let fact = self.fact_seq(&a.ak)?;
                let aux = if c == SeriesClass::FormalPowerSeriesCompose {
                    self.bell_coeff_seq(ffps)?
                } else {
                    let k = super::super::sequences::variables(&a.xk)
                        .pop()
                        .expect("a SeqFormula has a variable");
                    let inv = self.fps_eval_term(ffps, &self.zero())?;
                    let p = self.pow_(&inv, &self.neg_(&self.add_(vec![k.clone(), self.one()])));
                    let inv_seq = self.seq_to_oo(&p, &k, &self.one())?;
                    let kk = super::super::sequences::variables(&a.ak)
                        .pop()
                        .expect("a SeqFormula has a variable");
                    let sign = self.seq_per_new(
                        &self.tuple_(vec![self.int(-1), self.one()]),
                        Some(&super::super::sequences::LimitsArg::Seq(vec![
                            kk,
                            self.one(),
                            self.oo(),
                        ])),
                    )?;
                    let sf = self.seq_mul_new(vec![sign, fact.clone()], true)?;
                    self.seq_mul_new(vec![sf, inv_seq], true)?
                };
                let inner = if c == SeriesClass::FormalPowerSeriesCompose {
                    e.args()[1].clone()
                } else {
                    ffps.clone()
                };
                for i in 1..n {
                    let bell_seq = self.fps_coeff_bell(&inner, i)?;
                    let seq = self.seq_mul_new(vec![aux.clone(), bell_seq], true)?;
                    let s = self.add_(self.seq_slice(&seq, None, Some(i), None)?);
                    let f = self.seq_slice(&fact, Some(i - 1), Some(i), None)?.remove(0);
                    terms.push(self.mul_(vec![self.div_(&s, &f), xk(i)?]));
                }
                Ok(self.add_(terms))
            }
            _ => Err(Error::NotImplemented(format!(
                "({})._eval_terms()",
                bela_core::display::to_str(e)
            ))),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FormalFiniteContextInternal {
    /// The checks of `product`, `compose`: both series about the same
    /// point, from the same direction, in the same symbol.
    fn fps_check_pair(&self, e: &Expr, other: &Expr) -> Result<()>;
    /// `sequence(formula, (k, start, oo))` of the formula of `ak`.
    fn ak_from(&self, ak: &Expr, start: i64) -> Result<Expr>;
    /// `sequence(factorial(k), (k, 1, oo))` for the variable of `ak`.
    fn fact_seq(&self, ak: &Expr) -> Result<Expr>;
    /// `ak_seq * fact_seq` of a series (`bell_coeff_seq`).
    fn bell_coeff_seq(&self, s: &Expr) -> Result<Expr>;
    /// `convolution(a, b)` of SymPy numbers or expressions.
    fn fps_convolution(&self, a: &[Expr], b: &[Expr]) -> Result<Vec<Expr>>;
}

impl FormalFiniteContextInternal for crate::Context {
    fn fps_check_pair(&self, e: &Expr, other: &Expr) -> Result<()> {
        if fps_class(other) != Some(SeriesClass::FormalPowerSeries) {
            return Err(Error::InvalidArgument(
                "Both series should be an instance of FormalPowerSeries class.".into(),
            ));
        }
        let (a, b) = (fps_args(e)?, fps_args(other)?);
        if a.dir != b.dir {
            return Err(Error::InvalidArgument(
                "Both series should be calculated from the same direction.".into(),
            ));
        } else if a.x0 != b.x0 {
            return Err(Error::InvalidArgument(
                "Both series should be calculated about the same point.".into(),
            ));
        } else if a.x != b.x {
            return Err(Error::InvalidArgument(
                "Both series should have the same symbol.".into(),
            ));
        }
        Ok(())
    }
    fn ak_from(&self, ak: &Expr, start: i64) -> Result<Expr> {
        let k = super::super::sequences::variables(ak)
            .pop()
            .expect("a SeqFormula has a variable");
        self.seq_to_oo(&ak.args()[0], &k, &self.int(start))
    }
    fn fact_seq(&self, ak: &Expr) -> Result<Expr> {
        let k = super::super::sequences::variables(ak)
            .pop()
            .expect("a SeqFormula has a variable");
        let f = self.func_(Func::Factorial, vec![k.clone()]);
        self.seq_to_oo(&f, &k, &self.one())
    }
    fn bell_coeff_seq(&self, s: &Expr) -> Result<Expr> {
        let a = fps_args(s)?;
        let ak_seq = self.ak_from(&a.ak, 1)?;
        self.seq_mul_new(vec![ak_seq, self.fact_seq(&a.ak)?], true)
    }
    fn fps_convolution(&self, a: &[Expr], b: &[Expr]) -> Result<Vec<Expr>> {
        let fractions = |v: &[Expr]| {
            v.iter()
                .all(|e| matches!(e.as_number(), Some(Number::Rational(_))))
        };
        if !a.is_empty() && !b.is_empty() && fractions(a) && fractions(b) {
            let n = a.len() + b.len() - 1;
            let mut out = vec![self.zero(); n];
            for (i, x) in a.iter().enumerate() {
                for (j, y) in b.iter().enumerate() {
                    out[i + j] = self.add_(vec![
                        out[i + j].clone(),
                        self.mul_(vec![x.clone(), y.clone()]),
                    ]);
                }
            }
            return Ok(out);
        }
        self.convolution_fft(a, b, None)
    }
}
