//! A `CRootOf`'s isolating interval and its values: `is_real`,
//! `is_imaginary`, `_get_interval`, `eval_rational` (bisection to a
//! rational within a tolerance), `_eval_evalf`, `_eval_conjugate` and
//! `_reset`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys_roots::{ComplexInterval, RealInterval};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use super::cache::{self, Key};
use super::key_of;
use crate::error::Result;
use crate::expr::Expr;
use crate::number::Integer;

/// A root's isolating interval: SymPy's `RealInterval` or
/// `ComplexInterval`.
#[derive(Clone, Debug, PartialEq)]
pub enum Interval {
    Real(RealInterval),
    Complex(ComplexInterval),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootofEvalfContext {
    /// `CRootOf._eval_is_real()`.
    fn crootof_is_real(&self, e: &Expr) -> Result<bool>;
    /// `CRootOf._eval_is_imaginary()`.
    fn crootof_is_imaginary(&self, e: &Expr) -> Result<bool>;
    /// `CRootOf._get_interval()`.
    fn crootof_interval(&self, e: &Expr) -> Result<Interval>;
    /// `CRootOf._reset()`: recompute the intervals of all the roots.
    fn crootof_reset(&self, e: &Expr) -> Result<()>;
    /// `CRootOf.eval_rational(dx, dy, n)`: a rational approximation with
    /// parts within `dx` and `dy` of the root's, or else to `n` digits.
    fn crootof_eval_rational(
        &self,
        e: &Expr,
        dx: Option<BigRational>,
        dy: Option<BigRational>,
        n: i64,
    ) -> Result<Expr>;
    /// `CRootOf._eval_evalf(prec)`: `eval_rational` to the decimal digits
    /// of `prec`, evaluated.
    fn crootof_evalf(&self, e: &Expr, prec: i64) -> Result<Expr>;
    /// `CRootOf._eval_conjugate()`.
    fn crootof_conjugate(&self, e: &Expr) -> Result<Expr>;
}

impl RootofEvalfContext for crate::Context {
    fn crootof_is_real(&self, e: &Expr) -> Result<bool> {
        let (key, i) = self.rootof_key(e)?;
        self.rootof_ensure_init(&key, i, false)?;
        Ok(i < cache::reals_len(&key).unwrap_or(0))
    }
    fn crootof_is_imaginary(&self, e: &Expr) -> Result<bool> {
        if self.crootof_is_real(e)? {
            return Ok(false);
        }
        match self.crootof_interval(e)? {
            Interval::Complex(c) => Ok(!(c.ax() * c.bx()).is_positive()),
            Interval::Real(_) => Ok(false),
        }
    }
    fn crootof_interval(&self, e: &Expr) -> Result<Interval> {
        let (key, i) = self.rootof_key(e)?;
        self.rootof_ensure_init(&key, i, false)?;
        let nreals = cache::reals_len(&key).unwrap_or(0);
        if i < nreals {
            return Ok(Interval::Real(
                cache::real(&key, i).expect("a cached real root"),
            ));
        }
        self.rootof_ensure_init(&key, i, true)?;
        Ok(Interval::Complex(
            cache::complex(&key, i - nreals).expect("a cached complex root"),
        ))
    }
    fn crootof_reset(&self, e: &Expr) -> Result<()> {
        let (p, _) = self.rootof_parts(e)?;
        self.rootof_all_roots_raw(&p, false)?;
        Ok(())
    }
    fn crootof_eval_rational(
        &self,
        e: &Expr,
        dx: Option<BigRational>,
        dy: Option<BigRational>,
        n: i64,
    ) -> Result<Expr> {
        let dy = dy.or_else(|| dx.clone());
        // 5 binary (2 decimal) digits more, so that the n-th is rounded
        // correctly.
        let rtol = if dx.is_some() {
            None
        } else {
            Some(BigRational::new(
                BigInt::one(),
                num_traits::pow(BigInt::from(10), (n + 2).max(0) as usize),
            ))
        };
        let (mut dx, mut dy) = (dx, dy);
        let real = self.crootof_is_real(e)?;
        let imaginary = !real && self.crootof_is_imaginary(e)?;
        let mut interval = self.crootof_interval(e)?;
        let (re, im) = loop {
            match &interval {
                Interval::Real(r) => {
                    if let Some(t) = &rtol {
                        dx = Some((r.center() * t).abs());
                    }
                    let r = r.refine_size(dx.as_ref().expect("a tolerance"));
                    let c = r.center();
                    let done = rtol.as_ref().is_none_or(|t| r.dx() < (&c * t).abs());
                    interval = Interval::Real(r);
                    if done {
                        break (c, BigRational::zero());
                    }
                }
                Interval::Complex(z) => {
                    if let Some(t) = &rtol {
                        let (cx, cy) = z.center();
                        dy = Some((cy * t).abs());
                        dx = Some(if imaginary {
                            BigRational::one()
                        } else {
                            (cx * t).abs()
                        });
                    }
                    let z = z
                        .refine_size(dx.as_ref().expect("dx"), dy.as_ref().expect("dy"))
                        .map_err(crate::poly::poly_err)?;
                    let (cx, cy) = z.center();
                    let done = match &rtol {
                        None => true,
                        Some(t) if imaginary => z.dy() < (&cy * t).abs(),
                        Some(t) => z.dx() < (&cx * t).abs() && z.dy() < (&cy * t).abs(),
                    };
                    interval = Interval::Complex(z);
                    if done {
                        let cx = if imaginary { BigRational::zero() } else { cx };
                        break (cx, cy);
                    }
                }
            }
        };
        self.crootof_set_interval(e, interval)?;
        let re = self.big_rational(&re);
        let im = self.big_rational(&im);
        Ok(self.add_(vec![re, self.mul_(vec![self.imaginary_unit(), im])]))
    }
    fn crootof_evalf(&self, e: &Expr, prec: i64) -> Result<Expr> {
        let n = crate::build::evalf::prec_to_dps(prec);
        if let Interval::Complex(rect) = self.crootof_interval(e)? {
            let tolerance = BigRational::new(
                BigInt::one(),
                num_traits::pow(BigInt::from(10), (n + 2).max(0) as usize),
            );
            // Repeated evaluation at the same precision must leave an already
            // sufficient interval unchanged, just like eval_rational below.
            let sufficient = |rect: &ComplexInterval| {
                let (cx, cy) = rect.center();
                rect.dx() < (&cx * &tolerance).abs() && rect.dy() < (&cy * &tolerance).abs()
            };
            // A certified approximation of the root guides eval_rational's
            // bisection to SymPy's rectangle (see `guided`); eval_rational
            // then takes its center.
            if !sufficient(&rect) && !self.crootof_is_imaginary(e)? {
                let (key, _) = self.rootof_key(e)?;
                if let Some((root, radius)) =
                    super::newton::approximate_closer(&key, &rect, prec, sufficient)
                    && let Some(z) =
                        super::guided::refine_to_tolerance(&rect, &root, &radius, &tolerance)
                {
                    self.crootof_set_interval(e, Interval::Complex(z))?;
                }
            }
        }
        let r = self.crootof_eval_rational(e, None, None, n)?;
        Ok(self.eval_evalf_at(&r, prec).unwrap_or(r))
    }
    fn crootof_conjugate(&self, e: &Expr) -> Result<Expr> {
        if self.crootof_is_real(e)? {
            return Ok(e.clone());
        }
        let Interval::Complex(c) = self.crootof_interval(e)? else {
            return Ok(e.clone());
        };
        let (p, i) = self.rootof_parts(e)?;
        let j = if c.conj() { i + 1 } else { i - 1 };
        Ok(self.crootof_raw(&p, j))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootofEvalfContextInternal {
    fn rootof_key(&self, e: &Expr) -> Result<(Key, usize)>;
    /// `CRootOf._set_interval(interval)`.
    fn crootof_set_interval(&self, e: &Expr, interval: Interval) -> Result<()>;
    /// The rational `r` as an expression.
    fn big_rational(&self, r: &BigRational) -> Expr;
}

impl RootofEvalfContextInternal for crate::Context {
    fn rootof_key(&self, e: &Expr) -> Result<(Key, usize)> {
        if let Some(parts) = cache::root_key(e) {
            return Ok(parts);
        }
        let (p, i) = self.rootof_parts(e)?;
        let key = key_of(&p);
        cache::set_root_key(e, &key, i);
        Ok((key, i))
    }
    fn crootof_set_interval(&self, e: &Expr, interval: Interval) -> Result<()> {
        if bela_par::work::stop() {
            // Computed with stand-in values; the one in the cache is right.
            return Ok(());
        }
        let (key, i) = self.rootof_key(e)?;
        let nreals = cache::reals_len(&key).unwrap_or(0);
        match interval {
            Interval::Real(r) => cache::set_real(&key, i, r),
            Interval::Complex(c) => cache::set_complex(&key, i - nreals, c),
        }
        Ok(())
    }
    fn big_rational(&self, r: &BigRational) -> Expr {
        self.rational(
            Integer::from_big(r.numer().clone()),
            Integer::from_big(r.denom().clone()),
        )
        .expect("a nonzero denominator")
    }
}
