//! Hypergeometric parameter data, independent of the Python helper classes.
use bela_core::Error;
use bela_core::Expr;
use bela_simplify::hyperexpand::GFn;
use bela_simplify::hyperexpand::HyperFn;
use bela_simplify::prelude::HyperexpandContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::op::{Op, Ty, pos};
use crate::{Result, Value};

// Function helper receivers already carry their parameter tuples in their
// expression arguments. Runtime records provide the same fields to C without
// a Python constructor. Other inputs retain the host's attribute protocol.
pub fn parameters(
    ctx: &Ctx<'_>,
    value: &Value,
    owner: &str,
    names: &[&str],
) -> Result<Vec<Vec<Expr>>> {
    if let Value::Expr(e) = value
        && bela_core::order::class_name(e) == owner
        && e.args().len() == names.len()
        && e.args().iter().all(|field| {
            matches!(
                field.node(),
                bela_core::Node::Compound(bela_core::Compound::Tuple, _)
            )
        })
    {
        return Ok(e.args().iter().map(|field| field.args().to_vec()).collect());
    }
    let fields = match value {
        Value::Expr(e)
            if bela_core::order::class_name(e) == owner && e.args().len() == names.len() =>
        {
            e.args().iter().cloned().map(Value::Expr).collect()
        }
        _ => names
            .iter()
            .map(|name| ctx.host.get_attr(value, name))
            .collect::<Result<Vec<_>>>()?,
    };
    fields
        .into_iter()
        .map(|field| {
            let items = match &field {
                Value::List(xs) | Value::Tuple(xs) => xs.clone(),
                Value::Expr(e)
                    if matches!(
                        e.node(),
                        bela_core::Node::Compound(bela_core::Compound::Tuple, _)
                    ) =>
                {
                    e.args().iter().cloned().map(Value::Expr).collect()
                }
                _ => ctx.host.iter_items(&field, false)?.ok_or_else(|| {
                    Error::Type(format!(
                        "'{}' object is not iterable",
                        ctx.host.type_name(&field)
                    ))
                })?,
            };
            items.iter().map(|value| ctx.sympify_expr(value)).collect()
        })
        .collect()
}

fn hyper(ctx: &Ctx<'_>, value: &Value) -> Result<HyperFn> {
    let mut lists = parameters(ctx, value, "Hyper_Function", &["ap", "bq"])?;
    let bq = lists.pop().unwrap();
    Ok(HyperFn {
        ap: lists.pop().unwrap(),
        bq,
    })
}

fn gamma(ctx: &Ctx<'_>, value: &Value) -> Result<Value> {
    let native = matches!(value, Value::Expr(e) if bela_core::order::class_name(e) == "Hyper_Function")
        || matches!(value, Value::RuntimeObject(o) if o.class == "sympy.simplify.hyperexpand.Hyper_Function");
    if native {
        return Ok(Value::int(ctx.core.hx_gamma(&hyper(ctx, value)?) as i64));
    }
    ctx.host.get_attr(value, "gamma")
}

macro_rules! parameter_query {
    ($name:ident, $owner:literal, $method:literal, $kernel:ident) => {
        pub static $name: Op = Op::method(
            concat!($owner, ".", $method),
            concat!("sympy.simplify.hyperexpand.", $owner, ".", $method),
            $owner,
            &[pos("self", Ty::Any)],
            Ty::Any,
            $kernel,
        );
    };
}
parameter_query!(
    HYPER_INVARIANTS,
    "Hyper_Function",
    "build_invariants",
    invariants
);
parameter_query!(MEIJER_BUCKETS, "G_Function", "compute_buckets", buckets);

pub static HYPER_DIFFICULTY: Op = Op::method(
    "Hyper_Function.difficulty",
    "sympy.simplify.hyperexpand.Hyper_Function.difficulty",
    "Hyper_Function",
    &[pos("self", Ty::Any), pos("func", Ty::Any)],
    Ty::Any,
    difficulty,
);

fn invariants(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = hyper(ctx, &a.value(0))?;
    let (g, ap, bq) = ctx.core.hx_invariants(&f);
    let g = if matches!(a.value(0), Value::Expr(e) if bela_core::order::class_name(&e) == "Hyper_Function")
        || matches!(a.value(0), Value::RuntimeObject(o) if o.class == "sympy.simplify.hyperexpand.Hyper_Function")
    {
        Value::int(g as i64)
    } else {
        gamma(ctx, &a.value(0))?
    };
    let tuples = |items: Vec<(Expr, usize)>| {
        Value::Tuple(
            items
                .into_iter()
                .map(|(m, n)| Value::Tuple(vec![Value::Expr(m), Value::int(n as i64)]))
                .collect(),
        )
    };
    Ok(Value::Tuple(vec![g, tuples(ap), tuples(bq)]))
}

fn difficulty(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (origin_gamma, target_gamma) = (gamma(ctx, &a.value(0))?, gamma(ctx, &a.value(1))?);
    let different =
        if matches!(origin_gamma, Value::Foreign(_)) || matches!(target_gamma, Value::Foreign(_)) {
            ctx.truthy(&ctx.host.rich_compare("!=", &origin_gamma, &target_gamma)?)?
        } else {
            !ctx.host.eq(&origin_gamma, &target_gamma)?
        };
    if different {
        return Ok(Value::int(-1));
    }
    let (origin, target) = (hyper(ctx, &a.value(0))?, hyper(ctx, &a.value(1))?);
    // With no parameters SymPy's accumulator is still an ordinary int.
    if origin.ap.is_empty() && origin.bq.is_empty() && target.ap.is_empty() && target.bq.is_empty()
    {
        return Ok(Value::int(0));
    }
    Ok(ctx
        .core
        .hx_parameter_difficulty(&origin, &target)?
        .map(Value::Expr)
        .unwrap_or_else(|| Value::int(-1)))
}

fn buckets(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut lists = parameters(ctx, &a.value(0), "G_Function", &["an", "ap", "bm", "bq"])?;
    let (bq, bm, ap, an) = (
        lists.pop().unwrap(),
        lists.pop().unwrap(),
        lists.pop().unwrap(),
        lists.pop().unwrap(),
    );
    let g = GFn { an, ap, bm, bq };
    Ok(Value::Tuple(
        ctx.core
            .hx_compute_buckets(&g)?
            .into_iter()
            .map(|bucket| {
                Value::Dict(
                    bucket
                        .into_iter()
                        .map(|(key, values)| {
                            (
                                Value::Expr(key),
                                Value::List(values.into_iter().map(Value::Expr).collect()),
                            )
                        })
                        .collect(),
                )
            })
            .collect(),
    ))
}
