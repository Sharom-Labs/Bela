//! Polynomial identity and constructor views through the shared table.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Lit, Ty, opt, pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polytools::prelude::PartfracContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

fn eq(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let left = args.value(0);
    let (p, pure) = ctx
        .poly_of(&left)?
        .ok_or_else(|| Error::Type("expected a polynomial".into()))?;
    let right = args.value(1);
    let strict = args.truthy(ctx, 2)?;
    let mut other_pure = pure;
    let other = if let Some((q, qpure)) = ctx.poly_of(&right)? {
        other_pure = qpure;
        if strict && pure && !qpure {
            return Ok(Value::Bool(false));
        }
        q
    } else {
        if strict {
            ctx.sympify_expr(&right)?;
            return Ok(Value::Bool(false));
        }
        let op = &super::poly_new::POLY_NEW;
        let mut positional = vec![Value::str(if pure { "PurePoly" } else { "Poly" }), right];
        positional.extend(p.gens.iter().cloned().map(Value::Expr));
        let bound = crate::bind(
            op,
            positional,
            vec![("domain", Value::Domain(p.dom.clone()))],
        )?;
        let value = match op.run(ctx, &bound) {
            Ok(v) => v,
            Err(e)
                if matches!(
                    crate::exception_class(&e),
                    Some("PolynomialError" | "DomainError" | "CoercionFailed")
                ) =>
            {
                return Ok(Value::Bool(false));
            }
            Err(e) => return Err(e),
        };
        ctx.poly_of(&value)?
            .ok_or_else(|| Error::Type("expected a polynomial".into()))?
            .0
    };
    if pure || (!strict && other_pure) {
        if p.gens.len() != other.gens.len() {
            return Ok(Value::Bool(false));
        }
        let mut other = other;
        other.gens = p.gens.clone();
        if strict {
            return Ok(Value::Bool(p == other));
        }
        return Ok(Value::Bool(match ctx.core.poly_unify(&p, &other) {
            Ok((p, q)) => p == q,
            Err(_) => false,
        }));
    }
    Ok(Value::Bool(p == other))
}
fn as_poly(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    if args.varargs.is_empty() && args.varkw.is_empty() {
        return Ok(args.value(0));
    }
    let op = &super::poly_new::POLY_NEW;
    let receiver = args.value(0);
    let carrier = if ctx.poly_of(&receiver)?.is_some() {
        receiver
    } else {
        ctx.sympify(&receiver)?
    };
    let (poly, pure) = ctx
        .poly_of(&carrier)?
        .ok_or_else(|| Error::Type("expected a polynomial".into()))?;
    let mut positional = vec![Value::str("Poly"), Value::poly(poly, pure)];
    positional.extend(args.varargs.iter().cloned());
    let keywords: Vec<(&str, Value)> = args
        .varkw
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let bound = crate::bind(op, positional, keywords)?;
    match op.run(ctx, &bound) {
        Ok(value) => Ok(
            if match &(value) {
                Value::Payload(__n16_payload_0)
                    if crate::models::transport::POLY
                        .borrow(&__n16_payload_0)
                        .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
                {
                    let _ = crate::models::transport::POLY
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    true
                }
                _ => false,
            } {
                value
            } else {
                Value::None
            },
        ),
        Err(e)
            if matches!(
                crate::exception_class(&e),
                Some("PolynomialError" | "GeneratorsNeeded" | "PolynomialOptionError")
            ) =>
        {
            Ok(Value::None)
        }
        Err(e) => Err(e),
    }
}

macro_rules! compare_method {
    ($id:ident,$name:literal,$kernel:ident) => {
        pub static $id: Op = Op::method(
            concat!("Poly.", $name),
            concat!("sympy.polys.polytools.Poly.", $name),
            "Poly",
            &[
                pos("f", Ty::Any),
                pos("g", Ty::Any),
                opt("strict", Ty::Truthy, Lit::Bool(false)),
            ],
            Ty::Any,
            $kernel,
        );
    };
}
fn ne(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Value::Bool(equal) = eq(ctx, a)? else {
        unreachable!("equality is boolean")
    };
    Ok(Value::Bool(!equal))
}
compare_method!(EQ, "eq", eq);
compare_method!(NE, "ne", ne);
fn rat_clear_denoms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = super::methods::recv(ctx, a)?;
    let q = if let Some((q, _)) = ctx.poly_of(&a.value(1))? {
        q
    } else {
        super::methods::unify_values(ctx, &a.value(0), &a.value(1))?.1
    };
    let (p, q) = ctx.core.rat_clear_denoms(&p, &q)?;
    Ok(Value::Tuple(vec![
        Value::poly(p, pure),
        Value::poly(q, pure),
    ]))
}
pub static RAT_CLEAR_DENOMS: Op = Op::method(
    "Poly.rat_clear_denoms",
    "sympy.polys.polytools.Poly.rat_clear_denoms",
    "Poly",
    &[pos("self", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    rat_clear_denoms,
);
pub static AS_POLY: Op = Op::method(
    "Poly.as_poly",
    "sympy.polys.polytools.Poly.as_poly",
    "Poly",
    &[
        pos("self", Ty::Any),
        varargs("gens", Ty::Any),
        varkw("args"),
    ],
    Ty::Any,
    as_poly,
)
.borrow_objects();
