//! `Expr`'s simplification methods: `ratsimp`, `radsimp`, `nsimplify`,
//! `powsimp`, `collect`, `gammasimp` and `combsimp`, each SymPy's function
//! of the receiver.

use super::heuristics::{nsimplify_values, powsimp_call};
use super::radsimp::collect_values;
use crate::bind::{Args, bind};
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

const SELF: crate::op::Param = pos("self", Ty::Basic);

pub static EXPR_RATSIMP: Op = Op::method(
    "Expr.ratsimp",
    "sympy.core.expr.Expr.ratsimp",
    "Expr",
    &[SELF],
    Ty::Expr,
    ratsimp,
);
pub static EXPR_GAMMASIMP: Op = Op::method(
    "Expr.gammasimp",
    "sympy.core.expr.Expr.gammasimp",
    "Expr",
    &[SELF],
    Ty::Expr,
    gammasimp,
);
pub static EXPR_COMBSIMP: Op = Op::method(
    "Expr.combsimp",
    "sympy.core.expr.Expr.combsimp",
    "Expr",
    &[SELF],
    Ty::Expr,
    combsimp,
);
pub static EXPR_RADSIMP: Op = Op::method(
    "Expr.radsimp",
    "sympy.core.expr.Expr.radsimp",
    "Expr",
    &[SELF, varkw("kwargs")],
    Ty::Expr,
    radsimp,
);
pub static EXPR_NSIMPLIFY: Op = Op::method(
    "Expr.nsimplify",
    "sympy.core.expr.Expr.nsimplify",
    "Expr",
    &[
        SELF,
        opt("constants", Ty::Any, Lit::EmptyTuple),
        opt("tolerance", Ty::Any, Lit::None),
        opt("full", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Expr,
    nsimplify,
);
pub static EXPR_POWSIMP: Op = Op::method(
    "Expr.powsimp",
    "sympy.core.expr.Expr.powsimp",
    "Expr",
    &[SELF, varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Expr,
    powsimp,
);
pub static EXPR_COLLECT: Op = Op::method(
    "Expr.collect",
    "sympy.core.expr.Expr.collect",
    "Expr",
    &[
        SELF,
        pos("syms", Ty::Any),
        opt("func", Ty::Callable, Lit::None),
        opt("evaluate", Ty::Truthy, Lit::Bool(true)),
        opt("exact", Ty::Any, Lit::Bool(false)),
        opt("distribute_order_term", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    collect,
);

/// The same operation's kernel on `(self, *positional, **kwargs)`.
fn call(
    ctx: &Ctx<'_>,
    op: &'static Op,
    positional: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let args = bind(op, positional, kwargs)?;
    op.run(ctx, &args)
}

fn ratsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    call(ctx, &super::RATSIMP, vec![a.value(0)], vec![])
}

fn gammasimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    call(ctx, &super::GAMMASIMP, vec![a.value(0)], vec![])
}

fn combsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    call(ctx, &super::COMBSIMP, vec![a.value(0)], vec![])
}

fn radsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    call(ctx, &super::RADSIMP, vec![a.value(0)], a.varkw.clone())
}

fn nsimplify(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    nsimplify_values(
        ctx,
        &a.value(0),
        Some(&a.value(1)),
        &a.value(2),
        &a.value(3),
        &Value::None,
        None,
    )
}

fn powsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    powsimp_call(ctx, a.varargs.clone(), a.varkw.clone(), a.value(0))
}

fn collect(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let evaluate = a.given(3).cloned().unwrap_or(Value::Bool(true));
    collect_values(
        ctx,
        &a.value(0),
        &a.value(1),
        &a.value(2),
        &evaluate,
        &a.value(4),
        a.given(5),
    )
}
