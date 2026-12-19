//! Mutable explicit matrix operations over native storage and arithmetic.
use crate::objects::geometry_methods::{D, bind_method, p};
use crate::objects::matrix_methods::index;
use crate::objects::{MatrixValue, Value, indexing, to_expr};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use std::sync::Arc;

fn boolean_atom(v: &Value) -> bool {
    matches!(v, Value::Expr(e) if matches!(e.node(), crate::Node::Special(s) if s.is_boolean()))
}
pub(super) fn multiply(c: &Context, a: &Value, b: &Value, inplace: bool) -> Result<Expr> {
    if boolean_atom(a) || boolean_atom(b) {
        return Err(Error::Type(
            "BooleanAtom not allowed in this context.".into(),
        ));
    }
    if (matches!(a, Value::Matrix(_)) && matches!(b, Value::None))
        || (matches!(b, Value::Matrix(_)) && matches!(a, Value::None))
    {
        return Err(Error::Sympify("SympifyError: None".into()));
    }
    let rejects_bool = |v: &Value| matches!(v, Value::Expr(e) if !matches!(e.as_number(), Some(crate::Number::Integer(_))));
    if matches!(a, Value::None)
        || matches!(b, Value::None)
        || (matches!(a, Value::Bool(_)) && rejects_bool(b))
        || (matches!(b, Value::Bool(_)) && rejects_bool(a))
    {
        return Err(Error::Type(format!(
            "unsupported operand type(s) for {}: '{}' and '{}'",
            if inplace { "*=" } else { "*" },
            a.type_name()?,
            b.type_name()?
        )));
    }
    for value in [a, b] {
        if let Value::Matrix(m) = value
            && m.snapshot()?.data.is_empty()
        {
            return to_expr(c, value)?.ok_or_else(|| Error::Type("matrix expected".into()));
        }
    }
    let numeric_zero = |v: &Value| {
        matches!(v, Value::Float(n) if *n == 0.0) || matches!(v, Value::Expr(e) if e == &c.zero())
    };
    let singular = |v: &Value| matches!(v, Value::Expr(e) if matches!(e.node(), crate::Node::Special(crate::Special::Infinity | crate::Special::NegativeInfinity | crate::Special::ComplexInfinity | crate::Special::NaN)));
    if (numeric_zero(a) && !singular(b)) || (numeric_zero(b) && !singular(a)) {
        return Ok(c.zero());
    }
    let scalar = |value: &Value| match value {
        Value::Bool(b) => Ok(c.int(i64::from(*b))),
        Value::Int(_) | Value::BigInt(_) | Value::Float(_) | Value::Expr(_) => {
            to_expr(c, value)?.ok_or_else(|| Error::Type("expected scalar expression".into()))
        }
        _ => Err(Error::Unsupported(
            "matrix row arithmetic with this scalar class".into(),
        )),
    };
    Ok(c.mul_(vec![scalar(a)?, scalar(b)?]))
}

pub(super) fn method(
    c: &Context,
    value: &Arc<MatrixValue>,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    let (display, params): (_, &[_]) = match name {
        "row_swap" => (
            "MutableRepMatrix.row_swap",
            &[p("i", D::Required), p("j", D::Required)],
        ),
        "col_swap" => (
            "MutableRepMatrix.col_swap",
            &[p("i", D::Required), p("j", D::Required)],
        ),
        "fill" => ("MutableRepMatrix.fill", &[p("value", D::Required)]),
        "row_mult" => (
            "MutableRepMatrix.row_mult",
            &[p("i", D::Required), p("factor", D::Required)],
        ),
        "row_add" => (
            "MutableRepMatrix.row_add",
            &[
                p("s", D::Required),
                p("t", D::Required),
                p("k", D::Required),
            ],
        ),
        _ => return Ok(None),
    };
    if !value.mutable {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute '{name}'",
            if value.sparse {
                "ImmutableSparseMatrix"
            } else {
                "ImmutableDenseMatrix"
            }
        )));
    }
    let args = bind_method(c, display, params, args, kw)?;
    if name == "fill" {
        if matches!(
            args[0],
            Value::Str(_) | Value::List(_) | Value::Dict(_) | Value::Set(_)
        ) {
            return Err(Error::Sympify(format!(
                "SympifyError: {}",
                indexing::repr(&args[0])?
            )));
        }
        let image = to_expr(c, &args[0])?.ok_or_else(|| {
            Error::Unsupported("None matrix entries need typed cell storage".into())
        })?;
        value.lock()?.fill(image);
    } else if name.ends_with("swap") {
        let args = args.iter().map(Value::frozen).collect::<Result<Vec<_>>>()?;
        let count = {
            let mut state = value.lock()?;
            let row = name == "row_swap";
            let (count, size) = if row {
                (state.cols, state.rows)
            } else {
                (state.rows, state.cols)
            };
            if count == 0 {
                return Ok(Some(Value::None));
            }
            // Valid scalar indices use the shared storage kernel directly.
            // Other keys need per-cell evaluation to preserve partial writes.
            if let (Ok(j), Ok(i)) = (
                indexing::axis_index(&args[1], size),
                indexing::axis_index(&args[0], size),
            ) {
                state.swap(i, j, row);
                return Ok(Some(Value::None));
            }
            count
        };
        for k in 0..count {
            let key = |axis: &Value| {
                Value::Tuple(if name == "row_swap" {
                    vec![axis.clone(), Value::integer(k.into())]
                } else {
                    vec![Value::integer(k.into()), axis.clone()]
                })
            };
            let j_key = key(&args[1]);
            let i_key = key(&args[0]);
            let right = index::get(c, value, &j_key)?;
            let left = index::get(c, value, &i_key)?;
            index::set(c, value, &i_key, &right)?;
            index::set(c, value, &j_key, &left)?;
        }
    } else {
        let count = value.lock()?.cols;
        for j in 0..count {
            let col = Value::integer(j.into());
            let target = if name == "row_mult" {
                &args[0]
            } else {
                &args[1]
            };
            let key = Value::Tuple(vec![target.clone(), col.clone()]);
            let entry = index::get(c, value, &key)?;
            let image = if name == "row_mult" {
                multiply(c, &entry, &args[1], true)?
            } else {
                let source = index::get(c, value, &Value::Tuple(vec![args[0].clone(), col]))?;
                let product = multiply(c, &args[2], &source, false)?;
                if boolean_atom(&entry) {
                    return Err(Error::Type(
                        "BooleanAtom not allowed in this context.".into(),
                    ));
                }
                c.add_(vec![to_expr(c, &entry)?.expect("matrix scalar"), product])
            };
            index::set(c, value, &key, &Value::expression(image))?;
        }
    }
    Ok(Some(Value::None))
}
