//! Turning a numeric counterexample into a global nonzero proof for
//! homogeneous residuals. Positive scales do not change principal branches.

use num_rational::BigRational;
use num_traits::Zero;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use bela_ball::{ComplexBall, Precision};
use bela_ball_eval::{Dyadic, evaluate_complex_at};
use bela_core::{Expr, Node, Number, Special, assume};

type Weights = BTreeMap<Expr, BigRational>;

fn weights(e: &Expr, fuel: &mut usize, depth: usize) -> Option<Weights> {
    *fuel = fuel.checked_sub(1)?;
    if depth > 36 {
        return None;
    }
    let mut child = |x| weights(x, fuel, depth + 1);
    match e.node() {
        Node::Symbol(s)
            if s.subclass().is_none()
                && s.custom_assumptions().is_empty()
                && assume::facts(e).positive() == Some(true) =>
        {
            Some([(e.clone(), BigRational::from_integer(1.into()))].into())
        }
        Node::Number(Number::Float(_)) => None,
        Node::Number(_)
        | Node::Special(Special::Pi | Special::E | Special::EulerGamma | Special::ImaginaryUnit) => {
            Some(Weights::new())
        }
        Node::Add(args) => {
            let mut args = args.iter();
            let result = child(args.next()?)?;
            args.all(|x| child(x).as_ref() == Some(&result))
                .then_some(result)
        }
        Node::Mul(args) => {
            let mut result = Weights::new();
            for a in args {
                for (x, w) in child(a)? {
                    *result.entry(x).or_insert_with(BigRational::zero) += w;
                }
            }
            result.retain(|_, w| !w.is_zero());
            (result.len() <= 4 && result.values().all(small)).then_some(result)
        }
        Node::Pow([a, b]) => {
            let mut result = child(a)?;
            if !child(b)?.is_empty() {
                return None;
            }
            if !result.is_empty() {
                let n = match b.as_number()? {
                    Number::Integer(_) | Number::Rational(_) => b.as_number()?.to_big_rational()?,
                    _ => return None,
                };
                if !small(&n) {
                    return None;
                }
                for w in result.values_mut() {
                    *w *= &n;
                }
                result.retain(|_, w| !w.is_zero());
            }
            result.values().all(small).then_some(result)
        }
        Node::Func(_, args) if args.iter().all(|x| child(x).is_some_and(|w| w.is_empty())) => {
            Some(Weights::new())
        }
        _ => None,
    }
}

fn small(q: &BigRational) -> bool {
    q.numer().bits().max(q.denom().bits()) <= 128
}

/// True only if scaling positive parameters to one preserves nonvanishing
/// and the resulting complex enclosure is bounded away from zero.
pub fn homogeneous_residual_nonzero(e: &Expr) -> bool {
    // Record the actual symbols separately: a symbol can have net weight
    // zero (e.g. sin(pi*x/x)) but must still be bound in the original tree.
    let symbols = e.context().free_symbols(e);
    if symbols.is_empty() || symbols.len() > 4 || weights(e, &mut 1024, 0).is_none() {
        return false;
    }
    let Ok(one) = ComplexBall::integer(1) else {
        return false;
    };
    let bindings: Vec<_> = symbols.into_iter().map(|s| (s, one.clone())).collect();
    excludes_zero(e, &bindings)
}

/// A cheap certified nonzero decision for a closed residual. The margin
/// also excludes the legacy checksol tolerance; no ball containing zero is
/// used to accept a root.
pub fn closed_residual_nonzero(e: &Expr) -> bool {
    excludes_zero(e, &[])
}

fn excludes_zero(e: &Expr, bindings: &[(Expr, ComplexBall)]) -> bool {
    separated_from_zero(e, bindings, Some(-24))
}

pub(crate) fn separated_from_zero(
    e: &Expr,
    bindings: &[(Expr, ComplexBall)],
    margin_exponent: Option<i64>,
) -> bool {
    let bits = 56;
    let result = (|| {
        let value = evaluate_complex_at(e, bindings, bits)?;
        let separated = if let Some(exponent) = margin_exponent {
            let m = value.abs(Precision::new(bits)?)?;
            let bound = Dyadic::new(1.into(), exponent)?;
            m.bounds()?.0.compare(&bound)? == Ordering::Greater
        } else {
            // Nonzero in either component is sufficient; taking a norm
            // would introduce a multiplication and square root for no gain.
            let excludes = |ball: &bela_ball::Ball| {
                use bela_ball_eval::Sign;
                matches!(
                    bela_ball_eval::ball_sign(ball),
                    Ok(Sign::Positive | Sign::Negative)
                )
            };
            excludes(&value.re) || excludes(&value.im)
        };
        Ok::<_, bela_ball_eval::Failure>(separated)
    })();
    result.unwrap_or(false)
}

#[cfg(test)]
mod tests;
