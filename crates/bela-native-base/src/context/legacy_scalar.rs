//! Existing raw scalar/range-bound primitives shared by N6 and N15.
//! Preserve the original sequence-kind marker and numeric/error ordering.
use crate::{Ctx, Result, Value};
use num_bigint::BigInt;
use num_integer::Integer as _;
use bela_core::{Error, Func};

pub fn integer(v: &Value) -> Option<BigInt> {
    match v {
        Value::Int(i) => Some(i.to_big()),
        Value::Bool(b) => Some(BigInt::from(u8::from(*b))),
        _ => None,
    }
}
pub fn binary(ctx: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<Value> {
    if let Some(v) = ctx.host.binary_operator(op, a, b)? {
        return Ok(v);
    }
    if let (Some(a), Some(b)) = (integer(a), integer(b)) {
        return Ok(Value::Int(
            match op {
                "*" => a * b,
                "+" => a + b,
                "//" => a.div_floor(&b),
                _ => unreachable!(),
            }
            .into(),
        ));
    }
    if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
        let (a, b) = (ctx.host.float(a)?, ctx.host.float(b)?);
        let v = match op {
            "*" => a * b,
            "+" => a + b,
            "//" => {
                let rem = a % b;
                let mut div = (a - rem) / b;
                if rem != 0.0 && (b < 0.0) != (rem < 0.0) {
                    div -= 1.0;
                }
                if div == 0.0 {
                    0.0_f64.copysign(a / b)
                } else {
                    let floor = div.floor();
                    if div - floor > 0.5 {
                        floor + 1.0
                    } else {
                        floor
                    }
                }
            }
            _ => unreachable!(),
        };
        return Ok(Value::Float(v));
    }
    if matches!(a, Value::Expr(_)) || matches!(b, Value::Expr(_)) {
        let (a, b) = (ctx.sympify_expr(a)?, ctx.sympify_expr(b)?);
        return Ok(Value::Expr(match op {
            "*" => ctx.core.mul([a, b])?,
            "+" => ctx.core.add([a, b])?,
            "//" => ctx.core.func(Func::Floor, &[ctx.core.div(&a, &b)?])?,
            _ => unreachable!(),
        }));
    }
    // A repeated sequence is still not a valid range endpoint; retaining its
    // kind avoids converting an invalid matrix dimension into a symbolic atom.
    if op == "*" {
        let seq = if integer(b).is_some() { a } else { b };
        if integer(a).is_some() || integer(b).is_some() {
            return match seq {
                Value::Str(_) => Ok(Value::str("")),
                Value::List(_) => Ok(Value::List(vec![])),
                Value::Tuple(_) => Ok(Value::Tuple(vec![])),
                _ => Err(Error::Type(format!(
                    "unsupported operand type(s) for {op}: '{}' and '{}'",
                    ctx.host.type_name(a),
                    ctx.host.type_name(b)
                ))
                .into()),
            };
        }
    }
    Err(Error::Type(format!(
        "unsupported operand type(s) for {op}: '{}' and '{}'",
        ctx.host.type_name(a),
        ctx.host.type_name(b)
    ))
    .into())
}
