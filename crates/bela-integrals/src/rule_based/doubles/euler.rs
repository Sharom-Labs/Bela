//! `2F1` and `F1` in double precision by Euler's integral, with `g(t)` for
//! `(1-x*t)**(-b1)*(1-y*t)**(-b2)` and `T(t) = g0 + g1*t + ...` for the first
//! `k` terms of its series:
//! `F1(a; b1, b2; c; x, y) = g0 + g1*a/c + g2*a*(a+1)/(c*(c+1)) + ... +
//!     1/B(a, c-a) * integral(t**(a-1)*(1-t)**(c-a-1)*(g(t) - T(t)), t, 0, 1)`,
//! which converges for `-k < re(a) < re(c)`, whatever the sizes of `x` and
//! `y`: the principal branch, cut along the reals past 1 and from below there.
use num_complex::Complex64;

use super::tanh_sinh::{Path, integrals};
use super::{ROUNDING, Value, beside_a_pole};

/// Digits may cancel up to this factor.
const CANCELLATION: f64 = 1e3;
/// The most terms of the series left out of the integral.
const TERMS: usize = 12;

/// `log(1 + z)`, also for small `z`.
pub(super) fn ln_1p(z: Complex64) -> Complex64 {
    if z.norm() > 0.01 {
        return (1.0 + z).ln();
    }
    // The first terms left out are below 1e-18.
    (1..9)
        .rev()
        .fold(Complex64::from(0.0), |s, k| z * (1.0 / f64::from(k) - s))
}

/// The first `count` coefficients of the series of `(1-x*t)**(-b1)*(1-y*t)**(-b2)`.
pub(super) fn coefficients(
    count: usize,
    b1: Complex64,
    b2: Complex64,
    x: Complex64,
    y: Complex64,
) -> Vec<Complex64> {
    let binomial = |b: Complex64, x: Complex64| {
        let mut term = Complex64::from(1.0);
        let mut list = vec![term];
        for j in 1..count {
            let j = j as f64;
            term *= (b + j - 1.0) / j * x;
            list.push(term);
        }
        list
    };
    let (u, v) = (binomial(b1, x), binomial(b2, y));
    (0..u.len())
        .map(|n| (0..=n).map(|j| u[j] * v[n - j]).sum())
        .collect()
}

/// `F1(a; b1, b2; c; x, y)`, `None` where the integral diverges, on a cut, or
/// when it isn't exact enough.
pub(super) fn appell(
    a: Complex64,
    b1: Complex64,
    b2: Complex64,
    c: Complex64,
    x: Complex64,
    y: Complex64,
) -> Option<Value> {
    let s = c - a;
    let finite = [a, b1, b2, c, x, y].iter().all(|z| z.is_finite());
    if !finite || a.re < 0.5 - TERMS as f64 || s.re <= 0.02 {
        return None;
    }
    let path = Path::among(&[x, y])?;
    // Without them the integrand falls fast enough at 0. No more than needed:
    // they are large next to a small value.
    let terms = (0.15 - a.re).floor().max(-1.0) as i32 + 1;
    let terms = terms.unsigned_abs() as usize;
    // Where `t` is small, the further terms give the difference. With many
    // terms gone it is small for longer.
    let (near, more) = if terms > 2 { (0.5, 64) } else { (0.1, 24) };
    let near = near / x.norm().max(y.norm());
    let series = coefficients(terms + more, b1, b2, x, y);
    let mut head = Complex64::from(0.0);
    let mut head_size = 0.0;
    // `a*(a+1)*.../(c*(c+1)*...)`, at the end that of all the terms.
    let mut ratio = Complex64::from(1.0);
    for (j, g) in series[..terms].iter().enumerate() {
        head += g * ratio;
        head_size += (g * ratio).norm();
        ratio *= (a + j as f64) / (c + j as f64);
    }
    let ([part, beta], [part_size, beta_size], change) = integrals(
        path,
        ((a.re + terms as f64).min(1.0), s.re.min(1.0)),
        |at| {
            let weight = (a * at.ln_t + s * at.ln_rest).exp();
            let shifted = ((a + terms as f64) * at.ln_t + s * at.ln_rest).exp();
            let sum = |list: &[Complex64]| {
                let zero = Complex64::from(0.0);
                list.iter().rev().fold(zero, |v, g| v * at.t + g)
            };
            let difference = if at.t.norm() < near {
                shifted * sum(&series[terms..])
            } else {
                let power = -b1 * ln_1p(-x * at.t) - b2 * ln_1p(-y * at.t);
                weight * (power.exp() - sum(&series[..terms]))
            };
            [difference, shifted]
        },
        |[part, beta]| head + part * ratio / beta,
    )?;
    let value = head + part * ratio / beta;
    let size = head_size + part_size * ratio.norm() / beta.norm();
    let exact = beta_size <= CANCELLATION * beta.norm() && size <= CANCELLATION * value.norm();
    // The rounding of `1 - x` counts more the smaller that is.
    let beside_one = |z: Complex64, b: Complex64| {
        f64::EPSILON * (b.norm() + s.norm() + 1.0) * z.norm() / (1.0 - z).norm()
    };
    let singular = beside_one(x, b1) + beside_one(y, b2);
    (value.is_finite() && exact).then(|| Value {
        z: value,
        error: singular * size
            + change
            + beside_a_pole(c) * ROUNDING * (size + value.norm() * beta_size / beta.norm()),
    })
}

/// `2F1(a, b; c; z)`: `F1` with one of the arguments left out.
pub(super) fn hyper(a: Complex64, b: Complex64, c: Complex64, z: Complex64) -> Option<Value> {
    let zero = Complex64::from(0.0);
    appell(b, a, zero, c, z, zero).or_else(|| appell(a, b, zero, c, z, zero))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Option<Value>, b: Complex64) {
        let a = a.unwrap().z;
        assert!((a - b).norm() <= 1e-11 * b.norm(), "{a} {b}");
    }

    /// Closed forms on every side of the cut, inside the disk of the series
    /// and far outside, also with a divergent integral continued in `a`.
    #[test]
    fn the_integral_agrees_with_closed_forms() {
        let n = |re, im| Complex64::new(re, im);
        let one = n(1.0, 0.0);
        for z in [
            n(0.3, 0.0),
            n(-0.7, 0.0),
            n(-41.0, 0.0),
            n(3.0, 2.0),
            n(3.0, -2.0),
            n(-9.0, 5.0),
        ] {
            near(hyper(one, one, 2.0 * one, z), -(1.0 - z).ln() / z);
            for (p, q) in [(0.4, 0.3), (1.7, -5.8), (-2.5, 0.5)] {
                let (p, q) = (n(p, 0.1), n(q, 0.0));
                // F1(a; p, q; p+q; x, y) = (1-y)**(-a)*2F1(a, p; p+q; (x-y)/(1-y))
                let (a, w) = (n(0.45, 0.0), z / 3.0);
                if (p + q - a).re > 0.1 {
                    let inner = hyper(p, a, p + q, (z - w) / (1.0 - w)).unwrap().z;
                    near(appell(a, p, q, p + q, z, w), (1.0 - w).powc(-a) * inner);
                }
                // The derivative of z**a*F1(a; p, q; a+1; z, k*z)/a is
                // z**(a-1)*(1-z)**(-p)*(1-k*z)**(-q).
                for a in [n(0.21, 0.0), n(-0.24, 0.0), n(1.6, 0.7)] {
                    let f = |z: Complex64| appell(a, p, q, a + 1.0, z, z / 3.0).unwrap().z;
                    let h = 1e-3 * z.norm();
                    let slope = (8.0 * (f(z + h) - f(z - h)) - (f(z + 2.0 * h) - f(z - 2.0 * h)))
                        / (12.0 * h);
                    let wanted = a * ((1.0 - z).powc(-p) * (1.0 - z / 3.0).powc(-q) - f(z)) / z;
                    assert!(
                        (slope - wanted).norm() < 1e-6 * (wanted.norm() + f(z).norm() / z.norm()),
                        "{a} {p} {q} {z}: {slope} {wanted}"
                    );
                }
            }
        }
    }

    #[test]
    fn no_value_at_a_singular_point_or_for_a_divergent_integral() {
        let one = Complex64::from(1.0);
        assert_eq!(hyper(one, one, 2.0 * one, one), None);
        assert_eq!(hyper(3.0 * one, 2.0 * one, one, 0.5 * one), None);
    }
}
