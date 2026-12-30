//! `sympy.core.exprtools` and `count_ops`: `factor_terms`, `gcd_terms`
//! (the containers SymPy maps over, then one engine call), and the
//! function `count_ops` (containers summed, anything else sympified).
use bela_simplify::prelude::FactorContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use bela_core::Expr;

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static FACTOR_TERMS: Op = Op::function(
    "factor_terms",
    "sympy.core.exprtools.factor_terms",
    &[
        pos("expr", Ty::Expr),
        opt("radical", Ty::Truthy, Lit::Bool(false)),
        opt("clear", Ty::Truthy, Lit::Bool(false)),
        opt("fraction", Ty::Truthy, Lit::Bool(false)),
        opt("sign", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Expr,
    factor_terms,
);

pub static GCD_TERMS: Op = Op::function(
    "gcd_terms",
    "sympy.core.exprtools.gcd_terms",
    &[
        pos("terms", Ty::Any),
        opt("isprimitive", Ty::Truthy, Lit::Bool(false)),
        opt("clear", Ty::Truthy, Lit::Bool(true)),
        opt("fraction", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Expr,
    gcd_terms,
);

pub static COUNT_OPS: Op = Op::function(
    "count_ops",
    "sympy.core.function.count_ops",
    &[
        pos("expr", Ty::Any),
        opt("visual", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    count_ops,
)
.default_object();

/// The items of a list, tuple or set value (a host set included), with
/// the kind of container to rebuild; None for anything else.
/// A container's items and how to rebuild one of its kind.
type Container = (Vec<Value>, fn(Vec<Value>) -> Value);

fn container(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Container>> {
    Ok(match v {
        Value::List(xs) => Some((xs.clone(), Value::List)),
        Value::Tuple(xs) => Some((xs.clone(), Value::Tuple)),
        Value::Set(xs) => Some((xs.clone(), Value::Set)),
        Value::Foreign(_) => match ctx.host.items(v)? {
            Some(Items::Set(xs)) => Some((xs, Value::Set)),
            _ => None,
        },
        _ => None,
    })
}

/// `factor_terms(expr, radical, clear, fraction, sign)`: common factors
/// pulled out of sums without expanding; the items of a list, tuple or set
/// each done, in a container of the same kind.
fn factor_terms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let flags = [
        a.truthy(ctx, 1)?,
        a.truthy(ctx, 2)?,
        a.truthy(ctx, 3)?,
        a.truthy(ctx, 4)?,
    ];
    fn go(ctx: &Ctx<'_>, v: &Value, f: [bool; 4]) -> Result<Value> {
        if let Some((items, rebuild)) = container(ctx, v)? {
            let done = items
                .iter()
                .map(|x| go(ctx, x, f))
                .collect::<Result<Vec<_>>>()?;
            // `sympify` makes a tuple a `Tuple` (factor_terms rebuilds it
            // with `expr.func`).
            if let Value::Tuple(_) = v {
                let exprs = done
                    .iter()
                    .map(|x| match x {
                        Value::Expr(e) => Some(e.clone()),
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>();
                if let Some(exprs) = exprs {
                    return Ok(Value::Expr(ctx.core.tuple(&exprs)?));
                }
            }
            return Ok(rebuild(done));
        }
        let e = ctx.sympify_expr(v)?;
        let core = ctx.core;
        let r = ctx.detached(|| core.factor_terms_opts(&e, f[0], f[1], f[2], f[3]))?;
        Ok(Value::Expr(r))
    }
    go(ctx, &a.value(0), flags)
}

/// `gcd_terms(terms, isprimitive, clear, fraction)`: a sum (or the terms
/// of a list, tuple or set) over the common factors and denominator of
/// its terms, without expanding; an atom or a non-`Basic` is returned.
fn gcd_terms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let terms = ctx.own_expression(a.value(0))?;
    let (isprimitive, clear, fraction) = (a.truthy(ctx, 1)?, a.truthy(ctx, 2)?, a.truthy(ctx, 3)?);
    let core = ctx.core;
    let (ts, list): (Vec<Expr>, bool) = match &terms {
        Value::Expr(e) => {
            if bela_core::order::sympy_args(e).is_empty() {
                return Ok(terms);
            }
            (vec![e.clone()], false)
        }
        v => match container(ctx, v)? {
            Some((items, _)) => (
                items
                    .iter()
                    .map(|x| ctx.sympify_expr(x))
                    .collect::<Result<Vec<_>>>()?,
                true,
            ),
            None => return Ok(terms),
        },
    };
    let r = ctx.detached(|| core.gcd_terms_api(&ts, list, isprimitive, clear, fraction))?;
    Ok(Value::Expr(r))
}

/// The operations of `v` by name: a dict's keys and values, a container's
/// items, anything else sympified (nothing for what does not sympify to
/// an expression).
fn ops_of(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<(String, num_bigint::BigInt)>> {
    let items = match v {
        Value::Expr(e) => return Ok(ctx.core.count_ops_visual(e)),
        Value::Dict(kv) => Some(Items::Mapping(kv.clone())),
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => Some(Items::Sequence(xs.clone())),
        Value::Foreign(_) => match ctx.host.items(v)? {
            m @ Some(Items::Mapping(_) | Items::Set(_)) => m,
            _ => None,
        },
        _ => None,
    };
    let mut all = vec![];
    match items {
        Some(Items::Mapping(kv)) => {
            for (k, x) in &kv {
                all.extend(ops_of(ctx, k)?);
                all.extend(ops_of(ctx, x)?);
            }
        }
        Some(Items::Sequence(xs) | Items::Set(xs)) => {
            for x in &xs {
                all.extend(ops_of(ctx, x)?);
            }
        }
        None => {
            if let Some(Value::Expr(e)) = ctx.host.try_sympify(ctx.core, v, false)? {
                return Ok(ctx.core.count_ops_visual(&e));
            }
        }
    }
    Ok(all)
}

/// `count_ops(expr, visual=False)`: the number of operations in `expr`;
/// with `visual`, the sum of `OP*count` over the operation symbols.
fn count_ops(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ops = ops_of(ctx, &a.value(0))?;
    if !a.truthy(ctx, 1)? {
        return Ok(Value::Int(bela_core::Integer::from(
            ops.into_iter()
                .map(|(_, n)| n)
                .sum::<num_bigint::BigInt>(),
        )));
    }
    let c = ctx.core;
    let terms = ops
        .into_iter()
        .map(|(name, n)| c.mul([c.symbol(&name), c.integer(n)]))
        .collect::<bela_core::Result<Vec<Expr>>>()?;
    Ok(Value::Expr(c.add(terms)?))
}
