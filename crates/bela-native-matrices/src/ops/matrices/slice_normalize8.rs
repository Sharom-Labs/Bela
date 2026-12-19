//! Raw matrix-slice normalization; no indexing or sympification of bounds.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Compound, Error, Integer};

pub static NORMALIZE: Op = Op::function(
    "normalize",
    "sympy.matrices.expressions.slice.normalize",
    &[pos("i", Ty::Any), pos("parentsize", Ty::Any)],
    Ty::Any,
    normalize,
)
.borrow_objects();

fn fast(c: &Ctx<'_>, value: &Value, size: &Value) -> Result<Option<Value>> {
    let Some(mut integers) = c.host.exact_integer_tuple(value)? else {
        return fast_scalar(c, value, size);
    };
    if !matches!(integers.len(), 2 | 3) {
        return Ok(None);
    }
    let mut fields = c.host.exact_tuple_items(value)?.expect("exact tuple");
    if integers.len() == 2 {
        integers.push(Integer::Small(1));
        fields.push(Value::int(1));
    }
    if integers[2].is_zero() {
        integers[2] = Integer::Small(1);
        fields[2] = Value::int(1);
    }
    if integers[0].is_negative() || integers[1].is_negative() {
        let Some(size) = c.host.exact_integer(size)? else {
            return Ok(None);
        };
        for index in 0..2 {
            if integers[index].is_negative() {
                integers[index] = integers[index].add(&size);
                fields[index] = Value::Int(integers[index].clone());
            }
        }
    }
    if integers[1].sub(&integers[0]).mul(&integers[2]) < Integer::Small(1) {
        return Err(Error::Index(String::new()).into());
    }
    Ok(Some(Value::Tuple(fields)))
}
fn fast_scalar(c: &Ctx<'_>, value: &Value, size: &Value) -> Result<Option<Value>> {
    let Some(mut start) = c.host.exact_integer(value)? else {
        return Ok(None);
    };
    let mut field = value.clone();
    let parent = if start.is_negative() {
        let Some(parent) = c.host.exact_integer(size)? else {
            return Ok(None);
        };
        start = start.add(&parent);
        field = Value::Int(start.clone());
        Some(parent)
    } else {
        None
    };
    let mut stop = start.add(&Integer::Small(1));
    if start.is_negative() {
        start = start.add(parent.as_ref().expect("negative index"));
        field = Value::Int(start.clone());
    }
    if stop.is_negative() {
        stop = stop.add(parent.as_ref().expect("negative index"));
    }
    if stop.sub(&start) < Integer::Small(1) {
        return Err(Error::Index(String::new()).into());
    }
    Ok(Some(Value::Tuple(vec![
        field,
        Value::Int(stop),
        Value::int(1),
    ])))
}
fn none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}
fn fast_fields(c: &Ctx<'_>, fields: &[Value], size: &Value) -> Result<Option<Value>> {
    if fields.len() == 3
        && fields.iter().all(|value| none(c, value))
        && let Some(length) = c.host.exact_integer(size)?
    {
        if length < Integer::Small(1) {
            return Err(Error::Index(String::new()).into());
        }
        return Ok(Some(Value::Tuple(vec![
            Value::int(0),
            size.clone(),
            Value::int(1),
        ])));
    }
    let mut fields = fields.to_vec();
    if fields.len() == 2 {
        fields.push(Value::int(1));
    }
    if fields.len() != 3 {
        return Ok(None);
    }
    if none(c, &fields[0]) {
        fields[0] = Value::int(0);
    }
    if none(c, &fields[1]) {
        fields[1] = size.clone();
    }
    if none(c, &fields[2]) {
        fields[2] = Value::int(1);
    }
    fast(c, &Value::Tuple(fields), size)
}
fn binary(c: &Ctx<'_>, op: crate::Arith, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, op, a, b)
}
fn increment(c: &Ctx<'_>, value: &Value, size: &Value) -> Result<Value> {
    if let Some(result) = c.host.inplace_operator("+", value, size)? {
        return Ok(result);
    }
    binary(c, crate::Arith::Add, value, size)
}
fn below(c: &Ctx<'_>, value: &Value, bound: i64) -> Result<bool> {
    // Native symbolic comparisons must remain Relationals until == True;
    // converting their truth prematurely raises on symbolic slice bounds.
    let result = if let Value::Expr(expression) = value {
        Value::Expr(c.core.relational(
            Compound::StrictLessThan,
            expression,
            &c.core.integer(bound),
        )?)
    } else {
        c.host.rich_compare("<", value, &Value::int(bound))?
    };
    c.host.eq(&result, &Value::Bool(true))
}
fn sequence(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if matches!(value, Value::List(_) | Value::Tuple(_)) {
        return Ok(true);
    }
    for name in ["builtins.tuple", "builtins.list", "Tuple"] {
        if c.host.instance_of(value, &Value::Class(name.into()))? {
            return Ok(true);
        }
    }
    Ok(false)
}
fn normalize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let input = a.value(0);
    let size = a.value(1);
    if let Some(value) = fast(c, &input, &size)? {
        return Ok(value);
    }
    let fields = if let Value::Slice(slice) = &input {
        Some(vec![
            slice.start.clone(),
            slice.stop.clone(),
            slice.step.clone(),
        ])
    } else if c
        .host
        .instance_of(&input, &Value::Class("builtins.slice".into()))?
    {
        Some(
            ["start", "stop", "step"]
                .into_iter()
                .map(|name| c.host.borrow_attr(&input, name))
                .collect::<Result<Vec<_>>>()?,
        )
    } else {
        None
    };
    let mut fields = if let Some(fields) = fields {
        fields
    } else if sequence(c, &input)? {
        // list(i) invokes iteration and its length hint before unpacking,
        // but must not decode/copy the retained items themselves.
        let list = c.host.list_value(&input)?;
        if let Some(fields) = c.host.exact_unpack_items(&list)? {
            fields
        } else {
            let iterator = c.host.iterator(&list)?;
            let mut fields = Vec::new();
            while let Some(value) = c.host.next_object(&iterator)? {
                fields.push(value);
            }
            fields
        }
    } else {
        let input = if below(c, &input, 0)? {
            increment(c, &input, &size)?
        } else {
            input
        };
        vec![
            input.clone(),
            binary(c, crate::Arith::Add, &input, &Value::int(1))?,
            Value::int(1),
        ]
    };
    if let Some(value) = fast_fields(c, &fields, &size)? {
        return Ok(value);
    }
    if fields.len() == 2 {
        fields.push(Value::int(1));
    }
    if fields.len() != 3 {
        return Err(Error::Unpack {
            expected: 3,
            got: fields.len(),
        }
        .into());
    }
    let mut step = fields.pop().expect("triple");
    let mut stop = fields.pop().expect("triple");
    let mut start = fields.pop().expect("triple");
    if !c.truthy(&start)? {
        start = Value::int(0);
    }
    if stop.is_none() || c.host.same_object(&stop, &Value::None) {
        stop = size.clone();
    }
    if below(c, &start, 0)? {
        start = increment(c, &start, &size)?;
    }
    if below(c, &stop, 0)? {
        stop = increment(c, &stop, &size)?;
    }
    if !c.truthy(&step)? {
        step = Value::int(1);
    }
    if below(
        c,
        &binary(
            c,
            crate::Arith::Mul,
            &binary(c, crate::Arith::Sub, &stop, &start)?,
            &step,
        )?,
        1,
    )? {
        return Err(Error::Index(String::new()).into());
    }
    Ok(Value::Tuple(vec![start, stop, step]))
}
crate::register_ops! { NORMALIZE, }
