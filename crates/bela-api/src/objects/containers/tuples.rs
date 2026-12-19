//! Typed Tuple construction, retaining children that are not expressions.
use crate::objects::{Value, to_expr, truth};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Result};
use bela_parsing::sympy::ParsedValue;
use bela_parsing::sympy::sympify_value;

pub(in crate::objects) fn symbolic(c: &Context, value: &Value) -> Result<Value> {
    match value {
        Value::None | Value::Expr(_) | Value::SymbolicTuple(_) => Ok(value.clone()),
        Value::Str(source) => Ok(match sympify_value(c, source)? {
            ParsedValue::Expr(e) => Value::expression(e),
            ParsedValue::Bool(b) => Value::Bool(b),
            ParsedValue::None => Value::None,
        }),
        Value::Tuple(values) => construct(c, values, &[]),
        Value::Dict(entries) | Value::DefaultIntDict(entries) => {
            let entries = entries
                .iter()
                .map(|(k, v)| Ok((symbolic(c, k)?, symbolic(c, v)?)))
                .collect::<Result<Vec<_>>>()?;
            fn hashable(value: &Value) -> Result<()> {
                match value {
                    Value::List(_) => Err(Error::Type("cannot use 'sympy.core.containers.Tuple' as a set element (unhashable type: 'list')".into())),
                    Value::Tuple(v) | Value::SymbolicTuple(v) => v.iter().try_for_each(hashable),
                    _ => Ok(()),
                }
            }
            for (key, value) in &entries {
                hashable(key)?;
                hashable(value)?;
            }
            let entries = entries
                .into_iter()
                .map(|(k, v)| match (k, v) {
                    (Value::Expr(k), Value::Expr(v)) => Ok((k, v)),
                    _ => Err(Error::Unsupported(
                        "symbolic Dict with non-expression cells".into(),
                    )),
                })
                .collect::<Result<Vec<_>>>()?;
            bela_tensor::array::expr::dict(c, entries).map(Value::expression)
        }
        Value::List(values) => values
            .iter()
            .map(|v| symbolic(c, v))
            .collect::<Result<_>>()
            .map(Value::List)
            .map_err(|error| match error {
                Error::Type(_) => Error::SympifyType("list"),
                error => error,
            }),
        _ => to_expr(c, value)?
            .map(Value::expression)
            .ok_or_else(|| Error::Unsupported("typed Tuple child sympification".into())),
    }
}

pub(in crate::objects) fn construct(
    c: &Context,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    let sympify = kw
        .iter()
        .find(|(k, _)| k == "sympify")
        .map(|(_, v)| truth::truth(v))
        .transpose()?
        .unwrap_or(true);
    let values = if sympify {
        args.iter()
            .map(|v| symbolic(c, v))
            .collect::<Result<Vec<_>>>()?
    } else {
        args.to_vec()
    };
    if values.iter().all(|v| matches!(v, Value::Expr(_))) {
        let expressions = values
            .iter()
            .map(|v| match v {
                Value::Expr(e) => e.clone(),
                _ => unreachable!(),
            })
            .collect::<Vec<_>>();
        Ok(Value::expression(c.tuple(&expressions)?))
    } else {
        Ok(Value::SymbolicTuple(values))
    }
}

fn items(value: &Value) -> Option<std::borrow::Cow<'_, [Value]>> {
    match value {
        Value::Tuple(v) | Value::SymbolicTuple(v) => Some(std::borrow::Cow::Borrowed(v)),
        Value::Expr(e) if crate::is_tuple(e) => Some(std::borrow::Cow::Owned(
            e.args().iter().cloned().map(Value::expression).collect(),
        )),
        _ => None,
    }
}

fn operand_type(value: &Value) -> Result<String> {
    Ok(match value {
        Value::SymbolicTuple(_) => "<class 'sympy.core.containers.Tuple'>".into(),
        Value::Expr(e) if crate::is_tuple(e) => "<class 'sympy.core.containers.Tuple'>".into(),
        Value::Expr(e)
            if matches!(
                e.node(),
                crate::Node::Special(crate::Special::True | crate::Special::False)
            ) =>
        {
            format!(
                "<class 'sympy.logic.boolalg.{}'>",
                crate::order::class_name(e)
            )
        }
        Value::Expr(e) => bela_polytools::poly_api::sympy_type_repr(e),
        _ => format!("<class '{}'>", value.type_name()?),
    })
}

pub(in crate::objects) fn method(
    c: &Context,
    receiver: &Value,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    use crate::objects::geometry_methods::{D, bind_method, p};
    use num_traits::ToPrimitive;
    if !matches!(receiver, Value::SymbolicTuple(_))
        && !matches!(receiver, Value::Expr(e) if crate::is_tuple(e))
    {
        return Ok(None);
    }
    if !matches!(
        name,
        "args"
            | "__len__"
            | "__add__"
            | "__radd__"
            | "__mul__"
            | "__rmul__"
            | "__getitem__"
            | "__contains__"
            | "tuple_count"
            | "index"
    ) {
        return Ok(None);
    }
    if matches!(name, "args" | "__len__") {
        let display = if name == "args" {
            "Tuple"
        } else {
            "Tuple.__len__"
        };
        bind_method(c, display, &[], args, kw)?;
        return Ok(Some(if name == "args" {
            Value::Tuple(
                items(receiver)
                    .expect("checked Tuple receiver")
                    .into_owned(),
            )
        } else {
            let len = match receiver {
                Value::SymbolicTuple(v) => v.len(),
                Value::Expr(e) => e.args().len(),
                _ => unreachable!(),
            };
            Value::integer(len.into())
        }));
    }
    if matches!(name, "__contains__" | "tuple_count" | "index") {
        return search(c, receiver, name, args, kw).map(Some);
    }
    let values = items(receiver).expect("checked Tuple receiver");
    let parameter = if name == "__getitem__" { "i" } else { "other" };
    let display = match name {
        "__add__" => "Tuple.__add__",
        "__radd__" => "Tuple.__radd__",
        "__getitem__" => "Tuple.__getitem__",
        _ => "Tuple.__mul__",
    };
    let bound = bind_method(c, display, &[p(parameter, D::Required)], args, kw)?;
    let other = &bound[0];
    if name == "__getitem__" {
        let result = crate::objects::sequence::get(&values, other, true)?;
        return Ok(Some(match result {
            Value::Tuple(v) if matches!(other, Value::Slice(_)) => construct(c, &v, &[])?,
            value => value,
        }));
    }
    if matches!(name, "__add__" | "__radd__") {
        let Some(other) = items(other) else {
            return Ok(Some(Value::NotImplemented));
        };
        let (first, second) = if name == "__radd__" {
            (&other, &values)
        } else {
            (&values, &other)
        };
        let mut joined = Vec::new();
        joined
            .try_reserve_exact(first.len().checked_add(second.len()).ok_or(Error::Memory)?)
            .map_err(|_| Error::Memory)?;
        joined.extend_from_slice(first);
        joined.extend_from_slice(second);
        return construct(c, &joined, &[]).map(Some);
    }
    // SymPy as_int(strict=True) rejects builtin bool, even though it has __index__.
    let count = if matches!(other, Value::Bool(_)) {
        None
    } else {
        crate::objects::indexing::integer(other).ok()
    };
    let Some(count) = count else {
        return Err(Error::Type(format!(
            "Can't multiply sequence by non-integer of type '{}'",
            operand_type(other)?
        )));
    };
    let count = count
        .to_isize()
        .ok_or_else(|| Error::Overflow("cannot fit 'int' into an index-sized integer".into()))?;
    let count = if count.is_negative() {
        0
    } else {
        count as usize
    };
    let len = values
        .len()
        .checked_mul(count)
        .filter(|n| *n <= isize::MAX as usize)
        .ok_or(Error::Memory)?;
    let mut repeated = Vec::new();
    repeated.try_reserve_exact(len).map_err(|_| Error::Memory)?;
    if !values.is_empty() {
        for _ in 0..count {
            repeated.extend_from_slice(&values);
        }
    }
    construct(c, &repeated, &[]).map(Some)
}

fn search(
    c: &Context,
    receiver: &Value,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    use crate::objects::geometry_methods::{D, bind_method, p};
    let bound = match name {
        "__contains__" => {
            bind_method(c, "Tuple.__contains__", &[p("item", D::Required)], args, kw)?
        }
        "tuple_count" => bind_method(c, "Tuple.tuple_count", &[p("value", D::Required)], args, kw)?,
        _ => bind_method(
            c,
            "Tuple.index",
            &[
                p("value", D::Required),
                p("start", D::None),
                p("stop", D::None),
            ],
            args,
            kw,
        )?,
    };
    let length = match receiver {
        Value::SymbolicTuple(values) => values.len(),
        Value::Expr(e) => e.args().len(),
        _ => unreachable!("checked Tuple receiver"),
    };
    let mut start = 0;
    let mut stop = length;
    if name == "index" {
        // Source omits None bounds only when stop is None. Explicit stop with
        // a None start reaches builtin tuple.index and must reject that start.
        if !matches!(bound[1], Value::None) || !matches!(bound[2], Value::None) {
            start = crate::objects::sequence::index_bound(&bound[1], length)?;
        }
        if !matches!(bound[2], Value::None) {
            stop = crate::objects::sequence::index_bound(&bound[2], length)?;
        }
    }
    let mut count = 0;
    for index in start..stop {
        let equal = match receiver {
            Value::SymbolicTuple(values) => {
                crate::objects::mapping::equal(c, &values[index], &bound[0])?
            }
            Value::Expr(e) => crate::objects::mapping::equal(
                c,
                &Value::expression(e.args()[index].clone()),
                &bound[0],
            )?,
            _ => unreachable!("checked Tuple receiver"),
        };
        if equal {
            match name {
                "__contains__" => return Ok(Value::Bool(true)),
                "index" => return Ok(Value::integer(index.into())),
                _ => count += 1usize,
            }
        }
    }
    match name {
        "__contains__" => Ok(Value::Bool(false)),
        "index" => Err(Error::InvalidArgument(
            "tuple.index(x): x not in tuple".into(),
        )),
        _ => Ok(Value::integer(count.into())),
    }
}
