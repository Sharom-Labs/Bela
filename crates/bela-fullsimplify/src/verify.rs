//! Independent enclosure evaluator for the admitted real fragment.
use crate::{Evidence, Stop};
use std::{cmp::Ordering, time::Instant};
use bela_ball_eval::{Ball, Dyadic, evaluate_at};
use bela_core::{Compound, Context, Expr, Func, Node, Special};

fn point(
    c: &Context,
    e: &Expr,
    bindings: &[(Expr, Expr)],
    deadline: Option<Instant>,
    remaining: &mut usize,
) -> Option<Expr> {
    if *remaining == 0 || bela_core::interrupt::deadline_passed(deadline) {
        return None;
    }
    *remaining -= 1;
    if matches!(e.node(), Node::Symbol(_)) {
        return bindings
            .iter()
            .find(|(x, _)| x == e)
            .map(|(_, v)| v.clone());
    }
    if let Node::Func(Func::Piecewise, arms) = e.node() {
        for arm in arms {
            let Node::Compound(Compound::ExprCondPair, a) = arm.node() else {
                return None;
            };
            let [v, p] = &**a else {
                return None;
            };
            let take = match p.node() {
                Node::Special(Special::True) => true,
                Node::Special(Special::False) => false,
                Node::Compound(rel, args) => {
                    let [a, b] = &**args else {
                        return None;
                    };
                    let a = point(c, a, bindings, deadline, remaining)?;
                    let b = point(c, b, bindings, deadline, remaining)?;
                    let d = if a == b {
                        Ordering::Equal
                    } else {
                        compare(&a, &b)?
                    };
                    match rel {
                        Compound::StrictLessThan => d.is_lt(),
                        Compound::LessThan => d.is_le(),
                        Compound::StrictGreaterThan => d.is_gt(),
                        Compound::GreaterThan => d.is_ge(),
                        Compound::Equality => d.is_eq(),
                        Compound::Unequality => d.is_ne(),
                        _ => return None,
                    }
                }
                _ => return None,
            };
            if take {
                return point(c, v, bindings, deadline, remaining);
            }
        }
        return None;
    }
    if e.args().is_empty() {
        return Some(e.clone());
    }
    if !crate::structural(e) {
        return None;
    }
    let args = e
        .args()
        .iter()
        .map(|a| point(c, a, bindings, deadline, remaining))
        .collect::<Option<Vec<_>>>()?;
    if let Node::Func(f @ (Func::Min | Func::Max), _) = e.node() {
        let mut all = args.into_iter();
        let mut best = all.next()?;
        for q in all {
            if q != best
                && compare(&q, &best)?
                    == if *f == Func::Min {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    }
            {
                best = q;
            }
        }
        return Some(best);
    }
    if let Node::Func(Func::Abs, _) = e.node()
        && let [a] = args.as_slice()
    {
        return match compare(a, &c.zero())? {
            Ordering::Less => c.mul([c.integer(-1), a.clone()]).ok(),
            _ => Some(a.clone()),
        };
    }
    Some(c.rebuild_raw(e.node(), args))
}
fn ball(e: &Expr) -> Option<Ball> {
    evaluate_at(e, 160).ok()
}
fn compare(a: &Expr, b: &Expr) -> Option<Ordering> {
    let (a, b) = (ball(a)?, ball(b)?);
    let (l, u) = a.bounds().ok()?;
    let (m, n) = b.bounds().ok()?;
    if u.compare(&m).ok()?.is_lt() {
        Some(Ordering::Less)
    } else if l.compare(&n).ok()?.is_gt() {
        Some(Ordering::Greater)
    } else if a.is_exact() && b.is_exact() && l.compare(&m).ok()?.is_eq() {
        Some(Ordering::Equal)
    } else {
        None
    }
}

pub fn check(c: &Context, a: &Expr, b: &Expr, deadline: Option<Instant>) -> Result<Evidence, Stop> {
    let vars = c.free_symbols_sorted(a);
    if vars.len() > 8 {
        return Ok(Evidence::NumericInconclusive);
    }
    let mut count = 0;
    for (i, sample) in [-2i64, 0, 1, 3].into_iter().enumerate() {
        if bela_core::interrupt::deadline_passed(deadline) {
            return Err(Stop::Timeout);
        }
        // Uniform integer values plus one displaced assignment. Use only
        // admissible points for each declared finite-real symbol.
        let bindings: Vec<_> = vars
            .iter()
            .enumerate()
            .map(|(j, x)| {
                (
                    x.clone(),
                    c.integer(sample + i64::from(i == 3 && j % 2 == 1)),
                )
            })
            .collect();
        if !bindings
            .iter()
            .all(|(x, v)| bela_assumptions_checked::rewrite_guards::sample_allowed(x, v))
        {
            continue;
        }
        let (Some(a), Some(b)) = (
            point(c, a, &bindings, deadline, &mut 2048),
            point(c, b, &bindings, deadline, &mut 2048),
        ) else {
            continue;
        };
        let (Some(a), Some(b)) = (ball(&a), ball(&b)) else {
            continue;
        };
        let Some((l, u)) = a
            .sub(&b, bela_ball::Precision::new(160).unwrap())
            .ok()
            .and_then(|p| p.bounds().ok())
        else {
            continue;
        };
        let zero = Dyadic::integer(0).unwrap();
        if l.compare(&zero).is_ok_and(|o| o.is_gt()) || u.compare(&zero).is_ok_and(|o| o.is_lt()) {
            return Err(Stop::Counterexample);
        }
        let epsilon = Dyadic::new(1.into(), -72).unwrap();
        let minus = Dyadic::new((-1).into(), -72).unwrap();
        if l.compare(&minus).is_ok_and(|o| o.is_ge())
            && u.compare(&epsilon).is_ok_and(|o| o.is_le())
        {
            count += 1;
        }
        if vars.is_empty() {
            break;
        }
    }
    if bela_core::interrupt::deadline_passed(deadline) {
        return Err(Stop::Timeout);
    }
    Ok(if count > 0 {
        Evidence::CertifiedAtPoints(count)
    } else {
        Evidence::NumericInconclusive
    })
}
