//! Manual integration rule methods over immutable native snapshots.
use crate::bind::Args;
use crate::context::readers::type_error;
use crate::error::Result;
use crate::op::{Op, Ty, pos, varkw};
use crate::{Ctx, Value};
use std::sync::Arc;
use bela_core::{Context, Expr};
use bela_integrals::manual::Rule;
use bela_integrals::manual::construct::Slot;
use bela_integrals::manual::construct::Value as FieldValue;
#[allow(unused_imports)]
use bela_integrals::prelude::*;

macro_rules! rule_eval {
    ($stat:ident, $class:literal) => {
        pub static $stat: Op = Op::method(
            concat!($class, ".eval"),
            concat!("sympy.integrals.manualintegrate.", $class, ".eval"),
            $class,
            &[pos("self", Ty::Any)],
            Ty::Any,
            eval,
        )
        .borrow_objects()
        .fast(crate::Fast::ManualRule(true));
    };
}
macro_rules! rule_contains {
    ($stat:ident, $class:literal) => {
        pub static $stat: Op = Op::method(
            concat!($class, ".contains_dont_know"),
            concat!(
                "sympy.integrals.manualintegrate.",
                $class,
                ".contains_dont_know"
            ),
            $class,
            &[pos("self", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let r = bela_native_integrals_support::snapshot(ctx, &a.value(0))?
                    .ok_or_else(|| type_error("expected a manual integration rule"))?;
                Ok(Value::Bool(r.contains_dont_know()))
            },
        )
        .borrow_objects()
        .fast(crate::Fast::ManualRule(false));
    };
}

rule_eval!(CONSTANTRULE_EVAL, "ConstantRule");

rule_eval!(CONSTANTTIMESRULE_EVAL, "ConstantTimesRule");

rule_contains!(CONSTANTTIMESRULE_CONTAINS_DONT_KNOW, "ConstantTimesRule");

rule_eval!(POWERRULE_EVAL, "PowerRule");

rule_eval!(NESTEDPOWRULE_EVAL, "NestedPowRule");

rule_eval!(ADDRULE_EVAL, "AddRule");

rule_contains!(ADDRULE_CONTAINS_DONT_KNOW, "AddRule");

rule_eval!(URULE_EVAL, "URule");

rule_contains!(URULE_CONTAINS_DONT_KNOW, "URule");

rule_eval!(PARTSRULE_EVAL, "PartsRule");

rule_contains!(PARTSRULE_CONTAINS_DONT_KNOW, "PartsRule");

rule_eval!(CYCLICPARTSRULE_EVAL, "CyclicPartsRule");

rule_contains!(CYCLICPARTSRULE_CONTAINS_DONT_KNOW, "CyclicPartsRule");

rule_eval!(SINRULE_EVAL, "SinRule");

rule_eval!(COSRULE_EVAL, "CosRule");

rule_eval!(SECTANRULE_EVAL, "SecTanRule");

rule_eval!(CSCCOTRULE_EVAL, "CscCotRule");

rule_eval!(SEC2RULE_EVAL, "Sec2Rule");

rule_eval!(CSC2RULE_EVAL, "Csc2Rule");

rule_eval!(SINHRULE_EVAL, "SinhRule");

rule_eval!(COSHRULE_EVAL, "CoshRule");

rule_eval!(EXPRULE_EVAL, "ExpRule");

rule_eval!(RECIPROCALRULE_EVAL, "ReciprocalRule");

rule_eval!(ARCSINRULE_EVAL, "ArcsinRule");

rule_eval!(ARCSINHRULE_EVAL, "ArcsinhRule");

rule_eval!(
    RECIPROCALSQRTQUADRATICRULE_EVAL,
    "ReciprocalSqrtQuadraticRule"
);

rule_eval!(SQRTQUADRATICDENOMRULE_EVAL, "SqrtQuadraticDenomRule");

rule_eval!(SQRTQUADRATICRULE_EVAL, "SqrtQuadraticRule");

rule_eval!(ALTERNATIVERULE_EVAL, "AlternativeRule");

rule_contains!(ALTERNATIVERULE_CONTAINS_DONT_KNOW, "AlternativeRule");

rule_eval!(DONTKNOWRULE_EVAL, "DontKnowRule");

rule_contains!(DONTKNOWRULE_CONTAINS_DONT_KNOW, "DontKnowRule");

rule_eval!(DERIVATIVERULE_EVAL, "DerivativeRule");

rule_eval!(REWRITERULE_EVAL, "RewriteRule");

rule_contains!(REWRITERULE_CONTAINS_DONT_KNOW, "RewriteRule");

rule_eval!(PIECEWISERULE_EVAL, "PiecewiseRule");

rule_contains!(PIECEWISERULE_CONTAINS_DONT_KNOW, "PiecewiseRule");

rule_eval!(HEAVISIDERULE_EVAL, "HeavisideRule");

rule_contains!(HEAVISIDERULE_CONTAINS_DONT_KNOW, "HeavisideRule");

rule_eval!(DIRACDELTARULE_EVAL, "DiracDeltaRule");

rule_eval!(TRIGSUBSTITUTIONRULE_EVAL, "TrigSubstitutionRule");

rule_contains!(
    TRIGSUBSTITUTIONRULE_CONTAINS_DONT_KNOW,
    "TrigSubstitutionRule"
);

rule_eval!(ARCTANRULE_EVAL, "ArctanRule");

rule_eval!(JACOBIRULE_EVAL, "JacobiRule");

rule_eval!(GEGENBAUERRULE_EVAL, "GegenbauerRule");

rule_eval!(CHEBYSHEVTRULE_EVAL, "ChebyshevTRule");

rule_eval!(CHEBYSHEVURULE_EVAL, "ChebyshevURule");

rule_eval!(LEGENDRERULE_EVAL, "LegendreRule");

rule_eval!(HERMITERULE_EVAL, "HermiteRule");

rule_eval!(LAGUERRERULE_EVAL, "LaguerreRule");

rule_eval!(ASSOCLAGUERRERULE_EVAL, "AssocLaguerreRule");

rule_eval!(CIRULE_EVAL, "CiRule");

rule_eval!(CHIRULE_EVAL, "ChiRule");

rule_eval!(EIRULE_EVAL, "EiRule");

rule_eval!(SIRULE_EVAL, "SiRule");

rule_eval!(SHIRULE_EVAL, "ShiRule");

rule_eval!(LIRULE_EVAL, "LiRule");

rule_eval!(ERFRULE_EVAL, "ErfRule");

rule_eval!(FRESNELCRULE_EVAL, "FresnelCRule");

rule_eval!(FRESNELSRULE_EVAL, "FresnelSRule");

rule_eval!(POLYLOGRULE_EVAL, "PolylogRule");

rule_eval!(UPPERGAMMARULE_EVAL, "UpperGammaRule");

rule_eval!(ELLIPTICFRULE_EVAL, "EllipticFRule");

rule_eval!(ELLIPTICERULE_EVAL, "EllipticERule");

pub static MANUALINTEGRATE: Op = Op::function(
    "manualintegrate",
    "sympy.integrals.manualintegrate.manualintegrate",
    &[pos("f", Ty::Any), pos("var", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = ctx.sympify_expr(&a.value(0))?;
        let x = ctx.sympify_expr(&a.value(1))?;
        ctx.detached(|| entry(ctx.core, &f, &x, false))
    },
)
.detached()
.fast(crate::Fast::ManualEntry(false));
pub static INTEGRAL_STEPS: Op = Op::function(
    "integral_steps",
    "sympy.integrals.manualintegrate.integral_steps",
    &[
        pos("integrand", Ty::Any),
        pos("symbol", Ty::Any),
        varkw("options"),
    ],
    Ty::Any,
    |ctx, a| {
        let f = ctx.sympify_expr(&a.value(0))?;
        let x = ctx.sympify_expr(&a.value(1))?;
        ctx.detached(|| entry(ctx.core, &f, &x, true))
    },
)
.detached()
.fast(crate::Fast::ManualEntry(true));

/// Shared entry for the descriptors and borrowed expression-pair codec.
pub fn entry(core: &Context, f: &Expr, x: &Expr, steps: bool) -> Result<Value> {
    Ok(if steps {
        bela_native_integrals_support::value(Arc::new(core.integral_steps_entry(f, x)?))
    } else {
        Value::Expr(core.manualintegrate_entry(f, x)?)
    })
}

fn rule(v: &Value) -> Result<&Rule> {
    bela_native_integrals_support::get(v)
        .ok_or_else(|| type_error("expected a manual integration rule"))
}
fn eval(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(0);
    let r = bela_native_integrals_support::snapshot(ctx, &v)?
        .ok_or_else(|| type_error("expected a manual integration rule"))?;
    Ok(Value::Expr(ctx.detached(|| evaluate(ctx.core, &r))?))
}

/// Shared evaluation entry for the descriptor and borrowed snapshot codec.
pub fn evaluate(core: &Context, rule: &Rule) -> bela_core::Result<Expr> {
    core.manual_eval(rule)
}

/// Mechanical typed snapshot constructor shared with the C adapter.
pub fn snapshot(name: &str, fields: &[Value]) -> Result<Rule> {
    let schema = bela_integrals::manual::construct::schema(name)
        .ok_or_else(|| type_error(format!("no rule class {name}")))?;
    if fields.len() != schema.len() + 2 {
        return Err(type_error(format!(
            "{name} takes {} fields, got {}",
            schema.len() + 2,
            fields.len()
        )));
    }
    fn expr(v: &Value) -> Result<Expr> {
        match v {
            Value::Expr(e) => Ok(e.clone()),
            Value::Int(i) => Ok(Context::global().integer(i.clone())),
            _ => Err(type_error("expected an expression field")),
        }
    }
    fn items(v: &Value) -> Result<&[Value]> {
        match v {
            Value::List(xs) | Value::Tuple(xs) => Ok(xs),
            _ => Err(type_error("expected rule field sequence")),
        }
    }
    let optional = |v: &Value| {
        if v.is_none() {
            Ok(None)
        } else {
            expr(v).map(Some)
        }
    };
    let mut out = Vec::new();
    for ((_, slot), value) in schema.iter().zip(&fields[2..]) {
        out.push(match slot {
            Slot::Expr => FieldValue::Expr(expr(value)?),
            Slot::Rule => FieldValue::Rule(rule(value)?.clone()),
            Slot::OptRule if value.is_none() => FieldValue::None,
            Slot::OptRule => FieldValue::Rule(rule(value)?.clone()),
            Slot::Rules => FieldValue::Rules(
                items(value)?
                    .iter()
                    .map(|v| rule(v).cloned())
                    .collect::<Result<_>>()?,
            ),
            Slot::Exprs => {
                FieldValue::Exprs(items(value)?.iter().map(expr).collect::<Result<_>>()?)
            }
            Slot::Pairs => FieldValue::Pairs(
                items(value)?
                    .iter()
                    .map(|v| {
                        let p = items(v)?;
                        if p.len() != 2 {
                            return Err(type_error("expected (rule, condition)"));
                        }
                        Ok((rule(&p[0])?.clone(), expr(&p[1])?))
                    })
                    .collect::<Result<_>>()?,
            ),
        });
    }
    Rule::from_fields(name, optional(&fields[0])?, optional(&fields[1])?, out).map_err(type_error)
}

/// Shared rule selection for owned and borrowed IntegralInfo storage.
pub fn select(core: &Context, name: &str, f: &Expr, x: &Expr, degenerate: bool) -> Result<Value> {
    let rule = core
        .manual_rule_fn(name, f, x, degenerate)?
        .expect("registered manual rule helper");
    Ok(rule.map_or(Value::None, |r| {
        bela_native_integrals_support::value(Arc::new(r))
    }))
}

macro_rules! helper {
    ($id:ident, $name:literal, $degenerate:literal) => {
        pub static $id: Op = {
            const PARAMS: &[crate::op::Param] = if $degenerate {
                &[
                    pos("integral", Ty::Any),
                    crate::op::opt("degenerate", Ty::Any, crate::op::Lit::Bool(true)),
                ]
            } else {
                &[pos("integral", Ty::Any)]
            };
            Op::function(
                $name,
                concat!("sympy.integrals.manualintegrate.", $name),
                PARAMS,
                Ty::Any,
                |ctx, a| {
                    let info = a.value(0);
                    let Some(crate::Items::Sequence(fields)) = ctx.items(&info)? else {
                        return Err(type_error("expected IntegralInfo(integrand, symbol)"));
                    };
                    if fields.len() != 2 {
                        return Err(type_error("expected IntegralInfo(integrand, symbol)"));
                    }
                    let f = ctx.sympify_expr(&fields[0])?;
                    let x = ctx.sympify_expr(&fields[1])?;
                    let degenerate = if $degenerate { a.truthy(ctx, 1)? } else { true };
                    ctx.detached(|| select(ctx.core, $name, &f, &x, degenerate))
                },
            )
            .fast(crate::Fast::ManualSelector)
        };
    };
}
helper!(ADD_RULE, "add_rule", false);
helper!(CANCEL_RULE, "cancel_rule", false);
helper!(CONSTANT_RULE, "constant_rule", false);
helper!(DERIVATIVE_RULE, "derivative_rule", false);
helper!(DIRAC_DELTA_RULE, "dirac_delta_rule", false);
helper!(DISTRIBUTE_EXPAND_RULE, "distribute_expand_rule", false);
helper!(EXP_RULE, "exp_rule", false);
helper!(FALLBACK_RULE, "fallback_rule", false);
helper!(HEAVISIDE_RULE, "heaviside_rule", false);
helper!(HYPERBOLIC_RULE, "hyperbolic_rule", false);
helper!(INVERSE_TRIG_RULE, "inverse_trig_rule", true);
helper!(MUL_RULE, "mul_rule", false);
helper!(NESTED_POW_RULE, "nested_pow_rule", false);
helper!(ORTHOGONAL_POLY_RULE, "orthogonal_poly_rule", false);
helper!(PARTIAL_FRACTIONS_RULE, "partial_fractions_rule", false);
helper!(PARTS_RULE, "parts_rule", false);
helper!(POWER_RULE, "power_rule", false);
helper!(QUADRATIC_DENOM_RULE, "quadratic_denom_rule", false);
helper!(SPECIAL_FUNCTION_RULE, "special_function_rule", false);
helper!(SQRT_LINEAR_RULE, "sqrt_linear_rule", false);
helper!(SQRT_QUADRATIC_RULE, "sqrt_quadratic_rule", true);
helper!(SUBSTITUTION_RULE, "substitution_rule", false);
helper!(TRIG_COTCSC_RULE, "trig_cotcsc_rule", false);
helper!(TRIG_EXPAND_RULE, "trig_expand_rule", false);
helper!(
    TRIG_POWERS_PRODUCTS_RULE,
    "trig_powers_products_rule",
    false
);
helper!(TRIG_PRODUCT_RULE, "trig_product_rule", false);
helper!(TRIG_RULE, "trig_rule", false);
helper!(TRIG_SINCOS_RULE, "trig_sincos_rule", false);
helper!(TRIG_SINDOUBLE_RULE, "trig_sindouble_rule", false);
helper!(TRIG_SUBSTITUTION_RULE, "trig_substitution_rule", false);
helper!(TRIG_TANSEC_RULE, "trig_tansec_rule", false);

/// The unconditioned Wild pattern used by the Heaviside rule. The other
/// trig-pattern helpers attach live predicate functions to their Wilds.
pub static HEAVISIDE_PATTERN: Op = Op::function(
    "heaviside_pattern",
    "sympy.integrals.manualintegrate.heaviside_pattern",
    &[pos("symbol", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let x = ctx.sympify_expr(&a.value(0))?;
        let c = ctx.core;
        let m = c.wild("m", &[], vec![x.clone()], vec![])?;
        let b = c.wild("b", &[], vec![x.clone()], vec![])?;
        let g = c.wild("g", &[], vec![], vec![])?;
        let arg = c.add([c.mul([m.clone(), x])?, b.clone()])?;
        let pattern = c.mul([c.func(bela_core::Func::Heaviside, &[arg])?, g.clone()])?;
        Ok(Value::Tuple(
            vec![pattern, m, b, g]
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ))
    },
);

/// AtomicRule's unbound base implementation is constant even for a derived
/// receiver: it must not dispatch to that receiver's contains_dont_know.
pub static ATOMICRULE_CONTAINS_DONT_KNOW: Op = Op::method(
    "AtomicRule.contains_dont_know",
    "sympy.integrals.manualintegrate.AtomicRule.contains_dont_know",
    "AtomicRule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |_ctx, _a| Ok(Value::Bool(false)),
)
.borrow_objects();
