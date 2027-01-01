//! Independently derived Taylor algorithms with explicit geometric tails.
//! Mathematical sources/proofs: ../../../docs/design/ball-arithmetic-stage2.md.
use crate::coarse::{Coarse, NARROW, is_narrow};
use crate::{Ball, Dyadic, Error, Int, Precision, Result, fixed};
use std::cmp::Ordering;

const MAX_TERMS: u32 = 100_000;

fn work(p: Precision, extra: i128) -> Result<Precision> {
    let guard = 48 + (32 - p.bits().leading_zeros());
    let bits = i128::from(p.bits()) + i128::from(guard) + extra.max(0);
    let bits = u32::try_from(bits).map_err(|_| Error::ResourceLimit)?;
    Precision::new(bits).map_err(|_| Error::ResourceLimit)
}
fn scaled(x: &Dyadic, exponent: i128) -> Result<Dyadic> {
    Dyadic::from_wide(x.coefficient().clone(), i128::from(x.exponent()) + exponent)
}
fn absolute_upper(x: &Ball) -> Result<Dyadic> {
    let (a, b) = x.bounds()?;
    let a = if a.negative() { a.neg() } else { a };
    let b = if b.negative() { b.neg() } else { b };
    Ok(if a.compare(&b)? == Ordering::Greater {
        a
    } else {
        b
    })
}
fn inflate(x: Ball, error: &Dyadic, factor: u32) -> Result<Ball> {
    let error = error.mul(&Dyadic::integer(factor)?)?;
    Ball::new(x.midpoint.clone(), x.radius.add(&error)?)
}
fn small(x: &Dyadic, p: Precision) -> Result<bool> {
    Ok(x.compare(&Dyadic::new(Int::from(1), -i64::from(p.bits()))?)? != Ordering::Greater)
}
fn finish(x: Ball, p: Precision) -> Result<Ball> {
    let (lo, hi) = x.bounds()?;
    Ball::rounded(lo, hi, p)
}
fn monotone(x: &Ball, p: Precision, f: fn(&Dyadic, Precision) -> Result<Ball>) -> Result<Ball> {
    let (lo, hi) = x.bounds()?;
    let a = f(&lo, p)?;
    if lo == hi {
        return finish(a, p);
    }
    let b = f(&hi, p)?;
    Ball::rounded(a.bounds()?.0, b.bounds()?.1, p)
}

/// Whether the radius is so small that it changes `exp` only a little.
fn is_steady(x: &Ball, p: Precision) -> bool {
    p.bits() >= 64 && (x.radius.is_zero() || x.radius.magnitude() < -NARROW)
}

/// `value` at the midpoint of a narrow ball with the `error` to first order.
fn widened(value: Ball, error: Coarse, p: Precision) -> Result<Ball> {
    let error = error.and_more().plus(Coarse::above(&value.radius));
    Ball::around(value.midpoint, error, p)
}

/// atan(z), or 2*atanh(z), for a ball entirely within [-1/2,1/2].
/// With t the first omitted odd term, the absolute tail is <=2|t|
/// for atan and <=3|t| for 2*atanh. Arithmetic uncertainty is additional.
fn odd_series(z: &Ball, alternating: bool, p: Precision) -> Result<Ball> {
    if absolute_upper(z)?.compare(&Dyadic::new(Int::from(1), -1)?)? == Ordering::Greater {
        return Err(Error::ResourceLimit);
    }
    let square = z.mul(z, p)?;
    let mut power = z.clone();
    let mut sum = z.clone();
    for j in 1..MAX_TERMS {
        power = power.mul(&square, p)?;
        let term = power.div(&Ball::integer(2 * j + 1)?, p)?;
        let tail = absolute_upper(&term)?;
        if small(&tail, p)? {
            return if alternating {
                inflate(sum, &tail, 2)
            } else {
                inflate(sum.mul(&Ball::integer(2)?, p)?, &tail, 3)
            };
        }
        sum = if alternating && j % 2 == 1 {
            sum.sub(&term, p)?
        } else {
            sum.add(&term, p)?
        };
    }
    Err(Error::ResourceLimit)
}

/// The exponent range ends before `exp` of a larger number.
const LARGEST: i128 = 63;
/// Closer than `2**-CLOSE` to a zero of a function its series is short, and
/// keeps the relative error small.
const CLOSE: i128 = 32;

fn exp_point(x: &Dyadic, p: Precision) -> Result<Ball> {
    if x.is_zero() {
        return Ball::integer(1);
    }
    if x.magnitude() > LARGEST {
        return Err(Error::ExponentOverflow);
    }
    let (value, k) = fixed::exp(x, p.bits())?;
    value.ball(k)
}

fn log_point(x: &Dyadic, p: Precision) -> Result<Ball> {
    if x.negative() || x.is_zero() {
        return Err(Error::NonPositiveLogarithm);
    }
    let one = Dyadic::integer(1)?;
    if x == &one {
        return Ball::integer(0);
    }
    let delta = x.sub(&one)?;
    let near = (-delta.magnitude()).max(0);
    let wp = work(p, near)?;
    if near < CLOSE
        && let Some(value) = fixed::log(x, wp.bits())?
    {
        return value.ball(0);
    }
    let k = x.magnitude();
    let u = Ball::exact(scaled(x, -k)?);
    let one = Ball::integer(1)?;
    let z = u.sub(&one, wp)?.div(&u.add(&one, wp)?, wp)?;
    let log_u = odd_series(&z, false, wp)?;
    if k == 0 {
        return Ok(log_u);
    }
    log_u.add(&log_two(wp)?.mul(&Ball::integer(Int::from(k))?, wp)?, wp)
}

/// The constants the elementary functions use: pure functions of the
/// working precision.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Constant {
    Pi,
    LogTwo,
}

/// The most constant values kept per thread.
const MOST_CONSTANTS: usize = 16;

thread_local! {
    /// pi and log 2 at the working precisions already used. Every
    /// logarithm of a value outside [1/2, 1) and every reduced sine or
    /// cosine needed one, and each call summed its series again.
    static CONSTANTS: std::cell::RefCell<Vec<(Constant, u32, Ball)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// `compute(p)`, the value of `constant` at precision `p`, computed once per
/// thread and precision (the same ball every time).
fn constant(
    constant: Constant,
    p: Precision,
    compute: fn(Precision) -> Result<Ball>,
) -> Result<Ball> {
    let bits = p.bits();
    let known = CONSTANTS.with(|c| {
        c.borrow()
            .iter()
            .find(|(k, b, _)| *k == constant && *b == bits)
            .map(|(_, _, v)| v.clone())
    });
    if let Some(v) = known {
        return Ok(v);
    }
    let v = compute(p)?;
    CONSTANTS.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() == MOST_CONSTANTS {
            c.remove(0);
        }
        c.push((constant, bits, v.clone()));
    });
    Ok(v)
}

fn pi_work(p: Precision) -> Result<Ball> {
    constant(Constant::Pi, p, pi_series)
}

/// log 2 = 2*atanh(1/3).
pub(crate) fn log_two(p: Precision) -> Result<Ball> {
    constant(Constant::LogTwo, p, |p| {
        odd_series(&Ball::rational(Int::from(1), Int::from(3), p)?, false, p)
    })
}

pub(crate) fn half_pi(p: Precision) -> Result<Ball> {
    let Ball { midpoint, radius } = pi_work(p)?;
    Ok(Ball {
        midpoint: scaled(&midpoint, -1)?,
        radius: scaled(&radius, -1)?,
    })
}

fn pi_series(p: Precision) -> Result<Ball> {
    let fifth = Ball::rational(Int::from(1), Int::from(5), p)?;
    let other = Ball::rational(Int::from(1), Int::from(239), p)?;
    odd_series(&fifth, true, p)?
        .mul(&Ball::integer(16)?, p)?
        .sub(&odd_series(&other, true, p)?.mul(&Ball::integer(4)?, p)?, p)
}

fn atan_point(x: &Dyadic, p: Precision) -> Result<Ball> {
    if x.is_zero() {
        return Ball::integer(0);
    }
    let wp = work(p, 0)?;
    let negative = x.negative();
    let x = if negative { x.neg() } else { x.clone() };
    if x.magnitude().abs() < CLOSE {
        let bits = wp.bits() + u32::try_from((-x.magnitude()).max(0)).expect("small");
        if let Some(value) = fixed::atan(&x, bits)? {
            let value = value.ball(0)?;
            return Ok(if negative { value.neg() } else { value });
        }
    }
    let one = Ball::integer(1)?;
    let reciprocal = x.compare(one.midpoint())? == Ordering::Greater;
    let mut z = Ball::exact(x);
    if reciprocal {
        z = one.div(&z, wp)?;
    }
    // Small arguments already satisfy the series bound; otherwise two
    // half-angle steps reduce [0,1] to [0,tan(pi/16)] < [0,1/4].
    let factor =
        if absolute_upper(&z)?.compare(&Dyadic::new(Int::from(1), -2)?)? == Ordering::Greater {
            for _ in 0..2 {
                z = z.div(&one.add(&one.add(&z.mul(&z, wp)?, wp)?.sqrt(wp)?, wp)?, wp)?;
            }
            4
        } else {
            1
        };
    let mut result = odd_series(&z, true, wp)?.mul(&Ball::integer(factor)?, wp)?;
    if reciprocal {
        result = pi_work(wp)?.div(&Ball::integer(2)?, wp)?.sub(&result, wp)?;
    }
    Ok(if negative { result.neg() } else { result })
}

/// The sine and the cosine of a number.
fn trig_point(x: &Dyadic, p: Precision) -> Result<(Ball, Ball)> {
    if x.is_zero() {
        return Ok((Ball::integer(0)?, Ball::integer(1)?));
    }
    let size = x.magnitude();
    let wp = work(p, if size < 0 { CLOSE.min(-size) } else { size })?;
    let (sin, cos, error) = fixed::sin_cos(x, wp.bits())?;
    let ball = |n: Int| {
        let w = wp.bits();
        fixed::Fixed { n, error, w }.ball(0)
    };
    let (sin, cos) = (ball(sin)?, ball(cos)?);
    if size >= -CLOSE {
        return Ok((sin, cos));
    }
    // `x - x**3/6 + x**5/120 - ...` with a small relative error.
    let x = Ball::exact(x.clone());
    let square = x.mul(&x, wp)?;
    let (mut term, mut sum) = (x.clone(), x.clone());
    for j in 1..MAX_TERMS {
        let n = 2 * j + 1;
        term = term
            .mul(&square, wp)?
            .div(&Ball::integer(u64::from(n) * u64::from(n - 1))?, wp)?
            .neg();
        let tail = absolute_upper(&term)?;
        if tail.magnitude() < size - i128::from(wp.bits()) {
            return Ok((inflate(sum, &tail, 2)?, cos));
        }
        sum = sum.add(&term, wp)?;
    }
    Err(Error::ResourceLimit)
}

/// The sine and the cosine of a ball.
pub(crate) fn sin_cos(x: &Ball, p: Precision) -> Result<(Ball, Ball)> {
    let one = Dyadic::integer(1)?;
    if x.radius.compare(&Dyadic::integer(2)?)? != Ordering::Less {
        let any = Ball::new(Dyadic::integer(0)?, one)?;
        return Ok((any.clone(), any));
    }
    // Global derivative bound |sin'|, |cos'| <=1 handles every interior
    // extremum, including intervals crossing pi/2 or a reduction boundary.
    let within = |point: Ball| {
        let (mut lo, mut hi) = inflate(point, &x.radius, 1)?.bounds()?;
        if lo.compare(&one.neg())? == Ordering::Less {
            lo = one.neg();
        }
        if hi.compare(&one)? == Ordering::Greater {
            hi = one.clone();
        }
        Ball::rounded(lo, hi, p)
    };
    let (sin, cos) = trig_point(&x.midpoint, p)?;
    Ok((within(sin)?, within(cos)?))
}

impl Ball {
    /// Certified exponential; endpoints are evaluated using monotonicity.
    pub fn exp(&self, p: Precision) -> Result<Self> {
        if !is_steady(self, p) {
            return monotone(self, p, exp_point);
        }
        // For `r < 2**-16`: `exp(r) - 1 < r*(1 + r)`.
        let value = exp_point(&self.midpoint, p)?;
        let error = Coarse::above(&value.midpoint).times(Coarse::above(&self.radius));
        widened(value, error, p)
    }
    /// Certified natural logarithm. The whole input must be strictly positive.
    pub fn log(&self, p: Precision) -> Result<Self> {
        let (lo, _) = self.bounds()?;
        if lo.is_zero() || lo.negative() {
            return Err(Error::NonPositiveLogarithm);
        }
        if !is_narrow(self, p) {
            return monotone(self, p, log_point);
        }
        let value = log_point(&self.midpoint, p)?;
        let error = Coarse::above(&self.radius).over(Coarse::below(&self.midpoint));
        widened(value, error, p)
    }
    /// Certified principal real arctangent.
    pub fn atan(&self, p: Precision) -> Result<Self> {
        if !is_narrow(self, p) {
            return monotone(self, p, atan_point);
        }
        // The derivative `1/(1 + x**2)` at the midpoint.
        let value = atan_point(&self.midpoint, p)?;
        let mut error = Coarse::above(&self.radius);
        if self.midpoint.magnitude() > 0 {
            let size = Coarse::below(&self.midpoint);
            error = error.over(size).over(size);
        }
        widened(value, error, p)
    }
    /// Principal arcsine on the open real branch (-1, 1).
    pub fn asin(&self, p: Precision) -> Result<Self> {
        let (lo, hi) = self.bounds()?;
        let one = Dyadic::integer(1)?;
        if lo.compare(&one.neg())? != Ordering::Greater || hi.compare(&one)? != Ordering::Less {
            return Err(Error::OutsideRealBranch);
        }
        monotone(self, p, |x, p| {
            let wp = work(p, 0)?;
            let x = Ball::exact(x.clone());
            let radicand = Ball::integer(1)?.sub(&x.mul(&x, wp)?, wp)?;
            x.div(&radicand.sqrt(wp)?, wp)?.atan(p)
        })
    }

    /// Principal arccosine on the open real branch (-1, 1).
    pub fn acos(&self, p: Precision) -> Result<Self> {
        let wp = work(p, 0)?;
        Self::pi(wp)?
            .div(&Self::integer(2)?, wp)?
            .sub(&self.asin(wp)?, p)
    }

    /// Certified sine, including uncertain inputs and interior extrema.
    pub fn sin(&self, p: Precision) -> Result<Self> {
        Ok(sin_cos(self, p)?.0)
    }
    /// Certified cosine, including uncertain inputs and interior extrema.
    pub fn cos(&self, p: Precision) -> Result<Self> {
        Ok(sin_cos(self, p)?.1)
    }
    /// Machin's identity, evaluated with certified arctangent series.
    pub fn pi(p: Precision) -> Result<Self> {
        finish(pi_work(work(p, 0)?)?, p)
    }
}
