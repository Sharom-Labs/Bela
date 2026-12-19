//! Shared stats queries and the distribution / probability-space method shapes.
use bela_stats::prelude::DistContext as _;
use bela_stats::prelude::PspaceContext as _;
use bela_stats::prelude::QueryContext as _;
use bela_stats::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

use crate::bind::Args;
use crate::context::readers::{list, type_error};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Ctx, Value};
use bela_stats::Density;
use bela_stats::class_of;
use bela_stats::random_symbols;

fn density_value(density: Density) -> Value {
    match density {
        Density::Expr(e) => Value::Expr(e),
        Density::Finite(items) => Value::Dict(
            items
                .into_iter()
                .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                .collect(),
        ),
    }
}

fn evaluate(ctx: &Ctx<'_>, a: &Args, default: bool) -> Result<bool> {
    match a.op.params.iter().position(|p| p.name == "evaluate") {
        Some(i) => ctx.truthy(&a.value(i)),
        None => Ok(default),
    }
}

// Keep query integration choices in the shared kernel, not an adapter.
pub fn integration_hints(
    ctx: &Ctx<'_>,
    a: &Args,
) -> Result<Option<bela_integrals::IntegralHints>> {
    let options = &a.varkw;
    if options.is_empty() {
        return Ok(None);
    }
    let flag = |name: &str| -> Result<Option<bool>> {
        match options.iter().find(|(k, _)| k == name) {
            Some((_, v)) if !v.is_none() => ctx.truthy(v).map(Some),
            _ => Ok(None),
        }
    };
    let mut hints = bela_integrals::IntegralHints {
        meijerg: flag("meijerg")?,
        risch: flag("risch")?,
        manual: flag("manual")?,
        heurisch: flag("heurisch")?,
        ..Default::default()
    };
    if let Some((_, v)) = options.iter().find(|(k, _)| k == "conds") {
        let name = ctx
            .string_value(v)
            .ok_or_else(|| type_error("conds must be a string"))?;
        if let Some(conds) = bela_integrals::Conds::from_name(&name) {
            hints.conds = conds;
        }
    }
    Ok(Some(hints))
}

fn query(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let hints = if matches!(
        a.op.name,
        "cdf" | "characteristic_function" | "moment_generating_function" | "quantile"
    ) {
        integration_hints(ctx, a)?
    } else {
        None
    };
    bela_stats::with_integrate_hints(hints, || query_inner(ctx, a))
}

fn method(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    bela_stats::with_integrate_hints(integration_hints(ctx, a)?, || method_inner(ctx, a))
}

fn query_inner(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.op.name == "is_random" {
        return Ok(Value::Bool(super::random(ctx, &a.value(0))?));
    }
    if a.op.name == "random_symbols" {
        return Ok(Value::List(match a.value(0) {
            Value::Expr(e) => random_symbols(&e).into_iter().map(Value::Expr).collect(),
            _ => vec![],
        }));
    }
    if a.op.name == "given" && !super::random(ctx, &a.value(1))? {
        return Ok(a.value(0));
    }
    let x = ctx.sympify_expr(&a.value(0))?;
    let c = ctx.core;
    let e = match a.op.name {
        "pspace" => c.stats_pspace(&x)?,
        "dependent" | "independent" => {
            let y = ctx.sympify_expr(&a.value(1))?;
            return Ok(Value::Bool(
                c.stats_dependent(&x, &y)? == (a.op.name == "dependent"),
            ));
        }
        "cdf" => {
            return Ok(density_value(c.stats_cdf(
                &x,
                super::optional(ctx, &a.value(1))?.as_ref(),
                evaluate(ctx, a, true)?,
            )?));
        }
        "characteristic_function" | "moment_generating_function" => c.stats_transform(
            &x,
            super::optional(ctx, &a.value(1))?.as_ref(),
            evaluate(ctx, a, true)?,
            a.op.name == "characteristic_function",
        )?,
        "quantile" => c.stats_quantile(&x, evaluate(ctx, a, true)?)?,
        "given" => c.stats_given(&x, super::optional(ctx, &a.value(1))?.as_ref())?,
        "where" => c.stats_where(&x, super::optional(ctx, &a.value(1))?.as_ref())?,
        _ => unreachable!(),
    };
    if a.op.name == "given" {
        match e.node() {
            bela_core::Node::Special(bela_core::Special::True) => return Ok(Value::Bool(true)),
            bela_core::Node::Special(bela_core::Special::False) => return Ok(Value::Bool(false)),
            _ => {}
        }
    }
    Ok(Value::Expr(e))
}

fn method_inner(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = ctx.sympify_expr(&a.value(0))?;
    if class_of(&receiver).is_none() {
        return Err(type_error("expected a stats object"));
    }
    let c = ctx.core;
    let name = a.op.name.rsplit('.').next().unwrap();
    let distribution = a.op.receiver.unwrap().ends_with("Distribution");
    let e = if distribution {
        match name {
            "cdf" => c.dist_cdf(&receiver, &ctx.sympify_expr(&a.value(1))?)?,
            "compute_cdf" => c.dist_compute_cdf(&receiver)?,
            "characteristic_function" => {
                c.dist_characteristic_function(&receiver, &ctx.sympify_expr(&a.value(1))?)?
            }
            "moment_generating_function" => {
                c.dist_moment_generating_function(&receiver, &ctx.sympify_expr(&a.value(1))?)?
            }
            "compute_characteristic_function" => c.dist_compute_transform(&receiver, true)?,
            "compute_moment_generating_function" => c.dist_compute_transform(&receiver, false)?,
            "quantile" => c.dist_quantile(&receiver, &ctx.sympify_expr(&a.value(1))?)?,
            "compute_quantile" => c.dist_compute_quantile(&receiver)?,
            "expectation" => c.dist_expectation(
                &receiver,
                &ctx.sympify_expr(&a.value(1))?,
                &ctx.sympify_expr(&a.value(2))?,
                evaluate(ctx, a, true)?,
            )?,
            _ => unreachable!(),
        }
    } else {
        let expression = ctx.sympify_expr(&a.value(1))?;
        match name {
            "compute_density" => {
                let result = density_value(c.pspace_compute_density(&receiver, &expression)?);
                // A concrete single finite space returns the callable
                // FiniteDensity mapping, not a plain dict. The symbolic
                // finite-space branch still returns its Lambda expression.
                if a.op.receiver == Some("SingleFinitePSpace") && matches!(&result, Value::Dict(_))
                {
                    return super::super::product_density19::construct_density(ctx, vec![result]);
                }
                return Ok(result);
            }
            "compute_cdf" => {
                return Ok(density_value(c.pspace_compute_cdf(&receiver, &expression)?));
            }
            "compute_characteristic_function" => {
                c.pspace_compute_transform(&receiver, &expression, true)?
            }
            "compute_moment_generating_function" => {
                c.pspace_compute_transform(&receiver, &expression, false)?
            }
            "compute_quantile" => c.pspace_compute_quantile(&receiver, &expression)?,
            "compute_expectation" => {
                let rvs = a.value(2);
                let rvs = if rvs.is_none() {
                    None
                } else {
                    Some(
                        list(ctx, &rvs)?
                            .iter()
                            .map(|v| ctx.sympify_expr(v))
                            .collect::<Result<Vec<_>>>()?,
                    )
                };
                c.pspace_compute_expectation(
                    &receiver,
                    &expression,
                    rvs.as_deref(),
                    evaluate(ctx, a, true)?,
                )?
            }
            _ => unreachable!(),
        }
    };
    Ok(Value::Expr(e))
}

macro_rules! queries {
    ($($id:ident, $name:literal, $home:literal, [$($parameter:expr),*];)*) => {
        $(pub static $id: Op = Op::function($name, $home, &[$($parameter),*], Ty::Any, query);)*
    };
}
macro_rules! methods {
    ($($id:ident, $name:literal, $home:literal, $receiver:literal, [$($parameter:expr),*];)*) => {
        $(pub static $id: Op = Op::method($name, $home, $receiver, &[$($parameter),*], Ty::Any, method);)*
    };
}

methods! {
    SINGLECONTINUOUSDISTRIBUTION_CDF, "SingleContinuousDistribution.cdf", "sympy.stats.crv.SingleContinuousDistribution.cdf", "SingleContinuousDistribution", [pos("self", Ty::Any), pos("x", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSDISTRIBUTION_COMPUTE_CDF, "SingleContinuousDistribution.compute_cdf", "sympy.stats.crv.SingleContinuousDistribution.compute_cdf", "SingleContinuousDistribution", [pos("self", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSDISTRIBUTION_CHARACTERISTIC_FUNCTION, "SingleContinuousDistribution.characteristic_function", "sympy.stats.crv.SingleContinuousDistribution.characteristic_function", "SingleContinuousDistribution", [pos("self", Ty::Any), pos("t", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSDISTRIBUTION_COMPUTE_CHARACTERISTIC_FUNCTION, "SingleContinuousDistribution.compute_characteristic_function", "sympy.stats.crv.SingleContinuousDistribution.compute_characteristic_function", "SingleContinuousDistribution", [pos("self", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSDISTRIBUTION_MOMENT_GENERATING_FUNCTION, "SingleContinuousDistribution.moment_generating_function", "sympy.stats.crv.SingleContinuousDistribution.moment_generating_function", "SingleContinuousDistribution", [pos("self", Ty::Any), pos("t", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSDISTRIBUTION_COMPUTE_MOMENT_GENERATING_FUNCTION, "SingleContinuousDistribution.compute_moment_generating_function", "sympy.stats.crv.SingleContinuousDistribution.compute_moment_generating_function", "SingleContinuousDistribution", [pos("self", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSDISTRIBUTION_QUANTILE, "SingleContinuousDistribution.quantile", "sympy.stats.crv.SingleContinuousDistribution.quantile", "SingleContinuousDistribution", [pos("self", Ty::Any), pos("x", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSDISTRIBUTION_COMPUTE_QUANTILE, "SingleContinuousDistribution.compute_quantile", "sympy.stats.crv.SingleContinuousDistribution.compute_quantile", "SingleContinuousDistribution", [pos("self", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSDISTRIBUTION_EXPECTATION, "SingleContinuousDistribution.expectation", "sympy.stats.crv.SingleContinuousDistribution.expectation", "SingleContinuousDistribution", [pos("self", Ty::Any), pos("expr", Ty::Any), pos("var", Ty::Any), opt("evaluate", Ty::Any, Lit::Bool(true)), varkw("kwargs")];
    SINGLEDISCRETEDISTRIBUTION_CDF, "SingleDiscreteDistribution.cdf", "sympy.stats.drv.SingleDiscreteDistribution.cdf", "SingleDiscreteDistribution", [pos("self", Ty::Any), pos("x", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEDISTRIBUTION_COMPUTE_CDF, "SingleDiscreteDistribution.compute_cdf", "sympy.stats.drv.SingleDiscreteDistribution.compute_cdf", "SingleDiscreteDistribution", [pos("self", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEDISTRIBUTION_CHARACTERISTIC_FUNCTION, "SingleDiscreteDistribution.characteristic_function", "sympy.stats.drv.SingleDiscreteDistribution.characteristic_function", "SingleDiscreteDistribution", [pos("self", Ty::Any), pos("t", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEDISTRIBUTION_COMPUTE_CHARACTERISTIC_FUNCTION, "SingleDiscreteDistribution.compute_characteristic_function", "sympy.stats.drv.SingleDiscreteDistribution.compute_characteristic_function", "SingleDiscreteDistribution", [pos("self", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEDISTRIBUTION_MOMENT_GENERATING_FUNCTION, "SingleDiscreteDistribution.moment_generating_function", "sympy.stats.drv.SingleDiscreteDistribution.moment_generating_function", "SingleDiscreteDistribution", [pos("self", Ty::Any), pos("t", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEDISTRIBUTION_COMPUTE_MOMENT_GENERATING_FUNCTION, "SingleDiscreteDistribution.compute_moment_generating_function", "sympy.stats.drv.SingleDiscreteDistribution.compute_moment_generating_function", "SingleDiscreteDistribution", [pos("self", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEDISTRIBUTION_QUANTILE, "SingleDiscreteDistribution.quantile", "sympy.stats.drv.SingleDiscreteDistribution.quantile", "SingleDiscreteDistribution", [pos("self", Ty::Any), pos("x", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEDISTRIBUTION_COMPUTE_QUANTILE, "SingleDiscreteDistribution.compute_quantile", "sympy.stats.drv.SingleDiscreteDistribution.compute_quantile", "SingleDiscreteDistribution", [pos("self", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEDISTRIBUTION_EXPECTATION, "SingleDiscreteDistribution.expectation", "sympy.stats.drv.SingleDiscreteDistribution.expectation", "SingleDiscreteDistribution", [pos("self", Ty::Any), pos("expr", Ty::Any), pos("var", Ty::Any), opt("evaluate", Ty::Any, Lit::Bool(true)), varkw("kwargs")];
    CONTINUOUSPSPACE_COMPUTE_CDF, "ContinuousPSpace.compute_cdf", "sympy.stats.crv.ContinuousPSpace.compute_cdf", "ContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    CONTINUOUSPSPACE_COMPUTE_CHARACTERISTIC_FUNCTION, "ContinuousPSpace.compute_characteristic_function", "sympy.stats.crv.ContinuousPSpace.compute_characteristic_function", "ContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    CONTINUOUSPSPACE_COMPUTE_MOMENT_GENERATING_FUNCTION, "ContinuousPSpace.compute_moment_generating_function", "sympy.stats.crv.ContinuousPSpace.compute_moment_generating_function", "ContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    CONTINUOUSPSPACE_COMPUTE_QUANTILE, "ContinuousPSpace.compute_quantile", "sympy.stats.crv.ContinuousPSpace.compute_quantile", "ContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    CONTINUOUSPSPACE_COMPUTE_EXPECTATION, "ContinuousPSpace.compute_expectation", "sympy.stats.crv.ContinuousPSpace.compute_expectation", "ContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), opt("rvs", Ty::Any, Lit::None), opt("evaluate", Ty::Any, Lit::Bool(false)), varkw("kwargs")];
    CONTINUOUSPSPACE_COMPUTE_DENSITY, "ContinuousPSpace.compute_density", "sympy.stats.crv.ContinuousPSpace.compute_density", "ContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSPSPACE_COMPUTE_CDF, "SingleContinuousPSpace.compute_cdf", "sympy.stats.crv.SingleContinuousPSpace.compute_cdf", "SingleContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSPSPACE_COMPUTE_CHARACTERISTIC_FUNCTION, "SingleContinuousPSpace.compute_characteristic_function", "sympy.stats.crv.SingleContinuousPSpace.compute_characteristic_function", "SingleContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSPSPACE_COMPUTE_MOMENT_GENERATING_FUNCTION, "SingleContinuousPSpace.compute_moment_generating_function", "sympy.stats.crv.SingleContinuousPSpace.compute_moment_generating_function", "SingleContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSPSPACE_COMPUTE_QUANTILE, "SingleContinuousPSpace.compute_quantile", "sympy.stats.crv.SingleContinuousPSpace.compute_quantile", "SingleContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    SINGLECONTINUOUSPSPACE_COMPUTE_EXPECTATION, "SingleContinuousPSpace.compute_expectation", "sympy.stats.crv.SingleContinuousPSpace.compute_expectation", "SingleContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), opt("rvs", Ty::Any, Lit::None), opt("evaluate", Ty::Any, Lit::Bool(false)), varkw("kwargs")];
    SINGLECONTINUOUSPSPACE_COMPUTE_DENSITY, "SingleContinuousPSpace.compute_density", "sympy.stats.crv.SingleContinuousPSpace.compute_density", "SingleContinuousPSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEPSPACE_COMPUTE_CDF, "SingleDiscretePSpace.compute_cdf", "sympy.stats.drv.SingleDiscretePSpace.compute_cdf", "SingleDiscretePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEPSPACE_COMPUTE_CHARACTERISTIC_FUNCTION, "SingleDiscretePSpace.compute_characteristic_function", "sympy.stats.drv.SingleDiscretePSpace.compute_characteristic_function", "SingleDiscretePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEPSPACE_COMPUTE_MOMENT_GENERATING_FUNCTION, "SingleDiscretePSpace.compute_moment_generating_function", "sympy.stats.drv.SingleDiscretePSpace.compute_moment_generating_function", "SingleDiscretePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEPSPACE_COMPUTE_QUANTILE, "SingleDiscretePSpace.compute_quantile", "sympy.stats.drv.SingleDiscretePSpace.compute_quantile", "SingleDiscretePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    SINGLEDISCRETEPSPACE_COMPUTE_EXPECTATION, "SingleDiscretePSpace.compute_expectation", "sympy.stats.drv.SingleDiscretePSpace.compute_expectation", "SingleDiscretePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), opt("rvs", Ty::Any, Lit::None), opt("evaluate", Ty::Any, Lit::Bool(true)), varkw("kwargs")];
    SINGLEDISCRETEPSPACE_COMPUTE_DENSITY, "SingleDiscretePSpace.compute_density", "sympy.stats.drv.SingleDiscretePSpace.compute_density", "SingleDiscretePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), varkw("kwargs")];
    FINITEPSPACE_COMPUTE_CDF, "FinitePSpace.compute_cdf", "sympy.stats.frv.FinitePSpace.compute_cdf", "FinitePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any)];
    FINITEPSPACE_COMPUTE_CHARACTERISTIC_FUNCTION, "FinitePSpace.compute_characteristic_function", "sympy.stats.frv.FinitePSpace.compute_characteristic_function", "FinitePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any)];
    FINITEPSPACE_COMPUTE_MOMENT_GENERATING_FUNCTION, "FinitePSpace.compute_moment_generating_function", "sympy.stats.frv.FinitePSpace.compute_moment_generating_function", "FinitePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any)];
    FINITEPSPACE_COMPUTE_QUANTILE, "FinitePSpace.compute_quantile", "sympy.stats.frv.FinitePSpace.compute_quantile", "FinitePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any)];
    FINITEPSPACE_COMPUTE_EXPECTATION, "FinitePSpace.compute_expectation", "sympy.stats.frv.FinitePSpace.compute_expectation", "FinitePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), opt("rvs", Ty::Any, Lit::None), varkw("kwargs")];
    SINGLEFINITEPSPACE_COMPUTE_CDF, "SingleFinitePSpace.compute_cdf", "sympy.stats.frv.SingleFinitePSpace.compute_cdf", "SingleFinitePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any)];
    SINGLEFINITEPSPACE_COMPUTE_CHARACTERISTIC_FUNCTION, "SingleFinitePSpace.compute_characteristic_function", "sympy.stats.frv.SingleFinitePSpace.compute_characteristic_function", "SingleFinitePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any)];
    SINGLEFINITEPSPACE_COMPUTE_MOMENT_GENERATING_FUNCTION, "SingleFinitePSpace.compute_moment_generating_function", "sympy.stats.frv.SingleFinitePSpace.compute_moment_generating_function", "SingleFinitePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any)];
    SINGLEFINITEPSPACE_COMPUTE_QUANTILE, "SingleFinitePSpace.compute_quantile", "sympy.stats.frv.SingleFinitePSpace.compute_quantile", "SingleFinitePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any)];
    SINGLEFINITEPSPACE_COMPUTE_EXPECTATION, "SingleFinitePSpace.compute_expectation", "sympy.stats.frv.SingleFinitePSpace.compute_expectation", "SingleFinitePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any), opt("rvs", Ty::Any, Lit::None), varkw("kwargs")];
    SINGLEFINITEPSPACE_COMPUTE_DENSITY, "SingleFinitePSpace.compute_density", "sympy.stats.frv.SingleFinitePSpace.compute_density", "SingleFinitePSpace", [pos("self", Ty::Any), pos("expr", Ty::Any)];
}
// Explicit base-class compositions must retain the original receiver and
// expose the same live data/callback protocol to both adapters.
pub static FINITEPSPACE_COMPUTE_DENSITY: Op = Op::method(
    "FinitePSpace.compute_density",
    "sympy.stats.frv.FinitePSpace.compute_density",
    "FinitePSpace",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    super::super::product_density19::finite_density,
)
.borrow_objects()
.runtime_class("sympy.stats.frv", "FinitePSpace");

queries! {
    PSPACE, "pspace", "sympy.stats.rv.pspace", [pos("expr", Ty::Any)];
    IS_RANDOM, "is_random", "sympy.stats.rv.is_random", [pos("x", Ty::Any)];
    RANDOM_SYMBOLS, "random_symbols", "sympy.stats.rv.random_symbols", [pos("expr", Ty::Any)];
    CDF, "cdf", "sympy.stats.rv.cdf", [pos("expr", Ty::Any), opt("condition", Ty::Any, Lit::None), opt("evaluate", Ty::Any, Lit::Bool(true)), varkw("kwargs")];
    CHARACTERISTIC_FUNCTION, "characteristic_function", "sympy.stats.rv.characteristic_function", [pos("expr", Ty::Any), opt("condition", Ty::Any, Lit::None), opt("evaluate", Ty::Any, Lit::Bool(true)), varkw("kwargs")];
    MOMENT_GENERATING_FUNCTION, "moment_generating_function", "sympy.stats.rv.moment_generating_function", [pos("expr", Ty::Any), opt("condition", Ty::Any, Lit::None), opt("evaluate", Ty::Any, Lit::Bool(true)), varkw("kwargs")];
    QUANTILE, "quantile", "sympy.stats.rv.quantile", [pos("expr", Ty::Any), opt("evaluate", Ty::Any, Lit::Bool(true)), varkw("kwargs")];
    GIVEN, "given", "sympy.stats.rv.given", [pos("expr", Ty::Any), opt("condition", Ty::Any, Lit::None), varkw("kwargs")];
    WHERE, "where", "sympy.stats.rv.where", [pos("condition", Ty::Any), opt("given_condition", Ty::Any, Lit::None), varkw("kwargs")];
    DEPENDENT, "dependent", "sympy.stats.rv.dependent", [pos("a", Ty::Any), pos("b", Ty::Any)];
    INDEPENDENT, "independent", "sympy.stats.rv.independent", [pos("a", Ty::Any), pos("b", Ty::Any)];
}
