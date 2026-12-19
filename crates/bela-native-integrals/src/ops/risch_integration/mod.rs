//! Residue reduction and elementary integration over shared towers.
use super::risch_algorithms::{optional_expr, pair, poly};
use super::risch_tower::{risch_error, run, tower};
use crate::op::{Lit, Ty, kwonly, opt, pos, varkw};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_integrals::Conds;
use bela_integrals::risch as R;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

fn sequence(ctx: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    match value {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        _ => ctx.host.iter_items(value, false)?.ok_or_else(|| {
            Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(value)
            ))
            .into()
        }),
    }
}
fn log_arg(ctx: &Ctx<'_>, value: &Value) -> Result<R::residue::LogPart> {
    sequence(ctx, value)?
        .into_iter()
        .map(|v| {
            let parts = sequence(ctx, &v)?;
            if parts.len() != 2 {
                return Err(Error::InvalidArgument("expected a polynomial pair".into()).into());
            }
            Ok((
                super::risch::poly(ctx, &parts[0], "rep")?,
                super::risch::poly(ctx, &parts[1], "rep")?,
            ))
        })
        .collect()
}
fn laurent_series(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, d, f) = (poly(ctx, a, 0)?, poly(ctx, a, 1)?, poly(ctx, a, 2)?);
    let n = usize::try_from(a.int(ctx, 3)?)
        .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?;
    Ok(
        match run(ctx, &a.value(4), |de| {
            Ok(R::laurent::laurent_series(ctx.core, &p, &d, &f, n, de)?)
        })? {
            None => Value::int(0),
            Some((p, d, h)) => Value::Tuple(vec![
                Value::poly(p, false),
                Value::poly(d, false),
                Value::List(h.into_iter().map(|p| Value::poly(p, false)).collect()),
            ]),
        },
    )
}
fn residue_reduce(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, d, z) = (
        poly(ctx, a, 0)?,
        poly(ctx, a, 1)?,
        optional_expr(ctx, a, 3)?,
    );
    let invert = a.truthy(ctx, 4)?;
    let (h, b) = run(ctx, &a.value(2), |de| {
        Ok(R::residue::residue_reduce(
            ctx.core,
            &p,
            &d,
            de,
            z.as_ref(),
            invert,
        )?)
    })?;
    Ok(Value::Tuple(vec![
        Value::List(h.into_iter().map(pair).collect()),
        Value::Bool(b),
    ]))
}
macro_rules! residue_expression {
    ($name:ident) => {
        fn $name(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
            let (h, z) = (log_arg(ctx, &a.value(0))?, ctx.sympify_expr(&a.value(2))?);
            Ok(Value::Expr(run(ctx, &a.value(1), |de| {
                Ok(R::residue::$name(ctx.core, &h, de, &z)?)
            })?))
        }
    };
}
residue_expression!(residue_reduce_to_basic);
residue_expression!(residue_reduce_derivation);
fn integrate_primitive_polynomial(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = poly(ctx, a, 0)?;
    let (q, r, b) = run(ctx, &a.value(1), |de| {
        R::primitive::integrate_primitive_polynomial(ctx.core, &p, de)
    })?;
    Ok(Value::Tuple(vec![
        Value::poly(q, false),
        Value::poly(r, false),
        Value::Bool(b),
    ]))
}
fn expressions((g, i, b): (Expr, Expr, bool)) -> Value {
    Value::Tuple(vec![Value::Expr(g), Value::Expr(i), Value::Bool(b)])
}
fn integrate_primitive(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, d, z) = (
        poly(ctx, a, 0)?,
        poly(ctx, a, 1)?,
        optional_expr(ctx, a, 3)?,
    );
    Ok(expressions(run(ctx, &a.value(2), |de| {
        R::primitive::integrate_primitive(ctx.core, &p, &d, de, z.as_ref())
    })?))
}
fn integrate_hyperexponential_polynomial(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, z) = (poly(ctx, a, 0)?, ctx.sympify_expr(&a.value(2))?);
    let (qa, qd, b) = run(ctx, &a.value(1), |de| {
        R::hyperexponential::integrate_hyperexponential_polynomial(ctx.core, &p, de, &z)
    })?;
    Ok(Value::Tuple(vec![
        Value::poly(qa, false),
        Value::poly(qd, false),
        Value::Bool(b),
    ]))
}
fn conds(ctx: &Ctx<'_>, value: &Value) -> Result<Conds> {
    let name = ctx
        .string_value(value)
        .ok_or_else(|| Error::Type("conds must be a string".into()))?;
    Conds::from_name(&name).ok_or_else(|| {
        Error::InvalidArgument(format!(
            "conds must be one of \"separate\", \"piecewise\", \"none\", got: {name}"
        ))
        .into()
    })
}
fn integrate_hyperexponential(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, d, z, conds) = (
        poly(ctx, a, 0)?,
        poly(ctx, a, 1)?,
        optional_expr(ctx, a, 3)?,
        conds(ctx, &a.value(4))?,
    );
    Ok(expressions(run(ctx, &a.value(2), |de| {
        R::hyperexponential::integrate_hyperexponential(ctx.core, &p, &d, de, z.as_ref(), conds)
    })?))
}
fn integrate_hypertangent_polynomial(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = poly(ctx, a, 0)?;
    Ok(pair(run(ctx, &a.value(1), |de| {
        R::hypertangent::integrate_hypertangent_polynomial(ctx.core, &p, de)
    })?))
}
fn integrate_nonlinear_no_specials(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, d, z) = (
        poly(ctx, a, 0)?,
        poly(ctx, a, 1)?,
        optional_expr(ctx, a, 3)?,
    );
    let (g, b) = run(ctx, &a.value(2), |de| {
        R::hypertangent::integrate_nonlinear_no_specials(ctx.core, &p, &d, de, z.as_ref())
    })?;
    Ok(Value::Tuple(vec![Value::Expr(g), Value::Bool(b)]))
}
fn risch_integrate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x) = (
        ctx.sympify_expr(&a.value(0))?,
        ctx.sympify_expr(&a.value(1))?,
    );
    let extension = if a.value(2).is_none() {
        None
    } else {
        Some(
            tower(ctx, &a.value(2))?
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
        )
    };
    let name = ctx
        .string_value(&a.value(3))
        .ok_or_else(|| Error::Type("handle_first must be a string".into()))?;
    let opts = R::integrate::RischOptions {
        handle_first: R::extension::HandleFirst::from_name(&name)?,
        rewrite_complex: if a.value(5).is_none() {
            None
        } else {
            Some(a.truthy(ctx, 5)?)
        },
        conds: conds(ctx, &a.value(6))?,
    };
    let (r, i) = ctx
        .detached(|| R::integrate::risch_integrate_separate(ctx.core, &f, &x, extension, &opts))
        .map_err(risch_error)?;
    Ok(if a.truthy(ctx, 4)? {
        Value::Tuple(vec![
            Value::Expr(r),
            if i.is_zero() {
                Value::int(0)
            } else {
                Value::Expr(i)
            },
        ])
    } else {
        Value::Expr(ctx.core.add([r, i])?)
    })
}
fn expr(ctx: &Ctx<'_>, value: &Value) -> Result<Expr> {
    Ok(if let Some((p, _)) = ctx.poly_of(value)? {
        ctx.core.poly_as_expr(&p)
    } else {
        ctx.sympify_expr(value)?
    })
}
fn frac_in(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let f = match &f {
        Value::Tuple(xs) | Value::List(xs) if xs.len() == 2 => {
            bela_core::Context::div(ctx.core, &expr(ctx, &xs[0])?, &expr(ctx, &xs[1])?)?
        }
        _ => expr(ctx, &f)?,
    };
    let t = ctx.sympify_expr(&a.value(1))?;
    let cancel = a.truthy(ctx, 2)?;
    // The supported options are coefficient-domain metadata, not Python mathematics.
    let mut field = false;
    for (name, value) in &a.varkw {
        match name.as_str() {
            "field" => field = ctx.truthy(value)?,
            "expand" => {}
            _ => {
                return Err(
                    Error::NotImplemented(format!("frac_in with options ['{name}']")).into(),
                );
            }
        }
    }
    Ok(pair(ctx.detached(|| {
        R::basics::frac_in(ctx.core, &f, &t, cancel, field)
    })?))
}

pub static LAURENT_SERIES: Op = Op::function(
    "risch.laurent_series",
    "sympy.integrals.risch.laurent_series",
    &[
        pos("a", Ty::Any),
        pos("d", Ty::Any),
        pos("F", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    laurent_series,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("laurent_series"),
});

pub static RESIDUE_REDUCE: Op = Op::function(
    "risch.residue_reduce",
    "sympy.integrals.risch.residue_reduce",
    &[
        pos("a", Ty::Any),
        pos("d", Ty::Any),
        pos("DE", Ty::Any),
        opt("z", Ty::Any, Lit::None),
        opt("invert", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    residue_reduce,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("residue_reduce"),
});

pub static RESIDUE_REDUCE_TO_BASIC: Op = Op::function(
    "risch.residue_reduce_to_basic",
    "sympy.integrals.risch.residue_reduce_to_basic",
    &[pos("H", Ty::Any), pos("DE", Ty::Any), pos("z", Ty::Any)],
    Ty::Any,
    residue_reduce_to_basic,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("residue_reduce_to_basic"),
});

pub static RESIDUE_REDUCE_DERIVATION: Op = Op::function(
    "risch.residue_reduce_derivation",
    "sympy.integrals.risch.residue_reduce_derivation",
    &[pos("H", Ty::Any), pos("DE", Ty::Any), pos("z", Ty::Any)],
    Ty::Any,
    residue_reduce_derivation,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("residue_reduce_derivation"),
});

pub static INTEGRATE_PRIMITIVE_POLYNOMIAL: Op = Op::function(
    "risch.integrate_primitive_polynomial",
    "sympy.integrals.risch.integrate_primitive_polynomial",
    &[pos("p", Ty::Any), pos("DE", Ty::Any)],
    Ty::Any,
    integrate_primitive_polynomial,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("integrate_primitive_polynomial"),
});

pub static INTEGRATE_PRIMITIVE: Op = Op::function(
    "risch.integrate_primitive",
    "sympy.integrals.risch.integrate_primitive",
    &[
        pos("a", Ty::Any),
        pos("d", Ty::Any),
        pos("DE", Ty::Any),
        opt("z", Ty::Any, Lit::None),
    ],
    Ty::Any,
    integrate_primitive,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("integrate_primitive"),
});

pub static INTEGRATE_HYPEREXPONENTIAL_POLYNOMIAL: Op = Op::function(
    "risch.integrate_hyperexponential_polynomial",
    "sympy.integrals.risch.integrate_hyperexponential_polynomial",
    &[pos("p", Ty::Any), pos("DE", Ty::Any), pos("z", Ty::Any)],
    Ty::Any,
    integrate_hyperexponential_polynomial,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("integrate_hyperexponential_polynomial"),
});

pub static INTEGRATE_HYPEREXPONENTIAL: Op = Op::function(
    "risch.integrate_hyperexponential",
    "sympy.integrals.risch.integrate_hyperexponential",
    &[
        pos("a", Ty::Any),
        pos("d", Ty::Any),
        pos("DE", Ty::Any),
        opt("z", Ty::Any, Lit::None),
        opt("conds", Ty::Any, Lit::Str("piecewise")),
    ],
    Ty::Any,
    integrate_hyperexponential,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("integrate_hyperexponential"),
});

pub static INTEGRATE_HYPERTANGENT_POLYNOMIAL: Op = Op::function(
    "risch.integrate_hypertangent_polynomial",
    "sympy.integrals.risch.integrate_hypertangent_polynomial",
    &[pos("p", Ty::Any), pos("DE", Ty::Any)],
    Ty::Any,
    integrate_hypertangent_polynomial,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("integrate_hypertangent_polynomial"),
});

pub static INTEGRATE_NONLINEAR_NO_SPECIALS: Op = Op::function(
    "risch.integrate_nonlinear_no_specials",
    "sympy.integrals.risch.integrate_nonlinear_no_specials",
    &[
        pos("a", Ty::Any),
        pos("d", Ty::Any),
        pos("DE", Ty::Any),
        opt("z", Ty::Any, Lit::None),
    ],
    Ty::Any,
    integrate_nonlinear_no_specials,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("integrate_nonlinear_no_specials"),
});

pub static RISCH_INTEGRATE: Op = Op::function(
    "risch.risch_integrate",
    "sympy.integrals.risch.risch_integrate",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        opt("extension", Ty::Any, Lit::None),
        opt("handle_first", Ty::Any, Lit::Str("log")),
        opt("separate_integral", Ty::Truthy, Lit::Bool(false)),
        opt("rewrite_complex", Ty::Any, Lit::None),
        opt("conds", Ty::Any, Lit::Str("piecewise")),
    ],
    Ty::Any,
    risch_integrate,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("risch_integrate"),
});

pub static FRAC_IN: Op = Op::function(
    "risch.frac_in",
    "sympy.integrals.risch.frac_in",
    &[
        pos("f", Ty::Any),
        pos("t", Ty::Any),
        kwonly("cancel", Ty::Truthy, Lit::Bool(false)),
        varkw("kwargs"),
    ],
    Ty::Any,
    frac_in,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("frac_in"),
});
