use std::collections::BTreeMap;

use bela_core::{Error, Integer, Number};

use crate::error::Result;
use crate::op::{Lit, Op, Ty, kwonly, pos};
use crate::value::Value;

fn with_integer<T>(value: &Value, f: impl FnOnce(&Integer) -> T) -> Result<T> {
    match value {
        Value::Int(n) => Ok(f(n)),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(n)) => Ok(f(n)),
            _ => Err(Error::Type("expected an exact integer".into()).into()),
        },
        _ => Err(Error::Type("expected an exact integer".into()).into()),
    }
}

fn count_value(n: u64) -> Value {
    i64::try_from(n).map_or_else(|_| Value::Int(Integer::from_big(n.into())), Value::int)
}

pub static BIT_COUNT: Op = Op::method(
    "Integer.bit_count",
    "sympy_bela.core.numbers.Integer.bit_count",
    "Integer",
    &[pos("self", Ty::Any)],
    Ty::Int,
    |_, a| with_integer(&a.value(0), |n| count_value(n.bit_count())),
);

pub static BIT_LENGTH: Op = Op::method(
    "Integer.bit_length",
    "sympy_bela.core.numbers.Integer.bit_length",
    "Integer",
    &[pos("self", Ty::Any)],
    Ty::Int,
    |_, a| with_integer(&a.value(0), |n| count_value(n.bit_length())),
);

pub static DIGIT_COUNTS: Op = Op::function(
    "digit_counts",
    "sympy_bela.ext.native.digit_counts",
    &[pos("n", Ty::Any), kwonly("base", Ty::Any, Lit::Int(10))],
    Ty::Any,
    |_, a| {
        let base = with_integer(&a.value(1), Integer::to_i64)?
            .and_then(|base| u32::try_from(base).ok())
            .filter(|base| (2..=256).contains(base))
            .ok_or_else(|| Error::InvalidArgument("base must be between 2 and 256".into()))?;
        with_integer(&a.value(0), |n| digit_counts(n, base))?
    },
);

fn digit_counts(n: &Integer, base: u32) -> Result<Value> {
    if n.is_negative() {
        return Err(Error::InvalidArgument("digit_counts requires n >= 0".into()).into());
    }
    let counts = if base == 2 {
        let ones = n.bit_count();
        [(0, n.bit_length().max(1) - ones), (1, ones)]
            .into_iter()
            .filter(|&(_, count)| count != 0)
            .collect()
    } else {
        let mut counts = BTreeMap::new();
        for digit in n.to_big().magnitude().to_radix_le(base) {
            *counts.entry(digit).or_insert(0) += 1;
        }
        counts
    };
    Ok(Value::Dict(
        counts
            .into_iter()
            .map(|(digit, count)| (Value::int(i64::from(digit)), count_value(count)))
            .collect(),
    ))
}

crate::register_ops! { BIT_COUNT, BIT_LENGTH, DIGIT_COUNTS }
