//! A numeric check of a formal power series against its function.
//!
//! The algorithms build on a differential equation found by matching and on a
//! recurrence solved from a few initial values. At a tiny positive `x` a wrong
//! coefficient stands out against the terms that follow it.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_mp::exponent::Exponent;
use bela_mp::mpf::{self, Mpf, ROUND_FAST as FAST};

use super::FpsSolution;
use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::Expr;

/// `x` is 2 to this power.
const POINT: i64 = -30;
/// The terms that are compared, and those that bound the rest.
const COMPARED: i64 = 7;
const FOLLOWING: i64 = 6;
/// Bits for the smallest term beside the largest, with a margin for the
/// cancellation inside the function.
const PRECISION: i64 = 640;
/// By how many bits the difference must exceed the terms that follow.
const MARGIN: i64 = 12;

/// Values for the other symbols: `(numerator, denominator)`.
const SAMPLES: [(i64, i64); 4] = [(3, 7), (5, 11), (8, 13), (9, 17)];

type Parts = (Mpf, Mpf);

fn size(x: &Parts) -> Option<Exponent> {
    [&x.0, &x.1]
        .into_iter()
        .filter(|m| **m != Mpf::zero())
        .map(|m| m.exp.clone() + m.bc)
        .max()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FormalAgreementContextInternal {
    /// Whether the series `(formula, ind, start)` in `k` is that of `f`: false
    /// if its first terms contradict the function, and for a function whose
    /// terms all vanish although it doesn't (`exp(-1/x)`).
    fn fps_agrees(&self, f: &Expr, x: &Expr, k: &Expr, sol: &FpsSolution) -> Result<bool>;
    /// Whether `f` is smaller than every power that the check compares, at
    /// the tiny `x` with the sign `dir`.
    fn fps_vanishes(&self, f: &Expr, x: &Expr, dir: i64) -> Result<bool>;
    /// `x` and the other symbols of `f`, each with a value.
    fn sample_values(&self, f: &Expr, x: &Expr, dir: i64) -> Result<Vec<(Expr, Expr)>>;
    /// `e` at `values`, if it is a finite number there.
    fn at_values(&self, e: &Expr, values: &[(Expr, Expr)]) -> Result<Option<Parts>>;
}

impl FormalAgreementContextInternal for crate::Context {
    fn fps_agrees(&self, f: &Expr, x: &Expr, k: &Expr, sol: &FpsSolution) -> Result<bool> {
        let (formula, ind, start) = sol;
        if formula.is_zero() && ind.is_zero() {
            return Ok(ask(f, Fact::Zero) == Some(true));
        }
        let Some(start) = start
            .as_number()
            .and_then(|n| n.as_integer())
            .and_then(|i| i.to_i64())
        else {
            return Ok(true);
        };
        let values = self.sample_values(f, x, 1)?;
        let number = |e: &Expr| self.at_values(e, &values);
        let subtract = |a: &Parts, b: &Parts| {
            (
                mpf::mpf_sub(&a.0, &b.0, PRECISION, FAST),
                mpf::mpf_sub(&a.1, &b.1, PRECISION, FAST),
            )
        };
        let (Some(value), Some(first)) = (number(f)?, number(ind)?) else {
            return Ok(true);
        };
        let largest = size(&value);
        let mut difference = subtract(&value, &first);
        let mut rest: Option<Exponent> = None;
        for i in start..start + COMPARED + FOLLOWING {
            let at = self.int(i);
            let term = self.mul_(vec![self.subs(formula, k, &at)?, self.pow_(x, &at)]);
            let Some(term) = number(&term)? else {
                return Ok(true);
            };
            if i < start + COMPARED {
                difference = subtract(&difference, &term);
            } else {
                rest = rest.max(size(&term));
            }
        }
        // Terms past the last one computed, and rounding.
        let past = Exponent::from(POINT * (start + COMPARED + FOLLOWING) - 4 * POINT);
        let rounding = largest.unwrap_or(Exponent::ZERO) - (PRECISION - 160);
        let bound = rest.unwrap_or_else(|| past.clone()).max(past).max(rounding) + MARGIN;
        Ok(size(&difference).is_none_or(|d| d <= bound))
    }
    fn fps_vanishes(&self, f: &Expr, x: &Expr, dir: i64) -> Result<bool> {
        let least = Exponent::from(POINT * (COMPARED + FOLLOWING));
        let value = self.at_values(f, &self.sample_values(f, x, dir)?)?;
        Ok(value.is_some_and(|v| size(&v).is_none_or(|s| s < least)))
    }
    fn sample_values(&self, f: &Expr, x: &Expr, dir: i64) -> Result<Vec<(Expr, Expr)>> {
        let point = self.mul_(vec![
            self.int(dir),
            self.pow_(&self.int(2), &self.int(POINT)),
        ]);
        let mut values = vec![(x.clone(), point)];
        let mut others: Vec<Expr> = self
            .free_symbols(f)
            .into_iter()
            .filter(|s| s != x)
            .collect();
        crate::order::ordered(&mut others);
        for (i, symbol) in others.into_iter().enumerate() {
            let (p, q) = SAMPLES[i % SAMPLES.len()];
            let value = if ask(&symbol, Fact::Integer) == Some(true) {
                self.int(p)
            } else {
                self.rational(p, q)?
            };
            let value = if ask(&symbol, Fact::Negative) == Some(true) {
                self.neg_(&value)
            } else {
                value
            };
            values.push((symbol, value));
        }
        Ok(values)
    }
    fn at_values(&self, e: &Expr, values: &[(Expr, Expr)]) -> Result<Option<Parts>> {
        let e = self.subs_dict(e, values)?;
        if !crate::assume::is_number(&e) || super::special_illegal(&e) {
            return Ok(None);
        }
        Ok(self.evalf_complex(&e, PRECISION).filter(|(re, im)| {
            ![re, im]
                .into_iter()
                .any(|m| m.is_special() && *m != Mpf::zero())
        }))
    }
}
