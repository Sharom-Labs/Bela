//! Typed matrix construction and object protocols over existing native kernels.
use crate::objects::geometry_methods::{D, bind_method, p};
use crate::objects::{MatrixValue, Value, expression_arguments};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Result};
use std::sync::Arc;
use bela_core::matrix_node as immutable;
use bela_matrix::prelude::ReduceContext as _;
use bela_matrix::prelude::VectorsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
mod callbacks;
mod elementary;
mod index;
mod mutation;
mod predicates;
mod traversal;

pub(in crate::objects) fn construct(
    c: &Context,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if matches!(
        name,
        "eye"
            | "zeros"
            | "ones"
            | "diag"
            | "jordan_cell"
            | "hessian"
            | "rot_axis1"
            | "rot_axis2"
            | "rot_axis3"
            | "rot_ccw_axis1"
            | "rot_ccw_axis2"
            | "rot_ccw_axis3"
    ) {
        if kw.iter().any(|(name, _)| name == "cls") {
            return Err(Error::Unsupported(
                "matrix class-valued keyword arguments need class handles".into(),
            ));
        }
        let (args, keywords) = expression_arguments(c, args, kw)?;
        let keywords = keywords
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect::<Vec<_>>();
        let expr = crate::call(c, name, &args, &keywords)?
            .ok_or_else(|| Error::Unsupported("native matrix function returned None".into()))?;
        return Ok(Some(Value::matrix(immutable::to_matrix(&expr)?)));
    }
    let mutable = match name {
        "Matrix" | "MutableDenseMatrix" | "SparseMatrix" | "MutableSparseMatrix" => true,
        "ImmutableMatrix" | "ImmutableDenseMatrix" | "ImmutableSparseMatrix" => false,
        _ => return Ok(None),
    };
    let sparse = name.contains("Sparse");
    if !kw.is_empty() {
        return Err(Error::Unsupported(
            "matrix constructor keyword schema is not implemented".into(),
        ));
    }
    let dimensions = if args.len() == 3 {
        Some([args[0].clone(), args[1].clone()])
    } else {
        None
    };
    if let [rows, cols, Value::Callable(_)] = args {
        use num_traits::{Signed, ToPrimitive};
        let dimension = |value: &Value| {
            let invalid = || -> Result<Error> {
                Ok(Error::InvalidArgument(format!(
                    "{} is not an integer",
                    crate::objects::indexing::repr(value)?
                )))
            };
            match value {
                Value::Bool(_) => Err(invalid()?),
                _ => crate::objects::indexing::integer(value).or_else(|_| Err(invalid()?)),
            }
        };
        let rows = dimension(rows)?;
        let cols = dimension(cols)?;
        if rows.is_negative() || cols.is_negative() {
            return Err(Error::InvalidArgument(format!(
                "Cannot create a {rows} x {cols} matrix. Both dimensions must be positive"
            )));
        }
        let dimension = |value: num_bigint::BigInt| {
            value
                .to_usize()
                .ok_or_else(|| Error::InvalidArgument("matrix size exceeds address space".into()))
        };
        let matrix = crate::matrix_data::Matrix::from_callback(
            c,
            dimension(rows)?,
            dimension(cols)?,
            |i, j| {
                let result = crate::objects::invoke(
                    c,
                    &args[2],
                    &[Value::expression(i.clone()), Value::expression(j.clone())],
                    &[],
                )?;
                crate::objects::to_expr(c, &result)?.ok_or_else(|| {
                    Error::Sympify("callback result cannot be converted to an expression".into())
                })
            },
        )?;
        let mut layout = crate::matrix_data::EntryLayout::new(&matrix);
        if sparse {
            layout.symbolic_keys();
        }
        return Ok(Some(Value::matrix_layout_class(
            matrix, mutable, None, layout, sparse,
        )));
    }
    if let Some(dims) = &dimensions {
        for dim in dims {
            if let Value::Bool(b) = dim {
                return Err(Error::InvalidArgument(format!(
                    "{} is not an integer",
                    if *b { "True" } else { "False" }
                )));
            }
        }
    }
    if sparse && let [Value::Matrix(source)] = args {
        let (matrix, _, layout) = source.parts()?;
        let layout = layout.mapped(&matrix, false);
        return Ok(Some(Value::matrix_layout_class(
            matrix, mutable, None, layout, true,
        )));
    }
    if !mutable
        && let [Value::Matrix(source)] = args
        && !source.mutable
        && source.sparse == sparse
    {
        return Ok(Some(Value::Matrix(source.clone())));
    }
    // A sequence constructor tests builtin False against zero before
    // sympification; explicit flat data and matrix copies test symbolic cells.
    fn sequence_cells(v: &Value) -> Value {
        match v {
            Value::Bool(false) => Value::Int(0),
            Value::List(items) => Value::List(items.iter().map(sequence_cells).collect()),
            Value::Tuple(items) => Value::Tuple(items.iter().map(sequence_cells).collect()),
            _ => v.clone(),
        }
    }
    let normalized = if sparse {
        match args {
            [v @ (Value::List(_) | Value::Tuple(_))] => Some(vec![sequence_cells(v)]),
            [rows, cols, v @ (Value::List(items) | Value::Tuple(items))]
                if items
                    .iter()
                    .any(|v| matches!(v, Value::List(_) | Value::Tuple(_))) =>
            {
                Some(vec![rows.clone(), cols.clone(), sequence_cells(v)])
            }
            _ => None,
        }
    } else {
        None
    };
    let (projected, _) = expression_arguments(c, normalized.as_deref().unwrap_or(args), kw)?;
    let expr = crate::more::matrix(c, &projected)?;
    Ok(Some(Value::matrix_class(
        if sparse {
            let matrix = immutable::to_matrix(&expr)?;
            if matches!(args, [Value::List(_) | Value::Tuple(_)]) {
                matrix.sparse_sequence_constructor_image()
            } else {
                matrix
            }
        } else {
            immutable::to_matrix(&expr)?
        },
        mutable,
        sparse,
    )))
}

fn integer(v: &Value) -> Result<i64> {
    match v {
        Value::Int(n) => Ok(*n),
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::Expr(e) => {
            crate::integer_value(e).ok_or_else(|| Error::Type(format!("{e} is not an integer")))
        }
        _ => Err(Error::Type(format!("{} is not an integer", v.type_name()?))),
    }
}
fn size(n: usize) -> Result<Value> {
    Ok(Value::Int(i64::try_from(n).map_err(|_| {
        Error::Overflow("matrix size exceeds int64".into())
    })?))
}
fn matrix(c: &Context, v: &Value) -> Result<crate::matrix_data::Matrix> {
    match v {
        Value::Matrix(m) => m.snapshot(),
        _ => immutable::to_matrix(
            &crate::objects::to_expr(c, v)?
                .ok_or_else(|| Error::Type("expected a matrix".into()))?,
        ),
    }
}

pub(in crate::objects) fn method(
    c: &Context,
    value: &Arc<MatrixValue>,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    if let Some(result) = comparison(c, &Value::Matrix(value.clone()), name, args, kw)? {
        return Ok(result);
    }
    if value.sparse
        && !predicates::supports(name)
        && !matches!(
            name,
            "shape"
                | "rows"
                | "cols"
                | "__len__"
                | "tolist"
                | "flat"
                | "__getitem__"
                | "extract"
                | "row"
                | "col"
                | "copy"
                | "as_mutable"
                | "as_immutable"
                | "transpose"
                | "T"
                | "conjugate"
                | "C"
                | "adjoint"
                | "H"
                | "is_square"
                | "values"
                | "todok"
                | "iter_values"
                | "iter_items"
                | "__setitem__"
                | "fill"
                | "row_swap"
                | "col_swap"
                | "row_mult"
                | "row_add"
                | "row_op"
                | "col_op"
                | "zip_row_op"
                | "row_del"
                | "col_del"
                | "elementary_row_op"
                | "elementary_col_op"
                | "reshape"
        )
    {
        return Err(Error::Unsupported(
            "this matrix method needs sparse-class result support".into(),
        ));
    }
    if let Some(result) = traversal::method(c, value, name, args, kw)? {
        return Ok(result);
    }
    if let Some(result) = predicates::method(c, value, name, args, kw)? {
        return Ok(result);
    }
    if let Some(result) = elementary::method(c, value, name, args, kw)? {
        return Ok(result);
    }
    if let Some(result) = mutation::method(c, value, name, args, kw)? {
        return Ok(result);
    }
    if let Some(result) = callbacks::method(c, value, name, args, kw)? {
        return Ok(result);
    }
    if name == "applyfunc" {
        let bound = bind_method(c, "MatrixBase.applyfunc", &[p("f", D::Required)], args, kw)?;
        if !matches!(bound[0], Value::Callable(_)) {
            return Err(Error::Type("`f` must be callable.".into()));
        }
        let (matrix, dimensions, layout) = value.parts()?;
        let order = layout
            .items(&matrix)
            .map(|(key, _)| key)
            .collect::<Vec<_>>();
        let result = matrix.applyfunc_ordered(c, Some(&order), |entry| {
            let result =
                crate::objects::invoke(c, &bound[0], &[Value::expression(entry.clone())], &[])?;
            crate::objects::to_expr(c, &result)?.ok_or_else(|| {
                Error::Sympify("callback result cannot be converted to an expression".into())
            })
        })?;
        let mapped = layout.mapped(&result, false);
        return Ok(Value::matrix_layout(
            result,
            value.mutable,
            dimensions,
            mapped,
        ));
    }
    if let Some(result) = index::method(c, value, name, args, kw)? {
        return Ok(result);
    }
    let (display, params): (_, &[_]) = match name {
        "reshape" => (
            "MatrixBase.reshape",
            &[p("rows", D::Required), p("cols", D::Required)],
        ),
        "row_del" => ("MatrixBase.row_del", &[p("row", D::Required)]),
        "col_del" => ("MatrixBase.col_del", &[p("col", D::Required)]),
        "row_join" => ("MatrixBase.row_join", &[p("other", D::Required)]),
        "col_join" => ("MatrixBase.col_join", &[p("other", D::Required)]),
        "row_insert" => (
            "MatrixBase.row_insert",
            &[p("pos", D::Required), p("other", D::Required)],
        ),
        "col_insert" => (
            "MatrixBase.col_insert",
            &[p("pos", D::Required), p("other", D::Required)],
        ),
        "rows" | "cols" | "shape" | "is_square" | "__len__" | "flat" | "tolist" | "copy"
        | "as_mutable" | "as_immutable" | "as_explicit" | "transpose" | "T" | "conjugate" | "C"
        | "adjoint" | "H" | "trace" | "rank" | "__str__" | "__repr__" => (
            match name {
                "transpose" | "T" => "MatrixBase.transpose",
                "copy" => {
                    if value.mutable {
                        "MutableRepMatrix.copy"
                    } else {
                        "ImmutableRepMatrix.copy"
                    }
                }
                "flat" => "MatrixBase.flat",
                "tolist" => "MatrixBase.tolist",
                "trace" => "MatrixBase.trace",
                "rank" => "MatrixBase.rank",
                "__str__" => "MatrixBase.__str__",
                "__repr__" => "MatrixBase.__repr__",
                "__len__" => "MatrixBase.__len__",
                "as_explicit" => "MatrixBase.as_explicit",
                "as_mutable" => {
                    if value.sparse {
                        "SparseRepMatrix.as_mutable"
                    } else {
                        "DenseMatrix.as_mutable"
                    }
                }
                "as_immutable" => {
                    if value.sparse {
                        "SparseRepMatrix.as_immutable"
                    } else {
                        "DenseMatrix.as_immutable"
                    }
                }
                "conjugate" | "C" => "MatrixBase.conjugate",
                "adjoint" | "H" => "MatrixBase.adjoint",
                _ => "MatrixBase property",
            },
            &[],
        ),
        _ => {
            return Err(Error::Unsupported(format!(
                "matrix descriptor {name} needs a native adapter"
            )));
        }
    };
    let args = bind_method(c, display, params, args, kw)?;
    if name == "copy" {
        if !value.mutable {
            return Ok(Value::Matrix(value.clone()));
        }
        let state = value.lock()?;
        return Ok(Value::matrix_storage_class(
            state.storage.copied(),
            true,
            state.dimensions.clone(),
            value.sparse,
        ));
    }
    if name == "row_del" || name == "col_del" {
        let mut state = value.lock()?;
        let length = if name == "row_del" {
            state.rows
        } else {
            state.cols
        };
        let label = if name == "row_del" { "Row" } else { "Column" };
        let i = match &args[0] {
            Value::Float(n) => {
                let normalized = if *n < 0.0 { *n + length as f64 } else { *n };
                if !(normalized >= 0.0 && normalized < length as f64) {
                    return Err(Error::Index(format!(
                        "{label} {} is out of range.",
                        crate::objects::indexing::repr(&Value::Float(normalized))?
                    )));
                }
                if value.mutable {
                    return Err(Error::Type(
                        "slice indices must be integers or None or have an __index__ method".into(),
                    ));
                }
                (normalized.ceil() as i64).min(length as i64 - 1)
            }
            Value::None | Value::Str(_) => {
                return Err(Error::Type(format!(
                    "'<' not supported between instances of '{}' and 'int'",
                    args[0].type_name()?
                )));
            }
            Value::Expr(e) if crate::integer_value(e).is_none() => {
                let test = |kind, a: &crate::Expr, b: &crate::Expr| {
                    crate::objects::truth::truth(&Value::Expr(c.relational(kind, a, b)?))
                };
                let dimension = c.integer(crate::Integer::from_big(length.into()));
                let normalized = if test(crate::Compound::StrictLessThan, e, &c.zero())? {
                    c.add_(vec![e.clone(), dimension.clone()])
                } else {
                    e.clone()
                };
                if !test(crate::Compound::GreaterThan, &normalized, &c.zero())?
                    || !test(crate::Compound::StrictLessThan, &normalized, &dimension)?
                {
                    return Err(Error::Index(format!(
                        "{label} {normalized} is out of range."
                    )));
                }
                if value.mutable {
                    return Err(Error::Type(
                        "slice indices must be integers or None or have an __index__ method".into(),
                    ));
                }
                let ceil = c.func(crate::Func::Ceiling, std::slice::from_ref(&normalized))?;
                crate::integer_value(&ceil)
                    .ok_or_else(|| {
                        Error::Unsupported("deletion index ceiling needs integer support".into())
                    })?
                    .min(length as i64 - 1)
            }
            _ => {
                let i = integer(&args[0])?;
                if matches!(&args[0], Value::Bool(_)) && i >= length as i64 {
                    return Err(Error::Index(format!(
                        "{label} {} is out of range.",
                        crate::objects::indexing::repr(&args[0])?
                    )));
                }
                i
            }
        };
        // ImmutableRepMatrix's entry callback compares symbolic indices to
        // the original bool. Mutable storage instead accepts bool as an index.
        if !value.mutable
            && matches!(&args[0], Value::Bool(_))
            && state.rows > 0
            && state.cols > 0
            && ((name == "row_del" && state.rows > 1) || (name == "col_del" && state.cols > 1))
            && i >= 0
            && i < (if name == "row_del" {
                state.rows
            } else {
                state.cols
            }) as i64
        {
            return Err(Error::Type(
                "'<' not supported between instances of 'Zero' and 'bool'".into(),
            ));
        }
        let updated = if name == "row_del" {
            state.without_row(i)?
        } else {
            state.without_col(i)?
        };
        if value.mutable {
            if let Some(dims) = &mut state.dimensions {
                let index = usize::from(name == "col_del");
                dims[index] = size(if index == 0 {
                    updated.rows
                } else {
                    updated.cols
                })?;
            }
            let length = if name == "row_del" {
                state.rows
            } else {
                state.cols
            };
            let index = if i < 0 {
                (length as i64 + i) as usize
            } else {
                i as usize
            };
            state.layout.delete(index, name == "row_del");
            state.matrix = updated;
            state.refresh_representation();
            return Ok(Value::None);
        }
        let mut layout = crate::matrix_data::EntryLayout::new(&updated);
        if value.sparse {
            layout.symbolic_keys();
        }
        return Ok(Value::matrix_layout_class(
            updated,
            false,
            None,
            layout,
            value.sparse,
        ));
    }
    // Resolve argument matrices before touching the receiver, including aliases.
    let other = if matches!(name, "row_join" | "col_join" | "row_insert" | "col_insert") {
        Some(matrix(
            c,
            &args[if name.ends_with("insert") { 1 } else { 0 }],
        )?)
    } else {
        None
    };
    let (m, dimensions, layout) = value.parts()?;
    let dims = match &dimensions {
        Some(d) => d.clone(),
        None => [size(m.rows)?, size(m.cols)?],
    };
    let wrap = |m| Value::matrix_kind(m, value.mutable);
    Ok(match name {
        "__str__" => {
            let text = if m.rows == 0 || m.cols == 0 {
                format!("Matrix({}, {}, [])", m.rows, m.cols)
            } else {
                let rows = (0..m.rows)
                    .map(|i| {
                        let entries = m.data[i * m.cols..(i + 1) * m.cols]
                            .iter()
                            .map(crate::display::to_str_checked)
                            .collect::<Result<Vec<_>>>()?;
                        Ok(format!("[{}]", entries.join(", ")))
                    })
                    .collect::<Result<Vec<_>>>()?;
                format!("Matrix([{}])", rows.join(", "))
            };
            Value::Str(text)
        }
        "__repr__" => Value::Str(crate::display::to_str_checked(&immutable::from_matrix(
            c, &m,
        ))?),
        "rows" => dims[0].clone(),
        "cols" => dims[1].clone(),
        "shape" => Value::Tuple(dims.to_vec()),
        "is_square" => Value::Bool(m.rows == m.cols),
        "__len__" => size(m.data.len())?,
        "flat" => Value::list(m.data.clone()),
        "tolist" => Value::List(
            (0..m.rows)
                .map(|i| Value::list(m.data[i * m.cols..(i + 1) * m.cols].to_vec()))
                .collect(),
        ),
        "copy" => Value::matrix_layout(m, value.mutable, dimensions, layout),
        "as_mutable" => {
            let layout = if value.sparse {
                layout.mapped(&m, false)
            } else {
                crate::matrix_data::EntryLayout::new(&m)
            };
            Value::matrix_layout_class(m, true, dimensions, layout, value.sparse)
        }
        "as_immutable" => {
            let layout = if value.sparse {
                layout.mapped(&m, false)
            } else {
                layout
            };
            Value::matrix_layout_class(m, false, dimensions, layout, value.sparse)
        }
        "as_explicit" => Value::Matrix(value.clone()),
        "transpose" | "T" => Value::matrix_layout_class(
            m.transpose(),
            value.mutable,
            dimensions.map(|[rows, cols]| [cols, rows]),
            layout.transpose(),
            value.sparse,
        ),
        "conjugate" | "C" => {
            let result = c.matrix_conjugate_checked(&m)?;
            let mapped = layout.mapped(&result, true);
            Value::matrix_layout_class(result, value.mutable, dimensions, mapped, value.sparse)
        }
        "adjoint" | "H" => {
            let result = if value.sparse {
                c.matrix_adjoint_sparse_checked(&m)?
            } else {
                c.matrix_adjoint_checked(&m)?
            };
            let mapped = layout.transpose().mapped(&result, false);
            let dimensions = if value.sparse {
                // Sparse applyfunc reconstructs through the public constructor,
                // after applying the scalar map. It normalizes integer shapes
                // and rejects builtin bool dimensions even for empty results.
                for dimension in [&dims[1], &dims[0]] {
                    if matches!(dimension, Value::Bool(_)) {
                        return Err(Error::InvalidArgument(format!(
                            "{} is not an integer",
                            crate::objects::indexing::repr(dimension)?
                        )));
                    }
                }
                None
            } else {
                dimensions.map(|[rows, cols]| [cols, rows])
            };
            Value::matrix_layout_class(result, value.mutable, dimensions, mapped, value.sparse)
        }
        "trace" => Value::Expr(c.matrix_trace(&m)?),
        "rank" => size(c.matrix_rank(&m)?)?,
        "reshape" => {
            let rows = crate::objects::indexing::integer(&args[0])?;
            let cols = crate::objects::indexing::integer(&args[1])?;
            if &rows * &cols != m.data.len().into() {
                return Err(Error::InvalidArgument(format!(
                    "Invalid reshape parameters {rows} {cols}"
                )));
            }
            let rows = usize::try_from(rows)
                .map_err(|_| Error::InvalidArgument("unsupported matrix dimension".into()))?;
            let cols = usize::try_from(cols)
                .map_err(|_| Error::InvalidArgument("unsupported matrix dimension".into()))?;
            let result = m.reshape(rows, cols)?;
            let mapped = layout.reshaped(&m, &result, matches!(&args[1], Value::Expr(_)));
            Value::matrix_layout_class(
                result,
                value.mutable,
                Some([args[0].clone(), args[1].clone()]),
                mapped,
                value.sparse,
            )
        }
        "row_join" => wrap(m.row_join(other.as_ref().unwrap())?),
        "col_join" => wrap(m.col_join(other.as_ref().unwrap())?),
        "row_insert" => wrap(m.row_insert(integer(&args[0])?, other.as_ref().unwrap())?),
        "col_insert" => wrap(m.col_insert(integer(&args[0])?, other.as_ref().unwrap())?),
        _ => unreachable!("validated native matrix descriptor"),
    })
}

pub(in crate::objects) fn comparison(
    c: &Context,
    receiver: &Value,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    use bela_matrices::expressions::MatClass;
    use bela_matrices::expressions::class;
    if !matches!(name, "__eq__" | "__ne__") {
        return Ok(None);
    }
    let explicit = |value: &Value| -> Result<Option<(crate::matrix_data::Matrix, bool)>> {
        Ok(match value {
            Value::Matrix(m) => Some((m.snapshot()?, m.mutable)),
            Value::Expr(e)
                if matches!(
                    class(e),
                    Some(MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix)
                ) =>
            {
                Some((immutable::to_matrix(e)?, false))
            }
            _ => None,
        })
    };
    let Some((left, mutable)) = explicit(receiver)? else {
        return Ok(None);
    };
    let other = if name == "__ne__" && mutable {
        crate::objects::mapping::comparison_args(name, args, kw)?;
        &args[0]
    } else {
        // Immutable matrices inherit Basic.__ne__, while mutable matrices use
        // object's positional-only inequality wrapper around RepMatrix.__eq__.
        let display = if name == "__eq__" {
            "RepMatrix.__eq__"
        } else {
            "Basic.__ne__"
        };
        let bound = bind_method(c, display, &[p("other", D::Required)], args, kw)?;
        return Ok(Some(match explicit(&bound[0])? {
            Some((right, _)) => Value::Bool(if name == "__eq__" {
                left == right
            } else {
                left != right
            }),
            None if name == "__ne__" => Value::Bool(true),
            None => Value::NotImplemented,
        }));
    };
    Ok(Some(match explicit(other)? {
        Some((right, _)) => Value::Bool(left != right),
        None => Value::NotImplemented,
    }))
}
