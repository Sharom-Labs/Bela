//! Matrix indexing and assignment over native storage and structural kernels.
use crate::objects::geometry_methods::{D, bind_method, p};
use crate::objects::{MatrixValue, Value, indexing};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use std::sync::Arc;

fn unpack(key: &[Value]) -> Result<(&Value, &Value)> {
    if key.len() != 2 {
        return Err(Error::Unpack {
            expected: 2,
            got: key.len(),
        });
    }
    Ok((&key[0], &key[1]))
}
fn symbolic(v: &Value) -> bool {
    matches!(v,Value::Expr(e) if Context::is_expr_node(e) && !crate::assume::is_number(e))
}
fn index_expr(c: &Context, v: &Value) -> Result<Expr> {
    crate::objects::to_expr(c, v)?.ok_or_else(|| Error::Type("invalid matrix index".into()))
}
fn selection(key: &Value, len: usize) -> Result<Vec<usize>> {
    // RepMatrix falls back to extract, including its Boolean-mask semantics,
    // whenever the fast two-integer lookup cannot return a scalar.
    match key {
        Value::Slice(_) | Value::List(_) | Value::Tuple(_) => indexing::indices(key, len),
        _ => indexing::indices(&Value::List(vec![key.clone()]), len),
    }
}
pub(super) fn get(c: &Context, value: &Arc<MatrixValue>, key: &Value) -> Result<Value> {
    // Invalid aliased indices may be inspected while formatting an error.
    let key = key.frozen()?;
    // No callbacks run while reading. Borrow storage so scalar access stays
    // O(1), and small selections clone only their selected cells.
    let state = value.lock()?;
    let m = &state.matrix;
    if let Value::Tuple(keys) = &key {
        let (i, j) = unpack(keys)?;
        if let (Ok(row), Ok(col)) = (
            indexing::axis_index(i, m.rows),
            indexing::axis_index(j, m.cols),
        ) {
            return Ok(Value::expression(m.get(row, col).clone()));
        }
        if symbolic(i) || symbolic(j) {
            // Python comparisons run column first. Non-numeric builtin keys
            // fail before MatrixElement sympification (e.g. a slice + symbol).
            for (key, bound) in [(j, m.cols), (i, m.rows)] {
                let outside = match key {
                    Value::Int(_) | Value::BigInt(_) | Value::Bool(_) => {
                        let n = indexing::integer(key)?;
                        n < 0.into() || n >= bound.into()
                    }
                    Value::Float(n) => *n < 0.0 || *n >= bound as f64,
                    Value::Expr(e) => {
                        if matches!(
                            e.node(),
                            crate::Node::Special(crate::Special::True | crate::Special::False)
                        ) {
                            return Err(Error::Type("\nA Boolean argument can only be used in Eq and Ne; all other\nrelationals expect real expressions.".into()));
                        }
                        // Symbolic comparison returns a Boolean atom, not the
                        // builtin True tested by RepMatrix's boundary guard.
                        c.relational(crate::Compound::StrictLessThan, e, &c.zero())?;
                        false
                    }
                    _ => {
                        return Err(Error::Type(format!(
                            "'<' not supported between instances of '{}' and 'int'",
                            key.type_name()?
                        )));
                    }
                };
                if outside {
                    return Err(Error::InvalidArgument("index out of boundary".into()));
                }
            }
            if matches!(i, Value::Bool(_)) || matches!(j, Value::Bool(_)) {
                return Err(Error::Index("indices out of range".into()));
            }
            let node = if value.sparse {
                bela_core::matrix_node::from_matrix_sparse(c, m)
            } else {
                bela_core::matrix_node::from_matrix(c, m)
            };
            return Ok(Value::Expr(bela_matrices::expressions::matexpr::element(
                c,
                &node,
                &index_expr(c, i)?,
                &index_expr(c, j)?,
            )?));
        }
        let rows = selection(i, m.rows)?;
        let cols = selection(j, m.cols)?;
        return Ok(Value::matrix_layout_class(
            m.extract(&rows, &cols),
            value.mutable,
            None,
            state.layout.extracted(&rows, &cols),
            value.sparse,
        ));
    }
    if m.data.is_empty() {
        return crate::objects::sequence::get(&[], &key, false);
    }
    if let Value::Slice(bounds) = &key {
        return Ok(Value::list(
            indexing::slice_range(bounds, m.data.len())?
                .into_iter()
                .map(|i| m.data[i].clone())
                .collect(),
        ));
    }
    Ok(Value::expression(
        m.data[indexing::flat_index(&key, m.data.len())?].clone(),
    ))
}
// MatrixBase.key2ij preserves builtin bool spelling in bounds failures.
fn assignment_index(value: &Value, len: usize) -> Result<usize> {
    indexing::axis_index(value, len).map_err(|error| {
        if matches!(value, Value::Bool(_)) {
            Error::Index(format!(
                "Index out of range: a[{}]",
                indexing::repr(value).unwrap_or_default()
            ))
        } else {
            error
        }
    })
}
fn assignment_expr(c: &Context, rhs: &Value) -> Result<Expr> {
    Ok(match rhs {
        Value::Int(n) => c.integer(*n),
        Value::BigInt(n) => c.integer(crate::Integer::from_big(n.clone())),
        Value::Bool(b) => c.boolean(*b),
        Value::Float(n) => c.float(*n),
        Value::Expr(e) => e.clone(),
        Value::None => return Err(Error::Sympify("SympifyError: None".into())),
        _ => {
            return Err(Error::Unsupported(
                "this matrix assignment value needs a native adapter".into(),
            ));
        }
    })
}
fn immutable_set_error(value: &MatrixValue) -> Error {
    Error::Type(format!(
        "Cannot set values of <class 'sympy.matrices.immutable.{}'>",
        if value.sparse {
            "ImmutableSparseMatrix"
        } else {
            "ImmutableDenseMatrix"
        }
    ))
}
pub(super) fn set(
    c: &Context,
    value: &Arc<MatrixValue>,
    key: &Value,
    rhs: &Value,
) -> Result<Value> {
    if !value.mutable {
        return Err(immutable_set_error(value));
    }
    // Snapshot aliases before taking the receiver's mutation lock.
    let key = key.frozen()?;
    let rhs = rhs.frozen()?;
    let mut state = value.lock()?;
    let key = match key {
        Value::List(keys) | Value::Tuple(keys) => {
            if keys.len() != 2 {
                return Err(Error::Type("key must be a sequence of length 2".into()));
            }
            let axis = |key: &Value, n| -> Result<Value> {
                if matches!(key, Value::Slice(_)) {
                    Ok(key.clone())
                } else {
                    Ok(Value::integer(assignment_index(key, n)?.into()))
                }
            };
            Value::Tuple(vec![
                axis(&keys[0], state.rows)?,
                axis(&keys[1], state.cols)?,
            ])
        }
        key => key,
    };
    let block = match &rhs {
        Value::Matrix(m) => Some(m.snapshot()?),
        Value::List(_) | Value::Tuple(_) => {
            let value = crate::objects::matrix_methods::construct(
                c,
                "Matrix",
                std::slice::from_ref(&rhs),
                &[],
            )?
            .expect("known constructor");
            let Value::Matrix(m) = value else {
                unreachable!()
            };
            Some(m.snapshot()?)
        }
        _ => None,
    };
    if let Some(block) = block {
        let (i, j) = match &key {
            Value::Tuple(keys) => {
                let (i, j) = unpack(keys)?;
                (i.clone(), j.clone())
            }
            Value::Slice(bounds) => {
                let (start, stop, _) = indexing::slice_parts(bounds, &state.data.len().into())?;
                if state.cols == 0 {
                    return Err(Error::ZeroDivision("division by zero".into()));
                }
                use num_traits::ToPrimitive;
                let a = start.to_i64().expect("native matrix size");
                let b = stop.to_i64().expect("native matrix size");
                let cols = state.cols as i64;
                (
                    Value::Slice(Box::new([
                        Value::Int(a.div_euclid(cols)),
                        Value::Int(a.rem_euclid(cols)),
                        Value::None,
                    ])),
                    Value::Slice(Box::new([
                        Value::Int(b.div_euclid(cols)),
                        Value::Int(b.rem_euclid(cols)),
                        Value::None,
                    ])),
                )
            }
            _ => {
                let k = assignment_index(&key, state.data.len())?;
                (
                    Value::integer((k / state.cols).into()),
                    Value::integer((k % state.cols).into()),
                )
            }
        };
        let either_slice = matches!(i, Value::Slice(_)) || matches!(j, Value::Slice(_));
        let (rlo, rhi, clo, chi) = if either_slice {
            let bounds = |key: &Value, n: usize| -> Result<(i64, i64)> {
                if let Value::Slice(bounds) = key {
                    if n == 0 {
                        return Ok((0, 0));
                    }
                    let (a, b, _) = indexing::slice_parts(bounds, &n.into())?;
                    use num_traits::ToPrimitive;
                    Ok((
                        a.to_i64().expect("native matrix size"),
                        b.to_i64().expect("native matrix size"),
                    ))
                } else {
                    let k = assignment_index(key, n)? as i64;
                    Ok((k, k + 1))
                }
            };
            let (a, b) = bounds(&i, state.rows)?;
            let (d, e) = bounds(&j, state.cols)?;
            (a, b, d, e)
        } else {
            let i = assignment_index(&i, state.rows)? as i64;
            let j = assignment_index(&j, state.cols)? as i64;
            (i, i + block.rows as i64, j, j + block.cols as i64)
        };
        if (block.rows as i64, block.cols as i64) != (rhi - rlo, chi - clo)
            || rhi > state.rows as i64
            || chi > state.cols as i64
        {
            return Err(Error::Shape("\nThe Matrix `value` doesn't have the same dimensions as the in sub-\nMatrix given by `key`.".into()));
        }
        if let Some(error) = crate::take_pending_error() {
            return Err(error);
        }
        for i in 0..block.rows {
            for j in 0..block.cols {
                state.set(rlo as usize + i, clo as usize + j, block.get(i, j).clone());
            }
        }
        return Ok(Value::None);
    }
    let flat_bounds = if let Value::Slice(bounds) = &key {
        Some(indexing::slice_parts(bounds, &state.data.len().into())?)
    } else {
        None
    };
    let prepared = if flat_bounds.is_some() {
        let expr = assignment_expr(c, &rhs)?;
        state.unify_assignment_domain(&expr);
        Some(expr)
    } else {
        None
    };
    let (i, j) = match &key {
        Value::Tuple(keys) => {
            let (i, j) = unpack(keys)?;
            if matches!(i, Value::Slice(_) | Value::List(_) | Value::Tuple(_))
                || matches!(j, Value::Slice(_) | Value::List(_) | Value::Tuple(_))
            {
                return Err(Error::InvalidArgument(format!(
                    "unexpected value: {}",
                    indexing::repr(&rhs)?
                )));
            }
            (
                assignment_index(i, state.rows)?,
                assignment_index(j, state.cols)?,
            )
        }
        Value::Slice(_) => {
            // SDM accepts negative coordinates from normalized flat slices.
            let (i, j, _) = flat_bounds.expect("normalized flat slice");
            let bound = |index, len| {
                indexing::axis_index(&Value::integer(index), len)
                    .map_err(|_| Error::Index("index out of range".into()))
            };
            (bound(i, state.rows)?, bound(j, state.cols)?)
        }
        _ => {
            let k = assignment_index(&key, state.data.len())?;
            (k / state.cols, k % state.cols)
        }
    };
    let expr = if let Some(expr) = prepared {
        expr
    } else {
        assignment_expr(c, &rhs)?
    };
    if let Some(error) = crate::take_pending_error() {
        return Err(error);
    }
    state.set(i, j, expr);
    Ok(Value::None)
}
pub(super) fn method(
    c: &Context,
    value: &Arc<MatrixValue>,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    // ImmutableRepMatrix.__setitem__(*args) accepts any positional arguments,
    // but still validates keywords before raising the immutable-class error.
    if name == "__setitem__" && !value.mutable {
        bind_method(c, "ImmutableRepMatrix.__setitem__", &[], &[], kw)?;
        return Err(immutable_set_error(value));
    }
    let (display, params): (_, &[_]) = match name {
        "__getitem__" => ("RepMatrix.__getitem__", &[p("key", D::Required)]),
        "__setitem__" => (
            "MutableRepMatrix.__setitem__",
            &[p("key", D::Required), p("value", D::Required)],
        ),
        "extract" => (
            "MatrixBase.extract",
            &[p("rowsList", D::Required), p("colsList", D::Required)],
        ),
        "row" => ("MatrixBase.row", &[p("i", D::Required)]),
        "col" => ("MatrixBase.col", &[p("j", D::Required)]),
        _ => return Ok(None),
    };
    let args = bind_method(c, display, params, args, kw)?;
    Ok(Some(match name {
        "__getitem__" => get(c, value, &args[0])?,
        "__setitem__" => set(c, value, &args[0], &args[1])?,
        "extract" => {
            if !matches!(&args[0], Value::List(_) | Value::Tuple(_))
                || !matches!(&args[1], Value::List(_) | Value::Tuple(_))
            {
                return Err(Error::Type("rowsList and colsList must be iterable".into()));
            }
            // Freeze aliased arguments before borrowing receiver storage.
            let row_key = args[0].frozen()?;
            let col_key = args[1].frozen()?;
            let state = value.lock()?;
            let m = &state.matrix;
            let rows = indexing::indices(&row_key, m.rows)?;
            let cols = indexing::indices(&col_key, m.cols)?;
            Value::matrix_layout_class(
                m.extract(&rows, &cols),
                value.mutable,
                None,
                state.layout.extracted(&rows, &cols),
                value.sparse,
            )
        }
        "row" | "col" => {
            let all = Value::Slice(Box::new([Value::None, Value::None, Value::None]));
            let key = if name == "row" {
                vec![args[0].clone(), all]
            } else {
                vec![all, args[0].clone()]
            };
            get(c, value, &Value::Tuple(key))?
        }
        _ => unreachable!(),
    }))
}
