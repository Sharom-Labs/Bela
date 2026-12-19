//! Mutable matrix callback protocols. Never hold a storage lock across host code.
use crate::objects::geometry_methods::{D, bind_method, p};
use crate::objects::matrix_methods::index;
use crate::objects::{MatrixValue, Value};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Result};
use std::sync::Arc;

pub(super) fn method(
    c: &Context,
    value: &Arc<MatrixValue>,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    let (display, params): (_, &[_]) = match name {
        "row_op" => (
            "MutableRepMatrix.row_op",
            &[p("i", D::Required), p("f", D::Required)],
        ),
        "col_op" => (
            "MutableRepMatrix.col_op",
            &[p("j", D::Required), p("f", D::Required)],
        ),
        "zip_row_op" => (
            "MutableRepMatrix.zip_row_op",
            &[
                p("i", D::Required),
                p("k", D::Required),
                p("f", D::Required),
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
    let bound = bind_method(c, display, params, args, kw)?;
    // Python's range is fixed when iteration starts, even if f changes shape.
    // Index validation and callable validation are deliberately lazy: an empty
    // axis does not evaluate either, and a failing callback retains prior writes.
    let count = {
        let state = value.lock()?;
        if name == "col_op" {
            state.rows
        } else {
            state.cols
        }
    };
    for n in 0..count {
        let coordinate = Value::integer(n.into());
        let key = if name == "col_op" {
            Value::Tuple(vec![coordinate.clone(), bound[0].clone()])
        } else {
            Value::Tuple(vec![bound[0].clone(), coordinate.clone()])
        };
        let entry = index::get(c, value, &key)?;
        let second = if name == "zip_row_op" {
            index::get(c, value, &Value::Tuple(vec![bound[1].clone(), coordinate]))?
        } else {
            coordinate
        };
        let image = crate::objects::invoke(
            c,
            bound.last().expect("bound callback"),
            &[entry, second],
            &[],
        )?;
        index::set(c, value, &key, &image)?;
    }
    Ok(Some(Value::None))
}
