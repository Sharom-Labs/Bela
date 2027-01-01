//! Owen's T function `T(h, a) = integral(exp(-h**2*(1 + t**2)/2)/(1 + t**2),
//! (t, 0, a))/(2*pi)` for complex `h` and `a`, with the cuts and the values on
//! them of `atan(a)`.
//!
//! With `x = h**2/2`, `y = a**2*x`, and `z = x + y` there are three ways:
//! - `atan(a)` less a series that converges for all arguments (Owen 1956),
//! - for a small `a`, the series in `a**2`, whose coefficients are
//!   `integral(v**(2*n)*exp(-y*v**2), (v, 0, 1))`,
//! - for a large `y`, the value at `a = +-oo`, which is `erfc(sqrt(x))/4`, less
//!   the integral from `a` on. With `t**2 = a**2 + s/x` that is
//!   `exp(-z)/(4*pi*a)*integral(exp(-s)/((z + s)*sqrt(1 + s/y)), (s, 0, oo))`,
//!   expanded in `1/y` and, where `z` is large too, in `1/z`.

use super::ctx::{Er, PrecGuard, R, go_on, prec, set_prec};
use super::elem::{atan, exp, sqrt};
use super::value::V;
use super::{erf::erfc, expint::e1};

/// The most bits that may be added for digits that cancel.
const MOST: i64 = 40_000;

/// `log2` of the size of `v`, -infinity for 0.
fn size(v: &V) -> f64 {
    v.magf()
}

/// `2**n`.
fn two_to(n: i64) -> V {
    super::elem::ldexp(&V::one(), n)
}

/// A value, and `log2` of its possible error.
struct Value(V, f64);

/// Whether `v` is on the negative real axis or so close to it that the side
/// could be a matter of rounding.
fn beside_the_negative_axis(v: &V, close: &V) -> bool {
    v.re().lti(0) && v.im().abs().le(&(v.abs() * close))
}

/// `T(h, a)` to the working precision, in each of its parts.
pub(crate) fn owens_t(h: &V, a: &V) -> R<V> {
    to_digits(h, a, true, MOST)
}

/// `T(h, a)` with an error next to its size, where that takes few more bits.
pub(crate) fn quickly(h: &V, a: &V) -> R<V> {
    to_digits(h, a, false, 1_000)
}

/// At most `most` bits are added for digits that cancel: in `each` part, or in
/// the whole value, which then has to come out.
fn to_digits(h: &V, a: &V, each: bool, most: i64) -> R<V> {
    let (h, a) = (h.cv(), a.cv());
    if h.isnan() || a.isnan() {
        return Ok(V::nan());
    }
    if a.is_zero() {
        return Ok(V::zero());
    }
    if h.isinf() || a.isinf() {
        return infinite(&h, &a);
    }
    let guard = PrecGuard::new();
    let wanted = guard.orig();
    let squared = |v: &V| {
        let imaginary = v.re().is_zero();
        (imaginary || v.im().is_zero()).then_some(imaginary)
    };
    // For a real square of `h` the value is real for a real `a`, and for an
    // imaginary one the real part is a multiple of 1/4.
    let along = squared(&h).and(squared(&a));
    let mut p = wanted + 20;
    loop {
        go_on()?;
        set_prec(p);
        let Value(v, error) = value(&h, &a, p)?;
        let mut parts = vec![];
        if along != Some(true) {
            parts.push(size(&v.re()));
        }
        if along != Some(false) {
            parts.push(size(&v.im()));
        }
        // A part that is exactly 0 has no digits to lose.
        let least = parts.iter().copied().filter(|s| s.is_finite());
        let least = if each {
            least.fold(f64::INFINITY, f64::min)
        } else {
            least.fold(f64::NEG_INFINITY, f64::max)
        };
        let missing = error + (wanted + 4) as f64 - least;
        let unknown = along.is_some() && parts.iter().any(|s| !s.is_finite());
        let done = missing <= 0.0 && !unknown;
        if !done && !each && p - wanted > most {
            return Err(Er::NoConv("owens_t"));
        }
        if done || p - wanted > most {
            drop(guard);
            return Ok(match along {
                Some(false) => v.re().pos(),
                Some(true) => {
                    let past = a.im().abs().gti(1);
                    let quarter = match (past, a.im().gti(0)) {
                        (false, _) => V::zero(),
                        (true, true) => V::f(0.25),
                        (true, false) => V::f(-0.25),
                    };
                    (quarter + V::j() * v.im()).pos()
                }
                None => v.pos(),
            });
        }
        let more = if missing.is_finite() {
            missing as i64
        } else {
            p
        };
        p += more.clamp(10, most) + 10;
    }
}

/// `T(h, a)` with an infinite argument.
fn infinite(h: &V, a: &V) -> R<V> {
    if !h.im().is_zero() || !a.im().is_zero() {
        return Err(Er::NotImpl);
    }
    if h.isinf() {
        return Ok(V::zero());
    }
    let quarter = erfc(&(h.abs() * sqrt(&V::q(1, 2).cv())?))?.div(&V::int(4))?;
    Ok(if a.gti(0) { quarter } else { -quarter }.pos())
}

fn value(h: &V, a: &V, p: i64) -> R<Value> {
    let _guard = PrecGuard::new();
    // Enough for the squares to be exact, or as good as that.
    set_prec(3 * p);
    let x = (h * h).div(&V::int(2))?;
    let y = &x * (a * a);
    if x.is_zero() {
        let v = atan(a)?.div(&(V::int(2) * V::pi()))?;
        let error = size(&v) - p as f64;
        return Ok(Value(v, error));
    }
    if y.abs().gti(p + 10) {
        return far(&x, a, p);
    }
    if a.abs().le(&V::f(0.9)) {
        return small(&x, &y, a, p);
    }
    everywhere(&x, &y, a, p)
}

/// By powers of `a**2`.
fn small(x: &V, y: &V, a: &V, p: i64) -> R<Value> {
    let outer = prec();
    set_prec(p + 40 + 3 * y.abs().to_i64()?);
    let square = a * a;
    let last = ((p + 10) as f64 / (-2.0 * size_exactly(a)?)).min(1e7) as i64 + 2;
    // The last coefficient by its series, and the others by integration by parts.
    let decay = exp(&-y)?;
    let mut term = V::one().div(&V::int(2 * last + 1))?;
    let mut q = term.clone();
    let mut j = 0;
    while size(&term) > size(&q) - prec() as f64 {
        j += 1;
        term = (term * y * 2).div(&V::int(2 * (last + j) + 1))?;
        q = q + &term;
    }
    q = q * &decay;
    let mut sum = q.clone();
    for n in (1..=last).rev() {
        if n % 64 == 0 {
            go_on()?;
        }
        q = (&decay + y * &q * 2).div(&V::int(2 * n - 1))?;
        sum = &q - &square * sum;
    }
    let factor = (exp(&-x)? * a).div(&(V::int(2) * V::pi()))?;
    // The coefficients are no larger than `exp(-y)` and 1.
    let error = size(&factor) + size(&decay).max(0.0) - p as f64;
    let v = factor * sum;
    set_prec(outer);
    Ok(Value(v, error))
}

/// `log2(abs(v))` with a few digits.
fn size_exactly(v: &V) -> R<f64> {
    let (mantissa, exponent) = {
        let size = v.abs();
        let magnitude = size.magf();
        if magnitude.abs() > 1e6 {
            return Ok(magnitude);
        }
        (super::elem::ldexp(&size, -(magnitude as i64)), magnitude)
    };
    let f = crate::mpf::to_float(&mantissa.mpf().ok_or(Er::NotImpl)?, super::ctx::RND);
    Ok(f.log2() + exponent)
}

/// By the series that converges for all arguments: with the tails
/// `c_j = 1 - exp(-x)*sum(x**i/i!, (i, 0, j))` it is
/// `atan(a) - sum((-1)**j*c_j*a**(2*j + 1)/(2*j + 1))`, over `2*pi`.
fn everywhere(x: &V, y: &V, a: &V, p: i64) -> R<Value> {
    let outer = prec();
    let sizes = x.abs().to_i64()? + y.abs().to_i64()? + 2;
    set_prec(p + 40 + 4 * sizes);
    let (most, least) = (2.0 * size_linear(x)?.max(size_linear(y)?), prec() as f64);
    // `c_j*a**(2*j) = c_(j+1)*a**(2*j+2)/a**2 + exp(-x)*x*y**j/(j + 1)!`.
    let mut terms = vec![x * exp(&-x)?];
    while (terms.len() as f64) < most || size(&terms[terms.len() - 1]) > -least {
        if terms.len() % 64 == 0 {
            go_on()?;
        }
        let n = terms.len() as i64 + 1;
        let next = (&terms[terms.len() - 1] * y).div(&V::int(n))?;
        let done = next.is_zero();
        terms.push(next);
        if done {
            break;
        }
    }
    let inverse = V::one().div(&(a * a))?;
    let (mut tail, mut sum) = (V::zero(), V::zero());
    for (j, term) in terms.iter().enumerate().rev() {
        tail = tail * &inverse + term;
        let part = tail.div(&V::int(2 * j as i64 + 1))?;
        sum = if j % 2 == 0 { sum + part } else { sum - part };
    }
    let angle = atan(a)?;
    let v = (&angle - a * sum).div(&(V::int(2) * V::pi()))?;
    let scale = size(&angle).max(size(a) + size(x).max(0.0));
    let error = scale - (p + 20) as f64 - 2.2 * sizes as f64;
    set_prec(outer);
    Ok(Value(v, error))
}

fn size_linear(v: &V) -> R<f64> {
    Ok(v.abs().to_i64()? as f64 + 1.0)
}

/// From `a = +-oo`, for a large `y`.
fn far(x: &V, a: &V, p: i64) -> R<Value> {
    let close = two_to(-2 * p);
    let (mut x, mut a) = (x.clone(), a.clone());
    // On a cut of `a`, go to the side that the value there belongs to: it
    // changes by less than the last digit.
    if a.re().is_zero() && a.im().abs().gti(1) {
        a = a.im() * &close + V::j() * a.im();
    }
    let arguments = |x: &V, a: &V| (x * (a * a), x * (V::one() + a * a));
    let (mut y, mut z) = arguments(&x, &a);
    // The same where the side of a cut is open below. All three turn together.
    if [&x, &y, &z]
        .iter()
        .any(|v| beside_the_negative_axis(v, &close))
    {
        x = x * (V::one() + V::j() * &close * 8);
        (y, z) = arguments(&x, &a);
    }
    let root = sqrt(&x)?;
    let end = erfc(&root)?.div(&V::int(4))?;
    let end = if (&root * &a).re().gti(0) { end } else { -end };
    // The path to the end goes around one of the poles if `-z` is between the
    // directions of 1 and `x`.
    let mut around = V::zero();
    if !x.im().is_zero() {
        let across = (-z.im()).div(&x.im())?;
        let ahead = -z.re() - &across * x.re();
        if across.gti(0) && ahead.gti(0) {
            around = V::q(if a.re().gti(0) { 1 } else { -1 }, 2).cv();
        }
    }
    let rest = exp(&-&z)?.div(&(V::int(4) * V::pi() * &a))? * beyond(&y, &z, p)?;
    let error = [&end, &around, &rest]
        .iter()
        .map(|v| size(v))
        .fold(f64::NEG_INFINITY, f64::max);
    Ok(Value(end + around - rest, error + 3.0 - p as f64))
}

/// `integral(exp(-s)/((z + s)*sqrt(1 + s/y)), (s, 0, oo))` for a large `y`.
fn beyond(y: &V, z: &V, p: i64) -> R<V> {
    let _guard = PrecGuard::new();
    let enough = (p + 12) as f64;
    let most = 2 * p + 40;
    // The coefficients of `1/sqrt(1 + s/y)`.
    let next = |b: V, n: i64| (b * V::int(1 - 2 * n)).div(&(y * V::int(2 * n)));
    let (mut b, mut factorial, mut sum) = (V::one(), V::one(), V::zero());
    if z.abs().gti(p + 10) {
        let mut g = V::one();
        for n in 1..=most {
            let term = &factorial * &g;
            let small = size(&term) < size(&sum) - enough;
            sum = sum + term;
            if small {
                return sum.div(z);
            }
            b = next(b, n)?;
            g = &b - g.div(z)?;
            factorial = factorial * n;
        }
        return Err(Er::NoConv("owens_t"));
    }
    // `integral(s**n*exp(-s)/(z + s))` by its recurrence, which loses digits.
    let lost = most as f64 * (size(z).max(0.0) + 1.0);
    set_prec(prec() + lost as i64);
    let mut moment = exp(z)? * e1(z)?;
    for n in 1..=most {
        sum = sum + &b * &moment;
        if n > 1 && size(&b) + size(&factorial) < size(&sum) - enough {
            return Ok(sum);
        }
        moment = &factorial - z * moment;
        b = next(b, n)?;
        factorial = factorial * n;
    }
    Err(Er::NoConv("owens_t"))
}
