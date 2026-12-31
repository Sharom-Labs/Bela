//! The elliptic integrals in double precision, with `s = sin(phi)`:
//! `integral(s*R(s*t)/sqrt(1 - s**2*t**2), t, 0, 1)` for `-pi/2 <= re(phi) <=
//! pi/2` with `R(v)` one of `1/sqrt(1 - m*v**2)`, `sqrt(1 - m*v**2)`, and
//! `1/((1 - n*v**2)*sqrt(1 - m*v**2))`. On a straight path every root keeps
//! its principal branch. On a cut they are taken from below.
use num_complex::Complex64;

use super::tanh_sinh::{Path, integrals};
use super::{ROUNDING, Value};

/// Digits may cancel up to this factor.
const CANCELLATION: f64 = 1e3;
#[derive(Clone, Copy)]
enum Kind {
    First,
    Second,
    Third(Complex64),
}

pub(super) fn first(phi: Complex64, m: Complex64) -> Option<Value> {
    value(Kind::First, phi, m)
}

pub(super) fn second(phi: Complex64, m: Complex64) -> Option<Value> {
    value(Kind::Second, phi, m)
}

pub(super) fn third(n: Complex64, phi: Complex64, m: Complex64) -> Option<Value> {
    value(Kind::Third(n), phi, m)
}

fn value(kind: Kind, phi: Complex64, m: Complex64) -> Option<Value> {
    use std::f64::consts::{FRAC_PI_2, PI};
    let n = match kind {
        Kind::Third(n) => n,
        _ => Complex64::from(0.0),
    };
    if ![phi, m, n].iter().all(|z| z.is_finite()) {
        return None;
    }
    let turns = if phi.re.abs() <= FRAC_PI_2 {
        0.0
    } else {
        (phi.re / PI).round()
    };
    if turns.abs() > 1e3 {
        return None;
    }
    let inside = quarter(kind, phi - turns * PI, m, n)?;
    if turns == 0.0 {
        return Some(inside);
    }
    let quarter = quarter(kind, Complex64::from(FRAC_PI_2), m, n)?;
    let whole = 2.0 * turns * quarter.z;
    let sum = inside.z + whole;
    (whole.norm() <= CANCELLATION * sum.norm()).then(|| Value {
        z: sum,
        error: inside.error + 2.0 * turns.abs() * quarter.error + ROUNDING * whole.norm(),
    })
}

fn quarter(kind: Kind, phi: Complex64, m: Complex64, n: Complex64) -> Option<Value> {
    // The cosine of a double close to pi/2 is exact.
    // On the edge of the strip, the sine is real and past 1.
    let s = if phi.re.abs() == std::f64::consts::FRAC_PI_2 {
        Complex64::from(phi.im.cosh().copysign(phi.re))
    } else {
        phi.sin()
    };
    let s2 = s * s;
    let c2 = if s2.re > 1.0 {
        1.0 - s2
    } else {
        phi.cos() * phi.cos()
    };
    let (ms, ns) = (m * s2, n * s2);
    // `1 - z*t**2` is 0 at `t = 1/sqrt(z)`; at 1 the root may vanish.
    let mut singular = vec![ms.sqrt(), ns.sqrt()];
    if c2.norm() > 1e-9 {
        singular.push(s2.sqrt());
    } else if s2.re > 1.0 {
        return None;
    }
    // The sine is past 1 at `pi/2 - i*y` and at `pi/2 + i*y`; the way below
    // the singular points belongs to the first, the one above to the second.
    let above = s2.im == 0.0 && s2.re > 1.0 && phi.re * phi.im > 0.0;
    // There `evalf` passes the others on the line on another side.
    if above && [ms, ns].iter().any(|z| z.im == 0.0 && z.re >= 1.0) {
        return None;
    }
    let path = Path::beside(&singular, above)?;
    let ([sum], [size], change) = integrals(
        path,
        (1.0, 0.5),
        |at| {
            // `1 - t**2`, also close to 1.
            let short = at.rest * (1.0 + at.t);
            let early = at.t.norm() < 0.5;
            // `1 - z*t**2`, given `1 - z`, by the form that keeps the digits.
            let less = |z: Complex64, at_one: Complex64| {
                if early {
                    1.0 - z * at.t * at.t
                } else {
                    at_one + z * short
                }
            };
            let root = less(s2, c2).sqrt();
            let modulus = less(ms, 1.0 - ms).sqrt();
            let rest = match kind {
                Kind::First => 1.0 / modulus,
                Kind::Second => modulus,
                Kind::Third(_) => 1.0 / (modulus * less(ns, 1.0 - ns)),
            };
            [s * rest / root * at.t * at.rest]
        },
        |[sum]| *sum,
    )?;
    (size <= CANCELLATION * sum.norm()).then_some(Value {
        z: sum,
        error: change + ROUNDING * size,
    })
}
