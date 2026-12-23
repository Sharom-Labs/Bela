//! Hypergeometric functions in double precision, inside the disk where their
//! series converge quickly. `evalf` has the other values.
use num_complex::Complex64;

use crate::expr::{Expr, Func, Node};

/// Arguments up to this size, which need at most a few hundred terms.
const DISK: f64 = 0.8;
const TERMS: usize = 400;
/// The largest sum of the sizes of the terms relative to the result, so that
/// at least 11 digits are left.
const CANCELLATION: f64 = 1e3;

/// The outermost hypergeometric functions in `e`.
pub(super) fn hypergeometric(e: &Expr) -> Vec<Expr> {
    let mut found = vec![];
    let mut rest = vec![e.clone()];
    while let Some(n) = rest.pop() {
        match n.node() {
            Node::Func(Func::Hyper | Func::Appellf1, _) => {
                if !found.contains(&n) {
                    found.push(n);
                }
            }
            _ => rest.extend(n.args().iter().cloned()),
        }
    }
    found
}

/// The value of a hypergeometric function of numbers, `None` outside the disk
/// or when digits cancel.
pub(super) fn value(e: &Expr) -> Option<Complex64> {
    let number = |e: &Expr| crate::meijer::probe_float::value_at(e, &[], &mut |_| None);
    let numbers = |es: &[Expr]| es.iter().map(number).collect::<Option<Vec<_>>>();
    let Node::Func(f, args) = e.node() else {
        return None;
    };
    match f {
        Func::Hyper => {
            let (upper, lower, z) = crate::build::hyper_node::hyper_parts(args);
            let (upper, lower) = (numbers(&upper)?, numbers(&lower)?);
            (upper.len() <= lower.len() + 1)
                .then(|| hyper(&upper, &lower, number(z)?))
                .flatten()
        }
        Func::Appellf1 => match numbers(args)?[..] {
            [a, b1, b2, c, x, y] => appell(a, b1, b2, c, x, y),
            _ => None,
        },
        _ => None,
    }
}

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

fn accepted((total, size): (Complex64, f64)) -> Option<Complex64> {
    (size <= CANCELLATION * total.norm()).then_some(total)
}

fn hyper(upper: &[Complex64], lower: &[Complex64], z: Complex64) -> Option<Complex64> {
    if z.norm() > DISK {
        return None;
    }
    accepted(sum(1.0.into(), |k| {
        let up: Complex64 = upper.iter().map(|a| a + k).product();
        let low: Complex64 = lower.iter().map(|b| b + k).product();
        up / low / (k + 1.0) * z
    })?)
}

/// `F1(a; b1, b2; c; x, y)` as a series in `x` of series in `y`.
fn appell(
    a: Complex64,
    b1: Complex64,
    b2: Complex64,
    c: Complex64,
    x: Complex64,
    y: Complex64,
) -> Option<Complex64> {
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
            return accepted((total, size));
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

    fn near(a: Option<Complex64>, b: Complex64) {
        let a = a.unwrap();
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
                hyper(&[a, b + c], &[n(3.1, 0.0)], z).unwrap(),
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
