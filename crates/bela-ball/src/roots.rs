//! Principal roots by Newton's iteration, which costs a few products where a
//! logarithm and an exponential each sum a series.
//!
//! The iteration starts at a machine number and proves nothing. Its result
//! `w` is checked by exact and outward-rounded arithmetic:
//!
//! 1. Each `z` of the input is `w**q*(1 + t)` with `abs(t) <= d < 1`, so that
//!    `r(z) = w*(1 + t)**(1/q)` is one of its roots. On an input that doesn't
//!    cross the cut, `r` and the principal root are continuous, and their
//!    ratio is a root of unity: it is the same everywhere.
//! 2. At the center, with `Im(z) >= 0`, the argument of the principal root is
//!    in `[0, pi/q]`, and the other arguments are at least `2*pi/q` or at most
//!    `-pi/q`. The directions within `atan(3/q)` of `q + 2*I` are between
//!    `-1.3/q` and `5/q`, which has room for the principal root alone, also
//!    after turning by at most `2*d/q`.
use std::f64::consts::LN_2;

use crate::coarse::is_narrow;
use crate::{Ball, ComplexBall, Dyadic, Error, Precision, Result};

/// Larger degrees take the logarithm.
const MAX_DEGREE: u32 = 1 << 16;
/// The bits that a sum of bounds is rounded to.
const COARSE: u32 = 32;

fn center(z: &ComplexBall, p: Precision) -> Result<ComplexBall> {
    let part = |x: &Ball| Ok(Ball::exact(x.midpoint().round(p, false)?));
    Ok(ComplexBall {
        re: part(&z.re)?,
        im: part(&z.im)?,
    })
}

/// About `z**(-1/q)`, from the center of `z`.
fn inverse_root(z: &ComplexBall, q: u32) -> Option<ComplexBall> {
    let (a, b) = (z.re.midpoint(), z.im.midpoint());
    let size = |x: &Dyadic| {
        let bits = i64::try_from(x.coefficient().bits()).ok()?;
        (!x.is_zero()).then(|| x.exponent().checked_add(bits))?
    };
    let scale = size(a).max(size(b))?;
    let small = |x: &Dyadic| -> Option<f64> {
        let exponent = x.exponent().checked_sub(scale)?;
        Some(
            Dyadic::new(x.coefficient().clone(), exponent)
                .ok()?
                .round_f64(),
        )
    };
    let (a, b) = (small(a)?, small(b)?);
    let q = f64::from(q);
    let exponent = -(a.hypot(b).ln() / LN_2 + scale as f64) / q;
    let modulus = (exponent - exponent.floor()).exp2();
    let (sin, cos) = (-b.atan2(a) / q).sin_cos();
    let part = |x: f64| {
        let x = Dyadic::from_f64(modulus * x)?;
        let exponent = x.exponent().checked_add(exponent.floor() as i64)?;
        Some(Ball::exact(
            Dyadic::new(x.coefficient().clone(), exponent).ok()?,
        ))
    };
    Some(ComplexBall {
        re: part(cos)?,
        im: part(sin)?,
    })
}

/// Whether the second step of the proof holds for the root `w`.
fn is_principal(w: &ComplexBall, upper: bool, q: u32, p: Precision) -> Result<bool> {
    let w = if upper { w.clone() } else { w.conj() };
    let back = ComplexBall {
        re: Ball::integer(q)?,
        im: Ball::integer(-2)?,
    };
    let turned = w.mul(&back, p)?;
    let across = turned.im.abs()?.mul(&Ball::integer(q)?, p)?;
    let along = turned.re.mul(&Ball::integer(3)?, p)?;
    Ok(across.bounds()?.1.compare(&along.bounds()?.0)?.is_lt())
}

/// The principal `q`-th root on a rectangle off the cut, or on a part of the
/// cut. `None` when the rectangle is so wide that a logarithm loses no more;
/// an error, such as a number out of range, may be one of the iteration alone.
fn newton(z: &ComplexBall, q: u32, p: Precision) -> Result<Option<ComplexBall>> {
    let size = 32 - q.leading_zeros();
    let coarse = Precision::new(COARSE)?;
    let wp = Precision::new(p.bits() + 16 + 2 * size)?;
    let n = i64::from(q);
    let one = ComplexBall::integer(1)?;
    let Some(mut v) = inverse_root(z, q) else {
        return Ok(None);
    };
    // The inverse root v solves z*v**q = 1 without divisions.
    let mut known = 40;
    while known < wp.bits() {
        known = (2 * known - size - 2).min(wp.bits());
        let now = Precision::new((known + 16 + size).min(wp.bits()))?;
        let power = v.pow_integer(n, now)?;
        let off = one.sub(&center(z, now)?.mul(&power, now)?, now)?;
        let share = Ball::rational(1.into(), q.into(), now)?;
        let step = v.mul(&off, now)?.scale(&share, now)?;
        v = center(&v.add(&step, now)?, now)?;
    }
    let w = center(z, wp)?.mul(&v.pow_integer(n - 1, wp)?, wp)?;
    let w = center(&w, wp)?;

    let t = z.div(&w.pow_integer(n, wp)?, wp)?.sub(&one, wp)?;
    let d = t.magnitude_upper(coarse)?;
    let upper = !z.im.midpoint().negative();
    if d.compare(&Dyadic::new(1.into(), -16)?)?.is_gt() || !is_principal(&w, upper, q, coarse)? {
        return Ok(None);
    }
    // abs((1 + t)**(1/q) - 1) <= 1 - (1 - d)**(1/q) <= 2*d/q for d <= 1/2,
    // and that difference is real for a real t.
    let share = Ball::rational(2.into(), q.into(), coarse)?;
    let relative = Ball::exact(d).mul(&share, coarse)?;
    let modulus = w.abs(coarse)?;
    let widen = |x: &Ball| -> Result<Ball> {
        let size = if t.is_real() { &x.abs()? } else { &modulus };
        let error = size.mul(&relative, coarse)?.bounds()?.1;
        Ball::new(x.midpoint().clone(), error)?.add(&Ball::integer(0)?, p)
    };
    Ok(Some(ComplexBall {
        re: widen(&w.re)?,
        im: widen(&w.im)?,
    }))
}

/// The principal square root `u + v*I` of a narrow rectangle off the cut, from
/// `2*u**2 = abs(z) + re(z)` and `2*u*v = im(z)`, or `2*v**2 = abs(z) - re(z)`
/// on the left, where no digits cancel. `None` for a wide one.
fn square_root(z: &ComplexBall, p: Precision) -> Result<Option<ComplexBall>> {
    if !(is_narrow(&z.im, p) && (is_narrow(&z.re, p) || z.re.is_zero())) {
        return Ok(None);
    }
    let wp = Precision::new(p.bits() + 8)?;
    let size = z.abs(wp)?;
    let larger = size.add(&z.re.abs()?, wp)?.half()?.sqrt(wp)?;
    let smaller = z.im.abs()?.half()?.div(&larger, wp)?;
    let (re, im) = if z.re.midpoint().negative() {
        (smaller, larger)
    } else {
        (larger, smaller)
    };
    let im = if z.im.midpoint().negative() {
        im.neg()
    } else {
        im
    };
    let zero = Ball::integer(0)?;
    Ok(Some(ComplexBall {
        re: re.add(&zero, p)?,
        im: im.add(&zero, p)?,
    }))
}

impl ComplexBall {
    /// The principal `q`-th root on rectangles wholly off the nonpositive
    /// real axis.
    pub fn root(&self, q: u32, p: Precision) -> Result<Self> {
        let positive = |x: &Dyadic| !x.negative() && !x.is_zero();
        let (low, high) = self.im.bounds()?;
        let right = positive(&self.re.bounds()?.0);
        if !(right || positive(&low) || high.negative()) {
            return Err(Error::OutsideRealBranch);
        }
        if q == 2 && self.is_real() {
            return Self::real(self.re.sqrt(p)?);
        }
        if q == 2
            && let Some(root) = square_root(self, p)?
        {
            return Ok(root);
        }
        if (2..=MAX_DEGREE).contains(&q)
            && let Ok(Some(root)) = newton(self, q, p)
        {
            return Ok(root);
        }
        let share = Ball::rational(1.into(), q.into(), p)?;
        self.log(p)?.scale(&share, p)?.exp(p)
    }

    /// The principal `q`-th root of the negative numbers in `x`, for which the
    /// logarithm is on its cut: the argument is `pi/q`.
    pub fn root_of_negative(x: &Ball, q: u32, p: Precision) -> Result<Self> {
        if !x.bounds()?.1.negative() {
            return Err(Error::OutsideRealBranch);
        }
        let size = x.neg();
        if q == 2 {
            return Ok(Self {
                re: Ball::integer(0)?,
                im: size.sqrt(p)?,
            });
        }
        if (2..=MAX_DEGREE).contains(&q)
            && let Ok(Some(root)) = newton(&Self::real(x.clone())?, q, p)
        {
            return Ok(root);
        }
        let share = Ball::rational(1.into(), q.into(), p)?;
        let angle = Ball::pi(p)?.mul(&share, p)?;
        let turn = Self {
            re: angle.cos(p)?,
            im: angle.sin(p)?,
        };
        turn.scale(&size.log(p)?.mul(&share, p)?.exp(p)?, p)
    }
}
