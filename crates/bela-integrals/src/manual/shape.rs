//! Cheap necessary conditions for the Wild-based algebraic rules. They
//! inspect the stored expression, not an expanded polynomial. Unusual
//! representations are left to the compatibility matcher.

use crate::build::matching::has_subexpr;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::Number;

/// Wild matching also performs coefficient arithmetic. Even a failed shape
/// match can expose a nonfinite coefficient to the existing validation path.
/// Binomial may expose one when rewritten as a gamma quotient (for example
/// a negative upper integer with a symbolic lower argument).
pub(super) fn needs_legacy_matching(e: &Expr) -> bool {
    crate::traverse::has_where(e, |node| {
        matches!(
            node.node(),
            Node::Special(
                Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
                    | Special::NaN
            ) | Node::Func(Func::Binomial, _)
        )
    })
}

/// Could a radicand or denominator have coefficients independent of `x`?
/// The degree check is only on a single monomial; sums and products may
/// require collection and are not assigned a degree here.
pub(super) fn polynomial_candidate(e: &Expr, x: &Expr, degree: i64) -> bool {
    polynomial_shape(e, x, degree) || needs_legacy_matching(e)
}

fn polynomial_shape(e: &Expr, x: &Expr, degree: i64) -> bool {
    if !matches!(x.node(), Node::Symbol(_)) || e == x || e.is_ordered() || e.maybe_nc() {
        return true;
    }
    match e.node() {
        Node::Number(_) | Node::Symbol(_) | Node::Special(_) => true,
        Node::Add(args) | Node::Mul(args) => args.iter().all(|a| polynomial_shape(a, x, degree)),
        Node::Pow([base, exp]) => match exp.as_number() {
            Some(Number::Integer(k)) if !k.is_negative() => {
                if k.is_zero() {
                    return true;
                }
                if base == x {
                    k.to_i64().is_some_and(|k| k <= degree)
                } else {
                    polynomial_shape(base, x, degree)
                }
            }
            _ => !has_subexpr(e, x),
        },
        Node::Func(..) | Node::Apply(..) => !has_subexpr(e, x),
        _ => true,
    }
}

/// The trig-substitution pattern has a nonzero constant and a nonzero
/// quadratic term. A single atom or power cannot supply both terms.
pub(super) fn trig_quadratic_candidate(e: &Expr, x: &Expr, legacy: bool) -> bool {
    if legacy {
        return true;
    }
    if !matches!(x.node(), Node::Symbol(_)) || e.is_ordered() || e.maybe_nc() {
        return true;
    }
    match e.node() {
        Node::Add(_) => has_subexpr(e, x) && polynomial_shape(e, x, 2),
        // Keep products of sums for the legacy collection step.
        Node::Mul(args) => {
            args.iter().any(|a| matches!(a.node(), Node::Add(_))) && polynomial_shape(e, x, 2)
        }
        Node::Compound(..) | Node::Opaque(..) => true,
        _ => false,
    }
}

/// A product containing a quadratic radical has a power factor, either
/// the radical itself or an integer power of it. For powers with a
/// compound base or nonliteral exponent, defer to the legacy matcher.
pub(super) fn quadratic_radical_candidate(e: &Expr, x: &Expr) -> bool {
    quadratic_radical_shape(e, x) || needs_legacy_matching(e)
}

fn quadratic_radical_shape(e: &Expr, x: &Expr) -> bool {
    if !matches!(x.node(), Node::Symbol(_)) || e.is_ordered() || e.maybe_nc() {
        return true;
    }
    let factors: &[Expr] = match e.node() {
        Node::Mul(args) => args,
        _ => std::slice::from_ref(e),
    };
    factors.iter().any(|factor| match factor.node() {
        Node::Pow([base, ex]) => match ex.as_number() {
            Some(Number::Rational(r)) => r.denom().to_i64() == Some(2),
            Some(Number::Integer(_)) => matches!(base.node(), Node::Pow(_) | Node::Mul(_)),
            _ => true,
        },
        Node::Func(Func::Exp | Func::ExpPolar, _)
        | Node::Opaque(..)
        | Node::Compound(..)
        | Node::Special(_) => true,
        // Wild `f` can bind zero and cancel the entire radical pattern.
        Node::Number(_) => factor.is_zero(),
        _ => false,
    })
}

/// The reciprocal in a quadratic-denominator pattern must come from a
/// factor with a negative power. Multiple reciprocals can acquire a common
/// exponent in `as_base_exp`; leave that case to the matcher.
pub(super) fn quadratic_reciprocal_candidate(e: &Expr, x: &Expr) -> bool {
    quadratic_reciprocal_shape(e, x) || needs_legacy_matching(e)
}

fn quadratic_reciprocal_shape(e: &Expr, x: &Expr) -> bool {
    if !matches!(x.node(), Node::Symbol(_)) || e.is_ordered() || e.maybe_nc() {
        return true;
    }
    let factors: &[Expr] = match e.node() {
        Node::Mul(args) => args,
        _ => std::slice::from_ref(e),
    };
    let mut reciprocal = None;
    for factor in factors {
        match factor.node() {
            Node::Pow([base, exp]) => match exp.as_number() {
                Some(Number::Integer(k)) if !k.is_negative() => {}
                Some(Number::Integer(k)) if k.to_i64() == Some(-1) => {
                    if reciprocal.replace(base).is_some() {
                        return true;
                    }
                }
                // An integer power may split into a product in Mul.matches.
                Some(Number::Integer(_)) => return true,
                // A noninteger rational power cannot be split that way.
                Some(Number::Rational(_)) => {}
                _ => return true,
            },
            // ExpBase can supply its exponent without a Pow node.
            Node::Func(Func::Exp | Func::ExpPolar, _) => return true,
            Node::Compound(..) | Node::Opaque(..) => return true,
            _ => {}
        }
    }
    if let Some(base) = reciprocal {
        polynomial_candidate(base, x, 2)
            && factors.iter().all(|factor| {
                matches!(factor.node(), Node::Pow([b, exp]) if b == base && exp.as_number().and_then(Number::as_integer).and_then(|n| n.to_i64()) == Some(-1))
                    || polynomial_candidate(factor, x, 1)
            })
    } else {
        // A rational coefficient can supply a constant denominator. Only
        // skip this case on expressions containing a non-polynomial factor.
        polynomial_candidate(e, x, 1)
    }
}

#[cfg(test)]
mod tests;
