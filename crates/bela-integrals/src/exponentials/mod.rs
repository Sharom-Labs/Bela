//! Trigonometric and hyperbolic integrands through exponentials: where
//! neither the rules nor a substitution has an answer, the Risch algorithm
//! integrates the rational function of exponentials ([`rewrite`]), and
//! [`real_form`] writes the result with real functions again.
//!
//! The Risch algorithm for exponentials with complex coefficients is that of
//! Bronstein, "Symbolic Integration I", 2nd ed., chapter 5. For a real
//! integrand the real part of an antiderivative is one too, which makes the
//! way back possible without guessing.
//!
//! The answers are checked like those of the rules (`crate::rule_based`).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Conds;
use crate::expr::{Context, Expr};
use crate::risch::integrate::{RischOptions, risch_integrate_separate};
use crate::rule_based::RuleAnswer;

mod emission;
mod polynomial;
mod real_form;
mod rewrite;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// `exp(I*angle)`.
    Phase,
    /// `exp(angle)`.
    Growth,
    /// A symbol of the integrand.
    Real,
}

/// A variable of the rational functions here.
#[derive(Clone, Debug)]
struct Variable {
    symbol: Expr,
    kind: Kind,
    angle: Expr,
    has_x: bool,
}

/// The largest integrand that is tried.
const NODES: usize = 150;

/// The work for an integrand with powers of `x` beside its functions. Where
/// those are in a sum in the denominator, few such integrals are elementary,
/// and it takes long to find that out.
const WITH_POWERS: u64 = 300_000;

/// The antiderivative of `f` through exponentials, unchecked.
pub(crate) fn antiderivative(c: &Context, f: &Expr, x: &Expr) -> Option<RuleAnswer> {
    if crate::rule_based::choose::size(f) > NODES {
        return None;
    }
    if rewrite::applies(f, x)? {
        return crate::rule_based::within(WITH_POWERS, || through_exponentials(c, f, x)).flatten();
    }
    through_exponentials(c, f, x)
}

fn through_exponentials(c: &Context, f: &Expr, x: &Expr) -> Option<RuleAnswer> {
    let rewrite::Rewritten {
        integrand,
        constants,
    } = rewrite::rewritten(c, f, x)?;
    let options = RischOptions {
        conds: Conds::None,
        ..Default::default()
    };
    let (found, rest) = risch_integrate_separate(c, &integrand, x, None, &options).ok()?;
    if !rest.is_zero() || crate::has_integral(&found) {
        return None;
    }
    let primitive = real_form::real_form(c, &found, x, constants)?;
    Some(RuleAnswer {
        primitive,
        nonzero: vec![],
    })
}
