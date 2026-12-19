//! SymPy's module-level rule functions (`power_rule(integral)`, ...), each
//! the rule it picks for `IntegralInfo(integrand, symbol)` or `None`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::rules::{Kind, Rule};
use super::trig::Family;
use crate::error::Result;
use crate::expr::Expr;

/// The names of the rule functions [`Context::manual_rule_fn`] knows.
pub const RULE_FUNCTIONS: &[&str] = &[
    "add_rule",
    "cancel_rule",
    "constant_rule",
    "derivative_rule",
    "dirac_delta_rule",
    "distribute_expand_rule",
    "exp_rule",
    "fallback_rule",
    "heaviside_rule",
    "hyperbolic_rule",
    "inverse_trig_rule",
    "mul_rule",
    "nested_pow_rule",
    "orthogonal_poly_rule",
    "partial_fractions_rule",
    "parts_rule",
    "power_rule",
    "quadratic_denom_rule",
    "special_function_rule",
    "sqrt_linear_rule",
    "sqrt_quadratic_rule",
    "substitution_rule",
    "trig_cotcsc_rule",
    "trig_expand_rule",
    "trig_powers_products_rule",
    "trig_product_rule",
    "trig_rule",
    "trig_sincos_rule",
    "trig_sindouble_rule",
    "trig_substitution_rule",
    "trig_tansec_rule",
];

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ManualByNameContext {
    /// The rule function `name` of SymPy's `manualintegrate` on
    /// `IntegralInfo(integrand, x)` (`degenerate` for `inverse_trig_rule`
    /// and `sqrt_quadratic_rule`): `Some(step)`, or `None` for an unknown
    /// name.
    fn manual_rule_fn(
        &self,
        name: &str,
        integrand: &Expr,
        x: &Expr,
        degenerate: bool,
    ) -> Result<Option<Option<Rule>>>;
}

impl ManualByNameContext for crate::Context {
    fn manual_rule_fn(
        &self,
        name: &str,
        integrand: &Expr,
        x: &Expr,
        degenerate: bool,
    ) -> Result<Option<Option<Rule>>> {
        let _ = crate::build::func::take_eval_error();
        let (f, x) = (integrand, x);
        // The integrand classes `integral_steps` calls each rule on (SymPy
        // fails on others in ways of its own).
        use super::steps::Key as K;
        let keys: &[K] = match name {
            "power_rule" => &[K::Pow, K::Symbol],
            "inverse_trig_rule" => &[K::Pow],
            "sqrt_linear_rule" | "quadratic_denom_rule" | "nested_pow_rule" => &[K::Pow, K::Mul],
            "partial_fractions_rule" | "cancel_rule" | "distribute_expand_rule" => {
                &[K::Pow, K::Mul]
            }
            "exp_rule" => &[K::Exp],
            "add_rule" => &[K::Add],
            "mul_rule" | "trig_product_rule" | "sqrt_quadratic_rule" => &[K::Mul],
            "heaviside_rule" => &[K::Mul, K::Heaviside],
            "derivative_rule" => &[],
            "dirac_delta_rule" => &[K::DiracDelta],
            "orthogonal_poly_rule" => &[K::Ortho],
            "parts_rule" => &[K::Mul, K::Log, K::InverseTrig],
            _ => &[],
        };
        let derivative = matches!(
            f.node(),
            crate::expr::Node::Compound(crate::expr::Compound::Derivative, _)
        );
        if (!keys.is_empty() && !keys.contains(&self.manual_key(f, x)))
            || (name == "derivative_rule" && !derivative)
        {
            return Err(crate::error::Error::InvalidArgument(format!(
                "{name} does not apply to {f}"
            )));
        }
        let rule = |k| Some(Rule::new(f, x, k));
        Ok(Some(match name {
            "add_rule" => self.add_rule(f, x)?,
            "cancel_rule" => self.cancel_rule(f, x)?,
            "constant_rule" => rule(Kind::Constant),
            "derivative_rule" => Some(self.derivative_rule(f, x)?),
            "dirac_delta_rule" => self.dirac_delta_rule(f, x)?,
            "distribute_expand_rule" => self.distribute_expand_rule(f, x)?,
            "exp_rule" => self.mi_exp_rule(f, x)?,
            "fallback_rule" => rule(Kind::DontKnow),
            "heaviside_rule" => self.heaviside_rule(f, x)?,
            "hyperbolic_rule" => self.hyperbolic_rule(f, x)?,
            "inverse_trig_rule" => self.inverse_trig_rule(f, x, degenerate)?,
            "mul_rule" => self.mul_rule(f, x)?,
            "nested_pow_rule" => self.nested_pow_rule(f, x)?,
            "orthogonal_poly_rule" => self.orthogonal_poly_rule(f, x)?,
            "partial_fractions_rule" => self.partial_fractions_rule(f, x)?,
            "parts_rule" => self.parts_rule(f, x)?,
            "power_rule" => self.power_rule(f, x)?,
            "quadratic_denom_rule" => self.quadratic_denom_rule(f, x)?,
            "special_function_rule" => self.special_function_rule(f, x)?,
            "sqrt_linear_rule" => self.sqrt_linear_rule(f, x)?,
            "sqrt_quadratic_rule" => self.sqrt_quadratic_rule(f, x, degenerate)?,
            "substitution_rule" => self.substitution_rule(f, x)?,
            "trig_cotcsc_rule" => self.trig_family_rule(Family::CotCsc, f, x)?,
            "trig_expand_rule" => self.trig_expand_rule(f, x)?,
            "trig_powers_products_rule" => self.trig_powers_products_rule(f, x)?,
            "trig_product_rule" => self.trig_product_rule(f, x)?,
            "trig_rule" => self.mi_trig_rule(f, x)?,
            "trig_sincos_rule" => self.trig_family_rule(Family::SinCos, f, x)?,
            "trig_sindouble_rule" => self.trig_sindouble_rule(f, x)?,
            "trig_substitution_rule" => self.trig_substitution_rule(f, x)?,
            "trig_tansec_rule" => self.trig_family_rule(Family::TanSec, f, x)?,
            _ => return Ok(None),
        }))
    }
}
