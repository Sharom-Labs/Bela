//! `sympy.stats`'s entry points over values: `probability` (`P`),
//! `expectation` (`E`), `density`, `variance` and the `Normal`
//! constructor. The probability spaces and queries are the engine's
//! (`bela_stats`); sampling (`numsamples=`) draws random
//! numbers in the host ([`Host::call_function`]: SymPy's sampling over
//! Python's and NumPy's generators), unsupported natively.
//!
//! [`Host::call_function`]: crate::Host::call_function
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_stats::prelude::InterfaceContext as _;
use bela_stats::prelude::NewContext as _;
use bela_stats::prelude::QueryContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

use bela_core::{Error, Expr, Node};
use bela_stats::Density;
use bela_stats::StatsClass;
use bela_stats::is_random;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::value::Value;

pub static PROBABILITY: Op = Op::function(
    "probability",
    "sympy.stats.rv.probability",
    &[
        pos("condition", Ty::Any),
        opt("given_condition", Ty::Any, Lit::None),
        opt("numsamples", Ty::Any, Lit::None),
        opt("evaluate", Ty::Truthy, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    Ty::Any,
    probability,
);
pub static EXPECTATION: Op = Op::function(
    "expectation",
    "sympy.stats.rv.expectation",
    &[
        pos("expr", Ty::Any),
        opt("condition", Ty::Any, Lit::None),
        opt("numsamples", Ty::Any, Lit::None),
        opt("evaluate", Ty::Truthy, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    Ty::Any,
    expectation,
);
pub static DENSITY: Op = Op::function(
    "density",
    "sympy.stats.rv.density",
    &[
        pos("expr", Ty::Any),
        opt("condition", Ty::Any, Lit::None),
        opt("evaluate", Ty::Truthy, Lit::Bool(true)),
        opt("numsamples", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Any,
    density,
);
pub static VARIANCE: Op = Op::function(
    "variance",
    "sympy.stats.rv_interface.variance",
    &[
        pos("X", Ty::Any),
        opt("condition", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Any,
    variance,
);
pub static NORMAL: Op = Op::function(
    "Normal",
    "sympy.stats.crv_types.Normal",
    &[
        pos("name", Ty::Any),
        pos("mean", Ty::Any),
        pos("std", Ty::Any),
    ],
    Ty::Any,
    normal,
);

/// An optional expression argument (`None` absent).
fn optional(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Expr>> {
    if v.is_none() {
        return Ok(None);
    }
    ctx.sympify_expr(v).map(Some)
}

/// The sampled query of the host (`numsamples=`), with the keyword
/// arguments given.
fn sampled(ctx: &Ctx<'_>, name: &str, args: Vec<Value>, a: &Args) -> Result<Value> {
    ctx.host
        .call_function("sympy_bela.stats.rv", name, args, a.varkw.clone())
}

/// `P(condition, given_condition=None, numsamples=None, evaluate=True,
/// **kwargs)`.
fn probability(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (numsamples, evaluate) = (a.value(2), a.value(3));
    if ctx.truthy(&numsamples)? {
        return sampled(
            ctx,
            "_sampled_probability",
            vec![a.value(0), a.value(1), numsamples, evaluate],
            a,
        );
    }
    let c = ctx.sympify_expr(&a.value(0))?;
    let g = optional(ctx, &a.value(1))?;
    let evaluate = ctx.truthy(&evaluate)?;
    let core = ctx.core;
    Ok(Value::Expr(ctx.detached(|| {
        core.stats_probability(&c, g.as_ref(), evaluate)
    })?))
}

/// SymPy's `is_random(x)`: a `Basic` with random symbols, or a matrix
/// with a random entry.
fn random(ctx: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(match v {
        Value::Expr(e) => is_random(e),
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
            let m = matrix_owner::values::borrow(&__matrix).expect("matrix reader");
            m.0.data.iter().any(is_random)
        }
        v if ctx.host.is_explicit_matrix(v) => ctx.host.matrix(v)?.data.iter().any(is_random),
        _ => false,
    })
}

/// `E(expr, condition=None, numsamples=None, evaluate=True, **kwargs)`:
/// a non-random `expr` is returned as given.
fn expectation(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    if !random(ctx, &expr)? {
        return Ok(expr);
    }
    let (numsamples, evaluate) = (a.value(2), a.value(3));
    if ctx.truthy(&numsamples)? {
        return sampled(
            ctx,
            "_sampled_expectation",
            vec![expr, a.value(1), numsamples, evaluate],
            a,
        );
    }
    let e = ctx.sympify_expr(&expr)?;
    let c = optional(ctx, &a.value(1))?;
    let evaluate = ctx.truthy(&evaluate)?;
    let core = ctx.core;
    Ok(Value::Expr(ctx.detached(|| {
        core.stats_expectation(&e, c.as_ref(), evaluate)
    })?))
}

/// `density(expr, condition=None, evaluate=True, numsamples=None,
/// **kwargs)`: an expression (a `Lambda` or a distribution), or the
/// dict of a finite one (`FiniteDensity`; a plain dict for a single
/// finite random symbol).
fn density(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let numsamples = a.value(3);
    if ctx.truthy(&numsamples)? {
        return sampled(
            ctx,
            "_sampled_density",
            vec![a.value(0), a.value(1), numsamples],
            a,
        );
    }
    let e = ctx.sympify_expr(&a.value(0))?;
    let c = optional(ctx, &a.value(1))?;
    let evaluate = ctx.truthy(&a.value(2))?;
    let core = ctx.core;
    let r = ctx.detached(|| core.stats_density(&e, c.as_ref(), evaluate))?;
    Ok(match r {
        Density::Expr(d) => Value::Expr(d),
        Density::Finite(items) => {
            let d = Value::Dict(
                items
                    .into_iter()
                    .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                    .collect(),
            );
            let single = bela_stats::class_of(&e).is_some_and(StatsClass::is_single_finite);
            if single {
                return Ok(d);
            }
            // SymPy's `FiniteDensity` (a dict subclass) where the host has
            // it; natively the dict.
            match ctx.host.call_function(
                "sympy_bela.stats.frv",
                "FiniteDensity",
                vec![d.clone()],
                vec![],
            ) {
                Err(NativeError::Core(Error::Unsupported(_))) => d,
                r => r?,
            }
        }
    })
}

/// `variance(X, condition=None, **kwargs)` (`evaluate` read from the
/// keyword arguments).
fn variance(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = ctx.sympify_expr(&a.value(0))?;
    let c = optional(ctx, &a.value(1))?;
    let evaluate = match a.varkw.iter().find(|(k, _)| k == "evaluate") {
        Some((_, v)) => ctx.truthy(v)?,
        None => true,
    };
    let core = ctx.core;
    Ok(Value::Expr(ctx.detached(|| {
        core.stats_variance(&x, c.as_ref(), evaluate)
    })?))
}

/// `_symbol_converter(sym)`: a string as the `Symbol` of that name; any
/// other non-`Symbol` a `TypeError`.
pub fn symbol_name(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if let Some(s) = ctx.string_value(v) {
        return Ok(ctx.core.symbol(&s));
    }
    match v {
        Value::Expr(e) if matches!(e.node(), Node::Symbol(_)) => Ok(e.clone()),
        v => Err(NativeError::Core(Error::Type(format!(
            "{} is neither a Symbol nor a string",
            ctx.host.to_str(v)?
        )))),
    }
}

/// [`symbol_name`] of `rv(name, cls, args)`'s name: SymPy builds and checks
/// the distribution first, so its errors come before the name's.
pub fn rv_symbol_name(
    ctx: &Ctx<'_>,
    v: &Value,
    class: StatsClass,
    args: &[Expr],
    check: bool,
) -> Result<Expr> {
    symbol_name(ctx, v).or_else(|e| {
        ctx.core
            .stats_rv_distribution(class, args.to_vec(), check)?;
        Err(e)
    })
}

/// `Normal(name, mean, std)`: a `MultivariateNormal` for a list or
/// matrix mean (or std) as SymPy decides it, else the random symbol of a
/// checked `NormalDistribution(mean, std)`.
fn normal(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (name, mean, std) = (a.value(0), a.value(1), a.value(2));
    // `isinstance(mean, list) or getattr(mean, 'is_Matrix', False) and
    // isinstance(std, list) or getattr(std, 'is_Matrix', False)`.
    let is_matrix = |v: &Value| match v {
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => true,
        Value::Expr(e) => bela_matrices::is_matrix(e),
        v => ctx.host.flag(v, "is_Matrix"),
    };
    let list = |v: &Value| matches!(v, Value::List(_));
    if list(&mean) || (is_matrix(&mean) && list(&std)) || is_matrix(&std) {
        return ctx.host.call_function(
            "sympy_bela.stats.joint_rv_types",
            "MultivariateNormal",
            vec![name, mean, std],
            vec![],
        );
    }
    let args = vec![ctx.strict_sympify(&mean)?, ctx.strict_sympify(&std)?];
    let n = rv_symbol_name(ctx, &name, StatsClass::NormalDistribution, &args, true)?;
    let core = ctx.core;
    Ok(Value::Expr(ctx.detached(|| {
        core.stats_rv(&n, StatsClass::NormalDistribution, args, true)
    })?))
}

pub mod constructors;

pub mod matrix_spaces;
pub mod moments;
pub mod more_shapes;
pub mod multivariate;
pub mod queries;
pub mod remaining_shapes;
pub mod rv_helpers;
pub mod selectors;
pub mod spaces;
pub mod stochastic;
