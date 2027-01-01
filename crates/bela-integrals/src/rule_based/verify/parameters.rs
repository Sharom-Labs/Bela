//! The values of the parameters for the check of an antiderivative.
use super::Point;
use crate::assume::facts;
use crate::expr::Expr;

/// The size of parameter number `k` with a known sign: the directions can't
/// differ in signs, so they do in the order and in the ratios of the sizes.
fn signed_size(k: i64, direction: usize) -> Point {
    match (direction, k % 2 == 0) {
        (0, _) => (9 + 4 * k, 0, 7),
        (1, _) => (41, 0, 5 + 6 * k),
        (2, true) => (5 + 2 * k, 0, 11),
        (2, false) => (23 + 4 * k, 0, 5),
        (3, true) => (25 + 4 * k, 0, 6),
        (3, false) => (3 + 2 * k, 0, 13),
        _ => (29, 0, 8 + 3 * k),
    }
}

/// The value of parameter number `i`, or `None` when no value modelled here
/// agrees with its assumptions.
pub(super) fn parameter(s: &Expr, i: usize, direction: usize) -> Option<Point> {
    let known = facts(s);
    let k = i as i64;
    let positive = (9 + 4 * k, 0, 7);
    let negative = (-(8 + 5 * k), 0, 9);
    let integer = known.integer() == Some(true);
    if integer {
        let v = if (direction + i) % 2 == 0 {
            2 + k
        } else {
            // Of a sign that is known, these are in another order.
            -3 - (3 * k) % 5
        };
        let v = match (known.positive(), known.negative()) {
            (Some(true), _) => v.abs(),
            (_, Some(true)) => -v.abs(),
            _ if known.nonnegative() == Some(true) => v.abs(),
            _ if known.nonpositive() == Some(true) => -v.abs(),
            _ => v,
        };
        let parity_known = known.even().is_some() || known.odd().is_some();
        return (!parity_known && known.prime() != Some(true)).then_some((v, 0, 1));
    }
    if known.positive() == Some(true) || known.nonnegative() == Some(true) {
        return Some(signed_size(k, direction));
    }
    if known.negative() == Some(true) || known.nonpositive() == Some(true) {
        let (size, _, d) = signed_size(k, direction);
        return Some((-size, 0, d));
    }
    if known.imaginary() == Some(true) {
        return Some((0, 9 + 4 * k, 7));
    }
    if known.rational() == Some(false) || known.algebraic() == Some(false) {
        return None;
    }
    let real = known.real() == Some(true);
    Some(match direction {
        0 => positive,
        1 => negative,
        2 if i % 2 == 0 => positive,
        2 => negative,
        3 if i % 2 == 0 => negative,
        3 => positive,
        _ if real => positive,
        _ if i % 2 == 0 => (6 + 2 * k, 5 + k, 7),
        _ => (-(5 + k), 7 + 2 * k, 9),
    })
}

/// The value of parameter number `i` where it is part of an exponent: with the
/// same sign, but small, for large powers overflow and cancel. `None` where
/// its assumptions ask for something else.
pub(super) fn as_exponent(s: &Expr, i: usize, direction: usize) -> Option<Point> {
    if facts(s).integer() == Some(true) {
        return None;
    }
    let k = i as i64;
    let (re, im, d) = parameter(s, i, direction)?;
    match (im, re > 0) {
        (0, true) => Some((3 + 4 * k, 0, 17)),
        (0, false) => Some((-(7 + 5 * k), 0, 23)),
        _ => Some((re, im, 3 * d)),
    }
}

/// About the value of `p`, with the same signs and a prime denominator that no
/// other choice has. It is the same one for every parameter, and small: a sum or
/// a product of exponents must not ask for exact powers with millions of digits.
pub(super) fn chosen_again((re, im, d): Point) -> Point {
    const PRIME: i64 = 101;
    if d == 1 {
        return (re, im, d);
    }
    let near = |n: i64| {
        let k = n * PRIME / d;
        // Not an integer.
        if k % PRIME == 0 { k + n.signum() } else { k }
    };
    (near(re), near(im), PRIME)
}
