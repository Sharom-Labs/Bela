//! `sympy.simplify.radsimp`: `radsimp`, `collect` and its relatives
//! (`rcollect`, `collect_const`, `collect_sqrt`, `collect_abs`),
//! `fraction`/`numer`/`denom`, `rad_rationalize` and `split_surds`.
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use bela_core::{Error, Expr, Node};

use super::{evaluate_flag, expr};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs};
use crate::value::Value;

pub static RADSIMP: Op = Op::function(
    "radsimp",
    "sympy.simplify.radsimp.radsimp",
    &[
        pos("expr", Ty::Expr),
        opt("symbolic", Ty::Truthy, Lit::Bool(true)),
        opt("max_terms", Ty::Int, Lit::Int(4)),
    ],
    Ty::Expr,
    radsimp,
);
pub static FRACTION: Op = Op::function(
    "fraction",
    "sympy.simplify.radsimp.fraction",
    &[
        pos("expr", Ty::Expr),
        opt("exact", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    fraction,
);
pub static NUMER: Op = Op::function(
    "numer",
    "sympy.simplify.radsimp.numer",
    &[
        pos("expr", Ty::Expr),
        opt("exact", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Expr,
    numer,
);
pub static DENOM: Op = Op::function(
    "denom",
    "sympy.simplify.radsimp.denom",
    &[
        pos("expr", Ty::Expr),
        opt("exact", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Expr,
    denom,
);
pub static RAD_RATIONALIZE: Op = Op::function(
    "rad_rationalize",
    "sympy.simplify.radsimp.rad_rationalize",
    &[pos("num", Ty::Expr), pos("den", Ty::Expr)],
    Ty::Any,
    rad_rationalize,
);
pub static SPLIT_SURDS: Op = Op::function(
    "split_surds",
    "sympy.simplify.radsimp.split_surds",
    &[pos("expr", Ty::Expr)],
    Ty::Any,
    split_surds,
);
pub static COLLECT_CONST: Op = Op::function(
    "collect_const",
    "sympy.simplify.radsimp.collect_const",
    &[
        pos("expr", Ty::Expr),
        varargs("vars", Ty::Expr),
        kwonly("Numbers", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Expr,
    collect_const,
);
pub static COLLECT_SQRT: Op = Op::function(
    "collect_sqrt",
    "sympy.simplify.radsimp.collect_sqrt",
    &[pos("expr", Ty::Expr), opt("evaluate", Ty::Any, Lit::None)],
    Ty::Any,
    collect_sqrt,
);
pub static COLLECT_ABS: Op = Op::function(
    "collect_abs",
    "sympy.simplify.radsimp.collect_abs",
    &[pos("expr", Ty::Basic)],
    Ty::Expr,
    collect_abs,
);
pub static RCOLLECT: Op = Op::function(
    "rcollect",
    "sympy.simplify.radsimp.rcollect",
    &[pos("expr", Ty::Basic), varargs("vars", Ty::Basic)],
    Ty::Expr,
    rcollect,
);
pub static COLLECT: Op = Op::function(
    "collect",
    "sympy.simplify.radsimp.collect",
    COLLECT_PARAMS,
    Ty::Any,
    collect,
);

pub const COLLECT_PARAMS: &[crate::op::Param] = &[
    pos("expr", Ty::Expr),
    pos("syms", Ty::Any),
    opt("func", Ty::Callable, Lit::None),
    opt("evaluate", Ty::Any, Lit::None),
    opt("exact", Ty::Any, Lit::Bool(false)),
    opt("distribute_order_term", Ty::Truthy, Lit::Bool(true)),
];

/// `radsimp(expr, symbolic=True, max_terms=4)`. SymPy compares `nrad >
/// max_terms` only once a denominator has radicals: a `max_terms` an int
/// can't be compared with fails there.
fn radsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (max_terms, error) = match a.given(2) {
        Some(m) => match ctx.host.binary_type_error(">", &Value::int(1), m)? {
            None => {
                let n = ctx.host.int(m)?;
                let n = n.to_i64().map_or(i64::MAX, |n| n.max(0));
                (usize::try_from(n).unwrap_or(usize::MAX), None)
            }
            Some(msg) => (usize::MAX, Some(msg)),
        },
        None => (4, None),
    };
    let e = ctx.sympify_expr(&a.value(0))?;
    let symbolic = match a.given(1) {
        Some(s) => ctx.truthy(s)?,
        None => true,
    };
    let c = ctx.core;
    let r = bela_simplify::radsimp::with_max_terms_error(error, || {
        ctx.detached(|| c.radsimp(&e, symbolic, max_terms))
    })?;
    Ok(expr(r))
}

fn fraction_of(ctx: &Ctx<'_>, a: &Args) -> Result<(Expr, Expr)> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let exact = a.truthy(ctx, 1)?;
    Ok(ctx.core.fraction_pub(&e, exact))
}

fn fraction(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (n, d) = fraction_of(ctx, a)?;
    Ok(Value::Tuple(vec![expr(n), expr(d)]))
}

fn numer(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(expr(fraction_of(ctx, a)?.0))
}

fn denom(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(expr(fraction_of(ctx, a)?.1))
}

fn rad_rationalize(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    // `if not den.is_Add: return num, den`, both as given.
    match a.value(1) {
        Value::Expr(d) if matches!(d.node(), Node::Add(_)) => {}
        Value::Expr(_) => return Ok(Value::Tuple(vec![a.value(0), a.value(1)])),
        // A str is sympified, as `Ty::Expr` does for the Python adapter
        // (the catalog's strings are expressions).
        Value::Str(_) => {
            let d = a.expr(ctx, 1)?;
            if !matches!(d.node(), Node::Add(_)) {
                return Ok(Value::Tuple(vec![a.value(0), Value::Expr(d)]));
            }
        }
        v @ (Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::None) => {
            return Err(NativeError::Core(Error::Attribute(format!(
                "'{}' object has no attribute 'is_Add'",
                ctx.host.type_name(&v)
            ))));
        }
        _ => {}
    }
    let (n, d) = (a.expr(ctx, 0)?, a.expr(ctx, 1)?);
    let (x, y) = ctx.core.rad_rationalize(&n, &d)?;
    Ok(Value::Tuple(vec![expr(x), expr(y)]))
}

fn split_surds(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    let (g, x, y) = ctx.core.split_surds(&e)?;
    Ok(Value::Tuple(vec![expr(g), expr(x), expr(y)]))
}

fn collect_const(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vars = a.varargs_exprs(ctx)?;
    let e = ctx.sympify_expr(&a.value(0))?;
    let numbers = match a.given(2) {
        Some(n) => ctx.truthy(n)?,
        None => true,
    };
    Ok(expr(ctx.core.collect_const(&e, &vars, numbers)?))
}

/// `collect_sqrt(expr, evaluate=None)`: an expression, or the terms (a
/// tuple) and the number of terms with a square root.
fn collect_sqrt(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let evaluate = evaluate_flag(ctx, &a.value(1))?;
    let e = ctx.sympify_expr(&a.value(0))?;
    let c = ctx.core;
    if evaluate {
        return Ok(expr(c.collect_sqrt(&e)?));
    }
    let (ts, n) = c.collect_sqrt_terms(&e)?;
    Ok(Value::Tuple(vec![
        Value::Tuple(ts.into_iter().map(expr).collect()),
        Value::int(n as i64),
    ]))
}

fn collect_abs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let c = ctx.core;
    Ok(expr(ctx.detached_value(|| c.collect_abs(&e))?))
}

fn rcollect(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let vars = a.varargs_exprs(ctx)?;
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.rcollect_vars(&e, &vars))?))
}

/// The symbols `collect` collects in: a list, tuple, set or SymPy
/// `Tuple` gives its items, anything else is one symbol.
fn collect_syms(ctx: &Ctx<'_>, syms: &Value) -> Result<Vec<Expr>> {
    let items: Vec<Value> = match syms {
        Value::List(xs) | Value::Tuple(xs) => xs.clone(),
        Value::Expr(e) if matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _)) => {
            e.args().iter().cloned().map(Value::Expr).collect()
        }
        Value::Foreign(_) if ctx.host.type_name(syms) == "set" => {
            ctx.host.iter_items(syms, false)?.unwrap_or_default()
        }
        v => vec![v.clone()],
    };
    items.iter().map(|s| ctx.sympify_expr(s)).collect()
}

/// `collect(expr, syms, evaluate, exact)` in the engine: the expression,
/// or the `(key, value)` pairs.
fn collect_raw(
    ctx: &Ctx<'_>,
    e: &Expr,
    syms: &[Expr],
    evaluate: bool,
    exact: Option<bool>,
    distribute: bool,
) -> Result<std::result::Result<Expr, Vec<(Expr, Expr)>>> {
    let c = ctx.core;
    match ctx.detached(|| c.collect_opts(e, syms, evaluate, exact, distribute)) {
        Err(Error::InvalidArgument(m)) if m == "Can not collect noncommutative symbol" => {
            Err(NativeError::Core(Error::Attribute(m)))
        }
        r => Ok(r?),
    }
}

fn pairs(ps: Vec<(Expr, Expr)>) -> Value {
    Value::Dict(ps.into_iter().map(|(k, v)| (expr(k), expr(v))).collect())
}

/// `collect(expr, syms, func=None, evaluate=None, exact=False,
/// distribute_order_term=True)`.
pub fn collect_values(
    ctx: &Ctx<'_>,
    e: &Value,
    syms: &Value,
    func: &Value,
    evaluate: &Value,
    exact: &Value,
    distribute: Option<&Value>,
) -> Result<Value> {
    let e = ctx.sympify_expr(e)?;
    let syms = collect_syms(ctx, syms)?;
    let distribute = match distribute {
        Some(d) => ctx.truthy(d)?,
        None => true,
    };
    let evaluate = evaluate_flag(ctx, evaluate)?;
    let exact = match exact {
        Value::None => None,
        x => Some(ctx.host.strict_bool(x, "exact")?),
    };
    if func.is_none() {
        return Ok(
            match collect_raw(ctx, &e, &syms, evaluate, exact, distribute)? {
                Ok(r) => expr(r),
                Err(ps) => pairs(ps),
            },
        );
    }
    let c = ctx.core;
    let symbol_like = |s: &Expr| -> Result<bool> {
        Ok(matches!(s.node(), Node::Symbol(_)) || matches!(c.neg(s)?.node(), Node::Symbol(_)))
    };
    let mut all_symbols = true;
    for s in &syms {
        all_symbols &= symbol_like(s)?;
    }
    if exact.is_none() || !all_symbols {
        return Err(NativeError::Core(Error::Unsupported(
            "collect with func= for non-symbols or exact=None".into(),
        )));
    }
    if !evaluate {
        let ps = match collect_raw(ctx, &e, &syms, false, exact, distribute)? {
            Err(ps) => ps,
            Ok(r) => vec![(r, c.integer(1))],
        };
        let mut out = vec![];
        for (k, v) in ps {
            out.push((expr(k), ctx.host.call(func, vec![expr(v)])?));
        }
        return Ok(Value::Dict(out));
    }
    collect_rec(ctx, &e, &syms, func, exact, distribute).map(expr)
}

fn collect(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    collect_values(
        ctx,
        &a.value(0),
        &a.value(1),
        &a.value(2),
        &a.value(3),
        &a.value(4),
        a.given(5),
    )
}

/// `Add(*args)`, `Mul(*args)` as the classes build them (unevaluated under
/// `evaluate(False)`).
fn add_of(ctx: &Ctx<'_>, args: Vec<Expr>) -> Result<Expr> {
    let c = ctx.core;
    if bela_core::parameters::evaluate() {
        Ok(c.add(args)?)
    } else {
        Ok(c.add_unevaluated(args)?)
    }
}

fn mul_of(ctx: &Ctx<'_>, args: Vec<Expr>) -> Result<Expr> {
    let c = ctx.core;
    if bela_core::parameters::evaluate() {
        Ok(c.mul(args)?)
    } else {
        Ok(c.mul_unevaluated(args)?)
    }
}

/// `collect` with `func` applied to every coefficient, through sums,
/// products and powers.
fn collect_rec(
    ctx: &Ctx<'_>,
    e: &Expr,
    syms: &[Expr],
    func: &Value,
    exact: Option<bool>,
    distribute: bool,
) -> Result<Expr> {
    let c = ctx.core;
    let class = bela_core::order::class_name(e);
    let rec_args = |e: &Expr| -> Result<Vec<Expr>> {
        e.args()
            .iter()
            .map(|a| collect_rec(ctx, a, syms, func, exact, distribute))
            .collect()
    };
    let mut e = e.clone();
    match class {
        "Add" => e = add_of(ctx, rec_args(&e)?)?,
        "Mul" => return mul_of(ctx, rec_args(&e)?),
        "Pow" => {
            let args = e.args();
            let base = collect_rec(ctx, &args[0], syms, func, exact, distribute)?;
            return if bela_core::parameters::evaluate() {
                Ok(c.pow(&base, &args[1])?)
            } else {
                Ok(c.pow_unevaluated(&base, &args[1])?)
            };
        }
        _ => {}
    }
    let ps = match collect_raw(ctx, &e, syms, false, exact, distribute)? {
        Err(ps) => ps,
        Ok(r) => vec![(r, c.integer(1))],
    };
    let mut terms = vec![];
    for (k, v) in ps {
        let f = ctx.host.call(func, vec![expr(v)])?;
        let t = ctx.host.mul(c, &expr(k), &f)?;
        terms.push(ctx.convert(&t)?);
    }
    add_of(ctx, terms)
}
