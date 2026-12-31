//! Complex functions that are accurate for all sizes of both parts, after
//! W. Kahan, "Branch cuts for complex elementary functions" (1987). The usual
//! formulas with logarithms cancel, or overflow, for small and large numbers.
//!
//! On a branch cut they have the values that `N` gives, which don't depend on
//! the sign of a zero.
use num_complex::Complex64;
use std::f64::consts::{FRAC_PI_2, LN_2};

fn complex(re: f64, im: f64) -> Complex64 {
    Complex64::new(re, im)
}

/// `z` without negative zeros: a number on a cut is on its one side.
pub(crate) fn unsigned_zeros(z: Complex64) -> Complex64 {
    complex(z.re + 0.0, z.im + 0.0)
}

/// `I*z`, and `-I*z` for the way back.
fn turned(z: Complex64) -> Complex64 {
    complex(-z.im, z.re)
}

fn turned_back(z: Complex64) -> Complex64 {
    complex(z.im, -z.re)
}

pub(crate) fn sqrt(z: Complex64) -> Complex64 {
    let z = unsigned_zeros(z);
    if z == Complex64::ZERO {
        return z;
    }
    if z.im.is_infinite() {
        return complex(f64::INFINITY, z.im);
    }
    let half = (z.re.abs() / 2.0 + (z.re / 2.0).hypot(z.im / 2.0)).sqrt();
    let other = z.im.abs() / half / 2.0;
    if z.re >= 0.0 {
        complex(half, other.copysign(z.im))
    } else {
        complex(other, half.copysign(z.im))
    }
}

pub(crate) fn ln(z: Complex64) -> Complex64 {
    let z = unsigned_zeros(z);
    let (a, b) = (z.re.abs().max(z.im.abs()), z.re.abs().min(z.im.abs()));
    let size = a.hypot(b);
    let re = if (0.7..1.5).contains(&size) {
        ((a - 1.0) * (a + 1.0) + b * b).ln_1p() / 2.0
    } else if size.is_infinite() && a.is_finite() {
        (a / 2.0).hypot(b / 2.0).ln() + LN_2
    } else {
        size.ln()
    };
    complex(re, z.arg())
}

/// The angle of `x + i*y`, as a function of complex numbers.
pub(crate) fn atan2(y: Complex64, x: Complex64) -> Complex64 {
    let size = y.norm().max(x.norm());
    if size == 0.0 || !size.is_finite() {
        return f64::NAN.into();
    }
    let (y, x) = (y / size, x / size);
    let z = Complex64::new(x.re - y.im, x.im + y.re);
    let w = ln(z / sqrt(x * x + y * y));
    Complex64::new(w.im, -w.re)
}

pub(crate) fn asin(z: Complex64) -> Complex64 {
    let z = unsigned_zeros(z);
    // Below the cut past 1, and above the one past -1.
    if z.im == 0.0 && z.re.abs() > 1.0 {
        return complex(FRAC_PI_2, -z.re.abs().acosh()) * z.re.signum();
    }
    let (minus, plus) = (sqrt(1.0 - z), sqrt(1.0 + z));
    complex(
        z.re.atan2((minus * plus).re),
        (minus.conj() * plus).im.asinh(),
    )
}

pub(crate) fn acos(z: Complex64) -> Complex64 {
    let z = unsigned_zeros(z);
    if z.im == 0.0 && z.re.abs() > 1.0 {
        return FRAC_PI_2 - asin(z);
    }
    let (minus, plus) = (sqrt(1.0 - z), sqrt(1.0 + z));
    complex(
        2.0 * minus.re.atan2(plus.re),
        (plus.conj() * minus).im.asinh(),
    )
}

pub(crate) fn acosh(z: Complex64) -> Complex64 {
    let z = unsigned_zeros(z);
    let (minus, plus) = (sqrt(z - 1.0), sqrt(z + 1.0));
    complex(
        (minus.conj() * plus).re.asinh(),
        2.0 * minus.im.atan2(plus.re),
    )
}

pub(crate) fn asinh(z: Complex64) -> Complex64 {
    turned_back(asin(turned(z)))
}

pub(crate) fn atanh(z: Complex64) -> Complex64 {
    const LARGE: f64 = 1e100;
    let z = unsigned_zeros(z);
    if z.re < 0.0 {
        return -atanh(-z);
    }
    if z.im == 0.0 && z.re > 1.0 {
        return complex((2.0 / (z.re - 1.0)).ln_1p() / 2.0, -FRAC_PI_2);
    }
    let (x, y) = (z.re, z.im);
    if x.abs().max(y.abs()) > LARGE {
        return complex(inverse(z).re, FRAC_PI_2.copysign(y));
    }
    let to_pole = (1.0 - x) * (1.0 - x) + y * y;
    complex(
        (4.0 * x / to_pole).ln_1p() / 4.0,
        (2.0 * y).atan2((1.0 - x) * (1.0 + x) - y * y) / 2.0,
    )
}

pub(crate) fn atan(z: Complex64) -> Complex64 {
    turned_back(atanh(turned(z)))
}

pub(crate) fn tanh(z: Complex64) -> Complex64 {
    /// `tanh` of any real number past this rounds to 1.
    const FLAT: f64 = 20.0;
    if z.re.abs() > FLAT {
        let im = 4.0 * z.im.sin() * z.im.cos() * (-2.0 * z.re.abs()).exp();
        return complex(z.re.signum(), im);
    }
    let (tan, sinh) = (z.im.tan(), z.re.sinh());
    let beta = 1.0 + tan * tan;
    let below = 1.0 + beta * sinh * sinh;
    complex(beta * sinh.hypot(1.0) * sinh / below, tan / below)
}

pub(crate) fn tan(z: Complex64) -> Complex64 {
    turned_back(tanh(turned(z)))
}

/// `1/z` without overflow of `|z|**2` (Smith's formula).
pub(crate) fn inverse(z: Complex64) -> Complex64 {
    if z.re.abs() >= z.im.abs() {
        let ratio = z.im / z.re;
        let below = z.re + z.im * ratio;
        complex(1.0 / below, -ratio / below)
    } else {
        let ratio = z.re / z.im;
        let below = z.re * ratio + z.im;
        complex(ratio / below, -1.0 / below)
    }
}

pub(crate) fn powi(z: Complex64, exponent: i32) -> Complex64 {
    let power = z.powu(exponent.unsigned_abs());
    if exponent < 0 { inverse(power) } else { power }
}
