//! Orders of rational functions require no differential-extension state.
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Value};
use bela_core::Error;
use bela_integrals::rde as D;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::poly::Poly;
fn poly(ctx: &Ctx<'_>, v: &Value) -> Result<Poly> {
    ctx.poly_of(v)?.map(|(p, _)| p).ok_or_else(|| {
        Error::Attribute(format!(
            "'{}' object has no attribute '_rep'",
            ctx.host.type_name(v)
        ))
        .into()
    })
}
/// SymPy's `order_at`/`order_at_oo`: `oo` for a zero polynomial, otherwise
/// a Python `int`.
fn order(ctx: &Ctx<'_>, v: i64) -> Value {
    if v >= D::order::INF / 2 {
        Value::Expr(D::oo(ctx.core))
    } else {
        Value::int(v)
    }
}
fn order_at(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = poly(ctx, &a.value(0))?;
    let p = poly(ctx, &a.value(1))?;
    let t = ctx.sympify_expr(&a.value(2))?;
    Ok(order(
        ctx,
        ctx.detached(|| D::order::order_at(ctx.core, &x, &p, &t))?,
    ))
}
fn order_at_oo(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = poly(ctx, &a.value(0))?;
    let p = poly(ctx, &a.value(1))?;
    let t = ctx.sympify_expr(&a.value(2))?;
    Ok(order(
        ctx,
        ctx.detached(|| D::order::order_at_oo(ctx.core, &x, &p, &t))?,
    ))
}

pub static ORDER_AT: Op = Op::function(
    "order_at",
    "sympy.integrals.rde.order_at",
    &[pos("a", Ty::Any), pos("p", Ty::Any), pos("t", Ty::Any)],
    Ty::Any,
    order_at,
);

pub static ORDER_AT_OO: Op = Op::function(
    "order_at_oo",
    "sympy.integrals.rde.order_at_oo",
    &[pos("a", Ty::Any), pos("d", Ty::Any), pos("t", Ty::Any)],
    Ty::Any,
    order_at_oo,
);

fn real_imag(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ba, bd) = (poly(ctx, &a.value(0))?, poly(ctx, &a.value(1))?);
    let generator = ctx.sympify_expr(&a.value(2))?;
    let (re, im, den) =
        ctx.detached(|| bela_integrals::prde::denom::real_imag(ctx.core, &ba, &bd, &generator))?;
    Ok(Value::Tuple(vec![
        Value::poly(re, false),
        Value::poly(im, false),
        Value::poly(den, false),
    ]))
}
pub static REAL_IMAG: Op = Op::function(
    "real_imag",
    "sympy.integrals.prde.real_imag",
    &[pos("ba", Ty::Any), pos("bd", Ty::Any), pos("gen", Ty::Any)],
    Ty::Any,
    real_imag,
);
