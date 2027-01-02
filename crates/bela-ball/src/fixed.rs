//! The elementary functions at one number, in fixed point: integers `n` that
//! stand for `n/2**w`.
//!
//! Every step rounds down, and the bounds count the errors in units of
//! `2**-w`. Starting values from machine numbers only make a series short:
//! what is left of the argument after them is computed, not assumed. Numbers
//! close to a zero of the function, where the relative error counts, are left to
//! the series in [`crate::elementary`], which then are short.
use crate::{Ball, Dyadic, Error, Int, Precision, Result};

/// A number within `error` units of `n/2**w`.
pub(crate) struct Fixed {
    pub(crate) n: Int,
    pub(crate) error: u128,
    pub(crate) w: u32,
}

impl Fixed {
    /// The ball of the number times `2**exponent`.
    pub(crate) fn ball(self, exponent: i128) -> Result<Ball> {
        let e = exponent - i128::from(self.w);
        Ball::new(
            Dyadic::from_wide(self.n, e)?,
            Dyadic::from_wide(Int::from(self.error), e)?,
        )
    }
}

/// `floor(x*2**w)`.
fn floor(x: &Dyadic, w: i64) -> Result<Int> {
    let count = i128::from(x.exponent()) + i128::from(w);
    if count >= 0 {
        let count = i64::try_from(count).map_err(|_| Error::ResourceLimit)?;
        return crate::shift(x.coefficient(), count);
    }
    Ok(match usize::try_from(-count) {
        Ok(count) => x.coefficient() >> count,
        Err(_) => Int::from(if x.negative() { -1 } else { 0 }),
    })
}

/// A constant within 2 units of `2**-w`, from balls of a precision.
fn constant(of: fn(Precision) -> Result<Ball>, w: u32) -> Result<Int> {
    // Few different precisions, each computed once.
    let p = Precision::new(w.next_multiple_of(64) + 16).map_err(|_| Error::ResourceLimit)?;
    let ball = of(p)?;
    if ball.radius().magnitude() >= -i128::from(w) {
        return Err(Error::ResourceLimit);
    }
    floor(ball.midpoint(), w.into())
}

/// `x - k*c` for the nearest whole `k`, and `k`; within 2 units of `2**-w`.
fn reduced(x: &Dyadic, of: fn(Precision) -> Result<Ball>, w: u32) -> Result<(Int, Int)> {
    // `abs(x) < 2**m`, and with `c > 0.69` no more than `1.45*2**m + 1` times.
    let m = u32::try_from((x.magnitude() + 1).max(0)).map_err(|_| Error::ResourceLimit)?;
    let extra = m.checked_add(4).ok_or(Error::ResourceLimit)?;
    let more = w.checked_add(extra).ok_or(Error::ResourceLimit)?;
    let c = constant(of, more)?;
    let x = floor(x, more.into())?;
    let k: Int = ((&x << 1usize) + &c).div_floor_by(&(&c << 1usize));
    let rest = x - &k * c;
    // `2*abs(k) + 1` units are less than `2**extra` of them.
    Ok((rest >> extra as usize, k))
}

trait DivFloor {
    fn div_floor_by(&self, d: &Int) -> Int;
}
impl DivFloor for Int {
    /// For a positive divisor.
    fn div_floor_by(&self, d: &Int) -> Int {
        let q = self / d;
        if &q * d > *self { q - 1 } else { q }
    }
}

/// Nothing is left of a term: its value is less than `1 + its error` units.
fn vanished(n: &Int) -> bool {
    n.bits() <= 1 && (*n == Int::from(0) || *n == Int::from(-1))
}

/// `exp(x) = value*2**k`, the value within `0.7..1.42`.
pub(crate) fn exp(x: &Dyadic, p: u32) -> Result<(Fixed, i128)> {
    // Halving the argument often enough makes the series about as long as
    // the squarings after it.
    let halvings = (p.isqrt() / 2).clamp(4, 30);
    let w = p + 2 * halvings + 24;
    let shift = w as usize;
    let (r, k) = reduced(x, crate::elementary::log_two, w)?;
    let t = r >> halvings as usize;
    // `abs(t) < 1/16` within 3 units. If a term is within 8 units, the next
    // one is within `(8/16 + 3 + 1)/n + 1 < 8`.
    let one = Int::from(1) << shift;
    let mut term = one.clone();
    let mut sum = one;
    let mut terms = 0u128;
    for n in 1u32.. {
        term = ((term * &t) >> shift) / n;
        terms += 1;
        if vanished(&term) {
            break;
        }
        sum += &term;
    }
    // The rest is less than twice the first term that is left out.
    let mut error = 8 * terms + 18;
    for _ in 0..halvings {
        // The value is less than 1.42, and the error is far less than 1/10.
        sum = (&sum * &sum) >> shift;
        error = 3 * error + 1;
    }
    let k = i128::try_from(k).map_err(|_| Error::ExponentOverflow)?;
    Ok((Fixed { n: sum, error, w }, k))
}

/// The sine and the cosine of `x`, within the same number of units.
pub(crate) fn sin_cos(x: &Dyadic, w: u32) -> Result<(Int, Int, u128)> {
    let shift = w as usize;
    let (r, k) = reduced(x, crate::elementary::half_pi, w)?;
    // `abs(r) < 0.79` within 2 units, its square within 5.
    let square = (&r * &r) >> shift;
    let mut terms = 0u128;
    let mut series = |first: Int, odd: u64| {
        let mut term = first;
        let mut sum = term.clone();
        for j in 1u64.. {
            // If a term is within 8 units, the next one is within
            // `(8*0.63 + 5 + 1)/2 + 1 < 8`.
            term = -((term * &square) >> shift) / ((2 * j - 1 + odd) * (2 * j + odd));
            terms += 1;
            if term.bits() <= 1 {
                break;
            }
            sum += &term;
        }
        sum
    };
    let sin = series(r.clone(), 1);
    let cos = series(Int::from(1) << shift, 0);
    // The terms alternate and get smaller: the rest is less than the first one.
    let error = 8 * terms + 20;
    let quadrant = k & Int::from(3);
    let (sin, cos) = match u8::try_from(quadrant).expect("less than 4") {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    };
    Ok((sin, cos, error))
}

/// `log(1 + t)`, or `atan(t)` for `odd`, for a small `t` within `error` units;
/// `None` if it isn't small enough for a short series.
fn correction(t: &Int, error: u128, w: u32, odd: bool) -> Option<(Int, u128)> {
    if t.bits() + 20 > u64::from(w) {
        return None;
    }
    let shift = w as usize;
    let factor = if odd { -((t * t) >> shift) } else { -t.clone() };
    let mut power = t.clone();
    let mut sum = t.clone();
    let mut terms = 0u128;
    for j in 1u32.. {
        // The errors of the powers are less than 2 units after the first one,
        // as `t` is less than `2**-20`.
        power = (power * &factor) >> shift;
        terms += 1;
        if vanished(&power) {
            break;
        }
        sum += &power / if odd { 2 * j + 1 } else { j + 1 };
    }
    Some((sum, error + (error >> 16) + 4 * terms + 8))
}

/// `log(x)` for a positive `x` that isn't close to 1; `None` where the machine
/// numbers don't give a starting value.
pub(crate) fn log(x: &Dyadic, p: u32) -> Result<Option<Fixed>> {
    let w = p + 24;
    let mut k = x.magnitude();
    let mut u = Dyadic::from_wide(x.coefficient().clone(), i128::from(x.exponent()) - k)?;
    let mut near = u.round_f64();
    if near > std::f64::consts::SQRT_2 {
        k += 1;
        u = Dyadic::from_wide(u.coefficient().clone(), i128::from(u.exponent()) - 1)?;
        near /= 2.0;
    }
    let Some(y) = Dyadic::from_f64(near.ln()) else {
        return Ok(None);
    };
    // `log(x) = y + log(1 + t) + k*log(2)` with `t = u*exp(-y) - 1`.
    let (e, two) = if y.is_zero() {
        let (n, error) = (Int::from(1) << w as usize, 0);
        (Fixed { n, error, w }, 0)
    } else {
        exp(&y.neg(), w)?
    };
    let wide = e.w;
    let product = (floor(&u, wide.into())? * &e.n) >> wide as usize;
    let product = match usize::try_from(two) {
        Ok(two) => product << two,
        Err(_) => product >> usize::try_from(-two).map_err(|_| Error::ResourceLimit)?,
    };
    let t = product - (Int::from(1) << wide as usize);
    // `abs(two) <= 1`, `u < 1.5`, and `exp(-y) < 1.5`.
    let Some((rest, error)) = correction(&t, 4 * e.error + 8, wide, false) else {
        return Ok(None);
    };
    let bits = 128 - k.unsigned_abs().leading_zeros();
    let multiple =
        (constant(crate::elementary::log_two, wide + bits)? * Int::from(k)) >> bits as usize;
    Ok(Some(Fixed {
        n: floor(&y, wide.into())? + rest + multiple,
        error: error + 4,
        w: wide,
    }))
}

/// `atan(x)` for a positive `x` that isn't close to 0 or very large; `None`
/// where the machine numbers don't give a starting value.
pub(crate) fn atan(x: &Dyadic, p: u32) -> Result<Option<Fixed>> {
    let w = p + 24;
    let shift = w as usize;
    let Some(y) = Dyadic::from_f64(x.round_f64().atan()) else {
        return Ok(None);
    };
    let (sin, cos, error) = sin_cos(&y, w)?;
    // `atan(x) = y + atan(t)` with `t = (x*cos - sin)/(cos + x*sin)`, and both
    // parts divided by `x` past 1. The divisor is at least 1.
    let (a, b) = if x.magnitude() < 0 {
        let x = floor(x, w.into())?;
        (((&x * &cos) >> shift) - &sin, cos + ((x * sin) >> shift))
    } else {
        let inverse = Dyadic::integer(1)?.quotient(x, Precision::new(w)?)?.0;
        let x = floor(&inverse, w.into())?;
        (&cos - ((&x * &sin) >> shift), ((x * cos) >> shift) + sin)
    };
    let t = ((a << shift) / b).clone();
    let Some((rest, error)) = correction(&t, 3 * error + 10, w, true) else {
        return Ok(None);
    };
    Ok(Some(Fixed {
        n: floor(&y, w.into())? + rest,
        error: error + 2,
        w,
    }))
}
