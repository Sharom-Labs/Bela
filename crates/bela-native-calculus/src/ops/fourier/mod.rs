//! Fourier policies over engine-owned series and coefficient dictionaries.
use bela_series::prelude::FourierContext as _;
use bela_series::prelude::FourierOpsContext as _;
#[allow(unused_imports)]
use bela_series::prelude::*;
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Items, Value};
use std::sync::{Arc, Mutex};
use bela_core::Expr;
use bela_series::LimitsArg;
use bela_series::SeqTerms;
use bela_series::TruncateTo;
fn expr(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<Expr> {
    ctx.sympify_expr(&a.value(i))
}
fn limits(ctx: &Ctx<'_>, v: &Value) -> Result<Option<LimitsArg>> {
    if matches!(v, Value::None) {
        return Ok(None);
    }
    Ok(Some(match ctx.items(v)? {
        Some(Items::Sequence(xs)) => LimitsArg::Seq(
            xs.iter()
                .map(|v| ctx.sympify_expr(v))
                .collect::<Result<_>>()?,
        ),
        _ => LimitsArg::Other(ctx.sympify_expr(v)?),
    }))
}
fn fourier_series(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = expr(ctx, a, 0)?;
    let l = limits(ctx, &a.value(1))?;
    let finite = a.truthy(ctx, 2)?;
    Ok(Value::Expr(ctx.detached(|| {
        ctx.core.fourier_series(&f, l.as_ref(), finite)
    })?))
}
fn truncate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    if matches!(a.value(1), Value::None) {
        let mut terms = SeqTerms::iter(ctx.core, &e)?;
        return Ok(Value::Iter(Arc::new(Mutex::new(Box::new(move || {
            Ok(terms.next_term()?.map(Value::Expr))
        })))));
    }
    // SymPy stops once `len(terms) == n`; a count no length equals (negative,
    // fractional, not a number) takes every term.
    let v = a.value(1);
    let n = match ctx.index(&v, "n") {
        Ok(n) => usize::try_from(n).map_or(TruncateTo::All, TruncateTo::Terms),
        Err(_) => match v {
            Value::Float(f) if f >= 0.0 && f.fract() == 0.0 && f < 2f64.powi(53) => {
                TruncateTo::Terms(f as usize)
            }
            _ => TruncateTo::All,
        },
    };
    Ok(Value::Expr(
        ctx.detached(|| ctx.core.fourier_truncate(&e, n))?,
    ))
}
fn sigma_approximation(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    let n = a.int(ctx, 1)?;
    Ok(Value::Expr(ctx.detached(|| {
        ctx.core.fourier_sigma_approximation(&e, n)
    })?))
}
macro_rules! entry {
    ($method:ident) => {
        fn $method(core: &bela_core::Context, e: &Expr, s: &Expr) -> Result<Value> {
            Ok(Value::Expr(core.$method(e, s)?))
        }
    };
}
entry!(fourier_shift);
entry!(fourier_shiftx);
entry!(fourier_scale);
entry!(fourier_scalex);
macro_rules! transform {
    ($id:ident,$class:literal,$name:literal,$kernel:ident) => {
        pub static $id: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.series.fourier.", $class, ".", $name),
            $class,
            &[pos("self", Ty::Any), pos("s", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let e = expr(ctx, a, 0)?;
                let s = expr(ctx, a, 1)?;
                ctx.detached(|| $kernel(ctx.core, &e, &s))
            },
        )
        .fast(crate::Fast::ExprPair($kernel));
    };
}
transform!(FOURIERSERIES_SHIFT, "FourierSeries", "shift", fourier_shift);
transform!(
    FOURIERSERIES_SHIFTX,
    "FourierSeries",
    "shiftx",
    fourier_shiftx
);
transform!(FOURIERSERIES_SCALE, "FourierSeries", "scale", fourier_scale);
transform!(
    FOURIERSERIES_SCALEX,
    "FourierSeries",
    "scalex",
    fourier_scalex
);
transform!(
    FINITEFOURIERSERIES_SHIFTX,
    "FiniteFourierSeries",
    "shiftx",
    fourier_shiftx
);
transform!(
    FINITEFOURIERSERIES_SCALE,
    "FiniteFourierSeries",
    "scale",
    fourier_scale
);
transform!(
    FINITEFOURIERSERIES_SCALEX,
    "FiniteFourierSeries",
    "scalex",
    fourier_scalex
);
fn finite_check(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = expr(ctx, a, 0)?;
    let x = expr(ctx, a, 1)?;
    let l = expr(ctx, a, 2)?;
    let result = ctx.detached(|| ctx.core.fourier_finite_check(&f, &x, &l))?;
    Ok(Value::Tuple(vec![
        Value::Bool(result.is_some()),
        Value::Expr(result.unwrap_or(f)),
    ]))
}
fn fourier_cos_seq(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = expr(ctx, a, 0)?;
    let limits = expr(ctx, a, 1)?;
    let n = expr(ctx, a, 2)?;
    let (a0, an) = ctx.detached(|| ctx.core.fourier_cos_seq(&f, &limits, &n))?;
    Ok(Value::Tuple(vec![Value::Expr(a0), Value::Expr(an)]))
}
fn fourier_sin_seq(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = expr(ctx, a, 0)?;
    let limits = expr(ctx, a, 1)?;
    let n = expr(ctx, a, 2)?;
    Ok(Value::Expr(
        ctx.detached(|| ctx.core.fourier_sin_seq(&f, &limits, &n))?,
    ))
}

pub static FOURIER_SERIES: Op = Op::function(
    "fourier_series",
    "sympy.series.fourier.fourier_series",
    &[
        pos("f", Ty::Any),
        opt("limits", Ty::Any, Lit::None),
        opt("finite", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    fourier_series,
);

pub static FOURIERSERIES_TRUNCATE: Op = Op::method(
    "FourierSeries.truncate",
    "sympy.series.fourier.FourierSeries.truncate",
    "FourierSeries",
    &[pos("self", Ty::Any), opt("n", Ty::Any, Lit::Int(3))],
    Ty::Any,
    truncate,
);

pub static FOURIERSERIES_SIGMA_APPROXIMATION: Op = Op::method(
    "FourierSeries.sigma_approximation",
    "sympy.series.fourier.FourierSeries.sigma_approximation",
    "FourierSeries",
    &[pos("self", Ty::Any), opt("n", Ty::Any, Lit::Int(3))],
    Ty::Any,
    sigma_approximation,
);

pub static FINITE_CHECK: Op = Op::function(
    "finite_check",
    "sympy.series.fourier.finite_check",
    &[pos("f", Ty::Any), pos("x", Ty::Any), pos("L", Ty::Any)],
    Ty::Any,
    finite_check,
);

pub static FOURIER_COS_SEQ: Op = Op::function(
    "fourier_cos_seq",
    "sympy.series.fourier.fourier_cos_seq",
    &[
        pos("func", Ty::Any),
        pos("limits", Ty::Any),
        pos("n", Ty::Any),
    ],
    Ty::Any,
    fourier_cos_seq,
);

pub static FOURIER_SIN_SEQ: Op = Op::function(
    "fourier_sin_seq",
    "sympy.series.fourier.fourier_sin_seq",
    &[
        pos("func", Ty::Any),
        pos("limits", Ty::Any),
        pos("n", Ty::Any),
    ],
    Ty::Any,
    fourier_sin_seq,
);
