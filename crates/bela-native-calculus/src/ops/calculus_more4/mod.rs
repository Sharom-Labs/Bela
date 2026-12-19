//! Finite differentiation assembled from shared derivative/stencil kernels.
use crate::{
    Value,
    bind::bind,
    context::Items,
    error::Result,
    op::{Lit, Op, Ty, kwonly, pos, varargs},
};
use bela_core::Compound;
use bela_core::Error;
use bela_core::Expr;
use bela_core::Node;
use bela_series::finite_diff::Points;
use bela_series::prelude::FiniteDiffContext as _;
#[allow(unused_imports)]
use bela_series::prelude::*;
static SOLVESET: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("solveset");
fn has_derivative(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Derivative, _))
        || e.args().iter().any(has_derivative)
}
pub static DIFFERENTIATE_FINITE: Op = Op::function(
    "differentiate_finite",
    "sympy.calculus.finite_diff.differentiate_finite",
    &[
        pos("expr", Ty::Any),
        varargs("symbols", Ty::Any),
        kwonly("points", Ty::Any, Lit::Int(1)),
        kwonly("x0", Ty::Any, Lit::None),
        kwonly("wrt", Ty::Any, Lit::None),
        kwonly("evaluate", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        let v = a.value(0);
        if !matches!(v, Value::Expr(_)) && !c.host.has_attr(&v, "is_Derivative") {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'is_Derivative'",
                c.host.type_name(&v)
            ))
            .into());
        }
        let expr = c.sympify_expr(&v)?;
        let evaluate = !has_derivative(&expr) && a.truthy(c, 5)?;
        let op = &super::calculus::EXPR_DIFF;
        let mut args = vec![v];
        args.extend(a.varargs.iter().cloned());
        let d = op.run(
            c,
            &bind(op, args, vec![("evaluate", Value::Bool(evaluate))])?,
        )?;
        let d = c.sympify_expr(&d)?;
        let p = a.value(2);
        let seq = match c.items(&p)? {
            Some(Items::Sequence(xs) | Items::Set(xs)) => Some(xs),
            Some(Items::Mapping(xs)) => Some(xs.into_iter().map(|(k, _)| k).collect()),
            None => None,
        };
        let points = if let Some(xs) = seq {
            Points::List(
                xs.iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<_>>()?,
            )
        } else {
            Points::Step(c.sympify_expr(&p)?)
        };
        let x0 = if a.value(3).is_none() {
            None
        } else {
            Some(c.sympify_expr(&a.value(3))?)
        };
        let wrt = if a.value(4).is_none() {
            None
        } else {
            Some(c.sympify_expr(&a.value(4))?)
        };
        if evaluate {
            c.host.deprecation_warning("\n        The evaluate flag to differentiate_finite() is deprecated.\n\n        evaluate=True expands the intermediate derivatives before computing\n        differences, but this usually not what you want, as it does not\n        satisfy the product rule.\n        ","1.5","deprecated-differentiate_finite-evaluate",2)?;
        }
        let out = c
            .core
            .as_finite_diff(&d, &points, x0.as_ref(), wrt.as_ref())?;
        Ok(Value::Expr(if evaluate {
            out
        } else {
            c.core.finite_diff_subs(&out, &points)?
        }))
    },
);

pub static MONOTONICITY_HELPER: Op = Op::function(
    "monotonicity_helper",
    "sympy.calculus.singularities.monotonicity_helper",
    &[
        pos("expression", Ty::Any),
        pos("predicate", Ty::Any),
        crate::op::opt("interval", Ty::Any, Lit::Name("Reals")),
        crate::op::opt("symbol", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let e = c.sympify_expr(&a.value(0))?;
        let free = c.core.free_symbols(&e);
        let symbol = a.value(3);
        if symbol.is_none() && free.len() > 1 {
            return Err(Error::NotImplemented(
                "The function has not yet been implemented for all multivariate expressions."
                    .into(),
            )
            .into());
        }
        let variable = if c.truthy(&symbol)? {
            c.sympify_expr(&symbol)?
        } else {
            free.into_iter()
                .next()
                .unwrap_or_else(|| c.core.symbol("x"))
        };
        let diff = &super::calculus::EXPR_DIFF;
        let derivative = diff.run(
            c,
            &bind::<String>(
                diff,
                vec![Value::Expr(e), Value::Expr(variable.clone())],
                vec![],
            )?,
        )?;
        let condition = c.host.call(&a.value(1), vec![derivative])?;
        let op = &SOLVESET;
        let domain = c.core.set_singleton(Compound::Reals);
        let interval = if matches!(a.value(2), Value::Builtin("Reals")) {
            domain.clone()
        } else {
            c.sympify_expr(&a.value(2))?
        };
        let solution = op.run(
            c,
            &bind::<String>(
                op,
                vec![condition, Value::Expr(variable), Value::Expr(domain)],
                vec![],
            )?,
        )?;
        let solution = c.sympify_expr(&solution)?;
        Ok(c.core
            .set_is_subset(&interval, &solution)?
            .map_or(Value::None, Value::Bool))
    },
);
