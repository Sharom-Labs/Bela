//! The one-expression simplifications of `sympy.simplify`: `ratsimp`,
//! `exptrigsimp`, `gammasimp`, `combsimp`, `powdenest`, `logcombine`,
//! `sqrtdenest`, `signsimp`, `nc_simplify`, `besselsimp`, `hyperexpand`,
//! `kroneckersimp`, `inversecombine`, `nthroot`, `clear_coefficients`,
//! `hypersimp`, `hypersimilar`, `separatevars` and the `sqrtdenest`
//! predicates.
use bela_simplify::prelude::KroneckersimpContext as _;
use bela_simplify::prelude::NcSimplifyContext as _;
use bela_simplify::prelude::SimplifyBesselContext as _;
use bela_simplify::prelude::TrigsimpContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use bela_core::Error;

use super::{evaluate_flag, expr, is_basic, py_index};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

const fn simplify_fn(
    name: &'static str,
    sympy: &'static str,
    params: &'static [crate::op::Param],
    kernel: crate::op::Kernel,
) -> Op {
    Op::function(name, sympy, params, Ty::Expr, kernel)
}

const EXPR: &[crate::op::Param] = &[pos("expr", Ty::Expr)];

pub static RATSIMP: Op = simplify_fn("ratsimp", "sympy.simplify.ratsimp.ratsimp", EXPR, ratsimp);
pub static EXPTRIGSIMP: Op = simplify_fn(
    "exptrigsimp",
    "sympy.simplify.trigsimp.exptrigsimp",
    EXPR,
    exptrigsimp,
);
pub static GAMMASIMP: Op = simplify_fn(
    "gammasimp",
    "sympy.simplify.gammasimp.gammasimp",
    EXPR,
    gammasimp,
);
pub static COMBSIMP: Op = simplify_fn(
    "combsimp",
    "sympy.simplify.combsimp.combsimp",
    EXPR,
    combsimp,
);
pub static POWDENEST: Op = simplify_fn(
    "powdenest",
    "sympy.simplify.powsimp.powdenest",
    &[
        pos("eq", Ty::Expr),
        opt("force", Ty::Truthy, Lit::Bool(false)),
        opt("polar", Ty::Truthy, Lit::Bool(false)),
    ],
    powdenest,
);
pub static LOGCOMBINE: Op = simplify_fn(
    "logcombine",
    "sympy.simplify.simplify.logcombine",
    &[
        pos("expr", Ty::Expr),
        opt("force", Ty::Truthy, Lit::Bool(false)),
    ],
    logcombine,
);
pub static SQRTDENEST: Op = simplify_fn(
    "sqrtdenest",
    "sympy.simplify.sqrtdenest.sqrtdenest",
    &[pos("expr", Ty::Expr), opt("max_iter", Ty::Int, Lit::Int(3))],
    sqrtdenest,
);
pub static IS_ALGEBRAIC: Op = Op::function(
    "is_algebraic",
    "sympy.simplify.sqrtdenest.is_algebraic",
    &[pos("p", Ty::Expr)],
    Ty::Truthy,
    is_algebraic,
);
pub static IS_SQRT: Op = Op::function(
    "is_sqrt",
    "sympy.simplify.sqrtdenest.is_sqrt",
    EXPR,
    Ty::Truthy,
    is_sqrt,
);
pub static SIGNSIMP: Op = simplify_fn(
    "signsimp",
    "sympy.simplify.simplify.signsimp",
    &[pos("expr", Ty::Expr), opt("evaluate", Ty::Any, Lit::None)],
    signsimp,
);
pub static NC_SIMPLIFY: Op = simplify_fn(
    "nc_simplify",
    "sympy.simplify.simplify.nc_simplify",
    &[
        pos("expr", Ty::Expr),
        opt("deep", Ty::Truthy, Lit::Bool(true)),
    ],
    nc_simplify,
);
pub static BESSELSIMP: Op = simplify_fn(
    "besselsimp",
    "sympy.simplify.simplify.besselsimp",
    EXPR,
    besselsimp,
);
pub static HYPEREXPAND: Op = simplify_fn(
    "hyperexpand",
    "sympy.simplify.hyperexpand.hyperexpand",
    &[
        pos("f", Ty::Expr),
        opt("allow_hyper", Ty::Truthy, Lit::Bool(false)),
        opt("rewrite", Ty::Any, Lit::Str("default")),
        opt("place", Ty::Expr, Lit::None),
    ],
    hyperexpand,
);
pub static KRONECKERSIMP: Op = simplify_fn(
    "kroneckersimp",
    "sympy.simplify.simplify.kroneckersimp",
    &[pos("expr", Ty::Basic)],
    kroneckersimp,
);
pub static INVERSECOMBINE: Op = simplify_fn(
    "inversecombine",
    "sympy.simplify.simplify.inversecombine",
    &[pos("expr", Ty::Basic)],
    inversecombine,
);
pub static NTHROOT: Op = simplify_fn(
    "nthroot",
    "sympy.simplify.simplify.nthroot",
    &[
        pos("expr", Ty::Expr),
        pos("n", Ty::Expr),
        opt("max_len", Ty::Int, Lit::Int(4)),
        opt("prec", Ty::Int, Lit::Int(15)),
    ],
    nthroot,
);
pub static CLEAR_COEFFICIENTS: Op = simplify_fn(
    "clear_coefficients",
    "sympy.simplify.simplify.clear_coefficients",
    &[pos("expr", Ty::Expr), opt("rhs", Ty::Expr, Lit::Int(0))],
    clear_coefficients,
);
pub static HYPERSIMP: Op = simplify_fn(
    "hypersimp",
    "sympy.simplify.simplify.hypersimp",
    &[pos("f", Ty::Expr), pos("k", Ty::Expr)],
    hypersimp,
);
pub static HYPERSIMILAR: Op = Op::function(
    "hypersimilar",
    "sympy.simplify.simplify.hypersimilar",
    &[pos("f", Ty::Expr), pos("g", Ty::Expr), pos("k", Ty::Expr)],
    Ty::Truthy,
    hypersimilar,
);
pub static SEPARATEVARS: Op = simplify_fn(
    "separatevars",
    "sympy.simplify.simplify.separatevars",
    &[
        pos("expr", Ty::Expr),
        opt("symbols", Ty::Any, Lit::EmptyList),
        opt("dict", Ty::Truthy, Lit::Bool(false)),
        opt("force", Ty::Truthy, Lit::Bool(false)),
    ],
    separatevars,
);

fn ratsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.ratsimp(&e))?))
}

fn exptrigsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.exptrigsimp(&e))?))
}

/// The argument of `gammasimp`/`combsimp`, which SymPy does not sympify
/// (it calls `expr.rewrite(gamma)`).
fn rewrite_receiver(ctx: &Ctx<'_>, v: &Value) -> Result<bela_core::Expr> {
    if !is_basic(v) {
        return Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'rewrite'",
            ctx.host.type_name(v)
        ))));
    }
    ctx.convert(v)
}

fn gammasimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = rewrite_receiver(ctx, &a.value(0))?;
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.gammasimp(&e))?))
}

fn combsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = rewrite_receiver(ctx, &a.value(0))?;
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.combsimp(&e))?))
}

fn powdenest(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (force, polar) = (a.truthy(ctx, 1)?, a.truthy(ctx, 2)?);
    let e = ctx.sympify_expr(&a.value(0))?;
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.powdenest_opts(&e, force, polar))?))
}

fn logcombine(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let force = a.truthy(ctx, 1)?;
    Ok(expr(ctx.core.logcombine(&e, force)))
}

/// `sqrtdenest(expr, max_iter=3)`: SymPy's `range(max_iter)` (none for a
/// non-positive count).
fn sqrtdenest(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = match a.given(1) {
        Some(m) => py_index(ctx, m)?,
        None => 3,
    };
    let e = ctx.sympify_expr(&a.value(0))?;
    let c = ctx.core;
    let n = usize::try_from(n.max(0)).unwrap_or(0);
    Ok(expr(ctx.detached(|| c.sqrtdenest(&e, n))?))
}

fn is_algebraic(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = ctx.sympify_expr(&a.value(0))?;
    Ok(Value::Bool(bela_core::build_sqrtdenest::is_algebraic(&p)))
}

fn is_sqrt(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = ctx.sympify_expr(&a.value(0))?;
    Ok(Value::Bool(bela_core::build_sqrtdenest::is_sqrt(&p)))
}

fn signsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let evaluate = evaluate_flag(ctx, &a.value(1))?;
    let e = ctx.sympify(&a.value(0))?;
    if !is_basic(&e) {
        return Ok(e);
    }
    let e = ctx.convert(&e)?;
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.signsimp_pub(&e, evaluate))?))
}

fn nc_simplify(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify(&a.value(0))?;
    if !is_basic(&e) {
        return Ok(e);
    }
    let e = ctx.convert(&e)?;
    let deep = match a.given(1) {
        Some(d) => ctx.truthy(d)?,
        None => true,
    };
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.nc_simplify_pub(&e, deep))?))
}

fn besselsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    Ok(expr(ctx.core.besselsimp(&e)?))
}

/// `hyperexpand(f, allow_hyper=False, rewrite='default', place=None)`.
fn hyperexpand(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    use bela_core::ext::hyperexpand::Rewrite;
    let place = a.opt_expr(ctx, 3)?;
    let f = ctx.sympify_expr(&a.value(0))?;
    let allow_hyper = a.truthy(ctx, 1)?;
    let rewrite = match a.given(2) {
        None => Rewrite::Default,
        Some(Value::None) => Rewrite::Off,
        Some(r) => match ctx.string(r, "rewrite")?.as_str() {
            "default" => Rewrite::Default,
            "nonrep" => Rewrite::NonRep,
            "nonrepsmall" => Rewrite::NonRepSmall,
            other => {
                return Err(NativeError::Core(Error::Unsupported(format!(
                    "hyperexpand with rewrite={other:?}"
                ))));
            }
        },
    };
    let c = ctx.core;
    Ok(expr(c.hyperexpand_opts(
        &f,
        allow_hyper,
        rewrite,
        place.as_ref(),
    )?))
}

fn kroneckersimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.kroneckersimp(&e))?))
}

fn inversecombine(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.inversecombine(&e))?))
}

/// A non-negative machine size (`int(v)` for a parameter PyO3 reads as
/// `usize`).
fn size(ctx: &Ctx<'_>, v: &Value) -> Result<usize> {
    let i = ctx.host.int(v)?;
    match i.to_i64() {
        Some(n) if n >= 0 => Ok(n as usize),
        Some(_) => Err(NativeError::Core(Error::Overflow(
            "can't convert negative int to unsigned".into(),
        ))),
        None => Err(NativeError::Core(Error::Overflow(
            "Python int too large to convert to C long".into(),
        ))),
    }
}

/// `nthroot(expr, n, max_len=4, prec=15)`.
fn nthroot(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let n = ctx.sympify_expr(&a.value(1))?;
    let max_len = match a.given(2) {
        Some(m) => size(ctx, m)?,
        None => 4,
    };
    let prec = match a.given(3) {
        Some(p) => ctx.host.int(p)?.to_i64().ok_or_else(|| {
            NativeError::Core(Error::Overflow(
                "Python int too large to convert to C long".into(),
            ))
        })?,
        None => 15,
    };
    let c = ctx.core;
    Ok(expr(ctx.detached(|| c.nthroot(&e, &n, max_len, prec))?))
}

fn clear_coefficients(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let rhs = ctx.sympify_expr(&a.value(1))?;
    let c = ctx.core;
    let (x, y) = ctx.detached(|| c.clear_coefficients(&e, &rhs))?;
    Ok(Value::Tuple(vec![expr(x), expr(y)]))
}

fn hypersimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, k) = (a.expr(ctx, 0)?, a.expr(ctx, 1)?);
    let c = ctx.core;
    Ok(match ctx.detached(|| c.hypersimp(&f, &k))? {
        Some(r) => expr(r),
        None => Value::None,
    })
}

fn hypersimilar(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, g, k) = (a.expr(ctx, 0)?, a.expr(ctx, 1)?, a.expr(ctx, 2)?);
    let c = ctx.core;
    Ok(Value::Bool(ctx.detached(|| c.hypersimilar(&f, &g, &k))?))
}

/// The items of a sequence argument (a list, tuple or host iterable).
fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        Value::Expr(e)
            if matches!(
                e.node(),
                bela_core::Node::Compound(bela_core::Compound::Tuple, _)
            ) =>
        {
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

/// `separatevars(expr, symbols=[], dict=False, force=False)`.
fn separatevars(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let dict = a.truthy(ctx, 2)?;
    let force = a.truthy(ctx, 3)?;
    let c = ctx.core;
    let sep = ctx.detached(|| c.separatevars(&e, force))?;
    if !dict {
        return Ok(expr(sep));
    }
    let symbols = a.value(1);
    if symbols.is_none() {
        return Ok(Value::Dict(vec![(Value::str("coeff"), expr(sep))]));
    }
    let symbols = items(ctx, &symbols)?
        .iter()
        .map(|s| ctx.sympify_expr(s))
        .collect::<Result<Vec<_>>>()?;
    let Some((parts, coeff)) = ctx.detached(|| c.separatevars_split(&sep, &symbols))? else {
        return Ok(Value::None);
    };
    let mut out: Vec<(Value, Value)> = parts.into_iter().map(|(s, p)| (expr(s), expr(p))).collect();
    out.push((Value::str("coeff"), expr(coeff)));
    Ok(Value::Dict(out))
}
