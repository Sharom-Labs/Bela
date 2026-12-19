//! Owned eager results and retained mutable/immutable nonzero iterators.
use crate::objects::geometry_methods::bind_method;
use crate::objects::{MatrixValue, Value};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Result};
use std::sync::Arc;

pub(super) fn method(
    c: &Context,
    value: &Arc<MatrixValue>,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    let display = match name {
        "values" => "MatrixBase.values",
        "todok" => "MatrixBase.todok",
        "iter_values" => "MatrixBase.iter_values",
        "iter_items" => "MatrixBase.iter_items",
        _ => return Ok(None),
    };
    bind_method(c, display, &[], args, kw)?;
    let state = value.lock()?;
    if let Some(representation) = &state.representation
        && name.starts_with("iter_")
    {
        let kind = if name == "iter_values" {
            state.layout.domain.iterator_name()
        } else {
            "generator"
        };
        let result = Value::iterator(Value::None, kind, c.zero(), None);
        if let Value::Iterator(iterator) = &result {
            iterator.lock()?.matrix_entries = Some((
                crate::matrix_data::StoredIterator::new(representation.clone()),
                name == "iter_items",
            ));
        }
        return Ok(Some(result));
    }
    let entries = state
        .layout
        .items(&state.matrix)
        .map(|((i, j), e)| {
            (
                Value::Tuple({
                    let (a, b) = state.layout.key_kind(i, j);
                    vec![
                        if a {
                            Value::Expr(c.integer(crate::Integer::from_big(i.into())))
                        } else {
                            Value::integer(i.into())
                        },
                        if b {
                            Value::Expr(c.integer(crate::Integer::from_big(j.into())))
                        } else {
                            Value::integer(j.into())
                        },
                    ]
                }),
                Value::expression(e.clone()),
            )
        })
        .collect::<Vec<_>>();
    Ok(Some(match name {
        "todok" => Value::Dict(entries),
        "values" => Value::List(entries.into_iter().map(|(_, v)| v).collect()),
        "iter_values" | "iter_items" => {
            let kind = if name == "iter_values" {
                state.layout.domain.iterator_name()
            } else {
                "generator"
            };
            let items = entries
                .into_iter()
                .map(|(key, v)| {
                    if name == "iter_items" {
                        Value::Tuple(vec![key, v])
                    } else {
                        v
                    }
                })
                .collect();
            Value::iterator(Value::List(items), kind, c.zero(), None)
        }
        _ => unreachable!(),
    }))
}
