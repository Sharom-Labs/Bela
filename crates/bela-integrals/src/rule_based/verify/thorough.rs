//! The check where some values take too much work: every part of the real line
//! between the possible singular points and jumps must have a point that
//! agrees, for every choice of the parameters, and no point may leave a doubt.

use super::regions::{between, close_places, critical, simplest};
use super::value::{Evaluated, has_value as exists};
use super::{Check, Outcome, Point, Verdict, allowed, number, open_after};
use crate::expr::Expr;
use crate::hash::ExprMap;
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;

/// At least this many points must agree.
const AGREEING: usize = 8;
/// How many values may be asked for.
const EVALUATIONS: usize = 300;
/// With more critical expressions the regions take too long.
const CRITICAL: usize = 48;
/// The largest denominator of a point.
const DENOMINATOR: i64 = 10_000;

/// `agreed` are the points that agree so far, with the number of the choice, and
/// get the further ones;
/// `work` is what `evalf` may do for further ones.
pub(super) fn covered(
    check: &Check,
    choices: &mut [ExprMap<Expr>],
    agreed: &mut Vec<(usize, Point)>,
    work: u64,
) -> Outcome {
    let Check {
        c,
        f,
        x,
        derivative,
        primitive,
        ..
    } = *check;
    let mut list = critical(c, f, x);
    for e in critical(c, derivative, x) {
        if !list.contains(&e) {
            list.push(e);
        }
    }
    if list.len() > CRITICAL {
        return Outcome::Refused;
    }
    let mut evaluated = Evaluated::new(EVALUATIONS, work, check.precision);
    let places = close_places();
    for (choice, at) in choices.iter_mut().enumerate() {
        let parameters: Vec<(Expr, Expr)> = at
            .iter()
            .filter(|(s, _)| *s != x)
            .map(|(s, v)| (s.clone(), v.clone()))
            .collect();
        // Every parameter keeps its value, `x` runs over the real line.
        let regions = between(
            &places,
            |u| allowed(x, &(if u < 0.0 { -1 } else { 1 }, 0, 1)),
            |u| {
                bela_par::work::charge(list.len() / 8);
                let mut values = parameters.clone();
                match Number::float(u) {
                    Some(u) => values.push((x.clone(), c.number(u))),
                    None => return vec![None; list.len()],
                }
                list.iter()
                    .map(|e| crate::meijer::probe_float::value_at(e, &values, &mut |_| None))
                    .collect()
            },
        );
        for (low, high) in regions {
            let inside = |(n, i, d): Point| {
                let u = n as f64 / d as f64;
                i == 0 && low < u && u < high
            };
            // A point stands for its region only where the answer has a value.
            let has_value = |p: Point, at: &mut ExprMap<Expr>, evaluated: &mut Evaluated| {
                at.insert(x.clone(), number(c, p));
                exists(c, primitive, at, evaluated)
            };
            let mut there = agreed
                .iter()
                .filter(|(k, p)| *k == choice && inside(*p))
                .map(|(_, p)| *p);
            if there.any(|p| has_value(p, at, &mut evaluated)) {
                continue;
            }
            let mut found = false;
            for part in [0.5, 0.27, 0.81] {
                let (middle, around) = (low + part * (high - low), (high - low) / 10.0);
                let (n, d) = simplest(middle - around, middle + around);
                if d > DENOMINATOR {
                    // Too narrow for a point whose exact powers can be found.
                    return Outcome::Refused;
                }
                let p = (n, 0, d);
                match check.at(p, at, &mut evaluated) {
                    Verdict::Agrees => {
                        found = has_value(p, at, &mut evaluated);
                        agreed.push((choice, p));
                    }
                    Verdict::Differs => return Outcome::Refused,
                    Verdict::NoValue => return open_after(evaluated.imprecise),
                    Verdict::Expensive | Verdict::Skipped => continue,
                }
                if found {
                    break;
                }
            }
            if !found {
                return open_after(evaluated.imprecise);
            }
        }
    }
    if agreed.len() >= AGREEING {
        Outcome::Right
    } else {
        open_after(evaluated.imprecise)
    }
}
