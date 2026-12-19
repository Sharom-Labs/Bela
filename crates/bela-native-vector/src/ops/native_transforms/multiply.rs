//! `T * x`: compose with a transform, apply to a spatial value, or apply to
//! every element of a list, tuple or set (bulk application). Transforms
//! apply on the left only, so `x * T` raises.
use crate::{Ctx, Items, Result, Value};
use bela_core::{Error, Expr};
use bela_vector_core::transforms::{self as t, Applier};

fn scalar(v: &Value) -> bool {
    match v {
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => true,
        Value::Expr(e) => {
            bela_core::build::logic::is_expr(e) && !bela_core::matrix_node::is_matrix(e)
        }
        _ => false,
    }
}

fn container(c: &Ctx<'_>, v: &Value) -> bool {
    match v {
        Value::List(_) | Value::Tuple(_) | Value::Set(_) | Value::FrozenSet(_) | Value::Dict(_) => {
            true
        }
        Value::Foreign(_) => matches!(c.host.type_name(v).as_str(), "set" | "frozenset" | "dict"),
        _ => false,
    }
}

/// The items of a host `set` (a Python set argument stays a host object).
fn host_set(c: &Ctx<'_>, v: &Value) -> Result<Option<Vec<Value>>> {
    if !matches!(v, Value::Foreign(_)) || c.host.type_name(v) != "set" {
        return Ok(None);
    }
    Ok(match c.items(v)? {
        Some(Items::Set(items) | Items::Sequence(items)) => Some(items),
        _ => None,
    })
}

fn array(c: &Ctx<'_>, v: &Value) -> bool {
    matches!(v, Value::Foreign(_)) && c.host.type_name(v) == "ndarray"
}

fn shown(items: &[Value]) -> Result<String> {
    Ok(items
        .iter()
        .map(Value::py_str)
        .collect::<Result<Vec<_>>>()?
        .join(", "))
}

fn element(c: &Ctx<'_>, items: &[Value], item: &Value) -> Result<Expr> {
    if let Value::Expr(e) = item
        && !scalar(item)
    {
        return Ok(e.clone());
    }
    let message = if !items.is_empty() && items.iter().all(scalar) {
        let xs = shown(items)?;
        format!(
            "raw coordinates are not points or vectors: write Point({xs}) or Vector({xs}) \
             to say what they are"
        )
    } else if scalar(item) {
        format!(
            "{} is a scalar, not a point or vector: a transform applies to points, vectors, \
             covectors, rays and planes; write coordinates as Point(...) or Vector(...)",
            item.py_str()?
        )
    } else if container(c, item) || array(c, item) {
        "a transform maps over the elements of a list, tuple or set, not nested \
         containers; use a comprehension"
            .to_string()
    } else {
        format!(
            "a transform applies to points, vectors, covectors, rays and planes, not {}",
            c.host.type_name(item)
        )
    };
    Err(Error::Type(message).into())
}

fn each(c: &Ctx<'_>, t: &Expr, items: &[Value]) -> Result<Vec<Value>> {
    let xs = items
        .iter()
        .map(|item| element(c, items, item))
        .collect::<Result<Vec<_>>>()?;
    let applier = Applier::new(c.core, t)?;
    xs.iter()
        .map(|x| Ok(Value::Expr(applier.apply(x)?)))
        .collect()
}

/// A set result keeps distinct values: a transform that isn't invertible
/// can map two elements to one.
fn distinct(values: Vec<Value>) -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    values
        .into_iter()
        .filter(|v| match v {
            Value::Expr(e) => seen.insert(e.clone()),
            _ => true,
        })
        .collect()
}

/// `T * other`.
pub(crate) fn multiply(c: &Ctx<'_>, t: &Expr, other: Value) -> Result<Value> {
    if let Some(items) = host_set(c, &other)? {
        return Ok(Value::Set(distinct(each(c, t, &items)?)));
    }
    match other {
        Value::Expr(e) if t::is_transform(&e) => Ok(Value::Expr(t::compose(c.core, t, &e)?)),
        Value::Expr(e) if t::is_applicable(&e) => Ok(Value::Expr(t::apply(c.core, t, &e)?)),
        Value::List(items) => Ok(Value::List(each(c, t, &items)?)),
        Value::Tuple(items) => Ok(Value::Tuple(each(c, t, &items)?)),
        Value::Set(items) => Ok(Value::Set(distinct(each(c, t, &items)?))),
        other if array(c, &other) => Err(Error::Type(
            "T * array: an array of numbers doesn't say whether its rows are points, vectors \
             or normals; use f = T.numeric_function() and call f(points=a), f(vectors=a) or \
             f(normals=a)"
                .into(),
        )
        .into()),
        other if scalar(&other) => Err(Error::Type(format!(
            "a transform doesn't multiply a scalar ({}): T * x applies T to a point, vector, \
             covector, ray or plane, or composes with another transform",
            other.py_str()?
        ))
        .into()),
        other => Err(Error::Type(format!(
            "T * x applies T to a point, vector, covector, ray or plane, composes with a \
             transform, or maps over a list, tuple or set, not {}; for other collections use \
             map(T, items) or a comprehension",
            c.host.type_name(&other)
        ))
        .into()),
    }
}

/// `other * T`: raises for the values a transform applies to.
pub(crate) fn multiply_right(c: &Ctx<'_>, t: &Expr, other: &Value) -> Result<Value> {
    let spatial = matches!(other, Value::Expr(e) if t::is_applicable(e));
    if spatial || container(c, other) || array(c, other) {
        return Err(t::left_application(t).into());
    }
    Ok(Value::NotImplemented)
}
