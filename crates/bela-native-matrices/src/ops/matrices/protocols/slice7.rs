//! Public slice composition, preserving raw operators and bounded unpacking.
use crate::op::{Ty, pos};
use crate::ops::polys::elements::operators::{Arith, binary};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;

pub fn triple(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    if let Some(fields) = c.host.exact_unpack_items(value)? {
        return match fields.len() {
            3 => Ok(fields),
            n if n < 3 => Err(Error::InvalidArgument(format!(
                "not enough values to unpack (expected 3, got {n})"
            ))
            .into()),
            n => Err(Error::InvalidArgument(if c.host.cpython_minor() >= 14 {
                format!("too many values to unpack (expected 3, got {n})")
            } else {
                "too many values to unpack (expected 3)".into()
            })
            .into()),
        };
    }
    let iterator = c.host.unpack_iterator(value)?;
    let mut fields = Vec::with_capacity(3);
    for _ in 0..3 {
        let Some(value) = c.host.next_object(&iterator)? else {
            return Err(Error::InvalidArgument(format!(
                "not enough values to unpack (expected 3, got {})",
                fields.len()
            ))
            .into());
        };
        fields.push(value);
    }
    if c.host.next_object(&iterator)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 3)".into()).into());
    }
    Ok(fields)
}

pub fn compose(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    let t = a.value(1);
    // Metadata only: exact tuples of exact integer primitives cannot execute
    // user iteration or arithmetic. All other inputs retain those protocols.
    if let Some(s) = c.host.exact_integer_tuple(&s)?
        && s.len() == 3
        && let Some(t) = c.host.exact_integer_tuple(&t)?
        && t.len() == 3
    {
        let start = s[0].add(&t[0].mul(&s[2]));
        let step = s[2].mul(&t[2]);
        let stop = s[0].add(&s[2].mul(&t[1]));
        if stop > s[1] {
            return Err(Error::Index(String::new()).into());
        }
        return Ok(Value::Tuple(vec![
            Value::Int(start),
            Value::Int(stop),
            Value::Int(step),
        ]));
    }
    let s = triple(c, &s)?;
    let t = triple(c, &t)?;
    let start = binary(c, Arith::Add, &s[0], &binary(c, Arith::Mul, &t[0], &s[2])?)?;
    let step = binary(c, Arith::Mul, &s[2], &t[2])?;
    let stop = binary(c, Arith::Add, &s[0], &binary(c, Arith::Mul, &s[2], &t[1])?)?;
    if c.host.compare(">", &stop, &s[1])? {
        return Err(Error::Index(String::new()).into());
    }
    Ok(Value::Tuple(vec![start, stop, step]))
}

pub static COMPOSE: Op = Op::function(
    "slice_of_slice",
    "sympy.matrices.expressions.slice.slice_of_slice",
    &[pos("s", Ty::Any), pos("t", Ty::Any)],
    Ty::Any,
    compose,
)
.borrow_objects();
