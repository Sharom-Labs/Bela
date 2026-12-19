//! Scalar PDE separation and ODE solution post-processing.
use super::solver_helpers::{e, es, list};
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Items, Value};
use bela_core::{Compound, Error};
use bela_ode::ode;
use bela_ode::pde;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

fn separate(ctx: &Ctx<'_>, a: &Args, add: bool) -> Result<Value> {
    let (eq, fun, sep) = (e(ctx, a, 0)?, e(ctx, a, 1)?, es(ctx, &a.value(2))?);
    Ok(ctx
        .detached(|| pde::pde_separate(ctx.core, &eq, &fun, &sep, add))?
        .map_or(Value::None, list))
}
fn pde_separate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let strategy = ctx.string(&a.value(3), "strategy")?;
    let add = match strategy.as_str() {
        "add" => true,
        "mul" => false,
        _ => return Err(Error::InvalidArgument(format!("Unknown strategy: {strategy}")).into()),
    };
    separate(ctx, a, add)
}
fn pde_separate_add(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    separate(ctx, a, true)
}
fn pde_separate_mul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    separate(ctx, a, false)
}
fn solve_ics(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (sols, funcs, constants) = (
        es(ctx, &a.value(0))?,
        es(ctx, &a.value(1))?,
        es(ctx, &a.value(2))?,
    );
    if funcs.is_empty() || funcs[0].args().is_empty() {
        return Err(Error::Index("tuple index out of range".into()).into());
    }
    let Some(Items::Mapping(ics)) = ctx.items(&a.value(3))? else {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'items'",
            ctx.host.type_name(&a.value(3))
        ))
        .into());
    };
    let ics = ics
        .iter()
        .map(|(k, v)| Ok((ctx.sympify_expr(k)?, ctx.sympify_expr(v)?)))
        .collect::<Result<Vec<_>>>()?;
    let out = ctx.detached(|| ode::solve_ics(ctx.core, &sols, &funcs, &constants, &ics))?;
    Ok(Value::Dict(
        out.into_iter()
            .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
            .collect(),
    ))
}
fn odesimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ode, eq, func) = (e(ctx, a, 0)?, e(ctx, a, 1)?, e(ctx, a, 2)?);
    let hint = ctx.string(&a.value(3), "hint")?;
    let mut out = ctx.detached(|| ode::odesimp(ctx.core, &ode, &eq, &func, &hint))?;
    Ok(if out.len() == 1 {
        Value::Expr(out.remove(0))
    } else {
        list(out)
    })
}
fn invert(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, y, x) = (e(ctx, a, 0)?, e(ctx, a, 1)?, e(ctx, a, 2)?);
    let domain = match a.value(3) {
        Value::Builtin("Complexes") => ctx.core.set_singleton(Compound::Complexes),
        value => ctx.sympify_expr(&value)?,
    };
    let (p, q) = ctx.detached(|| ctx.core.invert_dom(&f, &y, &x, &domain))?;
    Ok(Value::Tuple(vec![Value::Expr(p), Value::Expr(q)]))
}
pub static PDE_SEPARATE: Op = Op::function(
    "pde_separate",
    "sympy.solvers.pde.pde_separate",
    &[
        pos("eq", Ty::Any),
        pos("fun", Ty::Any),
        pos("sep", Ty::Any),
        opt("strategy", Ty::Any, Lit::Str("mul")),
    ],
    Ty::Any,
    pde_separate,
);
pub static PDE_SEPARATE_ADD: Op = Op::function(
    "pde_separate_add",
    "sympy.solvers.pde.pde_separate_add",
    &[pos("eq", Ty::Any), pos("fun", Ty::Any), pos("sep", Ty::Any)],
    Ty::Any,
    pde_separate_add,
);
pub static PDE_SEPARATE_MUL: Op = Op::function(
    "pde_separate_mul",
    "sympy.solvers.pde.pde_separate_mul",
    &[pos("eq", Ty::Any), pos("fun", Ty::Any), pos("sep", Ty::Any)],
    Ty::Any,
    pde_separate_mul,
);
pub static SOLVE_ICS: Op = Op::function(
    "solve_ics",
    "sympy.solvers.ode.ode.solve_ics",
    &[
        pos("sols", Ty::Any),
        pos("funcs", Ty::Any),
        pos("constants", Ty::Any),
        pos("ics", Ty::Any),
    ],
    Ty::Any,
    solve_ics,
);
pub static ODESIMP: Op = Op::function(
    "odesimp",
    "sympy.solvers.ode.ode.odesimp",
    &[
        pos("ode", Ty::Any),
        pos("eq", Ty::Any),
        pos("func", Ty::Any),
        pos("hint", Ty::Any),
    ],
    Ty::Any,
    odesimp,
);
pub static INVERT: Op = Op::function(
    "_invert",
    "sympy.solvers.solveset._invert",
    &[
        pos("f_x", Ty::Any),
        pos("y", Ty::Any),
        pos("x", Ty::Any),
        opt("domain", Ty::Any, Lit::Name("Complexes")),
    ],
    Ty::Any,
    invert,
);
