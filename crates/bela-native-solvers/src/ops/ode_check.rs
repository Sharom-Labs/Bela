//! `checksysodesol` (`sympy.solvers.ode.subscheck`): whether solutions
//! solve a system of ODEs, by the engine's check
//! (`bela_ode::ode::systems::check`).
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

use bela_core::Expr;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

use crate::context::iterable_items::iterable_items;

pub static CHECKSYSODESOL: Op = Op::function(
    "checksysodesol",
    "sympy.solvers.ode.subscheck.checksysodesol",
    &[
        pos("eqs", Ty::Any),
        pos("sols", Ty::Any),
        opt("func", Ty::Any, Lit::None),
    ],
    Ty::Any,
    checksysodesol,
);

/// SymPy's `list(map(sympify, eq if iterable(eq) else [eq]))`.
fn sympified(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    match iterable_items(ctx, v)? {
        Some(items) => items.iter().map(|x| ctx.sympify_expr(x)).collect(),
        None => Ok(vec![ctx.sympify_expr(v)?]),
    }
}

/// `checksysodesol(eqs, sols, func=None)`: `(passed, [residual per
/// equation])`, a residual of zero being Python's `0`.
fn checksysodesol(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eqs = sympified(ctx, &a.value(0))?;
    let sols = sympified(ctx, &a.value(1))?;
    let func = a.value(2);
    let func = if func.is_none() {
        None
    } else {
        Some(sympified(ctx, &func)?)
    };
    let (ok, residuals) =
        bela_ode::ode::systems::check::checksysodesol(ctx.core, &eqs, &sols, func.as_deref())?;
    let residuals = residuals
        .into_iter()
        .map(|r| r.map_or(Value::Int(0.into()), Value::Expr))
        .collect();
    Ok(Value::Tuple(vec![Value::Bool(ok), Value::List(residuals)]))
}

pub static CHECKODESOL: Op = Op::function(
    "checkodesol",
    "sympy.solvers.ode.subscheck.checkodesol",
    &[
        pos("ode", Ty::Any),
        pos("sol", Ty::Any),
        opt("func", Ty::Any, Lit::None),
        opt("order", Ty::Any, Lit::Str("auto")),
        opt("solve_for_func", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    checkodesol,
);

fn check_result(out: bela_ode::ode::CheckOut) -> Value {
    use bela_ode::ode::CheckOut;
    match out {
        CheckOut::One(ok, e) => Value::Tuple(vec![Value::Bool(ok), Value::Expr(e)]),
        CheckOut::IntZero => Value::Tuple(vec![Value::Bool(true), Value::Int(0.into())]),
        CheckOut::Many(xs) => Value::List(xs.into_iter().map(check_result).collect()),
    }
}

fn check_one(
    ctx: &Ctx<'_>,
    ode: &Value,
    sol: &Value,
    func: &Value,
    order: &Value,
    solve: bool,
) -> Result<Value> {
    let ode_expr = ctx.sympify_expr(ode)?;
    // SymPy uses is_sequence(sol, set), not arbitrary iterability: a
    // generator is not a collection of solutions.
    let sequence = (matches!(sol, Value::List(_) | Value::Tuple(_) | Value::Set(_))
        || matrix_owner::get(&(sol)).is_some())
        || matches!(sol, Value::Expr(e) if matches!(e.node(), bela_core::Node::Compound(bela_core::Compound::Tuple, _)) || bela_matrices::expressions::is_explicit(e))
        || ctx.host.has_attr(sol, "__getitem__")
        || ctx
            .host
            .instance_of(sol, &Value::Class("builtins.set".into()))?;
    let items = if sequence {
        iterable_items(ctx, sol)?
    } else {
        None
    };
    let func = if func.is_none() {
        let sols = match &items {
            Some(xs) => xs
                .iter()
                .map(|x| ctx.sympify_expr(x))
                .collect::<Result<Vec<_>>>()?,
            None => vec![ctx.sympify_expr(sol)?],
        };
        bela_ode::ode::subscheck::checkodesol_func(ctx.core, &ode_expr, &sols)?
    } else {
        ctx.sympify_expr(func)?
    };
    if !matches!(func.node(), bela_core::Node::Apply(h, _) if h.is_undefined())
        || func.args().len() != 1
    {
        return Err(bela_core::Error::InvalidArgument(format!(
            "func must be a function of one variable, not {}",
            func
        ))
        .into());
    }
    if let Some(xs) = items {
        let results = xs
            .iter()
            .map(|x| check_one(ctx, ode, x, &Value::None, order, solve))
            .collect::<Result<Vec<_>>>()?;
        return Ok(match sol {
            Value::List(_) => Value::List(results),
            Value::Tuple(_) => Value::Tuple(results),
            Value::Set(_) => Value::Set(results),
            _ => {
                return ctx
                    .host
                    .call(&ctx.host.class_of(sol)?, vec![Value::List(results)]);
            }
        });
    }
    let order =
        if matches!(order, Value::Str(s) if s.as_ref() == "auto") {
            None
        } else {
            Some(usize::try_from(ctx.index(order, "order")?).map_err(|_| {
                bela_core::Error::InvalidArgument("order must be nonnegative".into())
            })?)
        };
    let sol = ctx.sympify_expr(sol)?;
    Ok(check_result(ctx.detached(|| {
        bela_ode::ode::checkodesol_one(ctx.core, &ode_expr, &sol, &func, order, solve)
    })?))
}

fn checkodesol(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if iterable_items(ctx, &a.value(0))?.is_some() {
        let args = crate::bind(
            &CHECKSYSODESOL,
            vec![a.value(0), a.value(1), a.value(2)],
            Vec::<(String, Value)>::new(),
        )?;
        return checksysodesol(ctx, &args);
    }
    check_one(
        ctx,
        &a.value(0),
        &a.value(1),
        &a.value(2),
        &a.value(3),
        ctx.truthy(&a.value(4))?,
    )
}
