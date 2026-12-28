//! Stateless sequence algorithms over the shared expression records.
use bela_series::prelude::ApproximantsContext as _;
use bela_series::prelude::SequencesOpsContext as _;
use bela_series::prelude::FormalRationalContext as _;
use bela_series::prelude::FormalHypergeometricContext as _;
use bela_series::prelude::AccelerationContext as _;
use bela_series::prelude::FormalHyperContext as _;
use bela_series::prelude::KauersContext as _;
use bela_series::prelude::LimitseqContext as _;
#[allow(unused_imports)]
use bela_series::prelude::*;
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Items, Value};
use std::sync::{Arc, Mutex};
use bela_core::{Error, Expr};
fn expr(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<Expr> {
    if let Some(Value::Expr(e)) = a.given(i) {
        return Ok(e.clone());
    }
    ctx.sympify_expr(&a.value(i))
}
fn optional_expr(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<Option<Expr>> {
    if a.value(i).is_none() {
        Ok(None)
    } else {
        expr(ctx, a, i).map(Some)
    }
}
fn optional(e: Option<Expr>) -> Value {
    e.map_or(Value::None, Value::Expr)
}
fn seq(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match ctx.items(v)? {
        Some(Items::Sequence(v) | Items::Set(v)) => Ok(v),
        Some(Items::Mapping(v)) => Ok(v.into_iter().map(|(k, _)| k).collect()),
        None => Err(Error::Type(format!(
            "'{}' object is not iterable",
            ctx.host.type_name(v)
        ))
        .into()),
    }
}
fn finite_diff_entry(core: &bela_core::Context, values: &[Expr]) -> Result<Value> {
    Ok(Value::Expr(
        core.finite_diff(&values[0], &values[1], &values[2])?,
    ))
}
fn finite_diff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    let v = expr(ctx, a, 1)?;
    if a.value(2).is_none() {
        return Err(Error::Type(format!(
            "unsupported operand type(s) for +: '{}' and 'NoneType'",
            ctx.host.type_name(&a.value(1))
        ))
        .into());
    }
    let inc = expr(ctx, a, 2)?;
    ctx.detached(|| finite_diff_entry(ctx.core, &[e, v, inc]))
}
fn finite_diff_kauers(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    Ok(Value::Expr(
        ctx.detached(|| ctx.core.finite_diff_kauers(&e))?,
    ))
}
fn richardson(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    let k = expr(ctx, a, 1)?;
    let n = a.int(ctx, 2)?;
    let count = a.int(ctx, 3)?;
    Ok(Value::Expr(
        ctx.detached(|| ctx.core.richardson(&e, &k, n, count))?,
    ))
}
fn shanks(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    let k = expr(ctx, a, 1)?;
    let n = a.int(ctx, 2)?;
    let m = a.int(ctx, 3)?;
    Ok(Value::Expr(ctx.detached(|| ctx.core.shanks(&e, &k, n, m))?))
}
fn approximants(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let values = seq(ctx, &a.value(0))?
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let x = match a.value(1) {
        Value::Builtin("x") => ctx.core.symbol("x"),
        value => ctx.sympify_expr(&value)?,
    };
    let simplify = a.truthy(ctx, 2)?;
    let mut it = ctx.core.approximants(values, &x, simplify);
    Ok(Value::Iter(Arc::new(Mutex::new(Box::new(move || {
        Ok(it.next_term()?.map(Value::Expr))
    })))))
}
fn difference_delta(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    let n = optional_expr(ctx, a, 1)?;
    if a.value(2).is_none() {
        return Err(
            Error::Attribute("'NoneType' object has no attribute 'is_number'".into()).into(),
        );
    }
    let step = expr(ctx, a, 2)?;
    Ok(Value::Expr(ctx.detached(|| {
        ctx.core.difference_delta(&e, n.as_ref(), &step)
    })?))
}
fn limit_seq(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let e = match &value {
        Value::Expr(e) => e.clone(),
        _ => {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'free_symbols'",
                ctx.host.type_name(&value)
            ))
            .into());
        }
    };
    let n = optional_expr(ctx, a, 1)?;
    let trials = a.int(ctx, 2)?;
    // `for i in range(trials)`: a negative count makes no trial.
    let trials = usize::try_from(trials.max(0))
        .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?;
    Ok(optional(
        ctx.detached(|| ctx.core.limit_seq(&e, n.as_ref(), trials))?,
    ))
}
fn dominant(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    let n = expr(ctx, a, 1)?;
    Ok(optional(ctx.detached(|| ctx.core.dominant(&e, &n))?))
}
fn contains(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    let other = expr(ctx, a, 1)?;
    Ok(ctx
        .detached(|| ctx.core.order_contains(&e, &other))?
        .map_or(Value::None, Value::Bool))
}
fn as_expr_variables(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    // The given pairs as passed, by sympified variable: SymPy returns them
    // from `dict(order_symbols)` as Python tuples of the original objects
    // (a later duplicate variable replacing the earlier point).
    let mut given: Vec<(Expr, Value, Value)> = vec![];
    let symbols = if a.value(1).is_none() {
        None
    } else {
        Some(
            seq(ctx, &a.value(1))?
                .iter()
                .map(|v| {
                    let pair = seq(ctx, v)?;
                    if pair.len() != 2 {
                        return Err(Error::InvalidArgument(
                            "expected (variable, point) pairs".into(),
                        )
                        .into());
                    }
                    let var = ctx.sympify_expr(&pair[0])?;
                    match given.iter_mut().find(|(k, _, _)| *k == var) {
                        Some(entry) => entry.2 = pair[1].clone(),
                        None => given.push((var.clone(), pair[0].clone(), pair[1].clone())),
                    }
                    Ok((var, ctx.sympify_expr(&pair[1])?))
                })
                .collect::<Result<Vec<_>>>()?,
        )
    };
    let from_dict = symbols.is_some();
    let (e, mut pairs) = ctx.core.order_as_expr_variables_pub(&e, symbols)?;
    if !from_dict {
        let pairs = pairs
            .into_iter()
            .map(|(v, p)| ctx.core.tuple(&[v, p]).map(Value::Expr))
            .collect::<bela_core::Result<Vec<_>>>()?;
        return Ok(Value::Tuple(vec![Value::Expr(e), Value::Tuple(pairs)]));
    }
    let mut seen = vec![];
    pairs.retain(|(v, _)| {
        let first = !seen.contains(v);
        seen.push(v.clone());
        first
    });
    let pairs = pairs
        .into_iter()
        .map(|(v, p)| match given.iter().find(|(k, _, _)| *k == v) {
            Some((_, var, point)) => Value::Tuple(vec![var.clone(), point.clone()]),
            None => Value::Tuple(vec![Value::Expr(v), Value::Expr(p)]),
        })
        .collect();
    Ok(Value::Tuple(vec![Value::Expr(e), Value::Tuple(pairs)]))
}
fn triple(result: Option<(Expr, Expr, Expr)>) -> Value {
    result.map_or(Value::None, |(a, b, c)| {
        Value::Tuple(vec![Value::Expr(a), Value::Expr(b), Value::Expr(c)])
    })
}
fn rational_algorithm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = expr(ctx, a, 0)?;
    let x = expr(ctx, a, 1)?;
    let k = expr(ctx, a, 2)?;
    let order = a.int(ctx, 3)?;
    let full = a.truthy(ctx, 4)?;
    // `for i in range(order + 1)`: nothing to try for a negative order.
    let Ok(order) = usize::try_from(order) else {
        return Ok(Value::None);
    };
    // SymPy returns the derivative count `i` as a Python int.
    Ok(ctx
        .detached(|| ctx.core.fps_rational_algorithm(&f, &x, &k, order, full))?
        .map_or(Value::None, |(a, b, c)| {
            let i = match c.as_number().and_then(|n| n.as_integer()) {
                Some(i) => Value::Int(i.clone()),
                None => Value::Expr(c),
            };
            Value::Tuple(vec![Value::Expr(a), Value::Expr(b), i])
        }))
}
fn rational_independent(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let terms = seq(ctx, &a.value(0))?
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let x = expr(ctx, a, 1)?;
    Ok(Value::List(
        ctx.core
            .fps_rational_independent(&terms, &x)?
            .into_iter()
            .map(Value::Expr)
            .collect(),
    ))
}
fn hyper_algorithm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = expr(ctx, a, 0)?;
    let x = expr(ctx, a, 1)?;
    let k = expr(ctx, a, 2)?;
    let order = a.int(ctx, 3)?;
    let order = usize::try_from(order)
        .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?;
    Ok(triple(ctx.detached(|| {
        ctx.core.fps_hyper_algorithm(&f, &x, &k, order)
    })?))
}
fn rsolve_hypergeometric(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    for i in [2, 3] {
        let value = a.value(i);
        if !matches!(value, Value::Expr(_)) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'subs'",
                ctx.host.type_name(&value)
            ))
            .into());
        }
    }
    let f = expr(ctx, a, 0)?;
    let x = expr(ctx, a, 1)?;
    let p = expr(ctx, a, 2)?;
    let q = expr(ctx, a, 3)?;
    let k = expr(ctx, a, 4)?;
    let m = a.int(ctx, 5)?;
    Ok(triple(ctx.detached(|| {
        ctx.core.fps_rsolve_hypergeometric(&f, &x, &p, &q, &k, m)
    })?))
}

pub static FINITE_DIFF: Op = Op::function(
    "finite_diff",
    "sympy.series.kauers.finite_diff",
    &[
        pos("expression", Ty::Any),
        pos("variable", Ty::Any),
        opt("increment", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    finite_diff,
)
.fast(crate::Fast::Exprs(finite_diff_entry));

pub static FINITE_DIFF_KAUERS: Op = Op::function(
    "finite_diff_kauers",
    "sympy.series.kauers.finite_diff_kauers",
    &[pos("sum", Ty::Any)],
    Ty::Any,
    finite_diff_kauers,
);

pub static RICHARDSON: Op = Op::function(
    "richardson",
    "sympy.series.acceleration.richardson",
    &[
        pos("A", Ty::Any),
        pos("k", Ty::Any),
        pos("n", Ty::Any),
        pos("N", Ty::Any),
    ],
    Ty::Any,
    richardson,
);

pub static SHANKS: Op = Op::function(
    "shanks",
    "sympy.series.acceleration.shanks",
    &[
        pos("A", Ty::Any),
        pos("k", Ty::Any),
        pos("n", Ty::Any),
        opt("m", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    shanks,
);

pub static APPROXIMANTS: Op = Op::function(
    "approximants",
    "sympy.series.approximants.approximants",
    &[
        pos("l", Ty::Any),
        opt("X", Ty::Any, Lit::Name("x")),
        opt("simplify", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    approximants,
);

pub static DIFFERENCE_DELTA: Op = Op::function(
    "difference_delta",
    "sympy.series.limitseq.difference_delta",
    &[
        pos("expr", Ty::Any),
        opt("n", Ty::Any, Lit::None),
        opt("step", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    difference_delta,
);

pub static LIMIT_SEQ: Op = Op::function(
    "limit_seq",
    "sympy.series.limitseq.limit_seq",
    &[
        pos("expr", Ty::Any),
        opt("n", Ty::Any, Lit::None),
        opt("trials", Ty::Any, Lit::Int(5)),
    ],
    Ty::Any,
    limit_seq,
);

pub static DOMINANT: Op = Op::function(
    "dominant",
    "sympy.series.limitseq.dominant",
    &[pos("expr", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    dominant,
);

pub static ORDER_CONTAINS: Op = Op::method(
    "Order.contains",
    "sympy.series.order.Order.contains",
    "Order",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    contains,
);

pub static ORDER_AS_EXPR_VARIABLES: Op = Op::method(
    "Order.as_expr_variables",
    "sympy.series.order.Order.as_expr_variables",
    "Order",
    &[pos("self", Ty::Any), pos("order_symbols", Ty::Any)],
    Ty::Any,
    as_expr_variables,
);

pub static RATIONAL_ALGORITHM: Op = Op::function(
    "rational_algorithm",
    "sympy.series.formal.rational_algorithm",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        pos("k", Ty::Any),
        opt("order", Ty::Any, Lit::Int(4)),
        opt("full", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    rational_algorithm,
);

pub static RATIONAL_INDEPENDENT: Op = Op::function(
    "rational_independent",
    "sympy.series.formal.rational_independent",
    &[pos("terms", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    rational_independent,
);

pub static HYPER_ALGORITHM: Op = Op::function(
    "hyper_algorithm",
    "sympy.series.formal.hyper_algorithm",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        pos("k", Ty::Any),
        opt("order", Ty::Any, Lit::Int(4)),
    ],
    Ty::Any,
    hyper_algorithm,
);

pub static RSOLVE_HYPERGEOMETRIC: Op = Op::function(
    "rsolve_hypergeometric",
    "sympy.series.formal.rsolve_hypergeometric",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        pos("P", Ty::Any),
        pos("Q", Ty::Any),
        pos("k", Ty::Any),
        pos("m", Ty::Any),
    ],
    Ty::Any,
    rsolve_hypergeometric,
);

fn gruntz_compare_entry(core: &bela_core::Context, v: &[Expr]) -> Result<Value> {
    Ok(Value::Str(core.gruntz_compare(&v[0], &v[1], &v[2])?.into()))
}
fn gruntz_limitinf_entry(core: &bela_core::Context, v: &[Expr]) -> Result<Value> {
    Ok(Value::Expr(core.gruntz_limitinf(&v[0], &v[1])?))
}
fn gruntz_mrv_leadterm_entry(core: &bela_core::Context, v: &[Expr]) -> Result<Value> {
    let (c, power) = core.gruntz_mrv_leadterm(&v[0], &v[1])?;
    Ok(Value::Tuple(vec![Value::Expr(c), Value::Expr(power)]))
}
fn gruntz_sign_entry(core: &bela_core::Context, v: &[Expr]) -> Result<Value> {
    let out = core.gruntz_sign(&v[0], &v[1])?;
    Ok(match out.as_number() {
        Some(bela_core::Number::Integer(i)) => Value::Int(i.clone()),
        _ => Value::Expr(out),
    })
}
fn gruntz_compare(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = [expr(ctx, a, 0)?, expr(ctx, a, 1)?, expr(ctx, a, 2)?];
    ctx.detached(|| gruntz_compare_entry(ctx.core, &v))
}
fn gruntz_limitinf(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = [expr(ctx, a, 0)?, expr(ctx, a, 1)?];
    ctx.detached(|| gruntz_limitinf_entry(ctx.core, &v))
}
fn gruntz_mrv_leadterm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = [expr(ctx, a, 0)?, expr(ctx, a, 1)?];
    ctx.detached(|| gruntz_mrv_leadterm_entry(ctx.core, &v))
}
fn gruntz_sign(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Value::Expr(e) = a.value(0) else {
        return Err(Error::Type("e should be an instance of Basic".into()).into());
    };
    let v = [e, expr(ctx, a, 1)?];
    ctx.detached(|| gruntz_sign_entry(ctx.core, &v))
}
pub static GRUNTZ_COMPARE: Op = Op::function(
    "compare",
    "sympy.series.gruntz.compare",
    &[pos("a", Ty::Any), pos("b", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    gruntz_compare,
)
.fast(crate::Fast::Exprs(gruntz_compare_entry));
pub static GRUNTZ_LIMITINF: Op = Op::function(
    "limitinf",
    "sympy.series.gruntz.limitinf",
    &[pos("e", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    gruntz_limitinf,
)
.fast(crate::Fast::Exprs(gruntz_limitinf_entry));
pub static GRUNTZ_MRV_LEADTERM: Op = Op::function(
    "mrv_leadterm",
    "sympy.series.gruntz.mrv_leadterm",
    &[pos("e", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    gruntz_mrv_leadterm,
)
.fast(crate::Fast::Exprs(gruntz_mrv_leadterm_entry));
pub static GRUNTZ_SIGN: Op = Op::function(
    "sign",
    "sympy.series.gruntz.sign",
    &[pos("e", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    gruntz_sign,
)
.fast(crate::Fast::Exprs(gruntz_sign_entry));

fn pow_heuristics(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = expr(ctx, a, 0)?;
    if receiver.args().len() != 4 {
        return Err(Error::InvalidArgument(format!(
            "not enough values to unpack (expected 4, got {})",
            receiver.args().len()
        ))
        .into());
    }
    let value = a.value(1);
    let Value::Expr(e) = &value else {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'base'",
            ctx.host.type_name(&value)
        ))
        .into());
    };
    if !matches!(e.node(), bela_core::Node::Pow(_)) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'base'",
            ctx.host.type_name(&value)
        ))
        .into());
    }
    let [_, z, z0, dir] = receiver.args() else {
        unreachable!("four arguments, as checked above")
    };
    let dir = match dir.node() {
        bela_core::Node::Symbol(s) if s.name() == "-" => "-",
        _ => "+",
    };
    Ok(ctx
        .detached(|| ctx.core.limit_pow_heuristics(e, z, z0, dir))?
        .map_or(Value::None, Value::Expr))
}
pub static LIMIT_POW_HEURISTICS: Op = Op::method(
    "Limit.pow_heuristics",
    "sympy.series.limits.Limit.pow_heuristics",
    "Limit",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    pow_heuristics,
);

fn moveup(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = expr(ctx, a, 1)?;
    let replacement = ctx
        .core
        .func(bela_core::Func::Exp, std::slice::from_ref(&x))?;
    let map = [(x, replacement)].into_iter().collect();
    let out = crate::context::expression_args::items(ctx, &a.value(0))?
        .into_iter()
        .map(|value| {
            let Value::Expr(e) = value else {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'xreplace'",
                    ctx.host.type_name(&value)
                ))
                .into());
            };
            let mut v = ctx.detached(|| bela_core::subs::xreplace_user(&[e], &map))?;
            Ok(Value::Expr(v.remove(0)))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::List(out))
}
pub static MOVEUP: Op = Op::function(
    "moveup",
    "sympy.series.gruntz.moveup",
    &[pos("l", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    moveup,
);

macro_rules! coeff_mul_shape {
    ($id:ident, $class:literal, $parameter:literal) => {
        pub static $id: Op = Op::method(
            concat!($class, ".coeff_mul"),
            concat!("sympy.series.sequences.", $class, ".coeff_mul"),
            $class,
            &[pos("self", Ty::Any), pos($parameter, Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let receiver = a.value(0);
                if $class == "EmptySequence" {
                    return Ok(receiver);
                }
                let e = expr(ctx, a, 0)?;
                let coeff = expr(ctx, a, 1)?;
                if $class == "SeqBase" {
                    if coeff.is_one() {
                        return Ok(Value::Expr(e));
                    }
                    if bela_series::sequences::seq_class(&e).is_some() {
                        let rational = !coeff.is_zero()
                            && matches!(
                                coeff.as_number(),
                                Some(
                                    bela_core::Number::Integer(_)
                                        | bela_core::Number::Rational(_)
                                )
                            );
                        return Err(Error::Attribute(format!(
                            "'{}' object has no attribute '{}'",
                            bela_core::order::class_name(&e),
                            if rational {
                                "as_coeff_Mul"
                            } else {
                                "as_base_exp"
                            }
                        ))
                        .into());
                    }
                    return Ok(Value::Expr(ctx.core.mul([e, coeff])?));
                }
                Ok(Value::Expr(ctx.core.seq_coeff_mul(&e, &coeff)?))
            },
        );
    };
}
coeff_mul_shape!(SEQPER_COEFF_MUL, "SeqPer", "coeff");
coeff_mul_shape!(SEQFORMULA_COEFF_MUL, "SeqFormula", "coeff");
coeff_mul_shape!(EMPTYSEQUENCE_COEFF_MUL, "EmptySequence", "coeff");
coeff_mul_shape!(SEQBASE_COEFF_MUL, "SeqBase", "other");

pub static HEURISTICS: Op = Op::function(
    "heuristics",
    "sympy.series.limits.heuristics",
    &[
        pos("e", Ty::Any),
        pos("z", Ty::Any),
        pos("z0", Ty::Any),
        pos("dir", Ty::Str),
    ],
    Ty::Any,
    |ctx, a| {
        let (e, z, z0) = (expr(ctx, a, 0)?, expr(ctx, a, 1)?, expr(ctx, a, 2)?);
        let direction = ctx.string(&a.value(3), "dir")?;
        Ok(optional(ctx.detached(|| {
            ctx.core.heuristics(&e, &z, &z0, &direction)
        })?))
    },
);
fn function_head(ctx: &Ctx<'_>, v: &Value) -> Result<bela_core::function::FunctionHead> {
    match ctx.host.function_reference(v)? {
        Some(bela_core::raw::FunctionRef::Head(head)) => Ok(head),
        _ => Err(Error::Type("expected a function class".into()).into()),
    }
}
macro_rules! recurrence_shape {
    ($id:ident, $name:literal, $method:ident) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.series.formal.", $name),
            &[pos("DE", Ty::Any), pos("r", Ty::Any), pos("k", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let (de, r, k) = (
                    expr(ctx, a, 0)?,
                    function_head(ctx, &a.value(1))?,
                    expr(ctx, a, 2)?,
                );
                Ok(Value::Expr(ctx.detached(|| ctx.core.$method(&de, &r, &k))?))
            },
        );
    };
}
recurrence_shape!(EXP_RE, "exp_re", fps_exp_re);
recurrence_shape!(HYPER_RE, "hyper_re", fps_hyper_re);
pub static SIMPLE_DE: Op = Op::function(
    "simpleDE",
    "sympy.series.formal.simpleDE",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        pos("g", Ty::Any),
        opt("order", Ty::Any, Lit::Int(4)),
    ],
    Ty::Any,
    |ctx, a| {
        let (f, x, g) = (
            expr(ctx, a, 0)?,
            expr(ctx, a, 1)?,
            function_head(ctx, &a.value(2))?,
        );
        let order = ctx.index(&a.value(3), "order")?;
        let order = usize::try_from(order)
            .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?;
        let c = ctx.core.clone();
        let mut state = c.fps_simple_de(&f, &x, &g, order);
        Ok(Value::Iter(Arc::new(Mutex::new(Box::new(move || {
            Ok(c.fps_simple_de_next(&mut state)?
                .map(|(de, order)| Value::Tuple(vec![Value::Expr(de), Value::int(order as i64)])))
        })))))
    },
);

pub static SOLVE_DE: Op = Op::function(
    "solve_de",
    "sympy.series.formal.solve_de",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        pos("DE", Ty::Any),
        pos("order", Ty::Any),
        pos("g", Ty::Any),
        pos("k", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let (f, x, de) = (expr(ctx, a, 0)?, expr(ctx, a, 1)?, expr(ctx, a, 2)?);
        let order = if ctx.core.free_symbols(&de).iter().any(|s| s != &x) {
            usize::try_from(ctx.index(&a.value(3), "order")?)
                .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?
        } else {
            0
        };
        let (g, k) = (function_head(ctx, &a.value(4))?, expr(ctx, a, 5)?);
        Ok(triple(ctx.detached(|| {
            ctx.core.fps_solve_de(&f, &x, &de, order, &g, &k)
        })?))
    },
);
