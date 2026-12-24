//! `sympy.calculus.singularities` and `sympy.calculus.util`:
//! singularities, monotonicity, continuous domains, ranges, periods,
//! stationary points and extrema; and `sympy.calculus.finite_diff`'s
//! weights.
use bela_series::prelude::FiniteDiffContext as _;
#[allow(unused_imports)]
use bela_series::prelude::*;
use bela_sets::prelude::CalculusSingularitiesContext as _;
use bela_sets::prelude::CalculusUtilContext as _;
use bela_sets::prelude::CalculusUtilPeriodicityContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use bela_core::{Compound, Error, Expr, Integer, Node};
use bela_sets::calculus::singularities::Monotonic;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos};
use crate::value::Value;

const REALS: Lit = Lit::Name("Reals");

pub static SINGULARITIES: Op = Op::function(
    "singularities",
    "sympy.calculus.singularities.singularities",
    &[
        pos("expression", Ty::Expr),
        pos("symbol", Ty::Any),
        opt("domain", Ty::Basic, Lit::None),
    ],
    Ty::Expr,
    singularities,
);

const MONOTONIC: &[Param] = &[
    pos("expression", Ty::Expr),
    opt("interval", Ty::Basic, REALS),
    opt("symbol", Ty::Any, Lit::None),
];

pub static IS_INCREASING: Op = Op::function(
    "is_increasing",
    "sympy.calculus.singularities.is_increasing",
    MONOTONIC,
    Ty::Any,
    is_increasing,
);
pub static IS_STRICTLY_INCREASING: Op = Op::function(
    "is_strictly_increasing",
    "sympy.calculus.singularities.is_strictly_increasing",
    MONOTONIC,
    Ty::Any,
    is_strictly_increasing,
);
pub static IS_DECREASING: Op = Op::function(
    "is_decreasing",
    "sympy.calculus.singularities.is_decreasing",
    MONOTONIC,
    Ty::Any,
    is_decreasing,
);
pub static IS_STRICTLY_DECREASING: Op = Op::function(
    "is_strictly_decreasing",
    "sympy.calculus.singularities.is_strictly_decreasing",
    MONOTONIC,
    Ty::Any,
    is_strictly_decreasing,
);
pub static IS_MONOTONIC: Op = Op::function(
    "is_monotonic",
    "sympy.calculus.singularities.is_monotonic",
    MONOTONIC,
    Ty::Truthy,
    is_monotonic,
);

const F_SYMBOL_DOMAIN: &[Param] = &[
    pos("f", Ty::Expr),
    pos("symbol", Ty::Expr),
    pos("domain", Ty::Basic),
];

pub static CONTINUOUS_DOMAIN: Op = Op::function(
    "continuous_domain",
    "sympy.calculus.util.continuous_domain",
    F_SYMBOL_DOMAIN,
    Ty::Expr,
    continuous_domain,
);
pub static FUNCTION_RANGE: Op = Op::function(
    "function_range",
    "sympy.calculus.util.function_range",
    F_SYMBOL_DOMAIN,
    Ty::Expr,
    function_range,
);
pub static NOT_EMPTY_IN: Op = Op::function(
    "not_empty_in",
    "sympy.calculus.util.not_empty_in",
    &[
        pos("finset_intersection", Ty::Basic),
        crate::op::varargs("syms", Ty::Expr),
    ],
    Ty::Expr,
    not_empty_in,
);
pub static PERIODICITY: Op = Op::function(
    "periodicity",
    "sympy.calculus.util.periodicity",
    &[
        pos("f", Ty::Expr),
        pos("symbol", Ty::Basic),
        opt("check", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Expr,
    periodicity,
);
pub static LCIM: Op = Op::function(
    "lcim",
    "sympy.calculus.util.lcim",
    &[pos("numbers", Ty::Any)],
    Ty::Expr,
    lcim,
);

const F_SYMBOL_REALS: &[Param] = &[
    pos("f", Ty::Expr),
    pos("symbol", Ty::Expr),
    opt("domain", Ty::Basic, REALS),
];

pub static STATIONARY_POINTS: Op = Op::function(
    "stationary_points",
    "sympy.calculus.util.stationary_points",
    F_SYMBOL_REALS,
    Ty::Expr,
    stationary_points,
);
pub static MAXIMUM: Op = Op::function(
    "maximum",
    "sympy.calculus.util.maximum",
    F_SYMBOL_REALS,
    Ty::Expr,
    maximum,
);
pub static MINIMUM: Op = Op::function(
    "minimum",
    "sympy.calculus.util.minimum",
    F_SYMBOL_REALS,
    Ty::Expr,
    minimum,
);
pub static FINITE_DIFF_WEIGHTS: Op = Op::function(
    "finite_diff_weights",
    "sympy.calculus.finite_diff.finite_diff_weights",
    &[
        pos("order", Ty::Expr),
        pos("x_list", Ty::Any),
        opt("x0", Ty::Expr, Lit::Int(1)),
    ],
    Ty::Any,
    finite_diff_weights,
);
pub static APPLY_FINITE_DIFF: Op = Op::function(
    "apply_finite_diff",
    "sympy.calculus.finite_diff.apply_finite_diff",
    &[
        pos("order", Ty::Expr),
        pos("x_list", Ty::Any),
        pos("y_list", Ty::Any),
        opt("x0", Ty::Expr, Lit::Int(0)),
    ],
    Ty::Expr,
    apply_finite_diff,
);

/// `S.Reals` / `S.Complexes`.
fn set(ctx: &Ctx<'_>, c: Compound) -> Expr {
    ctx.core.set_singleton(c)
}

/// A set argument: `S.Reals` for the named default, else strictly
/// converted.
fn domain(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    match v {
        Value::Builtin("Reals") => Ok(set(ctx, Compound::Reals)),
        v => ctx.convert(v),
    }
}

fn attribute_error(ctx: &Ctx<'_>, v: &Value, name: &str) -> NativeError {
    NativeError::Core(Error::Attribute(format!(
        "'{}' object has no attribute '{name}'",
        ctx.host.type_name(v)
    )))
}

/// `singularities(expression, symbol, domain=None)`: by default the reals
/// for a real `symbol`, else the complexes.
fn singularities(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let symbol = a.value(1);
    let d = match a.value(2) {
        Value::None => {
            let Value::Expr(s) = &symbol else {
                return Err(attribute_error(ctx, &symbol, "is_real"));
            };
            let real = bela_core::assume::ask(s, bela_core::assume::Fact::Real);
            set(
                ctx,
                if real == Some(true) {
                    Compound::Reals
                } else {
                    Compound::Complexes
                },
            )
        }
        d => ctx.convert(&d)?,
    };
    let e = ctx.sympify_expr(&a.value(0))?;
    let s = ctx.sympify_expr(&symbol)?;
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| c.singularities(&e, &s, &d))?))
}

/// The variable of a monotonicity test: `symbol`, or the one free symbol
/// (`x` for none); `name` heads the multivariate error.
fn variable(ctx: &Ctx<'_>, e: &Expr, symbol: &Value, name: &str) -> Result<Expr> {
    let free = ctx.core.free_symbols(e);
    if symbol.is_none() && free.len() > 1 {
        return Err(NativeError::Core(Error::NotImplemented(format!(
            "{name} has not yet been implemented for all multivariate expressions."
        ))));
    }
    if ctx.truthy(symbol)? {
        return ctx.sympify_expr(symbol);
    }
    Ok(match free.into_iter().next() {
        Some(s) => s,
        None => ctx.core.symbol("x"),
    })
}

fn monotonicity(ctx: &Ctx<'_>, a: &Args, p: Monotonic) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let v = variable(ctx, &e, &a.value(2), "The function")?;
    let i = domain(ctx, &a.value(1))?;
    let c = ctx.core;
    Ok(match ctx.detached(|| c.monotonicity(&e, p, &i, &v))? {
        Some(b) => Value::Bool(b),
        None => Value::None,
    })
}

fn is_increasing(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    monotonicity(ctx, a, Monotonic::Increasing)
}

fn is_strictly_increasing(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    monotonicity(ctx, a, Monotonic::StrictlyIncreasing)
}

fn is_decreasing(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    monotonicity(ctx, a, Monotonic::Decreasing)
}

fn is_strictly_decreasing(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    monotonicity(ctx, a, Monotonic::StrictlyDecreasing)
}

fn is_monotonic(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let v = variable(ctx, &e, &a.value(2), "is_monotonic")?;
    let i = domain(ctx, &a.value(1))?;
    let c = ctx.core;
    Ok(match ctx.detached(|| c.is_monotonic(&e, &i, &v))? {
        Some(b) => Value::Bool(b),
        None => Value::None,
    })
}

/// `(f, symbol, domain)` of the `sympy.calculus.util` functions.
fn f_symbol_domain(ctx: &Ctx<'_>, a: &Args) -> Result<(Expr, Expr, Expr)> {
    let f = ctx.sympify_expr(&a.value(0))?;
    let s = ctx.sympify_expr(&a.value(1))?;
    Ok((f, s, domain(ctx, &a.value(2))?))
}

fn continuous_domain(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, s, d) = f_symbol_domain(ctx, a)?;
    let c = ctx.core;
    Ok(Value::Expr(
        ctx.detached(|| c.continuous_domain(&f, &s, &d))?,
    ))
}

fn function_range(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, s, d) = f_symbol_domain(ctx, a)?;
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| c.function_range(&f, &s, &d))?))
}

fn stationary_points(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, s, d) = f_symbol_domain(ctx, a)?;
    let c = ctx.core;
    Ok(Value::Expr(
        ctx.detached(|| c.stationary_points(&f, &s, &d))?,
    ))
}

fn maximum(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, s, d) = f_symbol_domain(ctx, a)?;
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| c.extremum(&f, &s, &d, true))?))
}

fn minimum(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, s, d) = f_symbol_domain(ctx, a)?;
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| c.extremum(&f, &s, &d, false))?))
}

/// `not_empty_in(finset_intersection, *syms)`.
fn not_empty_in(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.varargs.is_empty() {
        return Err(NativeError::Core(Error::InvalidArgument(
            "One or more symbols must be given in syms.".into(),
        )));
    }
    let fi = a.value(0);
    let empty =
        matches!(&fi, Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::EmptySet, _)));
    if a.varargs.len() > 1 && !empty {
        let syms = a
            .varargs
            .iter()
            .map(|s| ctx.host.repr(s))
            .collect::<Result<Vec<_>>>()?;
        let shown = if syms.len() == 1 {
            format!("({},)", syms[0])
        } else {
            format!("({})", syms.join(", "))
        };
        return Err(NativeError::Core(Error::NotImplemented(format!(
            "more than one variables {shown} not handled"
        ))));
    }
    let fi = ctx.convert(&fi)?;
    let s = ctx.sympify_expr(&a.varargs[0])?;
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| c.not_empty_in(&fi, &s))?))
}

/// `periodicity(f, symbol, check=False)`: `symbol` must be a `Symbol`.
fn periodicity(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let symbol = a.value(1);
    let is_symbol = matches!(&symbol, Value::Expr(e) if matches!(e.node(), Node::Symbol(_)));
    let mut f = ctx.sympify_expr(&a.value(0))?;
    let s = if is_symbol {
        ctx.convert(&symbol)?
    } else if let Value::Expr(e) = &symbol
        && bela_core::kind::kind(e) == bela_core::kind::Kind::Number
    {
        // The engine's kind (C has no `kind` attribute to read).
        let d = ctx
            .core
            .dummy(Some("x"), &[(bela_core::assume::Fact::Real, true)], None)?;
        f = ctx.core.subs(&f, e, &d)?;
        d
    } else {
        let kind = match ctx.host.get_method(&symbol, "kind") {
            Ok(Value::None) | Err(_) => ctx.host.type_name(&symbol),
            Ok(k) => ctx.host.to_str(&k)?,
        };
        let Value::Expr(e) = &symbol else {
            return Err(NativeError::Core(Error::NotImplemented(format!(
                "Cannot use symbol of kind {kind}"
            ))));
        };
        if kind != "NumberKind" {
            return Err(NativeError::Core(Error::NotImplemented(format!(
                "Cannot use symbol of kind {kind}"
            ))));
        }
        // Another expression of NumberKind: `f.subs(symbol, Dummy('x',
        // real=True))`, then the period in that symbol.
        let d = ctx
            .core
            .dummy(Some("x"), &[(bela_core::assume::Fact::Real, true)], None)?;
        f = ctx.core.subs(&f, e, &d)?;
        d
    };
    let check = a.truthy(ctx, 2)?;
    let c = ctx.core;
    Ok(match ctx.detached(|| c.periodicity(&f, &s, check))? {
        Some(p) => Value::Expr(p),
        None => Value::None,
    })
}

/// The items of an iterable argument.
fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)) => {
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

fn exprs(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    items(ctx, v)?.iter().map(|x| ctx.sympify_expr(x)).collect()
}

/// `lcim(numbers)`.
fn lcim(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ns = exprs(ctx, &a.value(0))?;
    Ok(match ctx.core.lcim(&ns)? {
        Some(r) => Value::Expr(r),
        None => Value::None,
    })
}

/// The derivative order of `finite_diff_weights`: a non-negative integer
/// number, else SymPy's `ValueError`.
fn order(ctx: &Ctx<'_>, v: &Value) -> Result<usize> {
    let o = ctx.sympify_expr(v)?;
    let bad = |m: &str| NativeError::Core(Error::InvalidArgument(m.into()));
    if !o.is_number() {
        return Err(bad("Cannot handle symbolic order."));
    }
    let x = crate::context::native_float(&Value::Expr(o.clone()));
    match o.as_number() {
        Some(bela_core::Number::Integer(i)) => match i.to_i64() {
            Some(n) if n < 0 => Err(bad("Negative derivative order illegal.")),
            Some(n) => Ok(n as usize),
            None => Err(bad("Non-integer order illegal")),
        },
        _ if x.is_some_and(|x| x < 0.0) => Err(bad("Negative derivative order illegal.")),
        _ => Err(bad("Non-integer order illegal")),
    }
}

/// `finite_diff_weights(order, x_list, x0=1)`.
fn finite_diff_weights(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = order(ctx, &a.value(0))?;
    let xs = exprs(ctx, &a.value(1))?;
    let x0 = ctx.sympify_expr(&a.value(2))?;
    if xs.is_empty() {
        // `delta[0][0][0] = S.One` of empty rows.
        return Err(NativeError::Core(Error::Index(
            "list index out of range".into(),
        )));
    }
    // SymPy's table starts as Python int zeros and assigns SymPy numbers
    // only to `delta[0][0][0]` and to `delta[m][n][nu]` with
    // `1 <= n`, `m <= min(n, order)`, `nu <= n`; the rest stay ints.
    let d = ctx.core.finite_diff_weights(n, &xs, &x0);
    Ok(Value::List(
        d.into_iter()
            .enumerate()
            .map(|(m, rows)| {
                Value::List(
                    rows.into_iter()
                        .enumerate()
                        .map(|(i, row)| {
                            Value::List(
                                row.into_iter()
                                    .enumerate()
                                    .map(|(nu, w)| {
                                        let assigned = (m, i, nu) == (0, 0, 0)
                                            || (i >= 1 && m <= i && nu <= i);
                                        if assigned {
                                            Value::Expr(w)
                                        } else {
                                            Value::Int(Integer::from(0))
                                        }
                                    })
                                    .collect(),
                            )
                        })
                        .collect(),
                )
            })
            .collect(),
    ))
}

/// `apply_finite_diff(order, x_list, y_list, x0=0)`.
fn apply_finite_diff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (xl, yl) = (items(ctx, &a.value(1))?, items(ctx, &a.value(2))?);
    if xl.len() != yl.len() {
        return Err(NativeError::Core(Error::InvalidArgument(
            "x_list and y_list not equal in length.".into(),
        )));
    }
    let n = order(ctx, &a.value(0))?;
    let xs = xl
        .iter()
        .map(|x| ctx.sympify_expr(x))
        .collect::<Result<Vec<_>>>()?;
    let ys = yl
        .iter()
        .map(|y| ctx.sympify_expr(y))
        .collect::<Result<Vec<_>>>()?;
    let x0 = ctx.sympify_expr(&a.value(3))?;
    Ok(Value::Expr(ctx.core.apply_finite_diff(n, &xs, &ys, &x0)))
}
