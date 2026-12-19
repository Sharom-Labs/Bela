//! Typed argument normalization for the existing elementary operation kernels.
use crate::matrix_data::ElementaryOp;
use crate::objects::geometry_methods::{D, bind_method, p};
use crate::objects::{MatrixValue, Value, indexing, to_expr};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Result};
use num_traits::{FromPrimitive, ToPrimitive};
use std::sync::Arc;

fn unique(c: &Context, values: &[Option<&Value>]) -> Result<Vec<Value>> {
    fn hashable(v: &Value) -> Result<()> {
        match v {
            Value::None
            | Value::Bool(_)
            | Value::Int(_)
            | Value::BigInt(_)
            | Value::Float(_)
            | Value::Expr(_)
            | Value::Str(_) => Ok(()),
            Value::Tuple(items) => items.iter().try_for_each(hashable),
            Value::List(_) | Value::Dict(_) | Value::Set(_) => Err(Error::Type(format!(
                "cannot use '{}' as a set element (unhashable type: '{}')",
                v.type_name()?,
                v.type_name()?
            ))),
            _ => Err(Error::Unsupported(
                "elementary-operation set normalization for this argument class".into(),
            )),
        }
    }
    let mut result = Vec::new();
    for value in values.iter().flatten() {
        hashable(value)?;
        let mut duplicate = false;
        for other in &result {
            if crate::objects::mapping::equal(c, value, other)? {
                duplicate = true;
                break;
            }
        }
        if !duplicate {
            result.push((*value).clone());
        }
    }
    result.sort_by_cached_key(|v| match v {
        Value::Float(n) if n.fract() == 0.0 => num_bigint::BigInt::from_f64(*n),
        _ => indexing::integer(v).ok(),
    });
    Ok(result)
}

pub(super) fn method(
    c: &Context,
    value: &Arc<MatrixValue>,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    let (kind, display, params): (_, _, &[_]) = match name {
        "elementary_row_op" => (
            "row",
            "MatrixBase.elementary_row_op",
            &[
                p("op", D::Str("n->kn")),
                p("row", D::None),
                p("k", D::None),
                p("row1", D::None),
                p("row2", D::None),
            ],
        ),
        "elementary_col_op" => (
            "col",
            "MatrixBase.elementary_col_op",
            &[
                p("op", D::Str("n->kn")),
                p("col", D::None),
                p("k", D::None),
                p("col1", D::None),
                p("col2", D::None),
            ],
        ),
        _ => return Ok(None),
    };
    let args = bind_method(c, display, params, args, kw)?;
    let text = |v: &Value| {
        if let Value::Str(s) = v {
            Ok(s.clone())
        } else {
            indexing::repr(v)
        }
    };
    let op = text(&args[0])?;
    if !matches!(op.as_str(), "n->kn" | "n<->m" | "n->n+km") {
        return Err(Error::InvalidArgument(format!(
            "Unknown {kind} operation '{op}'. Valid col operations are 'n->kn', 'n<->m', 'n->n+km'"
        )));
    }
    let present = |i| (!matches!(args[i], Value::None)).then_some(&args[i]);
    let (line, factor, line1, line2) = (present(1), present(2), present(3), present(4));
    let matrix = value.snapshot()?;
    let rows = kind == "row";
    let lines = if rows { matrix.rows } else { matrix.cols };
    let index = |v: &Value| -> Result<Option<usize>> {
        let n = if let Value::Bool(b) = v {
            c.int(i64::from(*b))
        } else {
            to_expr(c, v)?.ok_or_else(|| Error::Type("expected numeric selector".into()))?
        };
        let test = |kind, rhs: &crate::Expr| {
            crate::objects::truth::truth(&Value::Expr(c.relational(kind, &n, rhs)?))
        };
        if !test(crate::Compound::GreaterThan, &c.zero())?
            || !test(
                crate::Compound::StrictLessThan,
                &c.integer(crate::Integer::from_big(lines.into())),
            )?
        {
            return Err(Error::InvalidArgument(format!(
                "This matrix does not have a {kind} '{}'",
                text(v)?
            )));
        }
        // Callback coordinates are symbolic Integers, whose structural
        // equality does not equate them with builtin or symbolic floats.
        if matches!(v, Value::Float(_)) {
            return Ok(None);
        }
        Ok(indexing::integer(v).ok().and_then(|n| n.to_usize()))
    };
    let retrieval = |v: &Value| -> Result<usize> {
        let Ok(n) = indexing::integer(v) else {
            return Err(Error::Index(format!("Invalid index a[{}]", text(v)?)));
        };
        n.to_usize()
            .ok_or_else(|| Error::Index("invalid matrix selector".into()))
    };
    let scalar = |v: &Value| -> Result<_> {
        if let Value::Bool(b) = v {
            return Ok(c.int(i64::from(*b)));
        }
        if !matches!(
            v,
            Value::Int(_) | Value::BigInt(_) | Value::Float(_) | Value::Expr(_)
        ) {
            return Err(Error::Unsupported(
                "elementary operations with this scalar class".into(),
            ));
        }
        to_expr(c, v)?.ok_or_else(|| Error::Type("expected scalar expression".into()))
    };
    let operation = match op.as_str() {
        "n->kn" => {
            let (Some(line), Some(factor)) = (line.or(line1), factor) else {
                return Err(Error::InvalidArgument(format!(
                    "For a {kind} operation 'n->kn' you must provide the kwargs `{kind}` and `k`"
                )));
            };
            match index(line)? {
                Some(line) => ElementaryOp::Scale(line, scalar(factor)?),
                None => ElementaryOp::Copy,
            }
        }
        "n<->m" => {
            let mut values = unique(c, &[line, factor, line1, line2])?;
            if values.len() > 2 {
                values = unique(c, &[line, line1, line2])?;
            }
            if values.len() != 2 {
                return Err(Error::InvalidArgument(format!(
                    "For a {kind} operation 'n<->m' you must provide the kwargs `{kind}1` and `{kind}2`"
                )));
            }
            let (a, b) = (index(&values[0])?, index(&values[1])?);
            if !matrix.data.is_empty() && (a.is_some() || b.is_some()) {
                retrieval(&values[0])?;
                retrieval(&values[1])?;
            }
            match (a, b) {
                (Some(a), Some(b)) => ElementaryOp::Swap(a, b),
                _ => ElementaryOp::Copy,
            }
        }
        _ => {
            let (Some(line), Some(factor), Some(other)) = (line.or(line1), factor, line2.or(line1))
            else {
                return Err(Error::InvalidArgument(format!(
                    "For a {kind} operation 'n->n+km' you must provide the kwargs `{kind}`, `k`, and `{kind}2`"
                )));
            };
            if crate::objects::mapping::equal(c, line, other)? {
                return Err(Error::InvalidArgument(format!(
                    "For a {kind} operation 'n->n+km' `{kind}` and `{kind}2` must be different."
                )));
            }
            let (line_index, other_index) = (index(line)?, index(other)?);
            if let Some(line) = line_index {
                let other = if matrix.data.is_empty() {
                    other_index.unwrap_or(0)
                } else {
                    retrieval(other)?
                };
                ElementaryOp::AddMultiple(line, scalar(factor)?, other)
            } else {
                ElementaryOp::Copy
            }
        }
    };
    let result = c.matrix_elementary_op_try(
        &matrix,
        &operation,
        rows,
        |_, entry| {
            crate::objects::matrix_methods::mutation::multiply(
                c,
                factor.expect("arithmetic factor"),
                &Value::expression(entry.clone()),
                false,
            )
        },
        |a, b| {
            if matches!(a.node(), crate::Node::Special(s) if s.is_boolean()) {
                return Err(Error::Type(
                    "BooleanAtom not allowed in this context.".into(),
                ));
            }
            Ok(c.op_add(a, b))
        },
    )?;
    if let Some(error) = crate::take_pending_error() {
        return Err(error);
    }
    let mut layout = crate::matrix_data::EntryLayout::new(&result);
    if value.sparse {
        layout.symbolic_keys();
    }
    Ok(Some(Value::matrix_layout_class(
        result,
        value.mutable,
        None,
        layout,
        value.sparse,
    )))
}
