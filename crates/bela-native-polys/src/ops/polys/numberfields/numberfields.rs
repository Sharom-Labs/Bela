//! Number-field utilities over shared values.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use num_bigint::BigInt;
use num_integer::Integer as _;

use bela_core::{Error, foreign::ExceptionKind};
use bela_polys::{
    domain::{Coef, Dom},
    numberfields::utilities::{self, DiscriminantError, PrimeExps},
};

use crate::Result;
use crate::op::pos;
use crate::{Args, Ctx, NativeError, Op, Ty, Value, bind, find};

pub static EXTRACT_FUNDAMENTAL_DISCRIMINANT: Op = Op::function(
    "extract_fundamental_discriminant",
    "sympy.polys.numberfields.utilities.extract_fundamental_discriminant",
    &[pos("a", Ty::Any)],
    Ty::Any,
    extract,
)
.borrow_objects()
.fast(crate::Fast::DiscriminantConstant);

const CONGRUENCE: &str = "To extract fundamental discriminant, number must be 0 or 1 mod 4.";

fn pair(parts: (PrimeExps, PrimeExps)) -> Value {
    let dict = |xs: PrimeExps| {
        Value::Dict(
            xs.into_iter()
                .map(|(p, e)| (Value::Int(p.into()), Value::int(i64::from(e))))
                .collect(),
        )
    };
    Value::Tuple(vec![dict(parts.0), dict(parts.1)])
}

fn unsupported(ctx: &Ctx<'_>, value: &Value) -> NativeError {
    Error::Type(format!(
        "unsupported operand type(s) for %: '{}' and 'int'",
        ctx.host.type_name(value)
    ))
    .into()
}

/// Preserve Python's numeric operator types before the strict integer check.
fn rem_four(ctx: &Ctx<'_>, a: &Value) -> Result<Value> {
    // C can encode Poly as its expression node, not only Value::Poly.
    // Both representations must take polynomial remainder, not Mod(expr, 4).
    if (match &(a) {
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
        Value::Expr(_) => true,
        _ => false,
    }) && ctx.poly_of(a)?.is_some()
    {
        let op = find("rem").expect("shared polynomial remainder");
        let args = bind(
            op,
            vec![a.clone(), Value::int(4)],
            Vec::<(&str, Value)>::new(),
        )?;
        return op.run(ctx, &args);
    }
    let four = BigInt::from(4);
    match a {
        Value::Int(n) => Ok(Value::Int(n.to_big().mod_floor(&four).into())),
        Value::Bool(b) => Ok(Value::int(i64::from(*b))),
        Value::Expr(e) if matches!(e.node(), bela_core::Node::Special(s) if s.is_boolean()) => {
            Err(Error::Type("BooleanAtom not allowed in this context.".into()).into())
        }
        Value::Float(x) => {
            let mut r = x % 4.;
            if r < 0. {
                r += 4.;
            }
            Ok(Value::Float(r))
        }
        Value::Str(_) => {
            Err(Error::Type("not all arguments converted during string formatting".into()).into())
        }
        Value::None => Err(unsupported(ctx, a)),
        Value::List(_) => Err(unsupported(ctx, a)),
        Value::Tuple(_) => Err(unsupported(ctx, a)),
        Value::Set(_) => Err(unsupported(ctx, a)),
        Value::Dict(_) => Err(unsupported(ctx, a)),
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(unsupported(ctx, a))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            match (&e.dom, &e.coef) {
                (Dom::ZZ, Coef::Int(n)) => Ok(Value::Int(n.mod_floor(&four).into())),
                (Dom::FF(_), Coef::Mod(n)) => {
                    Ok(Value::element(&e.dom, Coef::Mod(n.mod_floor(&four))))
                }
                _ => Err(unsupported(ctx, a)),
            }
        }
        value if crate::owner::native_result(value) => {
            let mut result =
                crate::owner::data::<bela_core::matrix_data::Matrix>(ctx, "matrix.data", value)?;
            result.data = result
                .data
                .iter()
                .map(|e| ctx.core.number_mod_op(e, &ctx.core.integer(4)))
                .collect::<std::result::Result<_, _>>()?;
            crate::owner::query(
                ctx,
                "matrix.result-of",
                value,
                &[crate::owner::snapshot("matrix.storage-read", result)],
            )
        }
        _ => ctx.host.rem_verbatim(ctx.core, a, &Value::int(4)),
    }
}

fn equals_small(ctx: &Ctx<'_>, a: &Value, n: i64) -> Result<bool> {
    if (match &(a) {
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
        Value::Expr(_) => true,
        _ => false,
    }) && let Some((p, _)) = ctx.poly_of(a)?
    {
        return Ok(ctx.core.poly_as_expr(&p) == ctx.core.integer(n));
    }
    match a {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            match &e.coef {
                Coef::Int(i) | Coef::Mod(i) => Ok(*i == BigInt::from(n)),
                _ => ctx.host.eq(a, &Value::int(n)),
            }
        }
        _ => ctx.host.eq(a, &Value::int(n)),
    }
}

/// Constant results for exact builtin scalar data, not symbolic floats or
/// objects with user-defined numeric protocols. Also used by borrowed codecs.
pub fn constant(a: &Value) -> Option<[&'static [(i64, u32)]; 2]> {
    let n = match a {
        Value::Int(n) => n.to_i64()?,
        Value::Bool(b) => i64::from(*b),
        Value::Float(x) if *x == 0. => 0,
        Value::Float(x) if *x == 1. => 1,
        _ => return None,
    };
    utilities::discriminant_constant(n)
}

fn constant_value(parts: [&[(i64, u32)]; 2]) -> Value {
    Value::Tuple(
        parts
            .into_iter()
            .map(|xs| {
                Value::Dict(
                    xs.iter()
                        .map(|&(p, e)| (Value::int(p), Value::int(i64::from(e))))
                        .collect(),
                )
            })
            .collect(),
    )
}

/// Typed integer data entry, shared by the ordinary kernel and borrowed
/// codecs. No host operator can be overridden on a canonical builtin int.
pub fn integer_parts(ctx: &Ctx<'_>, n: &bela_core::Integer) -> Result<(PrimeExps, PrimeExps)> {
    utilities::discriminant_with_factorer(&n.to_big(), |n| {
        ctx.with_factor_cache(|| bela_ntheory::factorint(n))
    })
    .map_err(|error| Error::InvalidArgument(error.to_string()).into())
}

fn extract(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let a = args.value(0);
    if let Some(parts) = constant(&a) {
        return Ok(constant_value(parts));
    }
    if let Value::Int(n) = &a {
        return integer_parts(ctx, n).map(pair);
    }
    let r = rem_four(ctx, &a)?;
    if !equals_small(ctx, &r, 0)? && !equals_small(ctx, &r, 1)? {
        return Err(Error::InvalidArgument(CONGRUENCE.into()).into());
    }
    if equals_small(ctx, &a, 0)? {
        return Ok(constant_value(
            utilities::discriminant_constant(0).expect("constant"),
        ));
    }
    if equals_small(ctx, &a, 1)? {
        return Ok(constant_value(
            utilities::discriminant_constant(1).expect("constant"),
        ));
    }
    let n = match ctx.host.index_integer(&a) {
        Ok(n) => n.to_big(),
        Err(e) => {
            let is_type = matches!(&e, NativeError::Core(Error::Type(_)))
                || matches!(&e, NativeError::Core(Error::Foreign(f)) if f.kind() == ExceptionKind::Type);
            if is_type {
                return Err(Error::InvalidArgument(format!(
                    "{} is not an integer",
                    ctx.host.to_str(&a)?
                ))
                .into());
            }
            return Err(e);
        }
    };
    let factors = ctx.with_factor_cache(|| bela_ntheory::factorint(&n));
    let parts = utilities::discriminant_from_factors(factors).map_err(|e| match e {
        DiscriminantError::MissingTwo => NativeError::Key {
            key: Value::int(2),
            message: "2".into(),
        },
        DiscriminantError::NonpositiveTwoExponent => Error::Assertion(String::new()).into(),
    })?;
    Ok(pair(parts))
}
