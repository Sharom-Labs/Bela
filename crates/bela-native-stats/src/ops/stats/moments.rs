//! Moment and dispersion queries. Only explicit sampling uses the host sampler.
use bela_stats::prelude::InterfaceContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varkw};
use crate::{Ctx, Value};

fn option(a: &Args, name: &str) -> Value {
    if let Some(i) = a.op.params.iter().position(|p| p.name == name) {
        return a.value(i);
    }
    a.varkw
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.clone())
        .unwrap_or(Value::None)
}
fn evaluate(ctx: &Ctx<'_>, a: &Args) -> Result<bool> {
    let v = option(a, "evaluate");
    if v.is_none() {
        Ok(true)
    } else {
        ctx.truthy(&v)
    }
}
fn moment(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let condition = option(a, "condition");
    if matches!(
        a.op.name,
        "covariance" | "correlation" | "entropy" | "factorial_moment" | "coskewness"
    ) && ctx.truthy(&option(a, "numsamples"))?
    {
        let count = match a.op.name {
            "covariance" | "correlation" | "factorial_moment" => 2,
            "coskewness" => 3,
            _ => 1,
        };
        return ctx.host.call_function(
            "sympy_bela._sympy_bela.stats",
            "sampled_query",
            vec![
                Value::str(a.op.name),
                Value::Tuple((0..count).map(|i| a.value(i)).collect()),
                condition,
                Value::Dict(
                    a.varkw
                        .iter()
                        .map(|(k, v)| (Value::str(k), v.clone()))
                        .collect(),
                ),
            ],
            vec![],
        );
    }
    let x = ctx.sympify_expr(&a.value(0))?;
    if a.op.name == "median" && !bela_stats::is_random(&x) {
        return Ok(a.value(0));
    }
    let cond = super::optional(ctx, &condition)?;
    let c = ctx.core;
    let result = match a.op.name {
        "moment" => c.stats_moment(
            &x,
            &ctx.sympify_expr(&a.value(1))?,
            &ctx.sympify_expr(&a.value(2))?,
            cond.as_ref(),
            evaluate(ctx, a)?,
        )?,
        "cmoment" => c.stats_cmoment(
            &x,
            &ctx.sympify_expr(&a.value(1))?,
            cond.as_ref(),
            evaluate(ctx, a)?,
        )?,
        "smoment" => c.stats_smoment(&x, &ctx.sympify_expr(&a.value(1))?, cond.as_ref())?,
        "skewness" | "kurtosis" => c.stats_smoment(
            &x,
            &c.rational(if a.op.name == "skewness" { 3 } else { 4 }, 1)?,
            cond.as_ref(),
        )?,
        "standard_deviation" => c.stats_std(&x, cond.as_ref(), evaluate(ctx, a)?)?,
        "covariance" => c.stats_covariance(
            &x,
            &ctx.sympify_expr(&a.value(1))?,
            cond.as_ref(),
            evaluate(ctx, a)?,
        )?,
        "correlation" => c.stats_correlation(&x, &ctx.sympify_expr(&a.value(1))?, cond.as_ref())?,
        "entropy" => c.stats_entropy(
            &x,
            cond.as_ref(),
            super::optional(ctx, &option(a, "b"))?.as_ref(),
        )?,
        "factorial_moment" => {
            c.stats_factorial_moment(&x, &ctx.sympify_expr(&a.value(1))?, cond.as_ref())?
        }
        "coskewness" => c.stats_coskewness(
            &x,
            &ctx.sympify_expr(&a.value(1))?,
            &ctx.sympify_expr(&a.value(2))?,
            cond.as_ref(),
        )?,
        "median" => c.stats_median(&x)?,
        _ => unreachable!(),
    };
    Ok(Value::Expr(result))
}
macro_rules! moments {
    ($($id:ident, $name:literal, [$($p:expr),*];)*) => {
        $(pub static $id: Op = Op::function($name, concat!("sympy.stats.rv_interface.",$name), &[$($p),*], Ty::Any, moment);)*
    };
}

moments! {
    MOMENT, "moment", [pos("X", Ty::Any), pos("n", Ty::Any), opt("c", Ty::Any, Lit::Int(0)), opt("condition", Ty::Any, Lit::None), kwonly("evaluate", Ty::Any, Lit::Bool(true)), varkw("kwargs")];
    STANDARD_DEVIATION, "standard_deviation", [pos("X", Ty::Any), opt("condition", Ty::Any, Lit::None), varkw("kwargs")];
    ENTROPY, "entropy", [pos("expr", Ty::Any), opt("condition", Ty::Any, Lit::None), varkw("kwargs")];
    COVARIANCE, "covariance", [pos("X", Ty::Any), pos("Y", Ty::Any), opt("condition", Ty::Any, Lit::None), varkw("kwargs")];
    CORRELATION, "correlation", [pos("X", Ty::Any), pos("Y", Ty::Any), opt("condition", Ty::Any, Lit::None), varkw("kwargs")];
    CMOMENT, "cmoment", [pos("X", Ty::Any), pos("n", Ty::Any), opt("condition", Ty::Any, Lit::None), kwonly("evaluate", Ty::Any, Lit::Bool(true)), varkw("kwargs")];
    SMOMENT, "smoment", [pos("X", Ty::Any), pos("n", Ty::Any), opt("condition", Ty::Any, Lit::None), varkw("kwargs")];
    SKEWNESS, "skewness", [pos("X", Ty::Any), opt("condition", Ty::Any, Lit::None), varkw("kwargs")];
    KURTOSIS, "kurtosis", [pos("X", Ty::Any), opt("condition", Ty::Any, Lit::None), varkw("kwargs")];
    FACTORIAL_MOMENT, "factorial_moment", [pos("X", Ty::Any), pos("n", Ty::Any), opt("condition", Ty::Any, Lit::None), varkw("kwargs")];
    MEDIAN, "median", [pos("X", Ty::Any), opt("evaluate", Ty::Any, Lit::Bool(true)), varkw("kwargs")];
    COSKEWNESS, "coskewness", [pos("X", Ty::Any), pos("Y", Ty::Any), pos("Z", Ty::Any), opt("condition", Ty::Any, Lit::None), varkw("kwargs")];
}
