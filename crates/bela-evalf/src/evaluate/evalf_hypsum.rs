//! `hypsum`: the fast summation of an infinite hypergeometric series that
//! `evalf_sum` tries first, with `check_convergence` deciding between
//! direct summation and Richardson extrapolation (`sympy/core/evalf.py`,
//! `sympy/concrete/summations.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{FromPrimitive, One, Signed, ToPrimitive, Zero};
use bela_mp::mpf::{self as mp, Mpf, Rnd};

use super::quadosc::nsum;
use super::{Evaluator, Fail, kernel};
use kernel::expr::Expr;

const RND: Rnd = Rnd::Nearest;

fn value_error<T>(m: String) -> Result<T, Fail> {
    Err(Fail::Err(super::EvalfError::Value(m)))
}

/// The exact value of a number (a Float's binary value).
fn ratio(e: &Expr) -> Option<BigRational> {
    match e.as_number()? {
        kernel::number::Number::Float(f) => {
            let m = f.mpf();
            if m.is_special() {
                return None;
            }
            let (p, q) = mp::to_rational(m)
                .map_err(|e| {
                    kernel::build::defer_error(e.into());
                })
                .ok()?;
            Some(BigRational::new(p, q))
        }
        n => n.to_big_rational(),
    }
}

/// A number SymPy's `is_Rational` accepts (no Float).
fn rational(e: &Expr) -> Option<BigRational> {
    e.as_number()?.to_big_rational()
}

/// Python's `int(q)`: truncated toward zero.
fn trunc(q: &BigRational) -> BigInt {
    q.numer() / q.denom()
}

/// Apply a rational ratio before rounding the fixed-point term. No machine
/// float or independently truncated coefficient enters either summation path.
fn advance_fixed(term: &BigInt, numerator: &BigRational, denominator: &BigRational) -> BigInt {
    (term * numerator.numer() * denominator.denom())
        .div_floor(&(numerator.denom() * denominator.numer()))
}

/// The error of the next term, from that of the last and the rounding.
fn magnified(error: &BigInt, numerator: &BigRational, denominator: &BigRational) -> BigInt {
    let small = |x: &BigInt| x.to_i64().map(|x| u128::from(x.unsigned_abs()));
    if numerator.is_integer()
        && denominator.is_integer()
        && let (Some(e), Some(n), Some(d)) = (
            small(error),
            small(numerator.numer()),
            small(denominator.numer()),
        )
    {
        return BigInt::from(e * n / d + 2);
    }
    advance_fixed(error, &numerator.abs(), &denominator.abs()) + 2
}

/// `check_convergence`'s answer.
struct Convergence {
    /// `deg(denom) - deg(numer)`.
    rate: i64,
    /// `LC(denom)/LC(numer)` for equal degrees.
    constant: Option<BigRational>,
    /// For a constant of absolute value 1: the `p` of the `n**-p`
    /// behaviour of the terms.
    p: Option<BigRational>,
    /// The coefficients of the numerator and the denominator of the ratio.
    ratio: [Vec<BigRational>; 2],
}

impl Convergence {
    /// `r < 1` with `|term(i + 1)/term(i)| <= r` for every `i >= k > 0`,
    /// where the leading coefficients show one. Both bounds of the ratio,
    /// `|a| k**-rate (1 + |b1/b0|/k + ...)/(1 - |c1/c0|/k - ...)`, fall.
    fn ratio_from(&self, k: i64) -> Option<f64> {
        // More than the rounding of these few operations.
        const UP: f64 = 1.0 + 1e-9;
        let k = k as f64;
        let size = |x: &BigRational| x.to_f64().map(f64::abs).filter(|x| x.is_finite());
        // The terms after the leading one, relative to it.
        let rest = |c: &[BigRational]| -> Option<f64> {
            let first = size(&c[0])?;
            let (mut scale, mut sum) = (1.0, 0.0);
            for x in &c[1..] {
                scale /= k;
                sum += size(x)? / first * scale;
            }
            Some(sum * UP)
        };
        let [num, den] = &self.ratio;
        let least = 1.0 - rest(den)?;
        let mut bound = size(&num[0])? / size(&den[0])? * (1.0 + rest(num)?) / least;
        for _ in 0..self.rate {
            bound /= k;
        }
        bound *= UP;
        (least > 1e-6 && bound < 1.0 - 1e-9).then_some(bound)
    }
}

/// A sum, and log2 of a bound on its error where one is known.
pub(super) struct Hypsum {
    pub(super) value: Mpf,
    pub(super) error: Option<i64>,
}

impl Hypsum {
    /// The relative accuracy of the sum in bits; `None` without a bound.
    pub(super) fn accuracy(&self) -> Option<i64> {
        let error = self.error?;
        if self.value.is_zero() {
            return Some(-1);
        }
        Some(super::accuracy_bound(
            &(super::fastlog(Some(&self.value)) - error - 1),
        ))
    }
}

impl Evaluator<'_> {
    /// `check_convergence(numer, denom, n)` (`NotImplemented` for
    /// coefficients that aren't rational numbers).
    fn check_convergence(self, num: &Expr, den: &Expr, n: &Expr) -> Result<Convergence, Fail> {
        let coeffs = |e: &Expr| -> Result<Vec<BigRational>, Fail> {
            kernel::ext::polys::polys()
                .all_coeffs(self.0, e, std::slice::from_ref(n))
                .map_err(|_| Fail::NotImpl)?
                .iter()
                .map(|c| ratio(c).ok_or(Fail::NotImpl))
                .collect()
        };
        let (nc, dc) = (coeffs(num)?, coeffs(den)?);
        let rate = dc.len() as i64 - nc.len() as i64;
        if rate != 0 {
            return Ok(Convergence {
                rate,
                constant: None,
                p: None,
                ratio: [nc, dc],
            });
        }
        if nc[0].is_zero() {
            return Err(Fail::NotImpl);
        }
        let constant = &dc[0] / &nc[0];
        if !constant.abs().is_one() {
            return Ok(Convergence {
                rate,
                constant: Some(constant),
                p: None,
                ratio: [nc, dc],
            });
        }
        let p = if nc.len() == 1 {
            BigRational::zero()
        } else {
            (&dc[1] - &nc[1]) / &dc[0]
        };
        Ok(Convergence {
            rate,
            constant: Some(constant),
            p: Some(p),
            ratio: [nc, dc],
        })
    }

    /// `hypsum(expr, n, start, prec)`: `Sum(expr, (n, start, oo))` at
    /// precision `prec` for a hypergeometric term with a rational first
    /// term; `ValueError` for a divergent series, `NotImplemented` for any
    /// other.
    pub(super) fn hypsum(
        self,
        expr: &Expr,
        n: &Expr,
        start: &Expr,
        prec: i64,
    ) -> Result<Hypsum, Fail> {
        let expr = if start.is_zero() {
            expr.clone()
        } else {
            let shifted = self.add_(vec![n.clone(), start.clone()]);
            self.subs_(expr, n, &shifted).map_err(|_| Fail::NotImpl)?
        };
        let Some(hs) = self.hypersimp(&expr, n).map_err(|_| Fail::NotImpl)? else {
            return Err(Fail::NotImpl);
        };
        let (num, den) = self.as_numer_denom(&hs);
        // #30591: retain the actual ratio, including a Float's exact binary
        // value. Truncating its numerator/denominator first can turn 1.9^n/n!
        // into the series for exp(1), not exp(1.9).
        let at = |e: &Expr, k: i64| -> Result<BigRational, Fail> {
            let v = self.subs_(e, n, &self.int(k)).map_err(|_| Fail::NotImpl)?;
            ratio(&v).ok_or(Fail::NotImpl)
        };
        let conv = self.check_convergence(&num, &den, n)?;
        if conv.rate < 0 {
            return value_error(format!("Sum diverges like (n!)^{}", -conv.rate));
        }
        let term = self
            .subs_(&expr, n, &self.zero())
            .map_err(|_| Fail::NotImpl)?;
        // "Non rational term functionality is not implemented."
        let Some(term) = rational(&term) else {
            return Err(Fail::NotImpl);
        };
        let (tp, tq) = (term.numer().clone(), term.denom().clone());
        let one = BigRational::one();
        let fixed = |bits: i64| (&tp << bits as usize).div_floor(&tq);
        if conv.rate > 0 || conv.constant.as_ref().is_some_and(|g| g.abs() > one) {
            // Direct summation, the terms as fixed-point integers. Each is
            // rounded, which the ratios after it magnify: the terms of
            // sum((-100)**k/k!) reach 10**42, with their errors.
            let mut term = fixed(prec);
            let mut s = term.clone();
            let (mut error, mut total) = (BigInt::one(), BigInt::one());
            let mut k = 1;
            // The terms are small for good only once they shrink for good:
            // those of sum(10**-40*100**k/k!) start below the precision.
            let mut look = 1;
            let ratio = loop {
                if term.is_zero() && tp.is_zero() {
                    return Ok(Hypsum {
                        value: Mpf::zero(),
                        error: None,
                    });
                }
                if k > look && term.abs() <= BigInt::from(5) {
                    match conv.ratio_from(k - 1) {
                        Some(ratio) => break ratio,
                        None => look = k + k / 8 + 1,
                    }
                }
                if k % 64 == 0 {
                    super::evalf_integral::poll_interrupt()?;
                }
                let d = at(&den, k - 1)?;
                if d.is_zero() {
                    return Err(Fail::NotImpl);
                }
                let n = at(&num, k - 1)?;
                term = advance_fixed(&term, &n, &d);
                error = magnified(&error, &n, &d);
                s += &term;
                total += &error;
                k += 1;
            };
            // The terms left out: a geometric series at most.
            let rest =
                (term.abs() + &error).to_f64().unwrap_or(f64::INFINITY) * ratio / (1.0 - ratio);
            let Some(rest) = BigInt::from_f64(rest.ceil() + 1.0) else {
                return Err(Fail::NotImpl);
            };
            total += rest;
            return Ok(Hypsum {
                value: mp::from_man_exp(s, -prec, 0, RND),
                error: Some(total.bits() as i64 - prec),
            });
        }
        let g = conv.constant.ok_or(Fail::NotImpl)?;
        let alt = g.is_negative();
        if g.abs() < one {
            return value_error(format!("Sum diverges like ({})^n", trunc(&(one / g).abs())));
        }
        let p = conv.p.ok_or(Fail::NotImpl)?;
        if p < one || (p == one && !alt) {
            return value_error(format!("Sum diverges like n^{}", trunc(&-p)));
        }
        // Polynomial convergence: Richardson extrapolation, the precision
        // doubled until two answers agree to the digits asked for.
        let digits = mp::dps_to_prec(mp::prec_to_dps(prec));
        // Terms that only begin to decay after a peak far out take too much:
        // the Euler-Maclaurin formula adds up to the peak instead.
        let most = 4 * prec;
        let mut prec = prec;
        let mut vold: Option<Mpf> = None;
        loop {
            let prec2 = 4 * prec;
            let mut cur = fixed(prec2);
            let mut failed: Option<Fail> = None;
            let mut summand = |k: i64, _p: i64| -> Result<Option<Mpf>, ()> {
                if k != 0 {
                    match (at(&num, k - 1), at(&den, k - 1)) {
                        (Ok(a), Ok(b)) if !b.is_zero() => {
                            cur = advance_fixed(&cur, &a, &b);
                        }
                        (Err(e), _) | (_, Err(e)) => {
                            failed = Some(e);
                            return Err(());
                        }
                        _ => {
                            failed = Some(Fail::NotImpl);
                            return Err(());
                        }
                    }
                }
                Ok(Some(mp::from_man_exp(cur.clone(), -prec2, 0, RND)))
            };
            let v = match nsum(&mut summand, prec, false) {
                Ok(Some(v)) => v,
                Ok(None) => return Err(Fail::NotImpl),
                Err(()) => return Err(failed.unwrap_or(Fail::NotImpl)),
            };
            let vf = mp::mpf_pos(&v, digits, RND);
            if vold.as_ref().is_some_and(|o| mp::mpf_eq(o, &vf)) {
                return Ok(Hypsum {
                    value: v,
                    error: None,
                });
            }
            if prec > most {
                return Err(Fail::NotImpl);
            }
            prec += prec;
            vold = Some(vf);
        }
    }
}

#[cfg(test)]
#[path = "evalf_hypsum/nonintegral_ratio_tests.rs"]
mod nonintegral_ratio_tests;
