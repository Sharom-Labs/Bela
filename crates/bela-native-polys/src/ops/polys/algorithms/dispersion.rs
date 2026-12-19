//! `sympy.polys.dispersion`: `dispersionset` and `dispersion` (functions
//! and `Poly` methods) over `Context::poly_dispersionset`.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::DispersionContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

/// `Poly(v, *gens, **args)`.
fn poly(ctx: &Ctx<'_>, v: &Value, a: &Args) -> Result<bela_polytools::poly::Poly> {
    let p = super::poly_new::new(ctx, v, &a.varargs, &a.varkw, false)?;
    match ctx.poly_of(&p)? {
        Some((p, _)) => Ok(p),
        None => Err(NativeError::Core(Error::Type("expected a Poly".into()))),
    }
}

fn set(v: Vec<Value>) -> Value {
    Value::Set(v.into_iter().collect())
}

/// `max(J)` of the dispersion set, `-oo` for an empty one.
fn largest(ctx: &Ctx<'_>, v: Vec<Value>) -> Result<Value> {
    let mut best: Option<Value> = None;
    for e in v {
        best = match best {
            Some(b) if !ctx.host.compare(">", &e, &b)? => Some(b),
            _ => Some(e),
        };
    }
    Ok(
        best.unwrap_or_else(|| {
            Value::Expr(ctx.core.special(bela_core::Special::NegativeInfinity))
        }),
    )
}

fn pair(ctx: &Ctx<'_>, a: &Args) -> Result<Vec<Value>> {
    let p = poly(ctx, &a.value(0), a)?;
    let q = match a.value(1) {
        Value::None => None,
        v => Some(poly(ctx, &v, a)?),
    };
    dispersionset(ctx, &p, q.as_ref())
}

/// `Value`s of the dispersion set: a constant polynomial's is the Python
/// set `{0}` (an int), computed shifts are SymPy numbers.
fn dispersionset(
    ctx: &Ctx<'_>,
    p: &bela_polytools::poly::Poly,
    q: Option<&bela_polytools::poly::Poly>,
) -> Result<Vec<Value>> {
    let j = ctx.core.poly_dispersionset(p, q)?;
    let deg = |f: &bela_polytools::poly::Poly| ctx.core.poly_degree(f, 0).unwrap_or(-1);
    let constant = deg(p) < 1 || q.is_some_and(|q| deg(q) < 1);
    Ok(if constant {
        vec![Value::int(0)]
    } else {
        j.into_iter().map(Value::Expr).collect()
    })
}

const PARAMS: &[crate::op::Param] = &[
    pos("p", Ty::Any),
    opt("q", Ty::Any, Lit::None),
    varargs("gens", Ty::Any),
    varkw("args"),
];

pub static DISPERSIONSET: Op = Op::function(
    "dispersionset",
    "sympy.polys.dispersion.dispersionset",
    PARAMS,
    Ty::Any,
    |ctx, a| Ok(set(pair(ctx, a)?)),
);

pub static DISPERSION: Op = Op::function(
    "dispersion",
    "sympy.polys.dispersion.dispersion",
    PARAMS,
    Ty::Any,
    |ctx, a| largest(ctx, pair(ctx, a)?),
);

fn method_pair(ctx: &Ctx<'_>, a: &Args) -> Result<Vec<Value>> {
    let f = ctx
        .poly_of(&a.value(0))?
        .ok_or_else(|| NativeError::Core(Error::Type("expected a Poly".into())))?
        .0;
    let g = match a.value(1) {
        Value::None => None,
        v => Some(match ctx.poly_of(&v)? {
            Some((g, _)) => g,
            None => poly(ctx, &v, a)?,
        }),
    };
    dispersionset(ctx, &f, g.as_ref())
}

pub static POLY_DISPERSIONSET: Op = Op::method(
    "Poly.dispersionset",
    "sympy.polys.polytools.Poly.dispersionset",
    "Poly",
    &[pos("f", Ty::Any), opt("g", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| Ok(set(method_pair(ctx, a)?)),
);

pub static POLY_DISPERSION: Op = Op::method(
    "Poly.dispersion",
    "sympy.polys.polytools.Poly.dispersion",
    "Poly",
    &[pos("f", Ty::Any), opt("g", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| largest(ctx, method_pair(ctx, a)?),
);
