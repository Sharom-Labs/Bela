//! `sympy.simplify.trigsimp`: `trigsimp` (its `matching`, `fu`,
//! `groebner`, `combined` and `old` methods), `futrig`, `trigsimp_old`,
//! `trigsimp_groebner` and `Expr.trigsimp`.
use bela_simplify::prelude::FuContext as _;
use bela_simplify::prelude::TrigsimpContext as _;
use bela_simplify::prelude::TrigsimpGroebnerContext as _;
use bela_simplify::prelude::TrigsimpOldContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use bela_core::{Error, Expr, Func, Node, Number};
use bela_polys::orderings::MonomialOrder;
use bela_simplify::trigsimp_groebner::TrigHint;
use bela_simplify::trigsimp_old::OldGroebner;
use bela_simplify::trigsimp_old::OldMethod;

use super::{expr, is_basic};
use crate::bind::{Args, bind};
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varkw};
use crate::value::Value;

pub static TRIGSIMP: Op = Op::function(
    "trigsimp",
    "sympy.simplify.trigsimp.trigsimp",
    &[
        pos("expr", Ty::Expr),
        opt("inverse", Ty::Truthy, Lit::Bool(false)),
        varkw("opts"),
    ],
    Ty::Expr,
    trigsimp,
);
pub static FUTRIG: Op = Op::function(
    "futrig",
    "sympy.simplify.trigsimp.futrig",
    &[
        pos("e", Ty::Expr),
        kwonly("hyper", Ty::Truthy, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    Ty::Expr,
    futrig,
);
pub static TRIGSIMP_OLD: Op = Op::function(
    "trigsimp_old",
    "sympy.simplify.trigsimp.trigsimp_old",
    &[
        pos("expr", Ty::Expr),
        kwonly("first", Ty::Truthy, Lit::Bool(true)),
        varkw("opts"),
    ],
    Ty::Expr,
    trigsimp_old,
);
pub static TRIGSIMP_GROEBNER: Op = Op::function(
    "trigsimp_groebner",
    "sympy.simplify.trigsimp.trigsimp_groebner",
    &[
        pos("expr", Ty::Expr),
        opt("hints", Ty::Any, Lit::EmptyList),
        opt("quick", Ty::Truthy, Lit::Bool(false)),
        opt("order", Ty::Str, Lit::Str("grlex")),
        opt("polynomial", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Expr,
    trigsimp_groebner,
);
pub static EXPR_TRIGSIMP: Op = Op::method(
    "Expr.trigsimp",
    "sympy.core.expr.Expr.trigsimp",
    "Expr",
    &[pos("self", Ty::Basic), varkw("args")],
    Ty::Expr,
    expr_trigsimp,
);

const RELATIONALS: &[&str] = &[
    "Equality",
    "Unequality",
    "StrictLessThan",
    "LessThan",
    "StrictGreaterThan",
    "GreaterThan",
];

/// An option of the `**opts` bag.
fn get<'a>(opts: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    opts.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn pop(opts: &mut Vec<(String, Value)>, key: &str) -> Option<Value> {
    let i = opts.iter().position(|(k, _)| k == key)?;
    Some(opts.remove(i).1)
}

fn flag(ctx: &Ctx<'_>, opts: &[(String, Value)], key: &str) -> Result<bool> {
    get(opts, key).map_or(Ok(false), |v| ctx.truthy(v))
}

fn monomial_order(name: &str) -> Result<MonomialOrder> {
    MonomialOrder::from_name(name).ok_or_else(|| {
        NativeError::Core(Error::InvalidArgument(format!(
            "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got '{name}'"
        )))
    })
}

/// The `order` option (`str(order)`), `grlex` by default.
fn order_of(ctx: &Ctx<'_>, opts: &[(String, Value)]) -> Result<MonomialOrder> {
    match get(opts, "order") {
        Some(o) => monomial_order(&ctx.host.to_str(o)?),
        None => Ok(MonomialOrder::Grlex),
    }
}

/// A function class's `Func` (`tan`, `tanh`, ...).
fn func_of(ctx: &Ctx<'_>, v: &Value) -> Result<Func> {
    let Some(name) = ctx.host.function_class(v) else {
        return Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute '__name__'",
            ctx.host.type_name(v)
        ))));
    };
    Func::from_name(&name).ok_or_else(|| {
        NativeError::Core(Error::Unsupported(format!(
            "trigsimp_groebner with the function {name}"
        )))
    })
}

/// The items of an iterable.
fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        Value::Expr(e) if matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _)) => {
            Ok(e.args().iter().cloned().map(Value::Expr).collect())
        }
        v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))
        }),
    }
}

/// The hints of `trigsimp_groebner`: integers, function classes, tuples
/// `(f, a, b, ...)` and other generators.
fn trig_hints(ctx: &Ctx<'_>, hints: Option<&Value>) -> Result<Vec<TrigHint>> {
    let Some(hints) = hints.filter(|h| !h.is_none()) else {
        return Ok(vec![]);
    };
    let mut out = vec![];
    for h in items(ctx, hints)? {
        match &h {
            Value::Int(i) => out.push(TrigHint::N(i.to_i64().unwrap_or(1))),
            Value::Bool(b) => out.push(TrigHint::N(i64::from(*b))),
            Value::Expr(e) if matches!(e.as_number(), Some(Number::Integer(_))) => {
                let Some(Number::Integer(i)) = e.as_number() else {
                    unreachable!("an integer")
                };
                out.push(TrigHint::N(i.to_i64().unwrap_or(1)));
            }
            v if ctx.host.function_class(v).is_some() => out.push(TrigHint::Func(func_of(ctx, v)?)),
            Value::List(xs) | Value::Tuple(xs) => {
                let f = func_of(ctx, &xs[0])?;
                let args = xs[1..]
                    .iter()
                    .map(|a| ctx.sympify_expr(a))
                    .collect::<Result<Vec<_>>>()?;
                out.push(TrigHint::Sum(f, args));
            }
            v => out.push(TrigHint::Gen(ctx.sympify_expr(v)?)),
        }
    }
    Ok(out)
}

/// `groebnersimp(expr, **opts)` of `trigsimp(method='groebner')`
/// (`combined`: `polynomial=True, hints=[2, tan]`).
fn groebnersimp(ctx: &Ctx<'_>, e: &Expr, opts: &[(String, Value)], combined: bool) -> Result<Expr> {
    let (hints, polynomial) = if combined {
        (vec![TrigHint::N(2), TrigHint::Func(Func::Tan)], true)
    } else {
        (
            trig_hints(ctx, get(opts, "hints"))?,
            flag(ctx, opts, "polynomial")?,
        )
    };
    let quick = flag(ctx, opts, "quick")?;
    let order = order_of(ctx, opts)?;
    let c = ctx.core;
    Ok(ctx.detached(|| c.trigsimp_groebner_deep(e, &hints, quick, order, polynomial))?)
}

fn trigsimp_inverse(ctx: &Ctx<'_>, r: Value) -> Result<Value> {
    if !is_basic(&r) {
        return Ok(r);
    }
    let e = ctx.convert(&r)?;
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.trigsimp(&e, "none", true))?))
}

fn trigsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    trigsimp_values(ctx, &a.value(0), a.given(1), a.varkw.clone())
}

/// `trigsimp(expr, inverse=False, **opts)`.
fn trigsimp_values(
    ctx: &Ctx<'_>,
    v: &Value,
    inverse: Option<&Value>,
    mut opts: Vec<(String, Value)>,
) -> Result<Value> {
    let e = ctx.sympify(v)?;
    if ctx.host.has_attr(&e, "_eval_trigsimp") {
        return ctx.host.call_method(&e, "_eval_trigsimp", vec![], opts);
    }
    let inverse = match inverse {
        Some(i) => ctx.truthy(i)?,
        None => false,
    };
    let c = ctx.core;
    if let Value::Expr(x) = &e
        && let Node::Compound(k, _) = x.node()
        && RELATIONALS.contains(&bela_core::order::class_name(x))
    {
        let args = x.args();
        let side = |s: &Expr| -> Result<Expr> {
            let r = trigsimp_values(ctx, &expr(s.clone()), None, opts.clone())?;
            ctx.convert(&r)
        };
        let (l, r) = (side(&args[0])?, side(&args[1])?);
        return Ok(expr(c.relational(*k, &l, &r)?));
    }
    let old = match pop(&mut opts, "old") {
        Some(o) => ctx.truthy(&o)?,
        None => false,
    };
    let method = if old {
        "old".to_owned()
    } else {
        pop(&mut opts, "deep");
        pop(&mut opts, "recursive");
        match pop(&mut opts, "method") {
            Some(m) => ctx.string(&m, "method")?,
            None => "matching".to_owned(),
        }
    };
    let x = || ctx.convert(&e);
    match method.as_str() {
        "fu" => {
            let r = if opts.is_empty() {
                let x = x()?;
                expr(ctx.detached(|| c.fu(&x))?)
            } else {
                // `fu(x, **opts)`
                let args = crate::bind::bind(&super::fu::FU, vec![e.clone()], opts)?;
                super::fu::FU.run(ctx, &args)?
            };
            if inverse {
                trigsimp_inverse(ctx, r)
            } else {
                Ok(r)
            }
        }
        "groebner" => {
            let r = expr(groebnersimp(ctx, &x()?, &opts, false)?);
            if inverse {
                trigsimp_inverse(ctx, r)
            } else {
                Ok(r)
            }
        }
        "combined" => {
            let g = groebnersimp(ctx, &x()?, &opts, true)?;
            Ok(expr(ctx.detached(|| c.trigsimp(&g, "matching", inverse))?))
        }
        "old" => {
            if flag(ctx, &opts, "recursive")? {
                return Err(NativeError::Core(Error::Unsupported(
                    "trigsimp(old=True, recursive=True)".into(),
                )));
            }
            let deep = flag(ctx, &opts, "deep")?;
            let inner = match get(&opts, "method") {
                Some(m) => ctx.string(m, "method")?,
                None => "matching".to_owned(),
            };
            let kind = match inner.as_str() {
                "groebner" => OldMethod::Groebner,
                "combined" => OldMethod::Combined,
                _ => OldMethod::Matching,
            };
            let g = OldGroebner {
                hints: trig_hints(ctx, get(&opts, "hints"))?,
                quick: flag(ctx, &opts, "quick")?,
                order: order_of(ctx, &opts)?,
                polynomial: flag(ctx, &opts, "polynomial")?,
            };
            let x = x()?;
            let r = expr(c.trigsimp_old(&x, deep, kind, &|v| c.trigsimp_method(v, &inner), &g)?);
            if inverse {
                trigsimp_inverse(ctx, r)
            } else {
                Ok(r)
            }
        }
        "matching" => {
            let x = x()?;
            Ok(expr(ctx.detached(|| c.trigsimp(&x, "matching", inverse))?))
        }
        _ => Err(NativeError::Core(Error::Key(method))),
    }
}

/// `futrig(e, *, hyper=True, **kwargs)`.
fn futrig(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify(&a.value(0))?;
    if !is_basic(&e) {
        return Ok(e);
    }
    let hyper = match a.given(1) {
        Some(h) => ctx.truthy(h)?,
        None => true,
    };
    let x = ctx.convert(&e)?;
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.futrig(&x, hyper))?))
}

/// `trigsimp_old(expr, *, first=True, **opts)`: `trigsimp(expr,
/// old=True, **opts)`.
fn trigsimp_old(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut kw = vec![("old".to_string(), Value::Bool(true))];
    kw.extend(a.varkw.iter().cloned());
    let args = bind(&TRIGSIMP, vec![a.value(0)], kw)?;
    trigsimp(ctx, &args)
}

/// `trigsimp_groebner(expr, hints=[], quick=False, order='grlex',
/// polynomial=False)`.
fn trigsimp_groebner(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let hints = match a.given(1) {
        Some(Value::None) => {
            return Err(NativeError::Core(Error::Type(
                "'NoneType' object is not iterable".into(),
            )));
        }
        Some(h) => trig_hints(ctx, Some(h))?,
        None => vec![],
    };
    let quick = match a.given(2) {
        Some(q) => ctx.host.strict_bool(q, "quick")?,
        None => false,
    };
    // `monomial_key(order)`: a Symbol names its order (`str(order)`).
    let order = match a.given(3) {
        Some(Value::Expr(o)) if matches!(o.node(), bela_core::Node::Symbol(_)) => {
            bela_core::display::to_str(o)
        }
        Some(o) => ctx.string(o, "order")?,
        None => "grlex".into(),
    };
    let polynomial = match a.given(4) {
        Some(p) => ctx.host.strict_bool(p, "polynomial")?,
        None => false,
    };
    let c = ctx.core;
    // SymPy reads `order` only in its `groebner` call: an expression that
    // returns before it comes back with any order.
    let order = match monomial_order(&order) {
        Ok(order) => order,
        Err(err) => {
            if ctx.detached(|| c.trigsimp_groebner_reaches_groebner(&e, &hints))? {
                return Err(err);
            }
            MonomialOrder::Grlex
        }
    };
    Ok(expr(ctx.detached(|| {
        c.trigsimp_groebner(&e, &hints, quick, order, polynomial)
    })?))
}

/// `e.trigsimp(**args)`: `trigsimp(e, **args)`.
fn expr_trigsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = bind(&TRIGSIMP, vec![a.value(0)], a.varkw.clone())?;
    trigsimp(ctx, &args)
}
