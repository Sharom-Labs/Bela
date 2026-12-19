//! Stateless Risch helpers over the shared expression/polynomial records.
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Items, Value};
use bela_core::{Error, Expr};
use bela_integrals::risch as R;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::poly::Poly;
pub fn poly(ctx: &Ctx<'_>, v: &Value, attribute: &str) -> Result<Poly> {
    ctx.poly_of(v)?.map(|(p, _)| p).ok_or_else(|| {
        Error::Attribute(format!(
            "'{}' object has no attribute '{}'",
            ctx.host.type_name(v),
            attribute
        ))
        .into()
    })
}
fn as_expr(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if let Some((p, _)) = ctx.poly_of(v)? {
        return Ok(R::poly::ex(ctx.core, &p));
    }
    match v {
        Value::Expr(e) => Ok(e.clone()),
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'as_expr'",
            ctx.host.type_name(v)
        ))
        .into()),
    }
}
fn pair((a, b): (Poly, Poly)) -> Value {
    Value::Tuple(vec![Value::poly(a, false), Value::poly(b, false)])
}
fn integer_powers(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let items = match ctx.items(&a.value(0))? {
        Some(Items::Sequence(v) | Items::Set(v)) => v,
        Some(Items::Mapping(v)) => v.into_iter().map(|(k, _)| k).collect(),
        None => {
            return Err(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(&a.value(0))
            ))
            .into());
        }
    };
    let exprs = items
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let python_numbers = items
        .iter()
        .map(|v| matches!(v, Value::Int(_) | Value::Float(_)))
        .collect::<Vec<_>>();
    let result =
        ctx.detached(|| R::basics::integer_powers_typed(ctx.core, &exprs, &python_numbers))?;
    // The source items remain the source values (Python ints are not Basic).
    // Only the bases and factors are computed symbolic expressions.
    let mut used = vec![false; items.len()];
    Ok(Value::List(
        result
            .into_iter()
            .map(|(b, terms)| {
                Value::Tuple(vec![
                    Value::Expr(b),
                    Value::List(
                        terms
                            .into_iter()
                            .map(|(item, k)| {
                                let i = exprs
                                    .iter()
                                    .enumerate()
                                    .position(|(i, e)| !used[i] && *e == item)
                                    .expect("source term");
                                used[i] = true;
                                Value::Tuple(vec![items[i].clone(), Value::Expr(k)])
                            })
                            .collect(),
                    ),
                ])
            })
            .collect(),
    ))
}
fn gcdex_diophantine(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = poly(ctx, &a.value(0), "half_gcdex")?;
    let q = poly(ctx, &a.value(1), "degree")?;
    let c = poly(ctx, &a.value(2), "exquo")?;
    Ok(pair(ctx.detached(|| {
        R::basics::gcdex_diophantine(ctx.core, &p, &q, &c)
    })?))
}
fn as_poly_1t(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = as_expr(ctx, &a.value(0))?;
    let t = ctx.sympify_expr(&a.value(1))?;
    let z = ctx.sympify_expr(&a.value(2))?;
    Ok(Value::poly(
        ctx.detached(|| R::basics::as_poly_1t(ctx.core, &p, &t, &z))?,
        false,
    ))
}
fn get_case_entry(core: &bela_core::Context, d: &Poly, t: &Expr) -> Result<Value> {
    Ok(Value::str(R::extension::get_case(core, d, t)?.name()))
}
fn get_case(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let d = poly(ctx, &a.value(0), "expr")?;
    let t = ctx.sympify_expr(&a.value(1))?;
    get_case_entry(ctx.core, &d, &t)
}

pub static INTEGER_POWERS: Op = Op::function(
    "risch.integer_powers",
    "sympy.integrals.risch.integer_powers",
    &[pos("exprs", Ty::Any)],
    Ty::Any,
    integer_powers,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("integer_powers"),
});

pub static GCDEX_DIOPHANTINE: Op = Op::function(
    "risch.gcdex_diophantine",
    "sympy.integrals.risch.gcdex_diophantine",
    &[pos("a", Ty::Any), pos("b", Ty::Any), pos("c", Ty::Any)],
    Ty::Any,
    gcdex_diophantine,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("gcdex_diophantine"),
});

pub static AS_POLY_1T: Op = Op::function(
    "risch.as_poly_1t",
    "sympy.integrals.risch.as_poly_1t",
    &[pos("p", Ty::Any), pos("t", Ty::Any), pos("z", Ty::Any)],
    Ty::Any,
    as_poly_1t,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("as_poly_1t"),
});

pub static GET_CASE: Op = Op::function(
    "risch.get_case",
    "sympy.integrals.risch.get_case",
    &[pos("d", Ty::Any), pos("t", Ty::Any)],
    Ty::Any,
    get_case,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("get_case"),
})
.fast(bela_native_polys::poly_expr_fast!(get_case_entry));
