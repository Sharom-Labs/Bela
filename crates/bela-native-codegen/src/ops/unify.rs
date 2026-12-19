//! The plain-data helpers of `sympy.unify.core`: `index`, `partition`,
//! `assoc`, `is_args` and `allcombinations`.

use bela_core::Error;
use bela_unify::kbins::KBins;

use crate::bind::Args;
use crate::context::readers::{index_error, list, type_error, value_error};
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `type(it)(items)`.
fn same_type(ctx: &Ctx<'_>, it: &Value, items: Vec<Value>) -> Result<Value> {
    match it {
        Value::List(_) => Ok(Value::List(items)),
        Value::Tuple(_) => Ok(Value::Tuple(items)),
        _ => {
            let class = ctx.host.get_attr(it, "__class__")?;
            ctx.call_value(&class, vec![Value::List(items)])
        }
    }
}

/// `type(it)([it[i] for i in ind])`.
fn index_items(ctx: &Ctx<'_>, it: &Value, ind: &Value) -> Result<Value> {
    let positions = list(ctx, ind)?;
    if !positions.is_empty()
        && matches!(
            it,
            Value::Int(_) | Value::Bool(_) | Value::Float(_) | Value::None
        )
    {
        return Err(type_error(format!(
            "'{}' object is not subscriptable",
            ctx.host.type_name(it)
        )));
    }
    let mut out = vec![];
    for position in positions {
        out.push(match it {
            Value::List(xs) | Value::Tuple(xs) => {
                let i = ctx.index(&position, "index")?;
                let at = if i < 0 { i + xs.len() as i64 } else { i };
                match usize::try_from(at).ok().and_then(|at| xs.get(at)) {
                    Some(x) => x.clone(),
                    None => {
                        let kind = if matches!(it, Value::List(_)) {
                            "list"
                        } else {
                            "tuple"
                        };
                        return Err(index_error(format!("{kind} index out of range")));
                    }
                }
            }
            _ => ctx
                .host
                .call_method(it, "__getitem__", vec![position], vec![])?,
        });
    }
    same_type(ctx, it, out)
}

/// `type(it)([index(it, ind) for ind in part])`.
fn partition_items(ctx: &Ctx<'_>, it: &Value, part: &Value) -> Result<Value> {
    let mut out = vec![];
    for ind in list(ctx, part)? {
        out.push(index_items(ctx, it, &ind)?);
    }
    same_type(ctx, it, out)
}

const IT_IND: &[crate::op::Param] = &[pos("it", Ty::Any), pos("ind", Ty::Any)];

pub static INDEX: Op = Op::function(
    "index",
    "sympy.unify.core.index",
    IT_IND,
    Ty::Any,
    |ctx, a| index_items(ctx, &a.value(0), &a.value(1)),
);

pub static PARTITION: Op = Op::function(
    "unify.partition",
    "sympy.unify.core.partition",
    &[pos("it", Ty::Any), pos("part", Ty::Any)],
    Ty::Any,
    |ctx, a| partition_items(ctx, &a.value(0), &a.value(1)),
);

/// `d.copy()` with `d[key] = val`: a new dictionary.
pub fn assoc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let d = a.value(0);
    let mut entries = match &d {
        Value::Dict(kv) => kv.clone(),
        Value::Foreign(_) if ctx.string_value(&d).is_none() => match ctx.items(&d)? {
            Some(Items::Mapping(kv)) => kv,
            _ => return Err(no_copy(ctx, &d)),
        },
        _ => return Err(no_copy(ctx, &d)),
    };
    entries.push((a.value(1), a.value(2)));
    ctx.host.dictionary(entries)
}

fn no_copy(ctx: &Ctx<'_>, d: &Value) -> NativeError {
    NativeError::Core(Error::Attribute(format!(
        "'{}' object has no attribute 'copy'",
        ctx.host.type_name(d)
    )))
}

pub static ASSOC: Op = Op::function(
    "unify.assoc",
    "sympy.unify.core.assoc",
    &[pos("d", Ty::Any), pos("key", Ty::Any), pos("val", Ty::Any)],
    Ty::Any,
    assoc,
);

pub static IS_ARGS: Op = Op::function(
    "is_args",
    "sympy.unify.core.is_args",
    &[pos("x", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let x = a.value(0);
        Ok(Value::Bool(match &x {
            Value::Tuple(_) | Value::List(_) | Value::Set(_) => true,
            Value::Foreign(_) => matches!(
                ctx.host.type_repr(&x).as_str(),
                "<class 'tuple'>" | "<class 'list'>" | "<class 'set'>"
            ),
            _ => false,
        }))
    },
);

pub static ALLCOMBINATIONS: Op = Op::function(
    "allcombinations",
    "sympy.unify.core.allcombinations",
    &[
        pos("A", Ty::Any),
        pos("B", Ty::Any),
        pos("ordered", Ty::Any),
    ],
    Ty::Any,
    allcombinations,
);

/// The items of a list or tuple operand and whether it is a tuple.
fn sequence(ctx: &Ctx<'_>, v: &Value) -> Result<(Vec<Value>, bool)> {
    match v {
        Value::List(xs) => Ok((xs.clone(), false)),
        Value::Tuple(xs) => Ok((xs.clone(), true)),
        _ => Err(type_error(format!(
            "allcombinations expects lists or tuples, not '{}'",
            ctx.host.type_name(v)
        ))),
    }
}

fn allcombinations(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (va, vb, ordered) = (a.value(0), a.value(1), a.value(2));
    let permute = match &ordered {
        Value::None => false,
        Value::Int(i) if i.to_i64() == Some(11) => true,
        v => match ctx.string_value(v).as_deref() {
            Some("commutative") => true,
            Some("associative") => false,
            _ => {
                return Err(value_error(format!(
                    "ordered must be one of 00, 01, 10 or 11, not {}",
                    ctx.host.to_str(v)?
                )));
            }
        },
    };
    let ((xs, xs_tuple), (ys, ys_tuple)) = (sequence(ctx, &va)?, sequence(ctx, &vb)?);
    // `sm, bg = (A, B) if len(A) < len(B) else (B, A)`; `B` is the one
    // regrouped when `bg == B`.
    let group_b = xs.len() < ys.len() || ctx.host.eq(&va, &vb)?;
    let (n, k) = if xs.len() < ys.len() {
        (ys.len(), xs.len())
    } else {
        (xs.len(), ys.len())
    };
    let mut bins = KBins::new(n, k, permute);
    let wrap = |items: Vec<Value>, tuple: bool| {
        if tuple {
            Value::Tuple(items)
        } else {
            Value::List(items)
        }
    };
    Ok(Value::iter(move || {
        let Some(part) = bins.next() else {
            return Ok(None);
        };
        let singles = |items: &[Value]| {
            Value::Tuple(
                items
                    .iter()
                    .map(|x| Value::Tuple(vec![x.clone()]))
                    .collect(),
            )
        };
        let grouped = |items: &[Value], tuple: bool| {
            wrap(
                part.iter()
                    .map(|ind| wrap(ind.iter().map(|i| items[*i].clone()).collect(), tuple))
                    .collect(),
                tuple,
            )
        };
        Ok(Some(Value::Tuple(if group_b {
            vec![singles(&xs), grouped(&ys, ys_tuple)]
        } else {
            vec![grouped(&xs, xs_tuple), singles(&ys)]
        })))
    }))
}
