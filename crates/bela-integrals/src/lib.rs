//! `sympy.integrals`: the `Integral` class and `integrate`.
//!
//! - [`integral`]: the `Integral` node (`sympy/integrals/integrals.py`):
//!   construction, assumptions, `diff`, `doit`, `transform`, `as_sum`, ...;
//! - [`dispatch`]: `Integral._eval_integral`, the order in which the
//!   integration methods are tried;
//! - [`methods`]: the integration methods as hooks with SymPy's outcomes
//!   (uncovered families retain their deliberate Unported status);
//! - [`interval`]: `_eval_interval`, an antiderivative between limits;
//! - [`piecewise`]: `Piecewise._eval_integral` and `_eval_interval`;
//! - [`rationaltools`]: `ratint`, rational function integration;
//! - [`trigonometry`]: `trigintegrate`, powers of `sin` and `cos`;
//! - [`deltafunctions`]: `deltaintegrate`, for `DiracDelta`;
//! - [`manual`]: `manualintegrate`, integration by hand-style rules;
//! - [`heurisch`]: `heurisch` and `heurisch_wrapper`, the heuristic Risch
//!   algorithm;
//! - [`lineintegrals`]: `line_integrate`, along a `Curve`.
//!
//! `polytope_integrate` (`sympy.integrals.intpoly`) lives with the geometry
//! it integrates over (`bela_geometry::intpoly`).
//!
//! `singularityintegrate` needs `SingularityFunction`, which bela doesn't
//! have yet, so it never applies.

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub mod batch;
mod bessel;
mod collapse;
mod decimals;
pub(crate) mod deltafunctions;
pub(crate) mod dispatch;
mod error_functions;
mod exp_polynomial;
mod exponential_trig_rational;
mod exponentials;
pub mod finite_polynomial;
pub mod heurisch;
pub(crate) mod indexed;
mod install;
pub mod integral;
pub(crate) mod interval;
mod lineintegrals;
mod long_exponential_polynomial;
pub mod manual;
pub mod meijer;
pub(crate) mod methods;
mod normal_forms;
pub(crate) mod piecewise;
mod power_exp;
pub mod prde;
mod principal_primitives;
pub mod quadrature;
mod rational_gaussian;
pub mod rationaltools;
pub mod rde;
pub mod risch;
pub mod rule_based;
pub(crate) mod singularityfunctions;
mod suite_principal;
pub mod transforms;
mod trig_substitution;
pub(crate) mod trigonometry;
mod undefined_functions;

pub use crate::integration::is_integral;
pub use crate::traverse::has;
pub(crate) use crate::traverse::has_node;
pub use install::install;
pub use integral::{Conds, IntegralHints};
pub use rationaltools::{LogPart, RatintFlags};
pub use suite_principal::principal_integral;

use crate::expr::{Compound, Context, Expr, Node};
use crate::integral::doit::IntegralDoitContext as _;

/// Evaluate `Integral(f, *limits).doit(deep=False)` with the default options.
/// A limit is a symbol or a tuple such as `(x,)` or `(x, a, b)`.
pub fn integrate(c: &Context, f: &Expr, limits: &[Expr]) -> Result<Expr> {
    stated(c, integrate_part(c, f, limits)?, &NOT_DEEP, false)
}

const NOT_DEEP: IntegralHints = IntegralHints {
    deep: false,
    meijerg: None,
    risch: None,
    manual: None,
    heurisch: None,
    conds: Conds::Piecewise,
    final_: true,
    integrals: true,
};

/// [`integrate`] for a part of another integral: without a proof for what stays
/// unevaluated.
pub(crate) fn integrate_part(c: &Context, f: &Expr, limits: &[Expr]) -> Result<Expr> {
    // A defined function (haversine, a formula function) is integrated
    // through its definition.
    let f = &c.unfold_all_definitions(f)?;
    let e = c.limits_new_evaluate(Compound::Integral, f, &c.api_limits(f, limits)?, 1, true)?;
    if !matches!(e.node(), Node::Compound(Compound::Integral, _)) {
        return Ok(e);
    }
    if let Some(primitive) = principal_integral(c, &e)? {
        return Ok(primitive);
    }
    c.integral_doit(&e, &NOT_DEEP)
}

/// The answer `value` of [`IntegralDoitContext::integral_doit`] with `hints`,
/// where an integral is a `NonElementaryIntegral` if that is proved, and only
/// then. What gives an answer to a user needs this step. It does little work
/// for a proof, and more for the `highest` effort.
pub fn stated(c: &Context, value: Expr, hints: &IntegralHints, highest: bool) -> Result<Expr> {
    risch::claims::stated(c, value, hints, highest)
}

/// Drop the evaluation errors an earlier computation left behind, before
/// starting a new one from outside.
pub fn clear_stale_errors() {
    let _ = crate::build::func::take_eval_error();
    let _ = crate::build::take_deferred_error();
}

/// `z or Dummy(name)`: the symbol an algorithm names its auxiliary
/// variable by. SymPy writes `z = z or Dummy('z')`, so a falsy `z` (zero or
/// `false`) is no symbol, like `None` (`residue_reduce(..., z=0)` used `0`
/// as the variable and returned no logarithms).
pub(crate) fn given_or_dummy(
    c: &crate::Context,
    z: Option<&Expr>,
    name: &str,
) -> crate::error::Result<Expr> {
    match z {
        Some(z)
            if !z.is_zero() && !matches!(z.node(), Node::Special(crate::expr::Special::False)) =>
        {
            Ok(z.clone())
        }
        _ => c.dummy(Some(name), &[], None),
    }
}

/// `e.has(Integral)`.
pub(crate) fn has_integral(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(is_integral)
}

/// Whether `e` has a part without a finite value, other than a whole case of a
/// `Piecewise`.
pub(crate) fn undefined(e: &Expr) -> bool {
    let without_value = |e: &Expr| {
        matches!(
            e.node(),
            Node::Special(
                expr::Special::NaN
                    | expr::Special::ComplexInfinity
                    | expr::Special::Infinity
                    | expr::Special::NegativeInfinity
            )
        )
    };
    let mut open = vec![e.clone()];
    let mut seen = hash::ExprMap::default();
    while let Some(e) = open.pop() {
        if seen.insert(e.clone(), ()).is_some() {
            continue;
        }
        if without_value(&e) {
            return true;
        }
        let cases = matches!(e.node(), Node::Func(Func::Piecewise, _));
        for a in e.args() {
            match a.args().first() {
                Some(value) if cases => {
                    if !without_value(value) {
                        open.push(value.clone());
                    }
                }
                _ => open.push(a.clone()),
            }
        }
    }
    false
}

#[cfg(test)]
mod coefficient_domain_tests;
#[cfg(test)]
mod test_support;

#[cfg(test)]
mod tests;

pub mod slim_ca1;
