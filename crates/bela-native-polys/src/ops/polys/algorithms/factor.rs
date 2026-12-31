//! `factor`, `sqf`, `factor_list` and `sqf_list` (`_generic_factor`,
//! `_generic_factor_list`): the options processed here, the factoring in
//! the engine (`Context::factor_opts`, `factor_list_opts`, ...).
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiFactorizationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_core::Expr;
use bela_polytools::poly::Mult;

use super::options::{Options, allowed_flags};
use super::polify::from_poly;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, kwonly, pos, varargs, varkw};
use crate::value::Value;

pub static FACTOR: Op = Op::function(
    "factor",
    "sympy.polys.polytools.factor",
    &[
        pos("f", Ty::Expr),
        varargs("gens", Ty::Expr),
        kwonly("deep", Ty::Truthy, Lit::Bool(false)),
        varkw("args"),
    ],
    Ty::Any,
    factor,
);

pub static SQF: Op = Op::function(
    "sqf",
    "sympy.polys.polytools.sqf",
    &[pos("f", Ty::Expr), varargs("gens", Ty::Expr), varkw("args")],
    Ty::Any,
    sqf,
);

pub static FACTOR_LIST: Op = Op::function(
    "factor_list",
    "sympy.polys.polytools.factor_list",
    &[pos("f", Ty::Expr), varargs("gens", Ty::Expr), varkw("args")],
    Ty::Any,
    factor_list,
);

pub static SQF_LIST: Op = Op::function(
    "sqf_list",
    "sympy.polys.polytools.sqf_list",
    &[pos("f", Ty::Expr), varargs("gens", Ty::Expr), varkw("args")],
    Ty::Any,
    sqf_list,
);

/// Pop keyword `name` from `args`, read by truth.
fn pop_flag(
    ctx: &Ctx<'_>,
    args: &mut Vec<(String, Value)>,
    name: &str,
    default: bool,
) -> Result<bool> {
    match args.iter().position(|(k, _)| k == name) {
        Some(i) => {
            let (_, v) = args.remove(i);
            ctx.truthy(&v)
        }
        None => Ok(default),
    }
}

/// `options.allowed_flags(args, flags)` and `build_options(gens, args)`
/// as the engine's options.
fn opts(
    ctx: &Ctx<'_>,
    gens: &[Value],
    args: &[(String, Value)],
    flags: &[&str],
) -> Result<bela_polytools::options::PolyOpts> {
    allowed_flags(args, flags)?;
    Ok(Options::build(ctx, gens, args)?.poly_opts())
}

fn mult(ctx: &Ctx<'_>, k: Mult) -> Value {
    match k {
        Mult::Py(k) => Value::int(k),
        Mult::Ex(e) => {
            let _ = ctx;
            Value::Expr(e)
        }
    }
}

/// `factor(f, *gens, deep=False, **args)`.
fn factor(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let deep = a.truthy(ctx, a.op.index("deep").expect("deep"))?;
    let mut args = a.varkw.clone();
    let fraction = pop_flag(ctx, &mut args, "fraction", true)?;
    let o = bela_polytools::options::PolyOpts {
        fraction,
        ..opts(ctx, &a.varargs, &args, &[])?
    };
    if let Some(p) = ctx.poly_of(&f)? {
        let core = ctx.core;
        return rebuild(ctx, p, |e| core.factor_opts(e, &o, deep));
    }
    factor_each(ctx, &f, &o, deep)
}

/// `_symbolic_factor` of a poly: `expr.func(*[_symbolic_factor(arg) for
/// arg in expr.args])`, the poly of the factored expression in its
/// generators (over the domain it then constructs).
fn rebuild(
    ctx: &Ctx<'_>,
    (p, pure): (bela_polytools::poly::Poly, bool),
    f: impl FnOnce(&Expr) -> bela_core::Result<Expr> + Send,
) -> Result<Value> {
    let core = ctx.core;
    let e = core.poly_as_expr(&p);
    let r = ctx.detached(|| f(&e))?;
    let o = bela_polytools::options::PolyOpts::with_gens(&p.gens);
    Ok(Value::poly(core.poly_new_opts(&r, &o)?, pure))
}

/// `_symbolic_factor` of an expression, or of each item of a list or
/// tuple (rebuilt as the same kind).
fn factor_each(
    ctx: &Ctx<'_>,
    f: &Value,
    o: &bela_polytools::options::PolyOpts,
    deep: bool,
) -> Result<Value> {
    match f {
        Value::List(xs) => {
            return Ok(Value::List(
                xs.iter()
                    .map(|x| factor_each(ctx, x, o, deep))
                    .collect::<Result<_>>()?,
            ));
        }
        Value::Tuple(xs) => {
            return Ok(Value::Tuple(
                xs.iter()
                    .map(|x| factor_each(ctx, x, o, deep))
                    .collect::<Result<_>>()?,
            ));
        }
        _ => {}
    }
    // Sympification can deliberately retain a foreign object. SymPy's
    // symbolic traversal rebuilds such a node through its own protocol,
    // rather than forcing it into the expression representation.
    let f = ctx.sympify(f)?;
    if matches!(f, Value::Foreign(_)) {
        if let Some(args) = ctx.host.optional_attribute(&f, "args")? {
            let func = ctx.host.get_attr(&f, "func")?;
            if let Some(args) = ctx.host.iter_items(&args, false)? {
                let args = args.iter().map(|x| factor_each(ctx, x, o, deep))
                    .collect::<Result<Vec<_>>>()?;
                return ctx.call_value(&func, args);
            }
        } else if ctx.host.optional_attribute(&f, "__iter__")?.is_some()
            && let Some(items) = ctx.host.iter_items(&f, false)?
        {
            let items = items.iter().map(|x| factor_each(ctx, x, o, deep))
                .collect::<Result<Vec<_>>>()?;
            let class = ctx.host.class_of(&f)?;
            return ctx.call_value(&class, vec![Value::List(items)]);
        } else {
            return Ok(f);
        }
    }
    let e = ctx.convert(&f)?;
    let core = ctx.core;
    Ok(Value::Expr(ctx.detached(|| core.factor_opts(&e, o, deep))?))
}

/// `sqf(f, *gens, **args)`.
fn sqf(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let mut args = a.varkw.clone();
    let fraction = pop_flag(ctx, &mut args, "fraction", true)?;
    let o = bela_polytools::options::PolyOpts {
        fraction,
        ..opts(ctx, &a.varargs, &args, &[])?
    };
    let core = ctx.core;
    if let Some(p) = ctx.poly_of(&f)? {
        return rebuild(ctx, p, |e| core.sqf_opts(e, &o));
    }
    let e = ctx.sympify_expr(&f)?;
    Ok(Value::Expr(ctx.detached(|| core.sqf_opts(&e, &o))?))
}

fn factor_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    generic_factor_list(ctx, a, false)
}

fn sqf_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    generic_factor_list(ctx, a, true)
}

/// `(coeff, [(factor, k)])` of a poly (`F.factor_list()`), polys unless
/// `polys=False`.
fn poly_factor_list(
    ctx: &Ctx<'_>,
    a: &Args,
    f: (bela_polytools::poly::Poly, bool),
    sqf: bool,
) -> Result<Value> {
    let mut args = a.varkw.clone();
    let polys = args
        .iter()
        .position(|(k, _)| k == "polys")
        .map(|i| args.remove(i).1);
    let (mut p, pure) = f;
    if sqf {
        if !a.varargs.is_empty() {
            let opt = Options::build(ctx, &a.varargs, &[])?;
            p = from_poly(ctx, &p, &opt)?;
        }
        for (k, v) in &args {
            if k != "all" {
                return Err(NativeError::Core(Error::Type(format!(
                    "Poly.sqf_list() got an unexpected keyword argument '{k}'"
                ))));
            }
            if ctx.truthy(v)? {
                return Err(NativeError::Core(Error::NotImplemented(
                    "sqf_list(all=True)".into(),
                )));
            }
        }
    } else if !a.varargs.is_empty() {
        let opt = Options::build(ctx, &a.varargs, &args)?;
        p = from_poly(ctx, &p, &opt)?;
    }
    let (c, fs) = if sqf {
        ctx.core.poly_sqf_list_pub(&p)?
    } else {
        ctx.core.poly_factor_list_pub(&p)?
    };
    let as_expr = matches!(polys, Some(Value::Bool(false)));
    let items = fs
        .into_iter()
        .map(|(g, k)| {
            let g = if as_expr {
                Value::Expr(ctx.core.poly_as_expr(&g))
            } else {
                Value::poly(g, pure)
            };
            Value::Tuple(vec![g, Value::int(k as i64)])
        })
        .collect();
    Ok(Value::Tuple(vec![Value::Expr(c), Value::List(items)]))
}

/// `_generic_factor_list(f, gens, args, method)`.
fn generic_factor_list(ctx: &Ctx<'_>, a: &Args, sqf: bool) -> Result<Value> {
    let f = a.value(0);
    if let Some(p) = ctx.poly_of(&f)? {
        return poly_factor_list(ctx, a, p, sqf);
    }
    let e = ctx.sympify_expr(&f)?;
    let o = opts(ctx, &a.varargs, &a.varkw, &["frac", "polys"])?;
    let flag = |name: &str| -> Result<bool> {
        match a.varkw.iter().find(|(k, _)| k == name) {
            Some((_, v)) => ctx.truthy(v),
            None => Ok(false),
        }
    };
    let (polys, frac) = (flag("polys")?, flag("frac")?);
    let core = ctx.core;
    if !polys && !frac {
        let (c, fs) = ctx.detached(|| core.factor_list_opts(&e, sqf, &o))?;
        let items = fs
            .into_iter()
            .map(|(f, k)| Value::Tuple(vec![Value::Expr(f), mult(ctx, k)]))
            .collect();
        return Ok(Value::Tuple(vec![Value::Expr(c), Value::List(items)]));
    }
    let (c, fp, fq) = ctx.detached(|| core.factor_list_polys(&e, sqf, &o, frac))?;
    let factors = |fs: Vec<(bela_polytools::poly::Poly, Mult)>| -> Value {
        Value::List(
            fs.into_iter()
                .map(|(p, k)| {
                    let f = if polys {
                        Value::poly(p, false)
                    } else {
                        Value::Expr(ctx.core.poly_as_expr(&p))
                    };
                    Value::Tuple(vec![f, mult(ctx, k)])
                })
                .collect(),
        )
    };
    let c: Expr = c;
    Ok(if frac {
        Value::Tuple(vec![Value::Expr(c), factors(fp), factors(fq)])
    } else {
        Value::Tuple(vec![Value::Expr(c), factors(fp)])
    })
}

bela_native_base::independent_call!(
    FACTOR_MANY,
    "factor_many",
    FACTOR,
    Some(16),
    factor_request,
    "factor",
    ">>> from sympy_bela import factor_many\n\
     >>> from sympy_bela.sympy import symbols\n\
     >>> x = symbols(\"x\")\n\
     >>> factor_many([x**2 - 1, x**2 + 2*x + 1])\n\
     [(x - 1)*(x + 1), (x + 1)**2]\n"
);
crate::register_ops! { FACTOR_MANY }

fn factor_request(_: &Ctx<'_>, a: &Args) -> bool {
    use bela_core::Node;
    use bela_native_base::independent_calls::scalar_tree;
    matches!(a.given(0), Some(Value::Expr(e)) if scalar_tree(e, &[]))
        && a.varargs
            .iter()
            .all(|v| matches!(v, Value::Expr(e) if matches!(e.node(), Node::Symbol(_))))
        && a.given(2).is_none_or(|v| matches!(v, Value::Bool(_)))
        && a.varkw
            .iter()
            .all(|(k, v)| k == "fraction" && matches!(v, Value::Bool(_)))
}
