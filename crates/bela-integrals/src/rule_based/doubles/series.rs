//! Hypergeometric functions in double precision by their series, inside the
//! disk where it converges quickly.
use num_complex::Complex64;

use super::{ROUNDING, Value, beside_a_pole};

/// Arguments up to this size, which need at most a few hundred terms.
const DISK: f64 = 0.8;
const TERMS: usize = 400;
/// The largest sum of the sizes of the terms relative to the result, so that
/// at least 11 digits are left.
const CANCELLATION: f64 = 1e3;

/// The sum of a series from its first term and the ratios of the next terms.
fn sum(first: Complex64, ratio: impl Fn(f64) -> Complex64) -> Option<(Complex64, f64)> {
    let (mut term, mut total, mut size) = (first, first, first.norm());
    let mut small = 0;
    for k in 0..TERMS {
        let r = ratio(k as f64);
        term *= r;
        total += term;
        size += term.norm();
        if !size.is_finite() {
            return None;
        }
        // The terms fall from here on, at least as fast as a geometric series.
        small = if term.norm() <= 1e-17 * size && r.norm() < 0.9 {
            small + 1
        } else {
            0
        };
        if small == 3 || term.norm() == 0.0 {
            bela_par::work::charge(1 + k / 16);
            return Some((total, size));
        }
    }
    None
}

fn accepted((total, size): (Complex64, f64), lower: &[Complex64]) -> Option<Value> {
    let lost: f64 = 1.0 + lower.iter().map(|b| beside_a_pole(*b)).sum::<f64>();
    (size <= CANCELLATION * total.norm()).then_some(Value {
        z: total,
        error: lost * ROUNDING * size,
    })
}

pub(super) fn hyper(upper: &[Complex64], lower: &[Complex64], z: Complex64) -> Option<Value> {
    if z.norm() > DISK {
        return None;
    }
    let found = sum(1.0.into(), |k| {
        let up: Complex64 = upper.iter().map(|a| a + k).product();
        let low: Complex64 = lower.iter().map(|b| b + k).product();
        up / low / (k + 1.0) * z
    })?;
    accepted(found, lower)
}

/// `F1(a; b1, b2; c; x, y)` as a series in `x` of series in `y`.
pub(super) fn appell(
    a: Complex64,
    b1: Complex64,
    b2: Complex64,
    c: Complex64,
    x: Complex64,
    y: Complex64,
) -> Option<Value> {
    if x.norm() > DISK || y.norm() > DISK {
        return None;
    }
    let (mut outer, mut total, mut size) = (Complex64::from(1.0), Complex64::from(0.0), 0.0);
    let mut small = 0;
    for m in 0..TERMS {
        let m = m as f64;
        let (row, row_size) = sum(outer, |n| {
            (a + m + n) * (b2 + n) / ((c + m + n) * (n + 1.0)) * y
        })?;
        total += row;
        size += row_size;
        let ratio = (a + m) * (b1 + m) / ((c + m) * (m + 1.0)) * x;
        small = if row_size <= 1e-17 * size && ratio.norm() < 0.9 {
            small + 1
        } else {
            0
        };
        outer *= ratio;
        if small == 3 || outer.norm() == 0.0 {
            return accepted((total, size), &[c]);
        }
        if !size.is_finite() {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Option<Value>, b: Complex64) {
        let a = a.unwrap().z;
        assert!((a - b).norm() <= 1e-12 * b.norm(), "{a} {b}");
    }

    /// `2F1(a, b; b; z) = (1 - z)**(-a)`, and `F1` with `y = x` is `2F1` with
    /// the sum of its two parameters.
    #[test]
    fn the_series_agree_with_closed_forms() {
        let n = |re, im| Complex64::new(re, im);
        for z in [n(0.3, 0.0), n(-0.7, 0.0), n(0.1, 0.6), n(0.0, 0.0)] {
            let (a, b, c) = (n(0.4, 0.2), n(1.7, -0.5), n(2.3, 0.0));
            near(hyper(&[a, b], &[b], z), (1.0 - z).powc(-a));
            near(hyper(&[], &[], z), z.exp());
            near(
                appell(a, b, c, n(3.1, 0.0), z, z),
                hyper(&[a, b + c], &[n(3.1, 0.0)], z).unwrap().z,
            );
            near(
                appell(c, a, b, c, z, z / 2.0),
                (1.0 - z).powc(-a) * (1.0 - z / 2.0).powc(-b),
            );
        }
    }

    #[test]
    fn no_value_outside_the_disk_or_at_a_pole() {
        let one = Complex64::from(1.0);
        assert_eq!(hyper(&[one, one], &[one * 2.0], one * 1.5), None);
        assert_eq!(hyper(&[one, one], &[-one], one * 0.5), None);
    }
}
