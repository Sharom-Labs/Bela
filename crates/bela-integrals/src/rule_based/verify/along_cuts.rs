//! Values of an answer where an argument of a special function runs along a
//! cut. The formula for the derivative isn't the derivative of the values
//! there: it may be that on the other side of the cut, with the other sign. So
//! the answer is right only if its values differ by the integral between them.
use super::super::doubles;
use super::segment::gauss;
use super::value::{Evaluated, value};
use super::{Check, Point, allowed, number};
use crate::expr::Expr;
use crate::hash::ExprMap;
#[allow(unused_imports)]
use crate::prelude::*;
use num_complex::Complex64;

/// The points `(2*k + 1)/14` to look for cuts, for `k` in this range.
const PLACES: std::ops::Range<i64> = -51..41;
const DENOMINATOR: i64 = 14;
/// How many segments are compared where the same functions are on a cut.
const SEGMENTS: usize = 3;
/// How many values `evalf` may find for one choice of the parameters.
const EVALUATIONS: usize = 100;
/// The error of a difference next to the two values, and next to the integral.
const CLOSE: (f64, f64) = (1e-6, 1e-3);
/// How much of a contradiction the integral over the two halves may differ.
const SETTLED: f64 = 0.01;
/// The parts of a segment that must all differ: a singular point inside of it
/// spoils the integral only in one of them.
const PARTS: i64 = 3;

/// Whether the values of the answer change by the integral wherever a function
/// is on a cut along the real line, as far as `work` is enough for the values;
/// `to_end` if it has to be enough.
pub(super) fn values_follow_the_integral(
    check: &Check,
    choices: &mut [ExprMap<Expr>],
    work: u64,
    to_end: bool,
) -> bool {
    let Check {
        c, x, primitive, ..
    } = *check;
    let special: Vec<Expr> = doubles::functions(primitive)
        .into_iter()
        .filter(|h| crate::has(h, x))
        .collect();
    if special.is_empty() {
        return true;
    }
    let work = work / choices.len().max(1) as u64;
    for at in choices {
        let mut evaluated = Evaluated::new(EVALUATIONS, work, check.precision);
        // Neighboring points with the same functions on a cut.
        let mut runs: Vec<(Vec<bool>, Vec<i64>)> = vec![];
        for k in PLACES {
            let p = (2 * k + 1, 0, DENOMINATOR);
            if !allowed(x, &p) {
                continue;
            }
            at.insert(x.clone(), number(c, p));
            let there: Vec<(Expr, Expr)> = at.iter().map(|(s, v)| (s.clone(), v.clone())).collect();
            let cuts: Vec<bool> = special
                .iter()
                .map(|h| doubles::on_a_cut(h, &there))
                .collect();
            match runs.last_mut() {
                Some((known, places)) if *known == cuts => places.push(k),
                _ => runs.push((cuts, vec![k])),
            }
        }
        for (cuts, places) in runs {
            let segments = places.len() - 1;
            if segments == 0 || !cuts.contains(&true) {
                continue;
            }
            let compared = SEGMENTS.min(segments);
            for i in 0..compared {
                let k = places[(2 * i + 1) * segments / (2 * compared)];
                if differs(check, k, at, &mut evaluated) || to_end && evaluated.used_up() {
                    return false;
                }
            }
        }
    }
    true
}

/// Whether the values of the answer differ by something else than the integral
/// between them in every part of the segment that starts at the place `k`.
/// Where a value is missing they aren't known to.
fn differs(check: &Check, k: i64, at: &mut ExprMap<Expr>, evaluated: &mut Evaluated) -> bool {
    let Check {
        c, f, x, primitive, ..
    } = *check;
    let point = |i: i64| -> Point { ((2 * k + 1) * PARTS + 2 * i, 0, DENOMINATOR * PARTS) };
    let end = |p: Point, at: &mut ExprMap<Expr>, evaluated: &mut Evaluated| {
        at.insert(x.clone(), number(c, p));
        evaluated.cheaply = true;
        let real = value(c, f, at, evaluated).is_some_and(super::is_real);
        evaluated.cheaply = false;
        if real {
            value(c, primitive, at, evaluated)
        } else {
            None
        }
    };
    let Some(mut before) = end(point(0), at, evaluated) else {
        return false;
    };
    for i in 1..=PARTS {
        let Some(here) = end(point(i), at, evaluated) else {
            return false;
        };
        evaluated.cheaply = true;
        let Some(between) = gauss(check, point(i - 1), point(i), at, evaluated) else {
            return false;
        };
        let error = (here - before - between).norm();
        let size = here.norm().max(before.norm());
        if error <= CLOSE.0 * size || error <= CLOSE.1 * between.norm() {
            return false;
        }
        // Next to a pole the nodes are too few, and the integral isn't known.
        let middle = ((2 * k + 1) * PARTS + 2 * i - 1, 0, DENOMINATOR * PARTS);
        let mut finer = Complex64::from(0.0);
        for (from, to) in [(point(i - 1), middle), (middle, point(i))] {
            let Some(half) = gauss(check, from, to, at, evaluated) else {
                return false;
            };
            finer += half;
        }
        if (finer - between).norm() > error * SETTLED {
            return false;
        }
        before = here;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values of `I*elliptic_f(asin(x), 1/4)` for `1 < x < 2`, where both
    /// roots of its derivative are on their cuts.
    #[test]
    fn a_difference_of_the_other_sign_on_a_cut_is_found() {
        let c = crate::expr::Context::new();
        crate::test_support::install_subsystems();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let (x, primitive) = (c.symbol("x"), parse("I*elliptic_f(asin(x), 1/4)"));
        let derivative = c.diff1(&primitive, &x).unwrap();
        for (f, right) in [(derivative.clone(), true), (c.neg_(&derivative), false)] {
            let check = Check {
                c: &c,
                f: &f,
                x: &x,
                derivative: &derivative,
                primitive: &primitive,
                least: 0.0,
                precision: 256,
            };
            let mut choices = [ExprMap::default()];
            let found = values_follow_the_integral(&check, &mut choices, 1_000_000, true);
            assert_eq!(found, right);
        }
    }
}
