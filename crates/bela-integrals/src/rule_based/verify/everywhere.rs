//! Points in the parts of the real line between the singular points and the
//! branch points of an integrand where the fixed points of the check are not,
//! and beyond the outermost ones: an answer may be wrong, or have no value, in
//! one of them only.

use super::regions::{between, critical, simplest, wide_places};
use super::value::Evaluated;
use super::{Check, Point, Verdict, allowed, number};
use crate::expr::{Expr, Func, Node};
use crate::hash::ExprMap;
use crate::meijer::probe_float::Along;
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;

/// How many values may be asked for.
const EVALUATIONS: usize = 60;
/// With more critical expressions the regions take too long to find.
const CRITICAL: usize = 24;
/// How many regions get a point for one choice of the parameters: there is no
/// end of them for a periodic integrand.
const REGIONS: usize = 12;
/// Where a part of the integrand is larger than this, or as small, the answer may
/// have no value only because it overflows.
const LARGEST: f64 = 1e60;
/// The largest denominator of a point.
const DENOMINATOR: i64 = 1000;

/// Whether `e` may have zeros without end along the real line.
fn is_periodic(e: &Expr, x: &Expr) -> bool {
    super::super::super::has_node(e, |n| {
        matches!(n.node(), Node::Func(Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc, a)
            if crate::has(&a[0], x))
    })
}

/// Whether no point in a region without one of the points that `agreed` shows
/// that the answer is wrong, or that it has no value where the integrand has
/// one. What takes more than `work` shows nothing.
pub(super) fn nothing_speaks_against(
    check: &Check,
    choices: &mut [ExprMap<Expr>],
    agreed: &[(usize, Point)],
    work: u64,
) -> bool {
    let Check { c, f, x, .. } = *check;
    let list = critical(c, f, x);
    // Zero is between the points of the check.
    if list.iter().all(|e| e == x) || list.len() > CRITICAL {
        return true;
    }
    let places = wide_places(!list.iter().any(|e| is_periodic(e, x)));
    let (first, last) = (places[0], places[places.len() - 1]);
    let work = work / choices.len() as u64;
    for (choice, at) in choices.iter_mut().enumerate() {
        let parameters: Vec<(Expr, Expr)> = at
            .iter()
            .filter(|(s, _)| *s != x)
            .map(|(s, v)| (s.clone(), v.clone()))
            .collect();
        let values_at = |u: f64| {
            let mut values = parameters.clone();
            match Number::float(u) {
                Some(u) => values.push((x.clone(), c.number(u))),
                None => return vec![None; list.len()],
            }
            list.iter()
                .map(|e| crate::meijer::probe_float::value_at(e, &values, &mut |_| None))
                .collect::<Vec<_>>()
        };
        let mut lines: Vec<Option<Along>> =
            list.iter().map(|e| Along::new(e, x, &parameters)).collect();
        let regions = between(
            &places,
            |u| allowed(x, &(if u < 0.0 { -1 } else { 1 }, 0, 1)),
            list.len(),
            |k, u| lines[k].as_mut()?.at(u),
        );
        let mut evaluated = Evaluated::new(EVALUATIONS, work, check.precision);
        let without_a_point = regions.into_iter().filter(|(low, high)| {
            !agreed.iter().any(|(k, (n, im, d))| {
                let u = *n as f64 / *d as f64;
                *k == choice && *im == 0 && *low < u && u < *high
            })
        });
        for (mut low, mut high) in without_a_point.take(REGIONS) {
            // Not far beyond the outermost one, where powers overflow.
            if high == last {
                high = high.min(2.0 * low.abs() + 2.0);
            }
            if low == first {
                low = low.max(-2.0 * high.abs() - 2.0);
            }
            let mut without = 0;
            for part in [0.5, 0.27] {
                let (middle, around) = (low + part * (high - low), (high - low) / 10.0);
                let (n, d) = simplest(middle - around, middle + around);
                if d > DENOMINATOR {
                    break;
                }
                let moderate = |z: &Option<num_complex::Complex64>| {
                    z.is_some_and(|z| z.norm() < LARGEST && z.norm() > 1.0 / LARGEST)
                };
                if !values_at(n as f64 / d as f64).iter().all(moderate) {
                    continue;
                }
                at.insert(x.clone(), number(c, (n, 0, d)));
                evaluated.imprecise = false;
                match check.at((n, 0, d), at, &mut evaluated) {
                    Verdict::Agrees => break,
                    Verdict::Differs => return false,
                    // A value with too few digits is one.
                    Verdict::NoValue if !evaluated.imprecise => without += 1,
                    Verdict::NoValue | Verdict::Expensive | Verdict::Skipped => (),
                }
            }
            if without == 2 {
                return false;
            }
        }
    }
    true
}
