//! Predicates on raw evalf tuples, without mpmath object construction.
use crate::{
    Value,
    error::Result,
    op::{Lit, Op, Ty, opt, pos},
};
use bela_core::Error;
fn at(c: &crate::context::Ctx<'_>, v: &Value, i: isize) -> Result<Value> {
    c.host.item_object(c, v, &Value::int(i as i64))
}
pub static ISZERO: Op = Op::function(
    "iszero",
    "sympy.core.evalf.iszero",
    &[
        pos("mpf", Ty::Any),
        opt("scaled", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        let v = a.value(0);
        if !a.truthy(c, 1)? {
            return Ok(Value::Bool(
                !c.truthy(&v)? || (!c.truthy(&at(c, &v, 1)?)? && !c.truthy(&at(c, &v, -1)?)?),
            ));
        }
        if !c.truthy(&v)? {
            return Ok(v);
        }
        let sign = at(c, &v, 0)?;
        if !(matches!(sign, Value::List(_))
            || c.host
                .instance_of(&sign, &Value::Class("builtins.list".into()))?)
        {
            return Ok(Value::Bool(false));
        }
        let first = at(c, &v, 1)?;
        let last = at(c, &v, -1)?;
        let comparison = c.host.rich_compare("==", &first, &last)?;
        if !c.truthy(&comparison)? {
            return Ok(comparison);
        }
        c.host.rich_compare("==", &last, &Value::int(1))
    },
)
.borrow_objects();

fn pair(c: &crate::context::Ctx<'_>, v: &Value) -> Result<(Value, Value)> {
    let values = crate::context::readers::list(c, v)?;
    if values.len() != 2 {
        return Err(Error::InvalidArgument(if values.len() < 2 {
            format!(
                "not enough values to unpack (expected 2, got {})",
                values.len()
            )
        } else {
            "too many values to unpack (expected 2)".into()
        })
        .into());
    }
    Ok((values[0].clone(), values[1].clone()))
}
pub static PURE_COMPLEX: Op = Op::function(
    "pure_complex",
    "sympy.core.evalf.pure_complex",
    &[pos("v", Ty::Any), opt("or_real", Ty::Any, Lit::Bool(false))],
    Ty::Any,
    |c, a| {
        let value = a.value(0);
        if let Value::Expr(e) = &value {
            let mut parts = c.core.evalf_pure_complex(e, false)?;
            if parts.is_none() {
                let real = c.core.evalf_pure_complex(e, true)?;
                if real.is_some() && a.truthy(c, 1)? {
                    parts = real;
                }
            }
            return Ok(match parts {
                Some((re, im)) => Value::Tuple(vec![Value::Expr(re), Value::Expr(im)]),
                None => Value::None,
            });
        }
        if !matches!(value, Value::Foreign(_)) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'as_coeff_Add'",
                c.host.type_name(&value)
            ))
            .into());
        }
        let (h, t) = pair(
            c,
            &c.host.call_method(&value, "as_coeff_Add", vec![], vec![])?,
        )?;
        if c.truthy(&t)? {
            let (co, i) = if let Value::Expr(e) = &t {
                let mro = bela_printing::mro::mro(e);
                let op = if mro.contains(&"Mul") {
                    &super::core_shapes::MUL_AS_COEFF_MUL
                } else if mro.contains(&"Rational") {
                    &super::core_shapes::RATIONAL_AS_COEFF_MUL
                } else if mro.contains(&"Number") {
                    &super::core_shapes::NUMBER_AS_COEFF_MUL
                } else {
                    &super::core_shapes::EXPR_AS_COEFF_MUL
                };
                pair(
                    c,
                    &op.run(
                        c,
                        &crate::bind::bind::<String>(op, vec![Value::Expr(e.clone())], vec![])?,
                    )?,
                )?
            } else {
                pair(c, &c.host.call_method(&t, "as_coeff_Mul", vec![], vec![])?)?
            };
            if c.host.same_object(
                &i,
                &Value::Expr(c.core.special(bela_core::Special::ImaginaryUnit)),
            ) {
                return Ok(Value::Tuple(vec![h, co]));
            }
        } else if a.truthy(c, 1)? {
            return Ok(Value::Tuple(vec![h, Value::Expr(c.core.zero())]));
        }
        Ok(Value::None)
    },
);

pub static EVALF_SUBS: Op = Op::function(
    "evalf_subs",
    "sympy.core.evalf.evalf_subs",
    &[pos("prec", Ty::Any), pos("subs", Ty::Any)],
    Ty::Any,
    |c, a| {
        let subs = a.value(1);
        let entries = match c.items(&subs)? {
            Some(crate::context::Items::Mapping(entries)) => entries,
            _ => {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'items'",
                    c.host.type_name(&subs)
                ))
                .into());
            }
        };
        let mut out = vec![];
        for (key, value) in entries {
            let value = c.sympify(&value)?;
            let value = if let Value::Expr(e) = &value {
                if matches!(e.as_number(), Some(bela_core::Number::Float(_))) {
                    let p = c.host.int(&a.value(0))?.to_i64().ok_or_else(|| {
                        Error::Overflow("Python int too large to convert to C long".into())
                    })?;
                    c.core
                        .eval_evalf_at(e, p)
                        .map(Value::Expr)
                        .unwrap_or(Value::None)
                } else {
                    value
                }
            } else if c.truthy(&c.host.get_attr(&value, "is_Float")?)? {
                c.host
                    .call_method(&value, "_eval_evalf", vec![a.value(0)], vec![])?
            } else {
                value
            };
            out.push((key, value));
        }
        Ok(Value::Dict(out))
    },
);

fn mpf_value(m: bela_core::bela_mp::mpf::Mpf) -> Value {
    Value::Tuple(vec![
        Value::int(i64::from(m.sign)),
        Value::Int(bela_core::Integer::from_big(m.man)),
        Value::Int(bela_core::Integer::from_big(m.exp.to_big())),
        Value::int(m.bc),
    ])
}
pub static MPF_NORM: Op = Op::function(
    "mpf_norm",
    "sympy.core.numbers.mpf_norm",
    &[pos("mpf", Ty::Any), pos("prec", Ty::Any)],
    Ty::Any,
    |c, a| {
        let v = a.value(0);
        let values = crate::context::readers::list(c, &v)?;
        if values.len() != 4 {
            return Err(Error::InvalidArgument(if values.len() < 4 {
                format!(
                    "not enough values to unpack (expected 4, got {})",
                    values.len()
                )
            } else {
                "too many values to unpack (expected 4)".into()
            })
            .into());
        }
        if !c.truthy(&values[1])? {
            return Ok(if c.truthy(&values[3])? {
                v
            } else {
                Value::Tuple(vec![Value::int(0); 4])
            });
        }
        let sign =
            c.host.int(&values[0])?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C long".into())
            })?;
        let man = c.host.int(&values[1])?.to_big();
        let exp = c.host.int(&values[2])?.to_big();
        let bc =
            c.host.int(&values[3])?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C long".into())
            })?;
        // `prec` is only compared with the bit count (`n = bc - prec`):
        // a precision past a machine word never rounds.
        let prec = c.host.int(&a.value(1))?;
        let prec = match prec.to_i64() {
            Some(p) => p,
            None if !prec.is_negative() => i64::MAX,
            None => {
                return Err(
                    Error::Overflow("Python int too large to convert to C long".into()).into(),
                );
            }
        };
        // mpmath's normalize returns the sign word as given (rounding to
        // nearest does not read it), so a sign of -1 or 2 is kept.
        let value = bela_core::bela_mp::mpf::Mpf::new(u8::from(sign != 0), man, exp, bc);
        let normalized = mpf_value(c.core.normalize_mpf(value, prec));
        Ok(match normalized {
            Value::Tuple(mut parts) if sign != 0 && sign != 1 => {
                parts[0] = values[0].clone();
                Value::Tuple(parts)
            }
            other => other,
        })
    },
);
