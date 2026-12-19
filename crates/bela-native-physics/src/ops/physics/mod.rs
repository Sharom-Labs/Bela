//! `sympy.physics.quantum`'s entry points over values: `qapply`,
//! `couple` and `uncouple`. The algorithms run in the engine
//! (`bela_physics::quantum`); its quantum classes may be defined by
//! the host (the engine calls their methods through the quantum registry),
//! so the kernels only read the arguments as SymPy's functions do.
#[allow(unused_imports)]
use bela_physics::prelude::*;

use bela_core::Expr;
use bela_physics::quantum::Opts;
use bela_physics::quantum::QArg;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::value::Value;

pub static QAPPLY: Op = Op::function(
    "qapply",
    "sympy.physics.quantum.qapply.qapply",
    &[pos("e", Ty::Basic), varkw("options")],
    Ty::Any,
    qapply,
);

pub static COUPLE: Op = Op::function(
    "couple",
    "sympy.physics.quantum.spin.couple",
    &[
        pos("expr", Ty::Expr),
        opt("jcoupling_list", Ty::Any, Lit::None),
    ],
    Ty::Any,
    couple,
);

pub static UNCOUPLE: Op = Op::function(
    "uncouple",
    "sympy.physics.quantum.spin.uncouple",
    &[
        pos("expr", Ty::Expr),
        opt("jn", Ty::Any, Lit::None),
        opt("jcoupling_list", Ty::Any, Lit::None),
    ],
    Ty::Any,
    uncouple,
);

/// A value as the quantum algorithms' argument: Python's scalars and
/// containers by kind, SymPy objects as expressions, any other host
/// object sympified if it can be (else opaque, as the engine never looks
/// into it).
fn qarg(ctx: &Ctx<'_>, v: &Value) -> Result<QArg> {
    Ok(match v {
        Value::None => QArg::None,
        Value::Bool(b) => QArg::Bool(*b),
        Value::Int(i) => match i.to_i64() {
            Some(i) => QArg::Int(i),
            None => QArg::Expr(ctx.core.integer(i.clone())),
        },
        Value::Str(s) => QArg::Str(s.to_string()),
        Value::List(xs) | Value::Tuple(xs) => {
            QArg::List(xs.iter().map(|x| qarg(ctx, x)).collect::<Result<_>>()?)
        }
        Value::Set(xs) => QArg::Set(xs.iter().map(|x| qarg(ctx, x)).collect::<Result<_>>()?),
        v => match v.to_expr() {
            Some(e) => QArg::Expr(e),
            None => match ctx.host.try_sympify(ctx.core, v, false)? {
                Some(s) => match s.to_expr() {
                    Some(e) => QArg::Expr(e),
                    None => QArg::Object(0),
                },
                None => QArg::Object(0),
            },
        },
    })
}

/// The `**options` bag, in call order.
fn options(ctx: &Ctx<'_>, a: &Args) -> Result<Opts> {
    a.varkw
        .iter()
        .map(|(k, v)| Ok((k.clone(), qarg(ctx, v)?)))
        .collect()
}

/// `qapply(e, **options)`: `e = _sympify(e)` (strict), then the operators
/// applied to the states.
fn qapply(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e: Expr = ctx.strict_sympify(&a.value(0))?;
    let opts = options(ctx, a)?;
    Ok(Value::Expr(ctx.core.qapply(&e, &opts)?))
}

/// `couple(expr, jcoupling_list=None)`.
fn couple(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let jcoupling = qarg(ctx, &a.value(1))?;
    Ok(Value::Expr(ctx.core.spin_couple(&e, &jcoupling)?))
}

/// `uncouple(expr, jn=None, jcoupling_list=None)`.
fn uncouple(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let jn = qarg(ctx, &a.value(1))?;
    let jcoupling = qarg(ctx, &a.value(2))?;
    Ok(Value::Expr(ctx.core.spin_uncouple(&e, &jn, &jcoupling)?))
}
