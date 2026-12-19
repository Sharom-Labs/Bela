use crate::objects::array_methods::*;
#[allow(unused_imports)]
use crate::prelude::*;

pub(in crate::objects) fn mutable_method(
    c: &Context,
    receiver: &std::sync::Arc<crate::objects::ArrayValue>,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    if name == "__setitem__" {
        let display = if matches!(receiver.snapshot()?.storage, Storage::Sparse(_)) {
            "MutableSparseNDimArray.__setitem__"
        } else {
            "MutableDenseNDimArray.__setitem__"
        };
        let bound = bind_method(
            c,
            display,
            &[p("index", D::Required), p("value", D::Required)],
            args,
            kw,
        )?;
        return set(c, receiver, &bound[0], &bound[1]);
    }
    let state = receiver.parts()?;
    if matches!(name, "__eq__" | "__ne__") {
        return equality(
            c,
            &state.array,
            state.valueless,
            Some(&state),
            name,
            args,
            kw,
        );
    }
    if state
        .raw
        .iter()
        .flatten()
        .chain(state.raw_sparse.values())
        .any(|v| matches!(v, Value::None))
        && !matches!(
            name,
            "shape" | "__len__" | "rank" | "__getitem__" | "tolist" | "as_mutable" | "reshape"
        )
    {
        return Err(Error::Unsupported(
            "this array operation needs nullable-cell support".into(),
        ));
    }
    if matches!(
        name,
        "shape" | "__len__" | "rank" | "as_mutable" | "as_immutable" | "free_symbols"
    ) {
        let display = match name {
            "shape" => "MutableNDimArray.shape",
            "__len__" => "NDimArray.__len__",
            "rank" => "NDimArray.rank",
            "as_mutable" => "MutableNDimArray.as_mutable",
            "as_immutable" => "MutableNDimArray.as_immutable",
            _ => "MutableNDimArray.free_symbols",
        };
        bind_method(c, display, &[], args, kw)?;
        return Ok(match name {
            "shape" => state.shape_value.clone().unwrap_or_else(|| {
                Value::Tuple(
                    state
                        .array
                        .shape
                        .iter()
                        .map(|&n| Value::integer(n.into()))
                        .collect(),
                )
            }),
            "__len__" => Value::integer(if state.valueless {
                0.into()
            } else {
                ar::size(&state.array.shape).map_err(value)?.into()
            }),
            "rank" => Value::integer(state.array.shape.len().into()),
            "as_mutable" => Value::Array(receiver.clone()),
            "as_immutable" => {
                if state.valueless {
                    return Err(value("arrays without shape need one scalar value"));
                }
                Value::Expr(native::pack_stored(c, state.array)?)
            }
            _ => Value::Set(
                native::entries(&state.array)
                    .iter()
                    .flat_map(|(_, e)| c.free_symbols(e))
                    .collect::<std::collections::HashSet<_>>()
                    .into_iter()
                    .map(Value::expression)
                    .collect(),
            ),
        });
    }
    if name == "tolist" && !state.raw_sparse.is_empty() {
        bind_method(c, "NDimArray.tolist", &[], args, kw)?;
        let cells = native::dense(c, &state.array)?
            .into_iter()
            .enumerate()
            .map(|(i, e)| state.raw_sparse.get(&i).cloned().unwrap_or(Value::Expr(e)))
            .collect::<Vec<_>>();
        fn nest(cells: &[Value], shape: &[usize], offset: &mut usize) -> Value {
            if shape.is_empty() {
                let cell = cells[*offset].clone();
                *offset += 1;
                cell
            } else {
                Value::List(
                    (0..shape[0])
                        .map(|_| nest(cells, &shape[1..], offset))
                        .collect(),
                )
            }
        }
        return Ok(nest(&cells, &state.array.shape, &mut 0));
    }
    if name == "tolist"
        && let Some(cells) = &state.raw
    {
        bind_method(c, "NDimArray.tolist", &[], args, kw)?;
        fn nest(cells: &[Value], shape: &[usize], offset: &mut usize) -> Value {
            if shape.is_empty() {
                let value = cells[*offset].clone();
                *offset += 1;
                value
            } else {
                Value::List(
                    (0..shape[0])
                        .map(|_| nest(cells, &shape[1..], offset))
                        .collect(),
                )
            }
        }
        return Ok(nest(cells, &state.array.shape, &mut 0));
    }
    if state.valueless && matches!(name, "__mul__" | "__rmul__" | "__truediv__") {
        let display = match name {
            "__mul__" => "NDimArray.__mul__",
            "__rmul__" => "NDimArray.__rmul__",
            _ => "NDimArray.__truediv__",
        };
        let bound = bind_method(c, display, &[p("other", D::Required)], args, kw)?;
        if crate::objects::iteration::iterable_instance(&bound[0]) {
            return Err(value(if name == "__truediv__" {
                "scalar expected"
            } else {
                "scalar expected, use tensorproduct(...) for tensorial product"
            }));
        }
        if matches!(state.array.storage, Storage::Sparse(_))
            && matches!(bound[0], Value::None)
            && name != "__truediv__"
        {
            return Err(Error::Attribute(
                "'NoneType' object has no attribute 'is_zero'".into(),
            ));
        }
        // No cells are operated on, but sympification still precedes result
        // construction. None is a valid sympify result for this empty path.
        crate::objects::to_expr(c, &bound[0])?;
        return Ok(Value::array_state(state));
    }
    if state.valueless {
        return Err(if name == "tolist" {
            Error::Index("tuple index out of range".into())
        } else {
            value("Index not valid with an empty array")
        });
    }
    if name == "applyfunc" {
        return Ok(Value::array_state(apply_callback(
            c,
            &state.array,
            state.raw.as_deref(),
            Some(&state.raw_sparse),
            true,
            args,
            kw,
        )?));
    }
    if name == "adjoint" && state.array.shape.len() != 2 {
        return Err(value("array rank not 2"));
    }
    if matches!(name, "conjugate" | "adjoint") {
        let class = if matches!(state.array.storage, Storage::Sparse(_)) {
            "MutableSparseNDimArray"
        } else {
            "MutableDenseNDimArray"
        };
        return Err(Error::Attribute(format!(
            "'{class}' object has no attribute 'func'"
        )));
    }
    let first_raw = state
        .raw
        .as_ref()
        .and_then(|cells| cells.first())
        .or_else(|| {
            if name == "__truediv__" {
                state.raw_sparse.first_key_value().map(|(_, cell)| cell)
            } else {
                None
            }
        });
    if matches!(name, "__mul__" | "__rmul__" | "__truediv__")
        && let Some(first) = first_raw
    {
        let display = match name {
            "__mul__" => "NDimArray.__mul__",
            "__rmul__" => "NDimArray.__rmul__",
            _ => "NDimArray.__truediv__",
        };
        let bound = bind_method(c, display, &[p("other", D::Required)], args, kw)?;
        if matches!(bound[0], Value::None) {
            if matches!(first, Value::Expr(e) if matches!(e.node(), crate::Node::Special(s) if s.is_boolean()))
            {
                return Err(Error::Type(
                    "BooleanAtom not allowed in this context.".into(),
                ));
            }
            let class = first.type_name()?;
            let (left, right) = if name == "__rmul__" {
                ("NoneType", class.as_str())
            } else {
                (class.as_str(), "NoneType")
            };
            return Err(Error::Type(format!(
                "unsupported operand type(s) for {}: '{left}' and '{right}'",
                if name == "__truediv__" { "/" } else { "*" }
            )));
        }
    }
    let mut snapshot_array = state.array.clone();
    if name == "__neg__"
        && let Storage::Sparse(entries) = &mut snapshot_array.storage
    {
        for (&i, cell) in &state.raw_sparse {
            if let Value::Bool(b) = cell {
                entries.insert(i, c.int(i64::from(*b)));
            }
        }
    }
    let snapshot = native::pack_stored(c, snapshot_array)?;
    if let Some(output) = method_kind(c, &snapshot, name, args, kw, Some(&state))? {
        if matches!(
            name,
            "__getitem__"
                | "reshape"
                | "transpose"
                | "__neg__"
                | "__add__"
                | "__sub__"
                | "__mul__"
                | "__rmul__"
                | "__truediv__"
        ) && let Value::Expr(e) = &output
            && native::is_array(e)
        {
            let mut array = native::read(e)?;
            let raw = if let Some(cells) = &state.raw {
                match name {
                    "reshape" => Some(cells.clone()),
                    "transpose" => {
                        let mut out = cells.clone();
                        for (i, cell) in cells.iter().enumerate() {
                            let coord = ar::coordinates(i, &state.array.shape);
                            out[ar::offset(&[coord[1], coord[0]], &array.shape)] = cell.clone();
                        }
                        Some(out)
                    }
                    "__add__" | "__sub__" => {
                        let display = if name == "__add__" {
                            "NDimArray.__add__"
                        } else {
                            "NDimArray.__sub__"
                        };
                        let bound = bind_method(c, display, &[p("other", D::Required)], args, kw)?;
                        let right_state = if let Value::Array(rhs) = &bound[0] {
                            Some(rhs.parts()?)
                        } else {
                            None
                        };
                        let right_array = match &bound[0] {
                            Value::Expr(e) if native::is_array(e) => Some(native::read(e)?),
                            _ => right_state.as_ref().map(|state| state.array.clone()),
                        };
                        Some(
                            native::dense(c, &array)?
                                .into_iter()
                                .enumerate()
                                .map(|(i, e)| {
                                    let implicit_zero = Value::Int(0);
                                    let right = if right_array.as_ref().is_some_and(|array| matches!(&array.storage, Storage::Sparse(v) if !v.contains_key(&i))) {
                                        Some(&implicit_zero)
                                    } else {
                                        right_state.as_ref().and_then(|state| {
                                            state.raw.as_ref().and_then(|cells| cells.get(i))
                                                .or_else(|| state.raw_sparse.get(&i))
                                        })
                                    };
                                    if let Some(right) = right
                                        && let Some(value) =
                                            crate::objects::builtin_float::primitive_arithmetic(
                                                name, &cells[i], right,
                                            )?
                                    {
                                        return Ok(value);
                                    }
                                    Ok(
                                        if matches!(
                                            cells[i],
                                            Value::Bool(_) | Value::Int(_) | Value::BigInt(_)
                                        ) && right.is_some_and(|v| {
                                            matches!(
                                                v,
                                                Value::Bool(_) | Value::Int(_) | Value::BigInt(_)
                                            )
                                        }) {
                                            e.as_number().and_then(|n| n.as_integer()).map_or_else(
                                                || Value::Expr(e.clone()),
                                                |n| Value::integer(n.to_big()),
                                            )
                                        } else {
                                            Value::Expr(e)
                                        },
                                    )
                                })
                                .collect::<Result<_>>()?,
                        )
                    }
                    "__neg__" => Some(
                        native::dense(c, &array)?
                            .iter()
                            .zip(cells)
                            .map(|(e, raw)| {
                                if let Value::Complex(n) = raw {
                                    Value::Complex(-n)
                                } else if let Value::Float(n) = raw {
                                    Value::Float(-n)
                                } else if matches!(raw, Value::Int(_) | Value::BigInt(_)) {
                                    e.as_number().and_then(|n| n.as_integer()).map_or_else(
                                        || Value::Expr(e.clone()),
                                        |n| Value::integer(n.to_big()),
                                    )
                                } else {
                                    Value::Expr(e.clone())
                                }
                            })
                            .collect(),
                    ),
                    "__getitem__" => {
                        let bound = bind_method(
                            c,
                            if matches!(state.array.storage, Storage::Sparse(_)) {
                                "SparseNDimArray.__getitem__"
                            } else {
                                "DenseNDimArray.__getitem__"
                            },
                            &[p("index", D::Required)],
                            args,
                            kw,
                        )?;
                        raw_indices(&state.array, &bound[0])?
                            .map(|indices| indices.into_iter().map(|i| cells[i].clone()).collect())
                    }
                    _ => None,
                }
            } else {
                None
            };
            if let Some(cells) = &raw
                && let Storage::Dense(entries) = &mut array.storage
            {
                for (entry, cell) in entries.iter_mut().zip(cells) {
                    if let Value::Float(n) = cell {
                        *entry = c.float(*n);
                    } else if let Value::Complex(n) = cell {
                        *entry = crate::objects::builtin_complex::expression(c, *n)?;
                    }
                }
            }
            // Sparse slices are rebuilt from a list: builtin zeros are filtered
            // before sympification, unlike explicit dict storage and reshape.
            if name == "__getitem__"
                && !state.raw_sparse.is_empty()
                && let Storage::Sparse(entries) = &mut array.storage
            {
                let bound = bind_method(
                    c,
                    "SparseNDimArray.__getitem__",
                    &[p("index", D::Required)],
                    args,
                    kw,
                )?;
                if let Some(indices) = raw_indices(&state.array, &bound[0])? {
                    for (j, i) in indices.into_iter().enumerate() {
                        let zero = state.raw_sparse.get(&i).is_some_and(primitive_zero);
                        if zero {
                            entries.remove(&j);
                        }
                    }
                }
            }
            let raw_sparse = if name == "reshape" {
                state.raw_sparse.clone()
            } else if name == "transpose" {
                state
                    .raw_sparse
                    .iter()
                    .map(|(&i, cell)| {
                        let coord = ar::coordinates(i, &state.array.shape);
                        (
                            ar::offset(&[coord[1], coord[0]], &array.shape),
                            cell.clone(),
                        )
                    })
                    .collect()
            } else if name == "__neg__" {
                state
                    .raw_sparse
                    .iter()
                    .map(|(&i, raw)| {
                        let e = match &array.storage {
                            Storage::Sparse(values) => {
                                values.get(&i).cloned().unwrap_or_else(|| c.zero())
                            }
                            Storage::Dense(values) => values[i].clone(),
                        };
                        let value = if let Value::Bool(b) = raw {
                            Value::Int(-i64::from(*b))
                        } else if let Value::Complex(n) = raw {
                            Value::Complex(-n)
                        } else if let Value::Float(n) = raw {
                            Value::Float(-n)
                        } else if matches!(raw, Value::Int(_) | Value::BigInt(_)) {
                            e.as_number().and_then(|n| n.as_integer()).map_or_else(
                                || Value::Expr(e.clone()),
                                |n| Value::integer(n.to_big()),
                            )
                        } else {
                            Value::Expr(e)
                        };
                        (i, value)
                    })
                    .collect()
            } else {
                Default::default()
            };
            if let Storage::Sparse(entries) = &mut array.storage {
                for (&i, cell) in &raw_sparse {
                    let projection = crate::objects::to_expr(c, cell)?;
                    if let Some(projection) = projection {
                        entries.insert(i, projection);
                    }
                }
            }
            return Ok(Value::array_state(crate::objects::values::ArrayState {
                array,
                valueless: false,
                raw_sparse,
                raw,
                shape_value: None,
            }));
        }
        if name == "__getitem__" && !state.raw_sparse.is_empty() {
            let bound = bind_method(
                c,
                "SparseNDimArray.__getitem__",
                &[p("index", D::Required)],
                args,
                kw,
            )?;
            if let Some(indices) = raw_indices(&state.array, &bound[0])?
                && indices.len() == 1
                && let Some(value) = state.raw_sparse.get(&indices[0])
            {
                return Ok(value.clone());
            }
        }
        if name == "__getitem__"
            && let Some(cells) = &state.raw
        {
            let bound = bind_method(
                c,
                "DenseNDimArray.__getitem__",
                &[p("index", D::Required)],
                args,
                kw,
            )?;
            if let Some(indices) = raw_indices(&state.array, &bound[0])?
                && indices.len() == 1
            {
                return Ok(cells[indices[0]].clone());
            }
        }
        return Ok(output);
    }
    Err(Error::Unsupported(
        "mutable array descriptor needs a native protocol adapter".into(),
    ))
}
