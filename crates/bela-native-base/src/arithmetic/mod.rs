//! Neutral scalar/Expr and reflected runtime arithmetic, extracted verbatim.
use crate::{Ctx, Result, Value};
use bela_core::{Error, Expr, Node, Special};

pub fn ordinary(ctx: &Ctx<'_>, value: &Value) -> Result<Option<Expr>> {
    if matches!(value, Value::Int(_) | Value::Float(_)) {
        return Ok(None);
    }
    Ok(ctx.host.native_expression(value)?.filter(|e| {
        !e.has_impure_opaque() && !matches!(e.node(), Node::Symbol(s) if s.subclass().is_some())
    }))
}
fn numeric_peer(ctx: &Ctx<'_>, value: &Value) -> Result<Option<Expr>> {
    match value {
        Value::Int(number) => return Ok(Some(ctx.core.integer(number.clone()))),
        Value::Float(number) => return Ok(Some(ctx.core.float(*number))),
        _ => {}
    }
    let primitive = ctx
        .host
        .primitive_value(value)?
        .unwrap_or_else(|| value.clone());
    Ok(match primitive {
        Value::Int(number) => Some(ctx.core.integer(number)),
        Value::Float(number) => Some(ctx.core.float(number)),
        _ => {
            if let Some((real, imaginary)) = ctx.host.primitive_complex(value)? {
                Some(ctx.core.add([
                    ctx.core.float(real),
                    ctx.core.mul([
                        ctx.core.float(imaginary),
                        ctx.core.special(Special::ImaginaryUnit),
                    ])?,
                ])?)
            } else {
                None
            }
        }
    })
}
pub fn arithmetic(ctx: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<Value> {
    let (ae, be) = (ordinary(ctx, a)?, ordinary(ctx, b)?);
    if ae.is_some() || be.is_some() {
        let a = match ae {
            Some(a) => Some(a),
            None => numeric_peer(ctx, a)?,
        };
        let b = match be {
            Some(b) => Some(b),
            None => numeric_peer(ctx, b)?,
        };
        if let (Some(a), Some(b)) = (a, b) {
            return Ok(Value::Expr(match op {
                "+" => ctx.core.py_add(&a, &b)?,
                "-" => ctx.core.py_sub(&a, &b)?,
                "*" => ctx.core.py_mul(&a, &b)?,
                "/" => ctx.core.py_div(&a, &b)?,
                "**" => ctx.core.pow(&a, &b)?,
                _ => unreachable!(),
            }));
        }
    }
    if let Some(value) = ctx.host.binary_operator(op, a, b)? {
        return Ok(value);
    }
    if op == "/" {
        return ctx.host.div(ctx.core, a, b);
    }
    if let (Value::Int(a), Value::Int(b)) = (a, b) {
        use num_traits::ToPrimitive;
        let (a, b) = (a.to_big(), b.to_big());
        let result = match op {
            "+" => a + b,
            "-" => a - b,
            "*" => a * b,
            "**" => a.pow(
                b.to_u32()
                    .ok_or_else(|| Error::Overflow("exponent too large".into()))?,
            ),
            _ => unreachable!(),
        };
        return Ok(Value::Int(bela_core::Integer::from_big(result)));
    }
    let (a, b) = (ctx.sympify_expr(a)?, ctx.sympify_expr(b)?);
    Ok(Value::Expr(match op {
        "+" => ctx.core.py_add(&a, &b)?,
        "-" => ctx.core.py_sub(&a, &b)?,
        "*" => ctx.core.py_mul(&a, &b)?,
        "/" => ctx.core.py_div(&a, &b)?,
        "**" => ctx.core.pow(&a, &b)?,
        _ => unreachable!(),
    }))
}
