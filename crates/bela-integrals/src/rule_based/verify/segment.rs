//! The difference of an antiderivative over a short segment against a
//! quadrature of the integrand, all in double precision. It needs no
//! derivative, whose terms may cancel or have further special functions.
use num_complex::Complex64;

use super::value::{ACCEPTED, Evaluated, value};
use super::{CLOSE, Check, Point, number};
use crate::expr::Expr;
use crate::hash::ExprMap;
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;

/// The lengths to try, next to the size of the starting point.
const LENGTHS: [f64; 3] = [0.05, 0.2, 0.6];
/// The same in the other direction, where a jump of the answer is close ahead.
const BACK: [f64; 2] = [-0.05, -0.2];
/// The relative difference that is taken for rounding.
const SAME: f64 = 10.0 * CLOSE;

/// The five-point rule of Gauss on `-1..1`: half of its nodes, with weights.
const GAUSS: [(f64, f64); 3] = [
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (0.906_179_845_938_664, 0.236_926_885_056_189_1),
];

/// Whether the difference over a segment from `p`, one way or the other, agrees.
/// No is no answer: the segment may cross a cut, or a value be missing.
pub(super) fn agrees(
    check: &Check,
    p: Point,
    at: &ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> bool {
    let before = (evaluated.cheaply, evaluated.expensive);
    evaluated.cheaply = true;
    let size = 0.2 + (p.0 as f64).hypot(p.1 as f64) / p.2 as f64;
    let found = LENGTHS
        .iter()
        .chain(&BACK)
        .any(|length| agree(check, p, length * size, &mut at.clone(), evaluated) == Some(true));
    (evaluated.cheaply, evaluated.expensive) = before;
    evaluated.accepted = ACCEPTED;
    found
}

/// Whether the differences over all segments from `p` whose integral is known
/// contradict it, two at least. A jump of the answer spoils only those that
/// reach it.
pub(super) fn disagrees(
    check: &Check,
    p: Point,
    at: &ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> bool {
    follows(check, p, at, evaluated) == Some(false)
}

/// Whether the values of the answer change by the integral from `p` on, `None`
/// where too few are known.
pub(super) fn follows(
    check: &Check,
    p: Point,
    at: &ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> Option<bool> {
    let size = 0.2 + (p.0 as f64).hypot(p.1 as f64) / p.2 as f64;
    let mut contradicted = 0;
    for length in LENGTHS {
        match agree(check, p, length * size, &mut at.clone(), evaluated) {
            Some(true) => {
                evaluated.accepted = ACCEPTED;
                return Some(true);
            }
            Some(false) => contradicted += 1,
            None => (),
        }
    }
    evaluated.accepted = ACCEPTED;
    (contradicted >= 2).then_some(false)
}

fn agree(
    check: &Check,
    p: Point,
    length: f64,
    at: &mut ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> Option<bool> {
    let Check {
        c, f, x, primitive, ..
    } = *check;
    let start = number(c, p);
    let mut there = |e: &Expr, u: f64, accepted: f64| -> Option<Complex64> {
        let u = c.number(Number::float(u * length)?);
        at.insert(x.clone(), c.add_(vec![start.clone(), u]));
        evaluated.accepted = accepted;
        value(c, e, at, evaluated)
    };
    // The answer first: where it has no cheap value there is no more to do.
    let ends = |there: &mut dyn FnMut(&Expr, f64, f64) -> Option<Complex64>, accepted| {
        Some((
            there(primitive, 0.0, accepted)?,
            there(primitive, 1.0, accepted)?,
        ))
    };
    let (mut from, mut to) = ends(&mut there, ACCEPTED)?;
    let kept = (to - from).norm() / from.norm().max(to.norm());
    if kept < 1.0 {
        // The errors of both, five times what is asked for, stay below half
        // of the difference taken for rounding.
        (from, to) = ends(&mut there, ACCEPTED.min(SAME * kept / 20.0))?;
    }
    let mut integral = |low: f64, high: f64| -> Option<Complex64> {
        let (middle, half) = (f64::midpoint(low, high), (high - low) / 2.0);
        let mut sum = Complex64::from(0.0);
        for (node, weight) in GAUSS {
            sum += there(f, middle + half * node, ACCEPTED)? * weight;
            if node != 0.0 {
                sum += there(f, middle - half * node, ACCEPTED)? * weight;
            }
        }
        Some(sum * half * length)
    };
    let mut whole = integral(0.0, 1.0)?;
    let mut settled = false;
    for parts in [2, 4, 8] {
        let step = 1.0 / f64::from(parts);
        let mut finer = Complex64::from(0.0);
        for k in 0..parts {
            finer += integral(f64::from(k) * step, f64::from(k + 1) * step)?;
        }
        settled = (whole - finer).norm() <= CLOSE * finer.norm();
        whole = finer;
        if settled {
            break;
        }
    }
    (settled && whole.norm() > 0.0).then(|| (to - from - whole).norm() <= SAME * whole.norm())
}

/// The integral of the integrand between two close real points.
pub(super) fn gauss(
    check: &Check,
    from: Point,
    to: Point,
    at: &mut ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> Option<Complex64> {
    let Check { c, f, x, .. } = *check;
    let real = |p: Point| p.0 as f64 / p.2 as f64;
    let (middle, half) = (
        f64::midpoint(real(from), real(to)),
        (real(to) - real(from)) / 2.0,
    );
    let mut sum = Complex64::from(0.0);
    for (node, weight) in GAUSS {
        for node in [node, -node] {
            at.insert(x.clone(), c.number(Number::float(middle + half * node)?));
            let weight = if node == 0.0 { weight / 2.0 } else { weight };
            sum += value(c, f, at, evaluated)? * weight;
        }
    }
    Some(sum * half)
}
