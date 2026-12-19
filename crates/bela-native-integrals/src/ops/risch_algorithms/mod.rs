//! Risch reduction kernels over shared polynomial values and aliased towers.
use super::risch_tower::run;
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Expr;
use bela_integrals::risch as R;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::poly::Poly;

pub fn poly(ctx: &Ctx<'_>, a: &Args, index: usize) -> Result<Poly> {
    super::risch::poly(ctx, &a.value(index), "rep")
}
pub fn optional_expr(ctx: &Ctx<'_>, a: &Args, index: usize) -> Result<Option<Expr>> {
    let value = a.value(index);
    if value.is_none() {
        Ok(None)
    } else {
        ctx.sympify_expr(&value).map(Some)
    }
}
pub fn pair((a, d): (Poly, Poly)) -> Value {
    Value::Tuple(vec![Value::poly(a, false), Value::poly(d, false)])
}

fn derivation(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = if let Some((p, _)) = ctx.poly_of(&a.value(0))? {
        R::basics::PolyOrExpr::Poly(p)
    } else {
        R::basics::PolyOrExpr::Expr(ctx.sympify_expr(&a.value(0))?)
    };
    let coefficient = a.truthy(ctx, 2)?;
    if a.truthy(ctx, 3)? {
        Ok(Value::Expr(run(ctx, &a.value(1), |de| {
            Ok(R::basics::derivation_basic(ctx.core, &p, de, coefficient)?)
        })?))
    } else {
        Ok(Value::poly(
            run(ctx, &a.value(1), |de| {
                Ok(R::basics::derivation_of(ctx.core, &p, de, coefficient)?)
            })?,
            false,
        ))
    }
}
fn splitfactor(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, z) = (poly(ctx, a, 0)?, optional_expr(ctx, a, 3)?);
    let coefficient = a.truthy(ctx, 2)?;
    Ok(pair(run(ctx, &a.value(1), |de| {
        Ok(R::split::splitfactor(
            ctx.core,
            &p,
            de,
            coefficient,
            z.as_ref(),
        )?)
    })?))
}
fn splitfactor_sqf(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, z) = (poly(ctx, a, 0)?, optional_expr(ctx, a, 3)?);
    let (coefficient, basic) = (a.truthy(ctx, 2)?, a.truthy(ctx, 4)?);
    let (normal, special) = run(ctx, &a.value(1), |de| {
        Ok(R::split::splitfactor_sqf(
            ctx.core,
            &p,
            de,
            coefficient,
            z.as_ref(),
            basic,
        )?)
    })?;
    let factors = |xs: Vec<(Poly, usize)>| {
        Value::Tuple(
            xs.into_iter()
                .map(|(p, n)| Value::Tuple(vec![Value::poly(p, false), Value::int(n as i64)]))
                .collect(),
        )
    };
    Ok(Value::Tuple(vec![factors(normal), factors(special)]))
}
fn canonical_representation(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, d) = (poly(ctx, a, 0)?, poly(ctx, a, 1)?);
    let (q, s, n) = run(ctx, &a.value(2), |de| {
        Ok(R::split::canonical_representation(ctx.core, &p, &d, de)?)
    })?;
    Ok(Value::Tuple(vec![Value::poly(q, false), pair(s), pair(n)]))
}
fn hermite_reduce(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, d) = (poly(ctx, a, 0)?, poly(ctx, a, 1)?);
    let (g, h, r) = run(ctx, &a.value(2), |de| {
        Ok(R::hermite::hermite_reduce(ctx.core, &p, &d, de)?)
    })?;
    Ok(Value::Tuple(vec![pair(g), pair(h), pair(r)]))
}
fn polynomial_reduce(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = poly(ctx, a, 0)?;
    Ok(pair(run(ctx, &a.value(1), |de| {
        Ok(R::hermite::polynomial_reduce(ctx.core, &p, de)?)
    })?))
}
macro_rules! recognize {
    ($name:ident) => {
        fn $name(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
            let (p, d, z) = (
                poly(ctx, a, 0)?,
                poly(ctx, a, 1)?,
                optional_expr(ctx, a, 3)?,
            );
            Ok(Value::Bool(run(ctx, &a.value(2), |de| {
                Ok(R::laurent::$name(ctx.core, &p, &d, de, z.as_ref())?)
            })?))
        }
    };
}
recognize!(recognize_derivative);
recognize!(recognize_log_derivative);

pub static DERIVATION: Op = Op::function(
    "risch.derivation",
    "sympy.integrals.risch.derivation",
    &[
        pos("p", Ty::Any),
        pos("DE", Ty::Any),
        opt("coefficientD", Ty::Truthy, Lit::Bool(false)),
        opt("basic", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    derivation,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("derivation"),
});

pub static SPLITFACTOR: Op = Op::function(
    "risch.splitfactor",
    "sympy.integrals.risch.splitfactor",
    &[
        pos("p", Ty::Any),
        pos("DE", Ty::Any),
        opt("coefficientD", Ty::Truthy, Lit::Bool(false)),
        opt("z", Ty::Any, Lit::None),
    ],
    Ty::Any,
    splitfactor,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("splitfactor"),
});

pub static SPLITFACTOR_SQF: Op = Op::function(
    "risch.splitfactor_sqf",
    "sympy.integrals.risch.splitfactor_sqf",
    &[
        pos("p", Ty::Any),
        pos("DE", Ty::Any),
        opt("coefficientD", Ty::Truthy, Lit::Bool(false)),
        opt("z", Ty::Any, Lit::None),
        opt("basic", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    splitfactor_sqf,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("splitfactor_sqf"),
});

pub static CANONICAL_REPRESENTATION: Op = Op::function(
    "risch.canonical_representation",
    "sympy.integrals.risch.canonical_representation",
    &[pos("a", Ty::Any), pos("d", Ty::Any), pos("DE", Ty::Any)],
    Ty::Any,
    canonical_representation,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("canonical_representation"),
});

pub static HERMITE_REDUCE: Op = Op::function(
    "risch.hermite_reduce",
    "sympy.integrals.risch.hermite_reduce",
    &[pos("a", Ty::Any), pos("d", Ty::Any), pos("DE", Ty::Any)],
    Ty::Any,
    hermite_reduce,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("hermite_reduce"),
});

pub static POLYNOMIAL_REDUCE: Op = Op::function(
    "risch.polynomial_reduce",
    "sympy.integrals.risch.polynomial_reduce",
    &[pos("p", Ty::Any), pos("DE", Ty::Any)],
    Ty::Any,
    polynomial_reduce,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("polynomial_reduce"),
});

pub static RECOGNIZE_DERIVATIVE: Op = Op::function(
    "risch.recognize_derivative",
    "sympy.integrals.risch.recognize_derivative",
    &[
        pos("a", Ty::Any),
        pos("d", Ty::Any),
        pos("DE", Ty::Any),
        opt("z", Ty::Any, Lit::None),
    ],
    Ty::Any,
    recognize_derivative,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("recognize_derivative"),
});

pub static RECOGNIZE_LOG_DERIVATIVE: Op = Op::function(
    "risch.recognize_log_derivative",
    "sympy.integrals.risch.recognize_log_derivative",
    &[
        pos("a", Ty::Any),
        pos("d", Ty::Any),
        pos("DE", Ty::Any),
        opt("z", Ty::Any, Lit::None),
    ],
    Ty::Any,
    recognize_log_derivative,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("recognize_log_derivative"),
});
