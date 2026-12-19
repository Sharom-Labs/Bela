//! `posify(eq)` (`sympy.simplify.simplify`) and `nfloat(expr, n=15,
//! exponent=False, dkeys=False)` (`sympy.core.function`): SymPy's
//! container handling over values, the expression work in the engine
//! (`Context::posify_pub`, `Context::nfloat_opts`).
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use bela_core::order::sympy_args;
use bela_core::{Compound, Error, Expr, Node};

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static POSIFY: Op = Op::function(
    "posify",
    "sympy.simplify.simplify.posify",
    &[pos("eq", Ty::Any)],
    Ty::Any,
    posify,
);

pub static NFLOAT: Op = Op::function(
    "nfloat",
    "sympy.core.function.nfloat",
    &[
        pos("expr", Ty::Any),
        opt("n", Ty::Any, Lit::Int(15)),
        opt("exponent", Ty::Truthy, Lit::Bool(false)),
        opt("dkeys", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    nfloat,
);

fn mapping(reps: Vec<(Expr, Expr)>) -> Value {
    Value::Dict(
        reps.into_iter()
            .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
            .collect(),
    )
}

/// `posify(eq)`: `(eq, {dummy: symbol})`, the symbols of unknown sign
/// replaced by positive dummies. `sympify` keeps a list a list: its items
/// are posified together (`e.atoms(Symbol)` of each, then `subs`), and
/// the result is a list.
fn posify(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let c = ctx.core;
    // `sympify` keeps a list a list (its items sympified, a nested list a
    // list).
    let eq = match a.value(0) {
        Value::List(xs) => Value::List(
            xs.iter()
                .map(|x| match x {
                    Value::List(_) => Ok(x.clone()),
                    x => ctx.sympify(x),
                })
                .collect::<Result<_>>()?,
        ),
        v => ctx.sympify(&v)?,
    };
    let items = match eq {
        Value::Expr(e) => {
            let (r, reps) = c.posify_pub(&e)?;
            return Ok(Value::Tuple(vec![Value::Expr(r), mapping(reps)]));
        }
        Value::List(items) => items,
        other => match crate::context::iterable_items::iterable_items(ctx, &other)? {
            Some(items) => items,
            None => {
                let e = ctx.convert(&other)?;
                let (r, reps) = c.posify_pub(&e)?;
                return Ok(Value::Tuple(vec![Value::Expr(r), mapping(reps)]));
            }
        },
    };
    // `syms = syms.union(e.atoms(Symbol))`
    let mut exprs = Vec::with_capacity(items.len());
    let mut syms: Vec<Expr> = vec![];
    for it in &items {
        let Value::Expr(e) = it else {
            return Err(NativeError::Core(Error::Attribute(format!(
                "'{}' object has no attribute 'atoms'",
                ctx.host.type_name(it)
            ))));
        };
        for n in bela_core::traverse::post_order(std::slice::from_ref(e)) {
            if matches!(n.node(), Node::Symbol(s) if !s.is_wild_function()) && !syms.contains(&n) {
                syms.push(n);
            }
        }
        exprs.push(e.clone());
    }
    bela_core::order::ordered(&mut syms);
    // `reps.update({v: k for k, v in posify(s)[1].items()})`
    let mut reps: Vec<(Expr, Expr)> = vec![];
    for s in &syms {
        for (d, s) in c.posify_pub(s)?.1 {
            reps.push((s, d));
        }
    }
    let mut out = Vec::with_capacity(exprs.len());
    for e in &exprs {
        out.push(Value::Expr(c.subs_dict(e, &reps)?));
    }
    Ok(Value::Tuple(vec![
        Value::List(out),
        mapping(reps.into_iter().map(|(s, d)| (d, s)).collect()),
    ]))
}

/// The options of `nfloat`, passed down unchanged.
struct NfloatOpts {
    n: Value,
    exponent: bool,
    dkeys: bool,
}

fn nfloat(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = NfloatOpts {
        n: a.value(1),
        exponent: a.truthy(ctx, 2)?,
        dkeys: a.truthy(ctx, 3)?,
    };
    nfloat_value(ctx, &a.value(0), &o)
}

/// `nfloat(expr, **kw)` of a value.
fn nfloat_value(ctx: &Ctx<'_>, v: &Value, o: &NfloatOpts) -> Result<Value> {
    // `MatrixBase`: `expr.applyfunc(lambda e: nfloat(e, **kw))`.
    let explicit = match v {
        value if crate::owner::native_result(&value) => true,
        Value::Expr(e) => bela_matrices::expressions::is_explicit(e),
        Value::Foreign(_) => {
            crate::owner::boolean_host(ctx.host, "matrix.call.is_explicit_matrix", v)
        }
        _ => false,
    };
    if explicit {
        let mut m = crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
            ctx.core,
            ctx.host,
            "matrix.data",
            v,
        )?;
        for x in m.data.iter_mut() {
            *x = nfloat_expr(ctx, x, o)?;
        }
        return crate::owner::query_host(
            ctx.core,
            ctx.host,
            "matrix.call.matrix_like",
            v,
            &[crate::owner::snapshot("matrix.storage-read", m)],
        );
    }
    // `iterable(expr, exclude=str)`: dicts by their items, a `Basic` by
    // its arguments, any other container rebuilt as its type.
    match v {
        Value::Str(_) => {}
        Value::Dict(kv) => return Ok(Value::Dict(nfloat_items(ctx, kv, o)?)),
        Value::List(xs) => return Ok(Value::List(nfloat_all(ctx, xs, o)?)),
        Value::Tuple(xs) => return Ok(Value::Tuple(nfloat_all(ctx, xs, o)?)),
        Value::Set(xs) => return Ok(Value::Set(nfloat_all(ctx, xs, o)?)),
        Value::Expr(e) => {
            if let Some(dict) = basic_container(e) {
                return nfloat_basic_container(ctx, e, dict, o).map(Value::Expr);
            }
        }
        Value::Foreign(_) if ctx.string_value(v).is_none() => match ctx.host.items(v)? {
            Some(Items::Mapping(kv)) => {
                let items = nfloat_items(ctx, &kv, o)?;
                let cls = ctx.host.class_of(v)?;
                let pairs = items
                    .into_iter()
                    .map(|(k, x)| Value::Tuple(vec![k, x]))
                    .collect();
                return ctx.call_value(&cls, vec![Value::List(pairs)]);
            }
            Some(Items::Set(xs) | Items::Sequence(xs)) => {
                let xs = nfloat_all(ctx, &xs, o)?;
                let cls = ctx.host.class_of(v)?;
                return ctx.call_value(&cls, vec![Value::List(xs)]);
            }
            None => {}
        },
        _ => {}
    }
    let rv = ctx.sympify_expr(v)?;
    nfloat_expr(ctx, &rv, o).map(Value::Expr)
}

fn nfloat_all(ctx: &Ctx<'_>, xs: &[Value], o: &NfloatOpts) -> Result<Vec<Value>> {
    xs.iter().map(|x| nfloat_value(ctx, x, o)).collect()
}

/// A dict's items: the values (and with `dkeys` the keys) done.
fn nfloat_items(
    ctx: &Ctx<'_>,
    kv: &[(Value, Value)],
    o: &NfloatOpts,
) -> Result<Vec<(Value, Value)>> {
    kv.iter()
        .map(|(k, x)| {
            let k = if o.dkeys {
                nfloat_value(ctx, k, o)?
            } else {
                k.clone()
            };
            Ok((k, nfloat_value(ctx, x, o)?))
        })
        .collect()
}

/// Whether `e` is an iterable SymPy container nfloat rebuilds from its
/// arguments (`Tuple`, `FiniteSet`), and whether it is a `Dict`.
fn basic_container(e: &Expr) -> Option<bool> {
    match e.node() {
        Node::Compound(Compound::Tuple | Compound::FiniteSet, _) => Some(false),
        _ if bela_core::order::class_name(e) == "Dict" => Some(true),
        _ => None,
    }
}

/// `expr.func(*[nfloat(a) for a in expr.args])` (a `Dict` by its items).
fn nfloat_basic_container(ctx: &Ctx<'_>, e: &Expr, dict: bool, o: &NfloatOpts) -> Result<Expr> {
    let c = ctx.core;
    let args = sympy_args(e);
    let mut out = Vec::with_capacity(args.len());
    for a in &args {
        if dict {
            // `(k, v)` pairs: the value done, the key with `dkeys`.
            let kv = sympy_args(a);
            let key = if o.dkeys {
                nfloat_expr(ctx, &kv[0], o)?
            } else {
                kv[0].clone()
            };
            out.push(c.tuple(&[key, nfloat_expr(ctx, &kv[1], o)?])?);
        } else {
            out.push(nfloat_expr(ctx, a, o)?);
        }
    }
    Ok(c.rebuild(e.node(), out)?)
}

/// `nfloat` of a SymPy object.
fn nfloat_expr(ctx: &Ctx<'_>, e: &Expr, o: &NfloatOpts) -> Result<Expr> {
    if let Some(dict) = basic_container(e) {
        return nfloat_basic_container(ctx, e, dict, o);
    }
    let n = ctx.host.int(&o.n)?;
    let n = n.to_i64().ok_or_else(|| {
        NativeError::Core(Error::Overflow(
            "Python int too large to convert to C ssize_t".into(),
        ))
    })?;
    Ok(ctx.core.nfloat_opts(e, n, o.exponent)?)
}
