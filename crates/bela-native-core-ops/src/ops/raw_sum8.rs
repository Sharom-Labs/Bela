//! Raw evalf summation with accuracy propagation and unbounded exponents.
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Ty, pos},
};
use num_traits::{FromPrimitive, Signed, ToPrimitive, Zero};
use bela_core::{
    Error, Integer,
    bela_mp::{self as mp, MpError, Mpf, Rnd, evalf_sum::Term},
};

pub static ADD_TERMS: Op = Op::function(
    "add_terms",
    "sympy.core.evalf.add_terms",
    &[
        pos("terms", Ty::Any),
        pos("prec", Ty::Any),
        pos("target_prec", Ty::Any),
    ],
    Ty::Any,
    add_terms,
)
.borrow_objects();

fn integer(value: num_bigint::BigInt) -> Value {
    Value::Int(Integer::from_big(value))
}
fn tuple(m: Mpf) -> Value {
    Value::Tuple(vec![
        Value::int(i64::from(m.sign)),
        integer(m.man),
        integer(m.exp.to_big()),
        Value::int(m.bc),
    ])
}
fn arithmetic(c: &Ctx<'_>, op: crate::Arith, a: &Value, b: &Value) -> Result<Value> {
    let primitive = |v: &Value| matches!(v, Value::Int(_) | Value::Bool(_) | Value::Float(_));
    if primitive(a) && primitive(b) {
        return crate::raw_ops::binary(&Ctx::new(c.core, &crate::NativeHost), op, a, b);
    }
    match crate::raw_ops::binary(c, op, a, b) {
        Err(crate::NativeError::Core(Error::Unsupported(_)))
            if !matches!(a, Value::Foreign(_)) && !matches!(b, Value::Foreign(_)) =>
        {
            Err(Error::Type(format!(
                "unsupported operand type(s) for {}: '{}' and '{}'",
                op.symbol(),
                c.host.type_name(a),
                c.host.type_name(b)
            ))
            .into())
        }
        result => result,
    }
}
fn index(c: &Ctx<'_>, value: &Value) -> Result<Integer> {
    match value {
        Value::Int(value) => Ok(value.clone()),
        Value::Bool(value) => Ok(Integer::Small(i64::from(*value))),
        _ => c.host.index_integer(value),
    }
}
fn greater(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    if let (Value::Int(a), Value::Int(b)) = (a, b) {
        return Ok(a > b);
    }
    c.truthy(&c.host.rich_compare(">", a, b)?)
}
fn at(c: &Ctx<'_>, v: &Value, index: i64) -> Result<Value> {
    c.host.item_object(c, v, &Value::int(index))
}
fn numeric_error(error: MpError) -> crate::NativeError {
    match error {
        MpError::Memory => Error::Memory,
        MpError::ShiftOverflow => Error::ShiftOverflow,
        MpError::Overflow => Error::Overflow("too many digits in integer".into()),
        MpError::OverflowMessage(message) => Error::Overflow(message.into()),
        other => Error::InvalidArgument(format!("{other:?}")),
    }
    .into()
}
fn add_terms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let zero = &super::core_eval_more4::ISZERO;
    let input = a.value(0);
    let iterator = c.host.iterator(&input)?;
    let mut static_iterator = None;
    let mut cached_helper: Option<Value> = None;
    let mut terms = Vec::new();
    while let Some(term) = c.host.next_object(&iterator)? {
        // Existing primitive type identity is enough to prove that advancing
        // an exact builtin list/tuple iterator cannot invoke caller code.
        let stable = if let Some(stable) = static_iterator {
            stable
        } else {
            let stable = if matches!(input, Value::List(_) | Value::Tuple(_)) {
                true
            } else {
                let class = c.host.class_of(&input)?;
                c.host
                    .same_object(&class, &Value::Class("builtins.list".into()))
                    || c.host
                        .same_object(&class, &Value::Class("builtins.tuple".into()))
            };
            static_iterator = Some(stable);
            stable
        };
        let helper = if stable && let Some(helper) = &cached_helper {
            helper.clone()
        } else {
            c.host.module_operation("sympy.core.evalf", "iszero")?
        };
        let pair = c.host.exact_tuple_items(&term)?;
        let part = if let Some(pair) = &pair {
            pair.first()
                .cloned()
                .ok_or_else(|| Error::Index("tuple index out of range".into()))?
        } else {
            at(c, &term, 0)?
        };
        let plain = if pair.as_ref().is_some_and(|p| p.len() == 2) {
            c.host.exact_integer_tuple(&part)?.filter(|v| v.len() == 4)
        } else {
            None
        };
        // Invalidate after any path that can execute caller slots or a
        // replacement helper. Such code can rebind the helper for the next term.
        let builtin = c.host.is_builtin(&helper, "iszero");
        cached_helper = if stable && builtin && plain.is_some() {
            Some(helper.clone())
        } else {
            None
        };
        let is_zero = if builtin {
            if let Some(values) = &plain {
                Value::Bool(values[1].is_zero() && values[3].is_zero())
            } else {
                zero.run(c, &crate::bind::bind::<String>(zero, vec![part], vec![])?)?
            }
        } else {
            c.host.call(&helper, vec![part])?
        };
        if !c.truthy(&is_zero)? {
            terms.push((term, plain, pair));
        }
    }
    if terms.is_empty() {
        return Ok(Value::Tuple(vec![Value::None, Value::None]));
    }
    if terms.len() == 1 {
        return Ok(terms.remove(0).0);
    }

    // Special values dominate finite terms. Their evalf accuracy is prec+4.
    let mut nan = false;
    let mut positive_inf = false;
    let mut negative_inf = false;
    for (term, plain, _) in &terms {
        if let Some(values) = plain {
            if values[1].is_zero() {
                nan |= values[0] == Integer::Small(0)
                    && values[2] == Integer::Small(-123)
                    && values[3] == Integer::Small(-1);
                positive_inf |= values[0] == Integer::Small(0)
                    && values[2] == Integer::Small(-456)
                    && values[3] == Integer::Small(-2);
                negative_inf |= values[0] == Integer::Small(1)
                    && values[2] == Integer::Small(-789)
                    && values[3] == Integer::Small(-3);
            }
            continue;
        }
        let part = at(c, term, 0)?;
        for (special, found) in [
            (Mpf::nan(), &mut nan),
            (Mpf::inf(), &mut positive_inf),
            (Mpf::ninf(), &mut negative_inf),
        ] {
            if c.host.eq(&part, &tuple(special))? {
                *found = true;
            }
        }
    }
    if nan || positive_inf || negative_inf {
        let value = if nan || positive_inf && negative_inf {
            Mpf::nan()
        } else if positive_inf {
            Mpf::inf()
        } else {
            Mpf::ninf()
        };
        return Ok(Value::Tuple(vec![
            tuple(value),
            arithmetic(c, crate::Arith::Add, &a.value(1), &Value::int(4))?,
        ]));
    }
    let working = arithmetic(c, crate::Arith::Mul, &Value::int(2), &a.value(1))?;
    let mut numeric = Vec::with_capacity(terms.len());
    let mut absolute_error: Option<Value> = None;
    for (term, plain, pair) in terms {
        let term = if let Some(pair) = pair {
            pair
        } else {
            crate::context::readers::unpack(c, &term, 2)?
        };
        if term.len() != 2 {
            return Err(Error::Unpack {
                expected: 2,
                got: term.len(),
            }
            .into());
        }
        let fields = if let Some(plain) = plain {
            plain.into_iter().map(Value::Int).collect()
        } else {
            crate::context::readers::unpack(c, &term[0], 4)?
        };
        let accuracy = c
            .host
            .exact_integer(&term[1])?
            .map_or_else(|| term[1].clone(), Value::Int);
        let error = arithmetic(
            c,
            crate::Arith::Sub,
            &arithmetic(c, crate::Arith::Add, &fields[3], &fields[2])?,
            &accuracy,
        )?;
        if let Some(old) = &absolute_error {
            if greater(c, &error, old)? {
                absolute_error = Some(error);
            }
        } else {
            absolute_error = Some(error);
        }
        let mut mantissa = index(c, &fields[1])?.to_big();
        if c.truthy(&fields[0])? {
            mantissa = -mantissa;
        }
        numeric.push(Term {
            mantissa,
            exponent: index(c, &fields[2])?.to_big(),
            bitcount: index(c, &fields[3])?.to_big(),
        });
    }
    let working = if let Some(Value::Float(value)) = c.host.primitive_arithmetic_value(&working)? {
        if value.is_finite() {
            num_bigint::BigInt::from_f64(value.floor()).expect("finite float")
        } else {
            // Every possible finite alignment comparison lies within this
            // bound. NaN, like +infinity, makes both greater-than tests false.
            let bound = numeric
                .iter()
                .fold(num_bigint::BigInt::from(1), |bound, term| {
                    bound + term.exponent.abs() + term.bitcount.abs()
                });
            if value == f64::NEG_INFINITY {
                -bound
            } else {
                bound
            }
        }
    } else {
        index(c, &working)?.to_big()
    };
    let sum = mp::evalf_sum::accumulate(&numeric, &working)
        .map_err(numeric_error)?
        .expect("at least two terms");
    let error = absolute_error.expect("at least two terms");
    if sum.mantissa.is_zero() {
        let actual = c.host.module_operation("sympy.core.evalf", "scaled_zero")?;
        if c.host.is_builtin(&actual, "scaled_zero") {
            let op = &super::scaled_zero8::SCALED_ZERO;
            return op.run(c, &crate::bind::bind::<String>(op, vec![error], vec![])?);
        }
        return c.host.call(&actual, vec![error]);
    }
    let sign = u8::from(sum.mantissa.is_negative());
    let mantissa = sum.mantissa.abs();
    let bits = mp::int::bitcount(&mantissa);
    let accuracy = arithmetic(c, crate::Arith::Sub, &integer(&sum.exponent + bits), &error)?;
    let target_value = a.value(2);
    let target =
        if let Some(Value::Float(value)) = c.host.primitive_arithmetic_value(&target_value)? {
            if (bits as f64) > value {
                return Err(Error::Type(
                    "unsupported operand type(s) for >>: 'int' and 'float'".into(),
                )
                .into());
            }
            num_bigint::BigInt::from(bits)
        } else {
            index(c, &target_value)?.to_big()
        };
    // A precision above the mantissa size never rounds, however large it is.
    let precision = if target >= bits.into() {
        bits
    } else {
        target
            .to_i64()
            .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()))?
    };
    let result = mp::mpf::normalize(sign, mantissa, sum.exponent, bits, precision, Rnd::Nearest);
    Ok(Value::Tuple(vec![tuple(result), accuracy]))
}

crate::register_ops! { ADD_TERMS, }
