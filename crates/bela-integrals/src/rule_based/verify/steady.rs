//! Whether an answer keeps to one branch along the real line. Where an
//! argument is real only after its imaginary parts cancel, rounding decides on
//! which side of a cut it is, and the values jump by a constant from one point
//! to the next. The derivative doesn't show it, but a difference of two values
//! is wrong.
use num_complex::Complex64;

use super::segment::gauss;
use super::value::{Evaluated, value};
use super::{Check, Point, allowed, number};
use crate::expr::{Expr, Func, Node};
use crate::hash::ExprMap;
#[allow(unused_imports)]
use crate::prelude::*;

/// Where the points begin, away from those of the check.
const PLACES: [Point; 3] = [(31, 0, 100), (-31, 0, 100), (17, 0, 9)];
/// How many points there are at a place, and the distance of two.
const POINTS: i64 = 7;
const STEP: (i64, i64) = (1, 2000);
/// How many values `evalf` may find for one choice of the parameters.
const EVALUATIONS: usize = 200;
/// Into how many parts a segment is divided where the values differ.
const PARTS: i64 = 8;
/// A jump is larger than this next to the values.
const JUMP: f64 = 1e-6;

/// Whether `e` has an incomplete elliptic integral. It has no value where it
/// can't be found out on which side of a cut the amplitude is.
fn has_incomplete_elliptic(e: &Expr) -> bool {
    super::super::super::has_node(e, |n| match n.node() {
        Node::Func(Func::EllipticF, _) => true,
        Node::Func(Func::EllipticE, args) => args.len() == 2,
        Node::Func(Func::EllipticPi, args) => args.len() == 3,
        _ => false,
    })
}

/// The integral over a short segment in [`PARTS`].
fn in_parts(
    check: &Check,
    (from, to): (Point, Point),
    at: &mut ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> Option<Complex64> {
    let point = |k: i64| (from.0 * (PARTS - k) + to.0 * k, 0, from.2 * PARTS);
    let mut sum = Complex64::from(0.0);
    for k in 0..PARTS {
        sum += gauss(check, point(k), point(k + 1), at, evaluated)?;
    }
    Some(sum)
}

/// Whether no two close values of the answer differ by something else than the
/// integral between them, for any of the `choices` of real parameters. A choice
/// where the side of a cut stays open and nothing can be compared is one doubt
/// too many for an answer that is already `doubtful`.
pub(super) fn keeps_to_one_branch(
    check: &Check,
    choices: &mut [ExprMap<Expr>],
    work: u64,
    doubtful: bool,
) -> bool {
    let Check {
        c, f, x, primitive, ..
    } = *check;
    let elliptic = has_incomplete_elliptic(primitive);
    for at in choices {
        let mut evaluated = Evaluated::new(EVALUATIONS, work, check.precision);
        let (mut undecided, mut compared) = (false, false);
        for place in PLACES.iter().filter(|p| allowed(x, p)) {
            at.insert(x.clone(), number(c, *place));
            evaluated.cheaply = true;
            // The bound on the error decides every side here, or there is
            // nothing to compare with.
            let decided = value(c, primitive, at, &mut evaluated).is_some();
            let real = value(c, f, at, &mut evaluated).is_some_and(super::is_real);
            if decided || !real {
                continue;
            }
            undecided = true;
            let mut before: Option<(Point, Complex64)> = None;
            for k in 0..POINTS {
                let d = place.2 * STEP.1;
                let p = (place.0 * STEP.1 + k * STEP.0 * place.2, 0, d);
                at.insert(x.clone(), number(c, p));
                evaluated.cheaply = false;
                evaluated.expensive = false;
                let here = value(c, primitive, at, &mut evaluated);
                let Some(here) = here else {
                    if elliptic && !evaluated.expensive {
                        // The side of a cut is open.
                        return false;
                    }
                    break;
                };
                if let Some((q, there)) = before {
                    evaluated.cheaply = true;
                    let between = gauss(check, q, p, at, &mut evaluated);
                    let size = here.norm().max(there.norm());
                    if let Some(between) = between {
                        if (here - there - between).norm() > JUMP * size {
                            // Next to a pole the quadrature needs finer parts.
                            let Some(between) = in_parts(check, (q, p), at, &mut evaluated) else {
                                return false;
                            };
                            if (here - there - between).norm() > JUMP * size {
                                return false;
                            }
                        }
                        compared = true;
                    }
                }
                before = Some((p, here));
            }
        }
        if doubtful && undecided && !compared {
            return false;
        }
    }
    true
}
