//! Operations on formal power series: addition, negation, products by
//! scalars, differentiation and integration.
#[allow(unused_imports)]
use crate::prelude::*;

use super::terms::{FpsArgs, fps_args};
use super::{SeriesClass, fps_class, has};
use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FormalOpsContext {
    /// `s + other` for a formal power series `s`.
    fn fps_add(&self, e: &Expr, other: &Expr) -> Result<Expr>;
    /// `-s`.
    fn fps_neg(&self, e: &Expr) -> Result<Expr>;
    /// `s * other`: a scalar multiple, or the unevaluated product.
    fn fps_mul(&self, e: &Expr, other: &Expr) -> Result<Expr>;
    /// `s.integrate(x)` (`limits` the `(x, a, b)` of a definite integral,
    /// which integrates the function).
    fn fps_integrate(&self, e: &Expr, x: Option<&Expr>, limits: Option<&Expr>) -> Result<Expr>;
}

impl FormalOpsContext for crate::Context {
    fn fps_add(&self, e: &Expr, other: &Expr) -> Result<Expr> {
        let a = fps_args(e)?;
        if fps_class(other) == Some(SeriesClass::FormalPowerSeries) {
            let b = fps_args(other)?;
            if a.dir != b.dir {
                return Err(Error::InvalidArgument(
                    "Both the series should be calculated from the same direction.".into(),
                ));
            } else if a.x0 != b.x0 {
                return Err(Error::InvalidArgument(
                    "Both the series should be calculated about the same point.".into(),
                ));
            }
            let f = self.add_(vec![
                a.function.clone(),
                self.subs(&b.function, &b.x, &a.x)?,
            ]);
            if !self.free_symbols(&f).contains(&a.x) {
                return Ok(f);
            }
            let ak = self.seq_add_new(vec![a.ak.clone(), b.ak.clone()], true)?;
            let (sa, sb) = (self.seq_start(&a.ak)?, self.seq_start(&b.ak)?);
            let gt =
                self.rel_truth(&self.relational(crate::Compound::StrictGreaterThan, &sa, &sb)?)?;
            let (seq, s, end) = if gt {
                (b.ak.clone(), sb, sa)
            } else {
                (a.ak.clone(), sa, sb)
            };
            let (s, end) = (self.as_i64(&s)?, self.as_i64(&end)?);
            let left = self.seq_slice(&seq, Some(0), Some(end - s), None)?;
            let right = self.seq_slice(&a.xk, Some(s), Some(end), None)?;
            let save = self.add_(
                left.into_iter()
                    .zip(right)
                    .map(|(p, q)| self.mul_(vec![p, q]))
                    .collect(),
            );
            let ind = self.add_(vec![a.ind.clone(), b.ind.clone(), save]);
            return Ok(self.fps_rebuild(&a, f, ak, a.xk.clone(), ind));
        }
        if !has(other, &a.x) {
            let f = self.add_(vec![a.function.clone(), other.clone()]);
            let ind = self.add_(vec![a.ind.clone(), other.clone()]);
            return Ok(self.fps_rebuild(&a, f, a.ak.clone(), a.xk.clone(), ind));
        }
        Ok(self.add_(vec![e.clone(), other.clone()]))
    }
    fn fps_neg(&self, e: &Expr) -> Result<Expr> {
        let a = fps_args(e)?;
        let ak = self.seq_coeff_mul(&a.ak, &self.int(-1))?;
        Ok(self.fps_rebuild(
            &a,
            self.neg_(&a.function),
            ak,
            a.xk.clone(),
            self.neg_(&a.ind),
        ))
    }
    fn fps_mul(&self, e: &Expr, other: &Expr) -> Result<Expr> {
        let a = fps_args(e)?;
        if has(other, &a.x) {
            return Ok(self.mul_(vec![e.clone(), other.clone()]));
        }
        let f = self.mul_(vec![a.function.clone(), other.clone()]);
        let ak = self.seq_coeff_mul(&a.ak, other)?;
        let ind = self.mul_(vec![a.ind.clone(), other.clone()]);
        Ok(self.fps_rebuild(&a, f, ak, a.xk.clone(), ind))
    }
    fn fps_integrate(&self, e: &Expr, x: Option<&Expr>, limits: Option<&Expr>) -> Result<Expr> {
        if fps_class(e).is_some_and(SeriesClass::is_finite_fps) {
            return Err(Error::NotImplemented(String::new()));
        }
        let a = fps_args(e)?;
        if let Some(l) = limits {
            return self.integrate_limits(&a.function, std::slice::from_ref(l));
        }
        let x = x.cloned().unwrap_or_else(|| a.x.clone());
        let f = self.integrate_x(&a.function, &x)?;
        let mut ind = self.integrate_x(&a.ind, &x)?;
        let c = self.limit(&self.sub_(&f, &ind), &x, &self.zero(), "+")?;
        ind = self.add_(vec![ind, c]);
        let ak = self.fps_shift_ak(&a, &x, false)?;
        Ok(self.fps_rebuild(&a, f, ak, a.xk.clone(), ind))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FormalOpsContextInternal {
    /// `s._eval_derivative(x)`.
    fn fps_derivative(&self, e: &Expr, x: &Expr) -> Result<Expr>;
}

impl FormalOpsContextInternal for crate::Context {
    fn fps_derivative(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        if fps_class(e).is_some_and(SeriesClass::is_finite_fps) {
            return Err(Error::NotImplemented(String::new()));
        }
        let a = fps_args(e)?;
        let f = self.diff1(&a.function, x)?;
        let ind = self.diff1(&a.ind, x)?;
        let ak = self.fps_shift_ak(&a, x, true)?;
        Ok(self.fps_rebuild(&a, f, ak, a.xk.clone(), ind))
    }
}

/// Helpers whose argument or result types are internal to this implementation.
trait FormalOpsLocalContextInternal {
    fn fps_rebuild(&self, a: &FpsArgs, f: Expr, ak: Expr, xk: Expr, ind: Expr) -> Expr;
    /// The coefficients of `d/dx` (`sign` 1) or of the integral (`sign`
    /// -1) of a series: each term of the formula times (divided by) its
    /// power of `x`, shifted by one.
    fn fps_shift_ak(&self, a: &FpsArgs, x: &Expr, deriv: bool) -> Result<Expr>;
}

impl FormalOpsLocalContextInternal for crate::Context {
    fn fps_rebuild(&self, a: &FpsArgs, f: Expr, ak: Expr, xk: Expr, ind: Expr) -> Expr {
        self.seq_raw(
            SeriesClass::FormalPowerSeries,
            vec![
                f,
                a.x.clone(),
                a.x0.clone(),
                a.dir.clone(),
                self.tuple_(vec![ak, xk, ind]),
            ],
        )
    }

    fn fps_shift_ak(&self, a: &FpsArgs, x: &Expr, deriv: bool) -> Result<Expr> {
        let pow_xk = self.fps_pow_x(&a.xk.args()[0], &a.x);
        let ak = &a.ak;
        let k = super::super::sequences::variables(ak)
            .pop()
            .expect("a SeqFormula has a variable");
        let formula = &ak.args()[0];
        let (start, stop) = (self.seq_start(ak)?, self.seq_stop(ak)?);
        let one = self.one();
        let scale = |t: &Expr, pow_x: &Expr| {
            if deriv {
                self.mul_(vec![
                    t.clone(),
                    self.add_(vec![pow_xk.clone(), pow_x.clone()]),
                ])
            } else {
                self.div_(
                    t,
                    &self.add_(vec![pow_xk.clone(), pow_x.clone(), one.clone()]),
                )
            }
        };
        let (shift_k, new_start) = if deriv {
            (
                self.add_(vec![k.clone(), self.one()]),
                self.sub_(&start, &self.one()),
            )
        } else {
            (
                self.sub_(&k, &self.one()),
                self.add_(vec![start.clone(), self.one()]),
            )
        };
        let form = if has(formula, x) {
            let Node::Func(Func::Piecewise, pairs) = formula.node() else {
                return Err(Error::Type("cannot unpack non-iterable object".into()));
            };
            let mut new_pairs = vec![];
            for pair in pairs.iter() {
                let (pe, c) = (&pair.args()[0], &pair.args()[1]);
                let mut temp = self.zero();
                for t in self.make_add_args(pe) {
                    let pow_x = self.fps_pow_x(&t, &a.x);
                    temp = self.add_(vec![temp, scale(&t, &pow_x)]);
                }
                new_pairs.push((temp, c.clone()));
            }
            self.piecewise(new_pairs, true)
        } else {
            scale(formula, &self.zero())
        };
        let form = self.subs(&form, &k, &shift_k)?;
        let limits = super::super::sequences::LimitsArg::Seq(vec![k, new_start, stop]);
        self.seq_formula_new(&form, Some(&limits))
    }
}
