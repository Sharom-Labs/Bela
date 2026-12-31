//! Limits and series: `limit`, `gruntz`, `series` and `Expr`'s `series`,
//! `as_leading_term` and `leadterm` (`sympy.series`, `sympy.core.expr`).

use bela_core::assume::facts;
use bela_core::traverse::has_where;
use bela_core::{Error, Expr, Func, Node};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs};
use crate::value::Value;

pub static LIMIT: Op = Op::function(
    "limit",
    "sympy.series.limits.limit",
    &[
        pos("e", Ty::Expr),
        pos("z", Ty::Expr),
        pos("z0", Ty::Expr),
        opt("dir", Ty::Any, Lit::Str("+")),
    ],
    Ty::Expr,
    limit,
);

pub static GRUNTZ: Op = Op::function(
    "gruntz",
    "sympy.series.gruntz.gruntz",
    &[
        pos("e", Ty::Expr),
        pos("z", Ty::Expr),
        pos("z0", Ty::Expr),
        opt("dir", Ty::Any, Lit::Str("+")),
    ],
    Ty::Expr,
    gruntz,
);

pub static SERIES: Op = Op::function(
    "series",
    "sympy.series.series.series",
    &[
        pos("expr", Ty::Expr),
        opt("x", Ty::Expr, Lit::None),
        opt("x0", Ty::Expr, Lit::Int(0)),
        opt("n", Ty::Int, Lit::Int(6)),
        opt("dir", Ty::Str, Lit::Str("+")),
    ],
    Ty::Expr,
    series,
);

pub static EXPR_SERIES: Op = Op::method(
    "Expr.series",
    "sympy.core.expr.Expr.series",
    "Expr",
    &[
        pos("self", Ty::Basic),
        opt("x", Ty::Expr, Lit::None),
        opt("x0", Ty::Expr, Lit::Int(0)),
        opt("n", Ty::Int, Lit::Int(6)),
        opt("dir", Ty::Str, Lit::Str("+")),
        opt("logx", Ty::Expr, Lit::None),
        opt("cdir", Ty::Expr, Lit::Int(0)),
    ],
    Ty::Expr,
    expr_series,
);

pub static EXPR_AS_LEADING_TERM: Op = Op::method(
    "Expr.as_leading_term",
    "sympy.core.expr.Expr.as_leading_term",
    "Expr",
    &[
        pos("self", Ty::Basic),
        varargs("symbols", Ty::Expr),
        kwonly("logx", Ty::Expr, Lit::None),
        kwonly("cdir", Ty::Expr, Lit::Int(0)),
    ],
    Ty::Expr,
    as_leading_term,
);

pub static EXPR_LEADTERM: Op = Op::method(
    "Expr.leadterm",
    "sympy.core.expr.Expr.leadterm",
    "Expr",
    &[
        pos("self", Ty::Basic),
        pos("x", Ty::Expr),
        opt("logx", Ty::Expr, Lit::None),
        opt("cdir", Ty::Expr, Lit::Int(0)),
    ],
    Ty::Expr,
    leadterm,
);

/// `Limit`'s direction: a string, or a `Symbol`'s name.
fn direction(ctx: &Ctx<'_>, v: &Value) -> Result<String> {
    match v {
        Value::Str(s) => Ok(s.to_string()),
        Value::Expr(e) if matches!(e.node(), Node::Symbol(_)) => match e.node() {
            Node::Symbol(s) => Ok(s.name().to_string()),
            _ => unreachable!("a symbol"),
        },
        other => ctx.host.str_arg(other).ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "direction must be of type basestring or Symbol, not {}",
                ctx.host.type_repr(other)
            )))
        }),
    }
}

/// `limit(e, z, z0, dir="+")`: SymPy's `Limit(e, z, z0, dir).doit(deep=False)`.
fn limit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let dir = match a.given(3) {
        Some(d) => direction(ctx, d)?,
        None => "+".into(),
    };
    let (e, z, z0) = (a.expr(ctx, 0)?, a.expr(ctx, 1)?, a.expr(ctx, 2)?);
    let c = ctx.core;
    let l = c.limit_node(&e, &z, &z0, &dir)?;
    Ok(Value::Expr(ctx.detached(|| c.limit_doit(&l, false))?))
}

/// `gruntz(e, z, z0, dir="+")`: the limit by the Gruntz algorithm.
fn gruntz(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let dir = match a.given(3) {
        Some(d) => ctx.host.to_str(d)?,
        None => "+".into(),
    };
    let (e, z, z0) = (a.expr(ctx, 0)?, a.expr(ctx, 1)?, a.expr(ctx, 2)?);
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| c.gruntz(&e, &z, &z0, &dir))?))
}

/// `series(expr, x=None, x0=0, n=6, dir="+")`: `sympify(expr).series(x,
/// x0, n, dir)`, dispatched to the object's own `series` where its class
/// overrides `Expr.series`.
fn series(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify(&a.value(0))?;
    let rest = vec![a.value(1), a.value(2), a.value(3), a.value(4)];
    if !matches!(e, Value::Expr(_)) || ctx.host.overrides(&e, "series") {
        return ctx.host.call_method(&e, "series", rest, vec![]);
    }
    let Value::Expr(e) = e else {
        unreachable!("an expression")
    };
    let [x, x0, n, dir]: [Value; 4] = rest.try_into().expect("four arguments");
    series_of(ctx, e, &x, &x0, &n, &dir, &Value::None, &Value::int(0))
}

/// `e.series(x=None, x0=0, n=6, dir="+", logx=None, cdir=0)`; `n=None`
/// gives the terms one at a time.
fn expr_series(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    series_of(
        ctx,
        e,
        &a.value(1),
        &a.value(2),
        &a.value(3),
        &a.value(4),
        &a.value(5),
        &a.value(6),
    )
}

/// `sympify(v)`, None staying None.
fn opt_sympify(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Expr>> {
    match v {
        Value::None => Ok(None),
        v => ctx.sympify_expr(v).map(Some),
    }
}

/// `Pow._eval_nseries` force-denests powers before expanding. A square
/// root of the square of a parameter is not that parameter without a
/// principal-branch proof.
fn check_principal_exponents(ctx: &Ctx<'_>, e: &Expr, x: Option<&Expr>) -> Result<()> {
    let c = ctx.core;
    let symbols;
    let x = if let Some(x) = x {
        x
    } else {
        symbols = c.free_symbols_sorted(e);
        let [x] = symbols.as_slice() else {
            return Ok(());
        };
        x
    };
    let half = c.half();
    let two = c.int(2);
    if has_where(e, |term| {
        let Node::Pow([base, exponent]) = term.node() else {
            return false;
        };
        c.has_free(base, x)
            && !c.has_free(exponent, x)
            && has_where(exponent, |part| {
                matches!(part.node(), Node::Pow([square, degree])
                    if degree == &half
                        && matches!(square.node(), Node::Pow([u, p]) if p == &two
                            && facts(u).nonnegative() != Some(true)
                            && facts(u).negative() != Some(true)))
            })
    }) {
        return Err(Error::NotImplemented(
            "series cannot prove the principal square-root branch in a parameter exponent; specialize the parameters".into(),
        )
        .into());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn series_of(
    ctx: &Ctx<'_>,
    e: Expr,
    x: &Value,
    x0: &Value,
    n: &Value,
    dir: &Value,
    logx: &Value,
    cdir: &Value,
) -> Result<Value> {
    let dir = ctx.string(dir, "dir")?;
    let x = opt_sympify(ctx, x)?;
    let x0 = ctx.sympify_expr(x0)?;
    let logx = opt_sympify(ctx, logx)?;
    let cdir = ctx.sympify_expr(cdir)?;
    let c = ctx.core;
    if n.is_none() {
        check_principal_exponents(ctx, &e, x.as_ref())?;
        let mut terms = c.lseries(&e, x.as_ref(), &x0, &dir, logx.as_ref(), &cdir)?;
        return Ok(Value::iter(move || Ok(terms.next_term()?.map(Value::Expr))));
    }
    let n = ctx.host.int(n)?.to_i64().ok_or_else(|| {
        NativeError::Core(Error::Overflow(
            "Python int too large to convert to C long".into(),
        ))
    })?;
    check_principal_exponents(ctx, &e, x.as_ref())?;
    // li(x) ~ x/log(x). Any finite truncation of its inverse-log
    // expansion still has a remainder larger than every inverse power of x.
    if n > 0
        && x0 == c.oo()
        && matches!(dir.as_str(), "+" | "-")
        && logx.is_none()
        && cdir.is_zero()
        && let Node::Func(Func::LogIntegral, args) = e.node()
        && let [argument] = args.as_ref()
        && matches!(argument.node(), Node::Symbol(_))
        && x.as_ref().is_none_or(|variable| variable == argument)
    {
        return Err(Error::NotImplemented(
            "li at positive infinity requires an asymptotic expansion in inverse powers of log(x)"
                .into(),
        )
        .into());
    }
    let r = ctx.detached(|| {
        if x0.is_zero()
            && cdir.is_zero()
            && logx.is_none()
            && n >= 0
            && matches!(dir.as_str(), "+" | "-")
            && let Some(x) = &x
            && matches!(x.node(), Node::Symbol(_))
            && let Some(s) =
                bela_series::asymptotic::positive_parameter_series(c, &e, x, n, &dir, &cdir)?
        {
            return Ok(s);
        }
        c.series(&e, x.as_ref(), &x0, n, &dir, logx.as_ref(), &cdir)
    })?;
    Ok(Value::Expr(r))
}

/// `e.as_leading_term(*symbols, logx=None, cdir=0)`.
fn as_leading_term(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    let syms = a.varargs_exprs(ctx)?;
    let logx = opt_sympify(ctx, &a.value(2))?;
    let cdir = ctx.sympify_expr(&a.value(3))?;
    let c = ctx.core;
    let r = ctx.detached(|| c.as_leading_term(&e, &syms, logx.as_ref(), &cdir))?;
    Ok(Value::Expr(r))
}

/// `e.leadterm(x, logx=None, cdir=0)`: `(a, b)` of the leading term
/// `a*x**b`.
fn leadterm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    let logx = opt_sympify(ctx, &a.value(2))?;
    let cdir = ctx.sympify_expr(&a.value(3))?;
    let x = a.expr(ctx, 1)?;
    let c = ctx.core;
    let (l, k) = ctx.detached(|| c.leadterm(&e, &x, logx.as_ref(), &cdir))?;
    Ok(Value::Tuple(vec![Value::Expr(l), Value::Expr(k)]))
}

pub static EXPR_LIMIT: Op = Op::method(
    "Expr.limit",
    "sympy.core.expr.Expr.limit",
    "Expr",
    &[
        pos("self", Ty::Basic),
        pos("x", Ty::Expr),
        pos("xlim", Ty::Expr),
        opt("dir", Ty::Any, Lit::Str("+")),
    ],
    Ty::Expr,
    expr_limit,
);

/// `e.limit(x, xlim, dir='+')`: `limit(e, x, xlim, dir)`.
fn expr_limit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = crate::bind::bind::<&str>(
        &LIMIT,
        vec![a.value(0), a.value(1), a.value(2), a.value(3)],
        [],
    )?;
    limit(ctx, &args)
}

bela_native_base::independent_call!(
    LIMIT_MANY,
    "limit_many",
    LIMIT,
    Some(10),
    limit_request,
    "limit",
    ">>> from sympy_bela import limit_many\n\
     >>> from sympy_bela.sympy import exp, sin, symbols\n\
     >>> x = symbols(\"x\")\n\
     >>> limit_many([sin(x)/x, (exp(x) - 1)/x], x, 0)\n\
     [1, 1]\n"
);
crate::register_ops! { LIMIT_MANY, SERIES_MANY }

fn limit_request(ctx: &Ctx<'_>, a: &Args) -> bool {
    use bela_native_base::independent_calls::scalar_tree;
    matches!(a.given(0), Some(Value::Expr(e)) if scalar_tree(e, &[]))
        && matches!(a.given(1), Some(Value::Expr(z)) if matches!(z.node(), Node::Symbol(_)))
        // Shifting several finite centers to zero can give the caller's
        // asymptotic memo the same expensive subproblem on each call.
        && match a.given(2) {
            Some(Value::Int(n)) => n.is_zero(),
            Some(Value::Expr(e)) => {
                e.is_zero()
                    || e == &ctx.core.oo()
                    || e == &ctx.core.neg_oo()
            }
            _ => false,
        }
        && a.given(3).is_none_or(|v| matches!(v, Value::Str(_)))
}

bela_native_base::independent_call!(
    SERIES_MANY,
    "series_many",
    SERIES,
    Some(8),
    series_request,
    "series",
    ">>> from sympy_bela import series_many\n\
     >>> from sympy_bela.sympy import cos, exp, symbols\n\
     >>> x = symbols(\"x\")\n\
     >>> series_many([exp(x), cos(x)], x, 0, 4)\n\
     [1 + x + x**2/2 + x**3/6 + O(x**4), 1 - x**2/2 + O(x**4)]\n"
);

fn series_request(ctx: &Ctx<'_>, a: &Args) -> bool {
    use bela_native_base::independent_calls::scalar_tree;
    let Some(v @ Value::Expr(e)) = a.given(0) else {
        return false;
    };
    scalar_tree(e, &[])
        && a.given(1).is_none_or(|v| {
            matches!(v, Value::None)
                || matches!(v, Value::Expr(x) if matches!(x.node(), Node::Symbol(_)))
        })
        && a.given(2).is_none_or(|v| {
            matches!(v, Value::Int(_)) || matches!(v, Value::Expr(x0) if scalar_tree(x0, &[]))
        })
        && a.given(3).is_none_or(|v| matches!(v, Value::Int(_)))
        && a.given(4).is_none_or(|v| matches!(v, Value::Str(_)))
        && !ctx.host.overrides(v, "series")
}
