//! `_lambertw_approx_hybrid(z, k)`: mpmath's rough machine-precision
//! starting value for the Halley iteration, computed with Python `float`
//! and `complex` arithmetic.
//!
//! The starting value decides the low bits of the iterates, so the float
//! operations follow CPython 3.14's (as built for macOS by clang): mixed
//! `float`/`complex` arithmetic works on the parts, `complex * complex`
//! is the plain textbook product, complex division (Smith's method) and
//! the real part of `cmath.log` are compiled with fused multiply-adds, and
//! `complex ** 0.5` is `hypot`/`pow`/`atan2` with a joint sine-cosine.

use std::hint::black_box;

use super::super::ctx::{R, RND, value_err};
use super::super::value::V;
use crate::mpf::{Mpf, to_float};

/// A Python `float` or `complex`.
#[derive(Clone, Copy, Debug)]
enum F {
    R(f64),
    C(f64, f64),
}

use F::C;

impl F {
    fn parts(self) -> (f64, f64) {
        match self {
            F::R(x) => (x, 0.0),
            C(a, b) => (a, b),
        }
    }

    fn add(self, o: F) -> F {
        match (self, o) {
            (F::R(a), F::R(b)) => F::R(a + b),
            (F::R(a), C(c, d)) | (C(c, d), F::R(a)) => C(c + a, d),
            (C(a, b), C(c, d)) => C(a + c, b + d),
        }
    }

    fn sub(self, o: F) -> F {
        match (self, o) {
            (F::R(a), F::R(b)) => F::R(a - b),
            (C(a, b), F::R(c)) => C(a - c, b),
            (F::R(a), C(c, d)) => C(a - c, -d),
            (C(a, b), C(c, d)) => C(a - c, b - d),
        }
    }

    fn mul(self, o: F) -> F {
        match (self, o) {
            (F::R(a), F::R(b)) => F::R(a * b),
            (F::R(a), C(c, d)) | (C(c, d), F::R(a)) => C(a * c, a * d),
            (C(a, b), C(c, d)) => C(a * c - b * d, a * d + b * c),
        }
    }

    /// `x / y` (here always two floats or two complexes).
    fn div(self, o: F) -> R<F> {
        match (self, o) {
            (F::R(_), F::R(0.0)) => value_err("float division by zero"),
            (F::R(a), F::R(b)) => Ok(F::R(a / b)),
            _ => c_quot(self.parts(), o.parts()),
        }
    }

    /// `x ** 2`.
    fn sq(self) -> F {
        match self {
            F::R(x) => F::R(x.powf(black_box(2.0))),
            C(..) => self.mul(self),
        }
    }

    /// `x ** 0.5`.
    fn sqrt(self) -> F {
        match self {
            F::R(x) => F::R(x.powf(black_box(0.5))),
            C(a, b) => c_pow_half(a, b),
        }
    }

    fn to_v(self) -> V {
        match self {
            F::R(x) => V::f(x),
            C(a, b) => V::cf(a, b),
        }
    }
}

/// `_Py_c_quot`.
fn c_quot((ar, ai): (f64, f64), (br, bi): (f64, f64)) -> R<F> {
    if br.abs() >= bi.abs() {
        if br == 0.0 {
            return value_err("complex division by zero");
        }
        let ratio = bi / br;
        let denom = bi.mul_add(ratio, br);
        Ok(C(
            ai.mul_add(ratio, ar) / denom,
            (-ar).mul_add(ratio, ai) / denom,
        ))
    } else {
        let ratio = br / bi;
        let denom = br.mul_add(ratio, bi);
        Ok(C(
            ar.mul_add(ratio, ai) / denom,
            ai.mul_add(ratio, -ar) / denom,
        ))
    }
}

/// `cmath.log(z)` (CPython's `c_log`) for the moderate arguments that
/// occur here.
fn c_log(z: F) -> R<F> {
    let (re, im) = z.parts();
    let (ax, ay) = (re.abs(), im.abs());
    if ax == 0.0 && ay == 0.0 {
        return value_err("math domain error");
    }
    let h = ax.hypot(ay);
    let lr = if (0.71..=1.73).contains(&h) {
        let (am, an) = if ax > ay { (ax, ay) } else { (ay, ax) };
        (am - 1.0).mul_add(am + 1.0, an * an).ln_1p() / 2.0
    } else {
        h.ln()
    };
    Ok(C(lr, im.atan2(re)))
}

/// `sin(x), cos(x)` as clang computes the pair: one `__sincos_stret`
/// call on macOS.
#[cfg(target_os = "macos")]
fn sin_cos(x: f64) -> (f64, f64) {
    #[repr(C)]
    struct SinCos {
        s: f64,
        c: f64,
    }
    unsafe extern "C" {
        fn __sincos_stret(x: f64) -> SinCos;
    }
    // SAFETY: a pure libm function of one double.
    let r = unsafe { __sincos_stret(x) };
    (r.s, r.c)
}

#[cfg(not(target_os = "macos"))]
fn sin_cos(x: f64) -> (f64, f64) {
    x.sin_cos()
}

/// `complex ** 0.5` (`_Py_c_pow`).
fn c_pow_half(re: f64, im: f64) -> F {
    if re == 0.0 && im == 0.0 {
        return C(0.0, 0.0);
    }
    let len = re.hypot(im).powf(black_box(0.5));
    let (s, c) = sin_cos(im.atan2(re) * 0.5);
    C(len * c, len * s)
}

/// `math.log(x)`.
fn log(x: f64) -> R<f64> {
    if x > 0.0 {
        Ok(x.ln())
    } else {
        value_err("math domain error")
    }
}

const R0: f64 = -0.367879441171442;

/// `-1 + sign*2.33164398159712*(z-r)**0.5 - 1.81218788563936*(z-r)`.
fn near_branch(z: F, sign: f64) -> F {
    let d = z.sub(F::R(R0));
    F::R(-1.0)
        .add(F::R(sign * 2.33164398159712).mul(d.sqrt()))
        .sub(F::R(1.81218788563936).mul(d))
}

/// `L1 - L2 + L2/L1 + L2*(L2-2)/(2*L1**2)`.
fn asymptotic(l1: F, l2: F) -> R<F> {
    let a = l1.sub(l2).add(l2.div(l1)?);
    let b = l2.mul(l2.sub(F::R(2.0))).div(F::R(2.0).mul(l1.sq()))?;
    Ok(a.add(b))
}

/// `_lambertw_approx_hybrid(z, k)` for `k` in `{0, -1}`.
pub(super) fn approx_hybrid(z: &V, k: i64) -> R<V> {
    let (xm, ym) = match z {
        V::C((a, b)) => (a.clone(), b.clone()),
        _ => (z.mpf().unwrap(), Mpf::zero()),
    };
    let x = to_float(&xm, RND);
    let imag_sign: i64 = if ym.is_zero() {
        0
    } else if ym.sign == 1 {
        -1
    } else {
        1
    };
    let mut y = to_float(&ym, RND);
    if y == 0.0 {
        y = 0.0;
    }
    let w = if k == 0 {
        approx0(x, y, imag_sign)?
    } else {
        approx_m1(x, y, imag_sign)?
    };
    Ok(w.to_v())
}

#[allow(clippy::approx_constant)] // mpmath's literals
fn approx0(x: f64, y: f64, imag_sign: i64) -> R<F> {
    let z = C(x, y);
    let taylor = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        C(a.0, a.1).add(C(b.0, b.1).mul(z.sub(C(c.0, c.1))))
    };
    if -4.0 < y && y < 4.0 && -1.0 < x && x < 2.5 {
        if imag_sign != 0 {
            if y > 1.00 {
                return Ok(taylor((0.876, 0.645), (0.118, -0.174), (0.75, 2.5)));
            }
            if y > 0.25 {
                return Ok(taylor((0.505, 0.204), (0.375, -0.132), (0.75, 0.5)));
            }
            if y < -1.00 {
                return Ok(taylor((0.876, -0.645), (0.118, 0.174), (0.75, -2.5)));
            }
            if y < -0.25 {
                return Ok(taylor((0.505, -0.204), (0.375, 0.132), (0.75, -0.5)));
            }
        }
        if x < -0.5 {
            let (a, b) = if imag_sign >= 0 {
                (C(-0.318, 1.34), C(-0.697, -0.593))
            } else {
                (C(-0.318, -1.34), C(-0.697, 0.593))
            };
            return Ok(a.add(b.mul(z.add(F::R(1.0)))));
        }
        let z = if imag_sign == 0 && x > R0 { F::R(x) } else { z };
        if x < -0.2 {
            return Ok(near_branch(z, 1.0));
        }
        if x < 0.5 {
            return Ok(z);
        }
        return Ok(F::R(0.2).add(F::R(0.3).mul(z)));
    }
    if imag_sign == 0 && x > 0.0 {
        let l1 = log(x)?;
        return asymptotic(F::R(l1), F::R(log(l1)?));
    }
    let l1 = c_log(z)?;
    asymptotic(l1, c_log(l1)?)
}

fn approx_m1(x: f64, y: f64, imag_sign: i64) -> R<F> {
    let z = if imag_sign == 0 && R0 < x && x < 0.0 {
        F::R(x)
    } else {
        C(x, y)
    };
    if imag_sign >= 0 && y < 0.1 && -0.6 < x && x < -0.2 {
        return Ok(near_branch(z, -1.0));
    }
    if imag_sign == 0 && (-0.2..0.0).contains(&x) {
        let l1 = log(-x)?;
        return Ok(F::R(l1 - log(-l1)?));
    }
    let shift = if imag_sign == -1 && y == 0.0 && x < 0.0 {
        std::f64::consts::PI
    } else {
        std::f64::consts::TAU
    };
    let l1 = c_log(z)?.sub(C(0.0, shift));
    asymptotic(l1, c_log(l1)?)
}
