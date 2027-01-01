//! `hyper` with an upper parameter `s` repeated `j` times over as many lower
//! parameters `s + 1`, in double precision. With `a` for the other upper one,
//! `sum((a)_k/k!*z**k*(s/(s+k))**j)` is
//! `s**j/(j-1)! * integral(t**(s-1)*(-log(t))**(j-1)*(1-z*t)**(-a), t, 0, 1)`,
//! also continued to `re(s) <= 0` by taking the first terms of the series out
//! of the integral. The integral has the principal branch, cut along the reals
//! past 1 and from below there.
use num_complex::Complex64;

use super::euler::{coefficients, ln_1p};
use super::tanh_sinh::{Path, integrals};
use super::{ROUNDING, Value, beside_a_pole};

/// Digits may cancel up to this factor.
const CANCELLATION: f64 = 1e3;
/// The most terms of the series left out of the integral.
const TERMS: usize = 12;
/// The most repetitions.
const MOST: usize = 4;

/// The parameters `a` and `s`, where the parameters have this form.
fn parts(upper: &[Complex64], lower: &[Complex64]) -> Option<(Complex64, Complex64)> {
    let (c, more) = lower.split_first()?;
    if more.is_empty() || lower.len() > MOST || upper.len() != lower.len() + 1 {
        return None;
    }
    // The same number, rounded after different sums.
    let same = |p: Complex64, q: Complex64| (p - q).norm() <= 4.0 * f64::EPSILON * (1.0 + q.norm());
    let s = c - 1.0;
    let mut others = upper.iter().filter(|p| !same(**p, s));
    let a = others.next().copied().unwrap_or(s);
    (others.next().is_none() && more.iter().all(|q| same(*q, *c))).then_some((a, s))
}

pub(super) fn hyper(upper: &[Complex64], lower: &[Complex64], z: Complex64) -> Option<Value> {
    let (a, s) = parts(upper, lower)?;
    let j = lower.len();
    let finite = [a, s, z].iter().all(|z| z.is_finite());
    if !finite || z.norm() == 0.0 || s.re < 0.5 - TERMS as f64 {
        return None;
    }
    let path = Path::among(&[z])?;
    let terms = (0.15 - s.re).floor().max(-1.0) as i32 + 1;
    let terms = terms.unsigned_abs() as usize;
    // Where `t` is small, the further terms give the difference.
    let (near, more) = if terms > 2 { (0.5, 64) } else { (0.1, 24) };
    let near = near / z.norm();
    let series = coefficients(terms + more, a, 0.0.into(), z, 0.0.into());
    let power = i32::try_from(j).ok()?;
    let (mut head, mut head_size) = (Complex64::from(0.0), 0.0);
    for (k, g) in series[..terms].iter().enumerate() {
        let term = g * (s / (s + k as f64)).powi(power);
        head += term;
        head_size += term.norm();
    }
    let factorial: f64 = (1..j).map(|k| k as f64).product();
    let factor = s.powi(power) / factorial;
    // The powers of the logarithm need a longer way to 0.
    let decay = 0.7 * (s.re + terms as f64).min(1.0);
    let ([part], [part_size], change) = integrals(
        path,
        (decay, 1.0),
        |at| {
            let sum = |list: &[Complex64]| {
                let zero = Complex64::from(0.0);
                list.iter().rev().fold(zero, |v, g| v * at.t + g)
            };
            let weight = at.rest * (-at.ln_t).powi(power - 1);
            [if at.t.norm() < near {
                weight * ((s + terms as f64) * at.ln_t).exp() * sum(&series[terms..])
            } else {
                let full = (-a * ln_1p(-z * at.t)).exp();
                weight * (s * at.ln_t).exp() * (full - sum(&series[..terms]))
            }]
        },
        |[part]| head + part * factor,
    )?;
    let value = head + part * factor;
    let size = head_size + part_size * factor.norm();
    let exact = size <= CANCELLATION * value.norm();
    // The rounding of `1 - z` counts more the smaller that is.
    let beside_one = f64::EPSILON * (a.norm() + 2.0) * z.norm() / (1.0 - z).norm();
    (value.is_finite() && exact).then(|| Value {
        z: value,
        error: beside_one * size
            + change
            + j as f64 * beside_a_pole(lower[0]) * ROUNDING * (size + value.norm()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_repeated_parameter_is_taken() {
        let n = |x: f64| Complex64::from(x);
        let z = n(-3.0);
        assert!(hyper(&[n(0.4), n(1.5), n(1.5)], &[n(2.5), n(2.5)], z).is_some());
        assert!(hyper(&[n(1.5), n(0.4), n(1.5)], &[n(2.5), n(2.5)], z).is_some());
        assert!(hyper(&[n(1.5), n(1.5), n(1.5)], &[n(2.5), n(2.5)], z).is_some());
        assert_eq!(hyper(&[n(0.4), n(1.5), n(1.6)], &[n(2.5), n(2.5)], z), None);
        assert_eq!(hyper(&[n(0.4), n(1.5), n(1.5)], &[n(2.5), n(2.6)], z), None);
        assert_eq!(hyper(&[n(0.4), n(1.5)], &[n(2.5)], z), None);
        assert_eq!(
            hyper(&[n(0.4), n(1.5), n(1.5)], &[n(2.5), n(2.5)], n(1.0)),
            None
        );
    }
}
