//! The plain-data helpers of `sympy.multipledispatch.utils`:
//! `expand_tuples`, `reverse_dict` and `groupby`.

use bela_multipledispatch::expand::Entry;
use bela_multipledispatch::expand::expand;

use crate::context::readers::{list, type_error};
use crate::context::{Ctx, Items};
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `list(v)`, with Python's error for a number or `None`.
fn iterate(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    if scalar(v) {
        return Err(type_error(format!(
            "'{}' object is not iterable",
            ctx.host.type_name(v)
        )));
    }
    list(ctx, v)
}

fn scalar(v: &Value) -> bool {
    matches!(
        v,
        Value::Int(_) | Value::Bool(_) | Value::Float(_) | Value::None
    )
}

/// Append `item` to the entry of `key` (by the host's equality), a new
/// entry going last.
fn push_at(
    ctx: &Ctx<'_>,
    groups: &mut Vec<(Value, Vec<Value>)>,
    key: Value,
    item: Value,
) -> Result<()> {
    for (k, items) in groups.iter_mut() {
        if ctx.host.eq(k, &key)? {
            items.push(item);
            return Ok(());
        }
    }
    groups.push((key, vec![item]));
    Ok(())
}

pub static EXPAND_TUPLES: Op = Op::function(
    "expand_tuples",
    "sympy.multipledispatch.utils.expand_tuples",
    &[pos("L", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let sigs = a.value(0);
        if scalar(&sigs) {
            // `not L`, else `L[0]`.
            if !ctx.truthy(&sigs)? {
                return Ok(Value::List(vec![Value::Tuple(vec![])]));
            }
            return Err(type_error(format!(
                "'{}' object is not subscriptable",
                ctx.host.type_name(&sigs)
            )));
        }
        let entries: Vec<Entry<Value>> = list(ctx, &sigs)?
            .into_iter()
            .map(|v| match v {
                Value::Tuple(alternatives) => Entry::Union(alternatives),
                one => Entry::One(one),
            })
            .collect();
        Ok(Value::List(
            expand(&entries).into_iter().map(Value::Tuple).collect(),
        ))
    },
);

pub static REVERSE_DICT: Op = Op::function(
    "reverse_dict",
    "sympy.multipledispatch.utils.reverse_dict",
    &[pos("d", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let d = a.value(0);
        let entries = match &d {
            Value::Dict(kv) => kv.clone(),
            _ => match ctx.items(&d)? {
                Some(Items::Mapping(kv)) => kv,
                _ => {
                    return Err(type_error(format!(
                        "'{}' object is not iterable",
                        ctx.host.type_name(&d)
                    )));
                }
            },
        };
        let mut groups = vec![];
        for (key, values) in entries {
            for value in iterate(ctx, &values)? {
                push_at(ctx, &mut groups, value, key.clone())?;
            }
        }
        Ok(Value::Dict(
            groups
                .into_iter()
                .map(|(k, keys)| (k, Value::Tuple(keys)))
                .collect(),
        ))
    },
);

pub static GROUPBY: Op = Op::function(
    "groupby",
    "sympy.multipledispatch.utils.groupby",
    &[pos("func", Ty::Any), pos("seq", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let func = a.value(0);
        let mut groups = vec![];
        for item in iterate(ctx, &a.value(1))? {
            if !ctx.host.is_callable(&func) {
                return Err(type_error(format!(
                    "'{}' object is not callable",
                    ctx.host.type_name(&func)
                )));
            }
            let key = ctx.call_value(&func, vec![item.clone()])?;
            push_at(ctx, &mut groups, key, item)?;
        }
        Ok(Value::Dict(
            groups
                .into_iter()
                .map(|(k, items)| (k, Value::List(items)))
                .collect(),
        ))
    },
);
