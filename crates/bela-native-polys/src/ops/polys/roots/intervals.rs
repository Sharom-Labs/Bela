//! `sympy.polys.polytools.intervals`: the isolating intervals of one
//! polynomial (`Poly(F).intervals(...)`) or the real roots of several
//! (`dup_isolate_real_roots_list` over `QQ`).
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use num_rational::BigRational;
use bela_core::Error;

use super::gcd::iterable;
use super::methods_more::INTERVALS as POLY_INTERVALS;
use super::options::Options;
use super::polify::parallel_poly_from_expr;
use super::roots::rational;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static INTERVALS: Op = Op::function(
    "intervals",
    "sympy.polys.polytools.intervals",
    &[
        pos("F", Ty::Any),
        opt("all", Ty::Any, Lit::Bool(false)),
        opt("eps", Ty::Any, Lit::None),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("strict", Ty::Any, Lit::Bool(false)),
        opt("fast", Ty::Any, Lit::Bool(false)),
        opt("sqf", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    intervals,
);

fn poly_error(m: String) -> NativeError {
    NativeError::Core(Error::Polynomial(m))
}

/// `QQ.convert(v)` of an optional bound.
fn bound(ctx: &Ctx<'_>, v: &Value) -> Result<Option<BigRational>> {
    if v.is_none() {
        return Ok(None);
    }
    rational(ctx, v).map(Some)
}

fn intervals(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    // A string has `__iter__`: its characters are the expressions.
    let items = match &f {
        Value::Str(s) => Some(s.chars().map(|c| Value::str(&c.to_string())).collect()),
        _ => iterable(ctx, &f)?,
    };
    let Some(items) = items else {
        // `Poly(F)` (`GeneratorsNeeded`: no roots), then `F.intervals`.
        let p = match super::poly_new::new(ctx, &f, &[], &[], false) {
            Err(NativeError::Core(Error::Polynomial(m))) if m.starts_with("GeneratorsNeeded") => {
                return Ok(Value::List(vec![]));
            }
            r => r?,
        };
        let args = crate::bind(
            &POLY_INTERVALS,
            vec![p, a.value(1), a.value(2), a.value(3), a.value(4)],
            vec![("fast", a.value(6)), ("sqf", a.value(7))],
        )?;
        return POLY_INTERVALS.run(ctx, &args);
    };
    let mut opt = Options::build(ctx, &[], &[("domain".into(), Value::str("QQ"))])?;
    let polys = match parallel_poly_from_expr(ctx, &items, &mut opt)? {
        Ok(ps) => ps,
        Err(failed) => {
            let shown = items
                .iter()
                .map(|v| ctx.host.to_str(v))
                .collect::<Result<Vec<_>>>()?;
            let _ = failed;
            return Err(poly_error(format!(
                "PolificationFailed: Cannot construct polynomials from {}",
                shown.join(", ")
            )));
        }
    };
    if opt.gens().len() > 1 {
        return Err(poly_error("MultivariatePolynomialError: ".into()));
    }
    let eps = bound(ctx, &a.value(2))?;
    if let Some(e) = &eps
        && *e <= BigRational::from_integer(0.into())
    {
        return Err(NativeError::Core(Error::InvalidArgument(
            "'eps' must be a positive rational".into(),
        )));
    }
    let inf = bound(ctx, &a.value(3))?;
    let sup = bound(ctx, &a.value(4))?;
    let strict = ctx.truthy(&a.value(5))?;
    let fast = ctx.truthy(&a.value(6))?;
    let ps: Vec<_> = polys.into_iter().map(|(p, _)| p).collect();
    let core = ctx.core;
    let r = ctx.detached(|| {
        core.polys_intervals(&ps, eps.as_ref(), inf.as_ref(), sup.as_ref(), strict, fast)
    })?;
    Ok(Value::List(
        r.into_iter()
            .map(|((s, t), ix)| {
                let iv = Value::Tuple(vec![Value::Expr(s), Value::Expr(t)]);
                let ix = Value::Dict(
                    ix.into_iter()
                        .map(|(i, k)| (Value::int(i as i64), Value::int(k as i64)))
                        .collect(),
                );
                Value::Tuple(vec![iv, ix])
            })
            .collect(),
    ))
}
