//! Bounded, certified checks on the original trees, on the real branch only.
use std::{cmp::Ordering, collections::BTreeSet};

use num_rational::BigRational;
use bela_ball::{ComplexBall, Error, Precision};
use bela_ball_eval::{Ball, Dyadic, Failure, Int, evaluate_at_point};
use bela_core::{Compound, Expr, Func, Node, Number, Special, assume};

use crate::{Point, PointPredicate, Verdict};

pub(crate) const SEED: u64 = 157_771_312;
const SAMPLES: usize = 3;
const MAX_SYMBOLS: usize = 12;

pub(crate) struct Fragment {
    pub(crate) symbols: BTreeSet<Expr>,
    pub(crate) inexact: bool,
}

pub(crate) fn inspect(roots: &[&Expr]) -> Result<Fragment, &'static str> {
    let mut fragment = Fragment {
        symbols: BTreeSet::new(),
        inexact: false,
    };
    let mut fuel = 2048;
    let mut stack: Vec<_> = roots.iter().map(|e| (*e, 0)).collect();
    while let Some((e, depth)) = stack.pop() {
        if fuel == 0 || depth > 40 || e.args().len() > fuel {
            return Err("expression budget exhausted");
        }
        fuel -= 1;
        match e.node() {
            Node::Number(Number::Float(f)) => {
                let m = f.mpf();
                if m.is_nan() || m.is_inf() || m.is_ninf() {
                    return Err("nonfinite or nonreal constant");
                }
                fragment.inexact = true;
            }
            Node::Number(n)
                if n.to_big_rational()
                    .is_some_and(|q| q.numer().bits().max(q.denom().bits()) <= 4096) =>
            {
                ()
            }
            Node::Number(_) => return Err("expression budget exhausted"),
            Node::Special(
                Special::Pi | Special::E | Special::EulerGamma | Special::True | Special::False,
            ) => (),
            Node::Special(_) => return Err("unsupported, nonfinite or nonreal constant"),
            Node::Symbol(s)
                if s.subclass().is_none()
                    && !s.is_wild()
                    && !s.is_wild_function()
                    && s.custom_assumptions().is_empty()
                    && assume::commutes(e) =>
            {
                fragment.symbols.insert(e.clone());
                if fragment.symbols.len() > MAX_SYMBOLS {
                    return Err("symbol budget exhausted");
                }
            }
            Node::Symbol(_) => return Err("unsupported symbol or assumptions"),
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) => (),
            Node::Func(
                Func::Sin
                | Func::Cos
                | Func::Exp
                | Func::Log
                | Func::Abs
                | Func::Asin
                | Func::Acos
                | Func::Cot
                | Func::Sec
                | Func::Csc
                | Func::Coth
                | Func::Sech
                | Func::Csch
                | Func::Atan
                | Func::Tan
                | Func::Sinh
                | Func::Cosh
                | Func::Tanh,
                args,
            ) if args.len() == 1 => (),
            Node::Func(f, args) if bela_ball_eval::supports_special(*f, args.len()) => (),
            Node::Func(Func::Piecewise, _) => (),
            Node::Compound(
                Compound::Tuple
                | Compound::TupleArg
                | Compound::ExprCondPair
                | Compound::And
                | Compound::Or
                | Compound::Not
                | Compound::Equality
                | Compound::Unequality
                | Compound::StrictLessThan
                | Compound::LessThan
                | Compound::StrictGreaterThan
                | Compound::GreaterThan,
                _,
            ) => (),
            Node::Func(..) | Node::Apply(..) => {
                return Err("unsupported function for certified evaluation");
            }
            Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, _) => {
                return Err("unevaluated integral");
            }
            _ => return Err("unsupported structural expression"),
        }
        stack.extend(e.args().iter().rev().map(|child| (child, depth + 1)));
    }
    Ok(fragment)
}

fn as_expr(like: &Expr, value: &Dyadic) -> Option<Expr> {
    let exponent = value.exponent();
    if exponent.unsigned_abs() > 16384 {
        return None;
    }
    let c = value.coefficient();
    let q = if exponent >= 0 {
        BigRational::from_integer(c << exponent as usize)
    } else {
        BigRational::new(c.clone(), Int::from(1) << (-exponent) as usize)
    };
    Some(
        like.context()
            .intern(Node::Number(Number::from_big_rational(q))),
    )
}

fn dyadic(n: i64, exponent: i64) -> Dyadic {
    Dyadic::new(Int::from(n), exponent).expect("small dyadic")
}

fn satisfies(symbol: &Expr, at: &Expr) -> bool {
    matches!(symbol.node(), Node::Symbol(s) if s.given().iter()
        .all(|&(fact, truth)| assume::ask(at, fact) == Some(truth)))
}

fn samples(left: &Expr, symbols: &BTreeSet<Expr>) -> Vec<Vec<(Expr, Dyadic)>> {
    let grids = [
        (1, 0),
        (2, 0),
        (1, -1),
        (-1, 0),
        (-2, 0),
        (-1, -1),
        (0, 0),
        (3, 0),
        (-3, 0),
        (5, 0),
        (-5, 0),
        (3, -1),
        (-3, -1),
        (1, -2),
        (-1, -2),
    ];
    let choices: Vec<_> = symbols
        .iter()
        .map(|s| {
            grids
                .iter()
                .map(|&(n, exp)| dyadic(n, exp))
                .filter(|p| as_expr(left, p).is_some_and(|at| satisfies(s, &at)))
                .collect::<Vec<_>>()
        })
        .collect();
    if choices.iter().any(Vec::is_empty) {
        return vec![];
    }
    if choices.is_empty() {
        return vec![vec![]];
    }
    let mut seed = SEED;
    let mut seen = Vec::new();
    for j in 0..24 {
        let at: Vec<_> = choices
            .iter()
            .map(|grid| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                let n = if j < 9 { j } else { (seed >> 32) as usize };
                grid[n % grid.len()].clone()
            })
            .collect();
        if !seen.contains(&at) {
            seen.push(at);
        }
    }
    seen.into_iter()
        .map(|at| symbols.iter().cloned().zip(at).collect())
        .collect()
}

pub(crate) fn evidence(
    left: &Expr,
    right: &Expr,
    at: &[(Expr, Dyadic)],
    a: &Ball,
    b: &Ball,
    bits: u32,
) -> Option<Point> {
    let (lo, hi) = a.bounds().ok()?;
    let (lb, hb) = b.bounds().ok()?;
    Some(Point {
        substitutions: at
            .iter()
            .map(|(s, v)| Some((s.clone(), as_expr(left, v)?)))
            .collect::<Option<_>>()?,
        left: as_expr(left, a.midpoint())?,
        right: as_expr(right, b.midpoint())?,
        bits: Some(bits),
        bounds: Some([
            [as_expr(left, &lo)?, as_expr(left, &hi)?],
            [as_expr(right, &lb)?, as_expr(right, &hb)?],
        ]),
    })
}

pub(crate) fn failure(failure: Failure) -> &'static str {
    match failure {
        Failure::Ball(
            Error::DivisionByZero
            | Error::NegativeSquareRoot
            | Error::NonPositiveLogarithm
            | Error::OutsideRealBranch,
        ) => "no admissible points on a supported real branch",
        Failure::Unsupported(_) => "unsupported certified evaluation",
        _ => "certified evaluation budget exhausted",
    }
}

// Retain early grid points for singular/nonnegative domains, and the
// tail of the seeded schedule to avoid testing just the diagonal.
fn witness_points(schedule: &[Vec<(Expr, Dyadic)>]) -> impl Iterator<Item = &Vec<(Expr, Dyadic)>> {
    schedule[..schedule.len().min(4)]
        .iter()
        .chain(schedule[schedule.len().saturating_sub(4).max(4).min(schedule.len())..].iter())
}

/// A strict positive witness for a real branch of an exact expression.
/// This says nothing about the sign at other points.
pub fn has_positive_witness(e: &Expr) -> bool {
    let Ok(Fragment {
        symbols,
        inexact: false,
    }) = inspect(&[e])
    else {
        return false;
    };
    witness_points(&samples(e, &symbols)).any(|point| {
        evaluate_at_point(e, point, 48).is_ok_and(|value| {
            bela_ball_eval::ball_sign(&value) == Ok(bela_ball_eval::Sign::Positive)
        })
    })
}

/// A bounded counterexample to constancy. Hold the other free symbols fixed
/// so that a change cannot come from a parameter outside `vary`.
pub fn refutes_constancy(e: &Expr, vary: &[Expr]) -> bool {
    use bela_ball_eval::Sign;

    let Ok(Fragment {
        symbols,
        inexact: false,
    }) = inspect(&[e])
    else {
        return false;
    };
    if !symbols.iter().any(|s| vary.contains(s)) {
        return false;
    }
    let schedule = samples(e, &symbols);
    let Some(anchor) = schedule.first() else {
        return false;
    };
    let mut first = None;
    for mut point in witness_points(&schedule).cloned() {
        // Reuse the anchor for every symbol not being varied.
        for (entry, fixed) in point.iter_mut().zip(anchor) {
            if !vary.contains(&entry.0) {
                entry.1 = fixed.1.clone();
            }
        }
        let Ok(value) = evaluate_at_point(e, &point, 48) else {
            continue;
        };
        let Some(previous) = first.as_ref() else {
            first = Some(value);
            continue;
        };
        let difference = value.sub(previous, Precision::new(48).expect("valid precision"));
        if matches!(
            difference.ok().as_ref().map(bela_ball_eval::ball_sign),
            Some(Ok(Sign::Positive | Sign::Negative))
        ) {
            return true;
        }
    }
    false
}

/// Refute a zero identity at an admissible point. This does not certify
/// the expression nonzero on all parameter fibers (e.g. a pole can remain
/// on an exceptional parameter locus of a generically defined solution).
pub fn refutes_zero_identity(e: &Expr) -> bool {
    let symbols = e.context().free_symbols(e);
    if symbols.len() > MAX_SYMBOLS
        || symbols.iter().any(|x| {
            !matches!(x.node(), Node::Symbol(s) if s.subclass().is_none()
                && !s.is_wild() && !s.is_wild_function()
                && s.custom_assumptions().is_empty() && assume::commutes(x))
        })
    {
        return false;
    }
    let symbols = symbols.into_iter().collect();
    // Real evaluation can choose a Piecewise branch without touching its
    // inactive (possibly singular) arms. Try that route before walking the
    // whole expression with the complex evaluator.
    let piecewise = bela_core::traverse::has_where(e, |node| {
        matches!(node.node(), Node::Func(Func::Piecewise, _))
    });
    witness_points(&samples(e, &symbols)).any(|point| {
        if piecewise
            && evaluate_at_point(e, point, 56).is_ok_and(|value| {
                use bela_ball_eval::Sign;
                matches!(
                    bela_ball_eval::ball_sign(&value),
                    Ok(Sign::Positive | Sign::Negative)
                )
            })
        {
            return true;
        }
        let Ok(bindings) = point
            .iter()
            .map(|(x, v)| Ok((x.clone(), ComplexBall::real(Ball::exact(v.clone()))?)))
            .collect::<Result<Vec<_>, Error>>()
        else {
            return false;
        };
        crate::homogeneous::separated_from_zero(e, &bindings, None)
    })
}

pub(crate) fn compare(
    left: &Expr,
    right: &Expr,
    candidate: Option<&Expr>,
    obligation: &'static str,
) -> Verdict {
    let mut roots = vec![left, right];
    roots.extend(candidate);
    let Fragment { symbols, inexact } = match inspect(&roots) {
        Ok(fragment) => fragment,
        Err(reason) => return Verdict::Unknown { reason },
    };
    let schedule = samples(left, &symbols);
    if schedule.is_empty() {
        return Verdict::Unknown {
            reason: "no samples satisfying symbol assumptions",
        };
    }
    // Require three distinct points when available; constants have exactly one.
    let required = if symbols.is_empty() { 1 } else { SAMPLES };
    let mut points = Vec::new();
    let mut reason = "insufficient tight overlapping points";
    for at in schedule {
        for bits in [80, 160] {
            let result = (|| {
                if let Some(original) = candidate.filter(|e| *e != left && *e != right) {
                    evaluate_at_point(original, &at, bits)?;
                }
                let a = evaluate_at_point(left, &at, bits)?;
                let b = if left == right {
                    a.clone()
                } else {
                    evaluate_at_point(right, &at, bits)?
                };
                let delta = a.sub(&b, Precision::new(bits)?)?;
                Ok((a, b, delta))
            })();
            let (a, b, delta) = match result {
                Ok(balls) => balls,
                Err(err) => {
                    reason = failure(err);
                    if reason == "unsupported certified evaluation" {
                        return Verdict::Unknown { reason };
                    }
                    continue;
                }
            };
            let sign = bela_ball_eval::ball_sign(&delta);
            if matches!(
                sign,
                Ok(bela_ball_eval::Sign::Positive | bela_ball_eval::Sign::Negative)
            ) {
                if inexact {
                    // The producer may round arithmetic on Float coefficients.
                    // The binary input model does not specify its error contract.
                    return Verdict::Unknown {
                        reason: "disjoint enclosures with inexact coefficients",
                    };
                }
                if let Some(counterexample) = evidence(left, right, &at, &a, &b, bits) {
                    return Verdict::Refuted {
                        obligation,
                        counterexample,
                    };
                }
                reason = "certified evaluation budget exhausted";
                continue;
            }
            if matches!(sign, Ok(bela_ball_eval::Sign::Unknown))
                && delta.radius().compare(&dyadic(1, -48)) == Ok(Ordering::Less)
                && let Some(point) = evidence(left, right, &at, &a, &b, bits)
            {
                if points.len() < required {
                    points.push(point);
                }
                // A later disjoint sample takes precedence over any overlaps.
                break;
            }
            reason = "insufficient tight overlapping points";
        }
    }
    if points.len() >= required {
        Verdict::CertifiedAtPoints {
            seed: SEED,
            predicate: PointPredicate::TightEnclosureOverlap,
            points,
        }
    } else {
        Verdict::Unknown { reason }
    }
}

/// Real sample agreement is not an identity proof. Complex samples supply
/// additional counterexamples for unrestricted symbols on principal branches;
/// they never increase the strength of the positive result.
pub(crate) fn branch_challenge(left: &Expr, right: &Expr) -> Option<Verdict> {
    use bela_ball_eval::{ComplexBall, evaluate_complex_at};
    fn symbols(roots: [&Expr; 2]) -> Option<BTreeSet<Expr>> {
        let mut todo = roots.into_iter().collect::<Vec<_>>();
        let mut symbols = BTreeSet::new();
        let mut fuel = 1024usize;
        while let Some(e) = todo.pop() {
            fuel = fuel.checked_sub(1)?;
            match e.node() {
                // Unrestricted complex symbols, including native ones that
                // declare only `complex` and `finite`.
                Node::Symbol(_) if crate::solutions::variable(e) => {
                    symbols.insert(e.clone());
                }
                Node::Symbol(_) | Node::Number(Number::Float(_)) => return None,
                _ => (),
            }
            todo.extend(e.args());
        }
        (symbols.len() <= 4).then_some(symbols)
    }
    let symbols = symbols([left, right])?;
    let ctx = left.context();
    let i = ctx.intern(Node::Special(Special::ImaginaryUnit));
    let grid = [
        (-2, 1),
        (-2, -1),
        (1, 1),
        (1, -1),
        (-1, 2),
        (-1, -2),
        (2, 0),
        (0, 0),
    ];
    let mut skipped_one_sided = false;
    for (j, _) in grid.iter().enumerate() {
        let mut bindings = vec![];
        let mut at = vec![];
        for (k, x) in symbols.iter().enumerate() {
            let (r, m) = grid[(j + k * 3) % grid.len()];
            let re = Ball::exact(dyadic(r, 0));
            let im = Ball::exact(dyadic(m, 0));
            bindings.push((x.clone(), ComplexBall { re, im }));
            at.push((x.clone(), ctx.int(r) + ctx.int(m) * &i));
        }
        let bits = 160;
        let a = evaluate_complex_at(left, &bindings, bits);
        let b = evaluate_complex_at(right, &bindings, bits);
        let (a, b) = match (a, b) {
            (Ok(a), Ok(b)) => (a, b),
            (Ok(_), Err(_)) | (Err(_), Ok(_)) => {
                skipped_one_sided = true;
                continue;
            }
            _ => continue,
        };
        for (a, b, obligation) in [
            (&a.re, &b.re, "disjoint principal-branch real parts"),
            (&a.im, &b.im, "disjoint principal-branch imaginary parts"),
        ] {
            let delta = a.sub(b, Precision::new(bits).ok()?).ok()?;
            if matches!(
                bela_ball_eval::ball_sign(&delta),
                Ok(bela_ball_eval::Sign::Positive | bela_ball_eval::Sign::Negative)
            ) {
                let mut counterexample = evidence(left, right, &[], a, b, bits)?;
                counterexample.substitutions = at;
                return Some(Verdict::Refuted {
                    obligation,
                    counterexample,
                });
            }
        }
    }
    skipped_one_sided.then_some(Verdict::Unknown {
        reason: "asymmetric principal-branch admission at a challenge point",
    })
}

pub(crate) fn symmetric_real_admission(left: &Expr, right: &Expr) -> bool {
    let Ok(f) = inspect(&[left, right]) else {
        return false;
    };
    samples(left, &f.symbols).into_iter().all(|at| {
        let a = evaluate_at_point(left, &at, 160);
        let b = evaluate_at_point(right, &at, 160);
        a.is_ok() == b.is_ok()
    })
}

// Keep the audit IDs recorded in the verification manifest.
#[cfg(test)]
include!("point_checks/tests.rs");
