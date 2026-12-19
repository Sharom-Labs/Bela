//! Builtin complex scalar protocols, separate from symbolic complex expressions.
use crate::{Context, Error, Expr, Result, Special};
use num_complex::Complex64;
use std::sync::atomic::{AtomicBool, Ordering};

use num_traits::ToPrimitive as _;
/// Sympify a builtin complex result, preserving its nonzero float components.
pub fn expression(c: &Context, n: Complex64) -> Result<Expr> {
    let re = if n.re == 0.0 { c.zero() } else { c.float(n.re) };
    let im = if n.im == 0.0 {
        c.zero()
    } else {
        c.mul([c.float(n.im), c.special(Special::ImaginaryUnit)])?
    };
    c.add([re, im])
}

// CPython's quotient expressions contract on baseline AArch64, but not
// baseline x86-64. An embedding interpreter can override this after probing.
static QUOTIENT_FUSION: AtomicBool = AtomicBool::new(cfg!(target_arch = "aarch64"));
pub fn set_quotient_fusion(enabled: bool) {
    QUOTIENT_FUSION.store(enabled, Ordering::Relaxed);
}
fn madd(a: f64, b: f64, c: f64) -> f64 {
    if QUOTIENT_FUSION.load(Ordering::Relaxed) {
        a.mul_add(b, c)
    } else {
        a * b + c
    }
}

/// Probe whose self-quotient distinguishes contracted and separate arithmetic.
pub fn quotient_probe() -> Complex64 {
    Complex64::new(1.0, 1.5)
}
/// A fused self-quotient retains a small imaginary residual; a plain one does not.
pub fn detect_quotient_fusion(result: Complex64) -> bool {
    result.im != 0.0
}
/// Componentwise addition/subtraction: no symbolic coercion or normalization.
pub fn add_sub(a: Complex64, b: Complex64, subtract: bool) -> Complex64 {
    if subtract {
        Complex64::new(a.re - b.re, a.im - b.im)
    } else {
        Complex64::new(a.re + b.re, a.im + b.im)
    }
}
/// Mixed real slots keep the imaginary component (or negate it for rsub)
/// rather than adding/subtracting a fabricated positive zero, as in CPython 3.14.
pub fn add_sub_real(a: Complex64, b: f64, subtract: bool, reverse: bool) -> Complex64 {
    if subtract && reverse {
        Complex64::new(b - a.re, -a.im)
    } else if subtract {
        Complex64::new(a.re - b, a.im)
    } else {
        Complex64::new(a.re + b, a.im)
    }
}
/// CPython 3.14 `_Py_cr_prod`: scale independently, without imaginary-zero terms.
pub fn multiply_real(a: Complex64, b: f64) -> Complex64 {
    Complex64::new(a.re * b, a.im * b)
}
fn box_infinity(x: f64) -> f64 {
    (if x.is_infinite() { 1.0_f64 } else { 0.0_f64 }).copysign(x)
}
fn zero_division() -> Error {
    Error::ZeroDivision("division by zero".into())
}
/// Smith division with CPython 3.14's C11 nonfinite recovery.
/// Reference: Objects/complexobject.c (`_Py_c_quot`, PSF-2.0).
pub fn divide(a: Complex64, b: Complex64) -> Result<Complex64> {
    let (br, bi) = (b.re.abs(), b.im.abs());
    let mut r = if br >= bi {
        if br == 0.0 {
            return Err(zero_division());
        }
        let ratio = b.im / b.re;
        let denom = madd(b.im, ratio, b.re);
        Complex64::new(
            madd(a.im, ratio, a.re) / denom,
            madd(-a.re, ratio, a.im) / denom,
        )
    } else if bi >= br {
        let ratio = b.re / b.im;
        let denom = madd(b.re, ratio, b.im);
        Complex64::new(
            madd(a.re, ratio, a.im) / denom,
            madd(a.im, ratio, -a.re) / denom,
        )
    } else {
        Complex64::new(f64::NAN, f64::NAN)
    };
    if r.re.is_nan() && r.im.is_nan() {
        if (a.re.is_infinite() || a.im.is_infinite()) && b.re.is_finite() && b.im.is_finite() {
            let (x, y) = (box_infinity(a.re), box_infinity(a.im));
            r = Complex64::new(
                f64::INFINITY * (x * b.re + y * b.im),
                f64::INFINITY * (y * b.re - x * b.im),
            );
        } else if (br.is_infinite() || bi.is_infinite()) && a.re.is_finite() && a.im.is_finite() {
            let (x, y) = (box_infinity(b.re), box_infinity(b.im));
            r = Complex64::new(0.0 * (a.re * x + a.im * y), 0.0 * (a.im * x - a.re * y));
        }
    }
    Ok(r)
}
/// CPython 3.14 mixed real quotient, including its distinct reflected formula.
pub fn divide_real(a: Complex64, b: f64, reverse: bool) -> Result<Complex64> {
    if !reverse {
        if b == 0.0 {
            return Err(zero_division());
        }
        return Ok(Complex64::new(a.re / b, a.im / b));
    }
    let (ar, ai) = (a.re.abs(), a.im.abs());
    let mut r = if ar >= ai {
        if ar == 0.0 {
            return Err(zero_division());
        }
        let ratio = a.im / a.re;
        let denom = madd(a.im, ratio, a.re);
        Complex64::new(b / denom, (-b * ratio) / denom)
    } else if ai >= ar {
        let ratio = a.re / a.im;
        let denom = madd(a.re, ratio, a.im);
        Complex64::new((b * ratio) / denom, -b / denom)
    } else {
        Complex64::new(f64::NAN, f64::NAN)
    };
    if r.re.is_nan() && r.im.is_nan() && b.is_finite() && (ar.is_infinite() || ai.is_infinite()) {
        let (x, y) = (box_infinity(a.re), box_infinity(a.im));
        r = Complex64::new(0.0 * (b * x), 0.0 * (-b * y));
    }
    Ok(r)
}
#[cfg(target_vendor = "apple")]
fn polar_sin_cos(phase: f64) -> (f64, f64) {
    // Darwin's paired routine can round differently from individual sin/cos.
    // Rust's sin_cos intrinsic only combines the calls in optimized builds;
    // use the system routine explicitly so debug/release have identical bits.
    unsafe extern "C" {
        #[link_name = "__sincos"]
        fn system_sincos(x: f64, sin: *mut f64, cos: *mut f64);
    }
    let (mut sin, mut cos) = (0.0, 0.0);
    // SAFETY: the system function writes two doubles to valid, distinct locals.
    unsafe { system_sincos(phase, &mut sin, &mut cos) };
    (sin, cos)
}
#[cfg(not(target_vendor = "apple"))]
fn polar_sin_cos(phase: f64) -> (f64, f64) {
    phase.sin_cos()
}
/// Builtin complex exponentiation, following CPython 3.14's small-integer
/// repeated-squaring path and polar formula (Objects/complexobject.c, PSF-2.0).
pub fn power(a: Complex64, b: Complex64) -> Result<Complex64> {
    let result = if b.im == 0.0 && b.re == b.re.floor() && b.re.abs() <= 100.0 {
        let exponent = b.re.to_i32().expect("small integral exponent");
        let mut n = exponent.unsigned_abs();
        let mut result = Complex64::new(1.0, 0.0);
        let mut factor = a;
        while n != 0 {
            if n & 1 != 0 {
                result = crate::order::python_complex::multiply(result, factor);
            }
            n >>= 1;
            factor = crate::order::python_complex::multiply(factor, factor);
        }
        if exponent < 0 {
            divide(Complex64::new(1.0, 0.0), result).map_err(|error| match error {
                Error::ZeroDivision(_) => {
                    Error::ZeroDivision("zero to a negative or complex power".into())
                }
                other => other,
            })?
        } else {
            result
        }
    } else if b.re == 0.0 && b.im == 0.0 {
        Complex64::new(1.0, 0.0)
    } else if a.re == 0.0 && a.im == 0.0 {
        if b.im != 0.0 || b.re < 0.0 {
            return Err(Error::ZeroDivision(
                "zero to a negative or complex power".into(),
            ));
        }
        Complex64::new(0.0, 0.0)
    } else {
        let radius = a.re.hypot(a.im);
        let mut length = radius.powf(b.re);
        let angle = a.im.atan2(a.re);
        let mut phase = angle * b.re;
        if b.im != 0.0 {
            length *= (-angle * b.im).exp();
            phase = madd(b.im, radius.ln(), phase);
        }
        // Keep the pair together: CPython's optimized C build uses sincos,
        // which can differ from standalone sin/cos by a last bit on Darwin.
        let (sin, cos) = polar_sin_cos(phase);
        Complex64::new(length * cos, length * sin)
    };
    if result.re.is_infinite() || result.im.is_infinite() {
        return Err(Error::Overflow("complex exponentiation".into()));
    }
    Ok(result)
}
fn part(n: f64) -> String {
    let s = crate::display::strings::py_float_repr(n);
    s.strip_suffix(".0").unwrap_or(&s).into()
}
pub fn repr(n: Complex64) -> String {
    if n.re == 0.0 && !n.re.is_sign_negative() {
        return format!("{}j", part(n.im));
    }
    let minus = n.im.is_sign_negative() && !n.im.is_nan();
    format!(
        "({}{}{}j)",
        part(n.re),
        if minus { "-" } else { "+" },
        part(n.im.abs())
    )
}
pub fn magnitude(n: Complex64) -> Result<f64> {
    let magnitude = n.re.hypot(n.im);
    if magnitude.is_infinite() && n.re.is_finite() && n.im.is_finite() {
        return Err(Error::Overflow("absolute value too large".into()));
    }
    Ok(magnitude)
}

#[cfg(test)]
#[path = "python_complex_scalar/tests.rs"]
mod tests;
