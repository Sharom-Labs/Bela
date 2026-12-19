//! Shared-table operations of `sympy.core.evalf` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use bela_core::Error;

/// `scaled_zero(mag: 'SCALED_ZERO_TUP | int', sign=1) -> 'MPF_TUP | tuple[SCALED_ZERO_TUP, int]'`
pub static SCALED_ZERO: Op = Op::function(
    "scaled_zero",
    "sympy.core.evalf.scaled_zero",
    &[pos("mag", Ty::Any), opt("sign", Ty::Any, Lit::Int(1))],
    Ty::Any,
    scaled_zero,
)
.borrow_objects();

fn scaled_zero(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mag = a.value(0);
    let sign = a.value(1);
    let at = |value: &Value, index| c.host.item_object(c, value, &Value::int(index));
    let tuple = c.host.is_tuple(&mag)?;
    let fields = if tuple {
        c.host.exact_tuple_items(&mag)?
    } else {
        None
    };
    let length = if let Some(fields) = &fields {
        fields.len()
    } else if tuple {
        c.host.sequence_len(&mag)?
    } else {
        0
    };
    if length == 4 {
        let actual = c.host.module_operation("sympy.core.evalf", "iszero")?;
        if c.host.is_builtin(&actual, "iszero") {
            if let Some(fields) = &fields {
                let is_one = |value: &Value| -> Result<bool> {
                    Ok(match c.host.primitive_arithmetic_value(value)? {
                        Some(Value::Int(n)) => n == bela_core::Integer::Small(1),
                        Some(Value::Bool(value)) => value,
                        Some(Value::Float(value)) => value == 1.0,
                        _ => false,
                    })
                };
                if is_one(&fields[1])?
                    && is_one(&fields[3])?
                    && (matches!(fields[0], Value::List(_))
                        || c.host
                            .instance_of(&fields[0], &Value::Class("builtins.list".into()))?)
                {
                    return Ok(Value::Tuple(vec![
                        at(&fields[0], 0)?,
                        fields[1].clone(),
                        fields[2].clone(),
                        fields[3].clone(),
                    ]));
                }
            }
        }
        let kwargs = vec![("scaled".into(), Value::Bool(true))];
        let result = if c.host.is_builtin(&actual, "iszero") {
            let op = &super::core_eval_more4::ISZERO;
            op.run(c, &crate::bind::bind(op, vec![mag.clone()], kwargs)?)?
        } else {
            c.host.call_kw(&actual, vec![mag.clone()], kwargs)?
        };
        if c.truthy(&result)? {
            // Exact builtin tuple storage has no subscription/slice overrides.
            // Keep its original objects instead of round-tripping through raw
            // arithmetic merely to concatenate the result tuple.
            if let Some(fields) = &fields {
                return Ok(Value::Tuple(vec![
                    at(&fields[0], 0)?,
                    fields[1].clone(),
                    fields[2].clone(),
                    fields[3].clone(),
                ]));
            }
            let sign = at(&at(&mag, 0)?, 0)?;
            let slice = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
                start: Value::int(1),
                stop: Value::None,
                step: Value::None,
                original: None,
            }));
            let rest = c.host.item_object(c, &mag, &slice)?;
            return crate::raw_ops::binary(c, crate::Arith::Add, &Value::Tuple(vec![sign]), &rest);
        }
    }
    let classes = c.host.module_value(
        "sympy.core.evalf",
        "SYMPY_INTS",
        Value::Tuple(vec![Value::Class("builtins.int".into())]),
    )?;
    let integer = match &classes {
        Value::Tuple(classes) => classes.iter().any(|class| {
            matches!(class, Value::Class(name) if &**name == "builtins.int")
                && matches!(mag, Value::Int(_) | Value::Bool(_))
        }),
        _ => c.host.instance_of(&mag, &classes)?,
    };
    if integer {
        // Membership and the final equality test are separate in the source.
        if !c.host.eq(&Value::int(-1), &sign)? && !c.host.eq(&Value::int(1), &sign)? {
            return Err(Error::InvalidArgument("sign must be +/-1".into()).into());
        }
        let exponent = crate::raw_ops::binary(c, crate::Arith::Add, &Value::int(0), &mag)?;
        let negative = !c.host.eq(&sign, &Value::int(1))?;
        return Ok(Value::Tuple(vec![
            Value::Tuple(vec![
                Value::List(vec![Value::int(i64::from(negative))]),
                Value::int(1),
                exponent,
                Value::int(1),
            ]),
            Value::int(-1),
        ]));
    }
    Err(Error::InvalidArgument("scaled zero expects int or scaled_zero tuple.".into()).into())
}

crate::register_ops! {
    SCALED_ZERO,
}
