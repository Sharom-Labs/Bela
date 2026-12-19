use crate::objects::array_methods::*;
#[allow(unused_imports)]
use crate::prelude::*;

pub(in crate::objects) fn construct(
    c: &Context,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    use crate::objects::values::ArrayState;
    if matches!(
        name,
        "MutableDenseNDimArray"
            | "MutableSparseNDimArray"
            | "ImmutableDenseNDimArray"
            | "ImmutableSparseNDimArray"
    ) && args.len() <= 2
        && (args.is_empty() || !kw.iter().any(|(k, _)| k == "iterable"))
        && !(args.get(1).is_some() && kw.iter().any(|(k, _)| k == "shape"))
    {
        let data = args
            .first()
            .or_else(|| kw.iter().find(|(k, _)| k == "iterable").map(|(_, v)| v));
        let shape = args
            .get(1)
            .or_else(|| kw.iter().find(|(k, _)| k == "shape").map(|(_, v)| v));
        fn recursive_string(value: &Value) -> bool {
            match value {
                Value::Str(s) => !s.is_empty(),
                Value::List(v) | Value::Tuple(v) => v.iter().any(recursive_string),
                _ => false,
            }
        }
        if shape.is_none_or(|v| matches!(v, Value::None)) && data.is_some_and(recursive_string) {
            return Err(Error::Recursion("maximum recursion depth exceeded".into()));
        }
    }
    if name == "ImmutableSparseNDimArray"
        && matches!(args.first(), Some(Value::List(_) | Value::Tuple(_)))
    {
        let mut args = args.to_vec();
        args[0] = sparse_list_data(&args[0]);
        let (args, keywords) = crate::objects::expression_arguments(c, &args, kw)?;
        let keywords = keywords
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect::<Vec<_>>();
        return crate::call(c, name, &args, &keywords).map(|v| v.map(Value::expression));
    }
    if name == "ImmutableSparseNDimArray"
        && (matches!(args.first(), Some(Value::Dict(_)))
            || kw
                .iter()
                .any(|(k, v)| k == "iterable" && matches!(v, Value::Dict(_))))
    {
        let keywords = kw
            .iter()
            .filter(|(k, _)| matches!(k.as_str(), "iterable" | "shape"))
            .cloned()
            .collect::<Vec<_>>();
        let bound = bind_method(
            c,
            "ImmutableSparseNDimArray.__new__",
            &[p("iterable", D::None), p("shape", D::None)],
            args,
            &keywords,
        )?;
        let Value::Dict(pairs) = &bound[0] else {
            unreachable!("dictionary input checked before binding")
        };
        let shape = crate::objects::to_expr(c, &bound[1])?;
        let expression = if let Some(shape) = shape {
            let pairs = pairs
                .iter()
                .map(|(k, v)| {
                    Ok((
                        crate::objects::to_expr(c, k)?.ok_or_else(|| {
                            Error::Unsupported("nullable sparse dictionary key".into())
                        })?,
                        crate::objects::to_expr(c, v)?.ok_or_else(|| {
                            Error::Unsupported("nullable sparse dictionary value".into())
                        })?,
                    ))
                })
                .collect::<Result<Vec<_>>>()?;
            let dict = native::dict(c, pairs.clone())?;
            let mut array = native::read(&native::construct(c, &dict, Some(&shape), true)?)?;
            for (key, value) in pairs {
                let i = native::dictionary_index(&key, &array.shape)?;
                if let Storage::Sparse(entries) = &mut array.storage {
                    entries.insert(i, value);
                }
            }
            native::pack_stored(c, array)?
        } else {
            // Without an explicit shape, SymPy treats a mapping as an iterable
            // of keys, rather than a sparse index/value dictionary.
            let keys = Value::List(pairs.iter().map(|(k, _)| k.clone()).collect());
            let data = crate::objects::to_expr(c, &keys)?
                .ok_or_else(|| Error::Unsupported("nullable array keys".into()))?;
            native::construct(c, &data, None, true)?
        };
        if let Some((key, _)) = kw
            .iter()
            .find(|(k, _)| !matches!(k.as_str(), "iterable" | "shape"))
        {
            return Err(Error::Type(format!(
                "Basic.__new__() got an unexpected keyword argument '{key}'"
            )));
        }
        return Ok(Some(Value::Expr(expression)));
    }
    let display = match name {
        "MutableDenseNDimArray" => "MutableDenseNDimArray.__new__",
        "MutableSparseNDimArray" => "MutableSparseNDimArray.__new__",
        _ => return Ok(None),
    };
    // These SymPy constructors explicitly accept and ignore extra **kwargs.
    let keywords = kw
        .iter()
        .filter(|(key, _)| matches!(key.as_str(), "iterable" | "shape"))
        .cloned()
        .collect::<Vec<_>>();
    let args = bind_method(
        c,
        display,
        &[p("iterable", D::None), p("shape", D::None)],
        args,
        &keywords,
    )?;
    let sparse = name.contains("Sparse");
    if matches!(&args[0], Value::None) && matches!(&args[1], Value::None) {
        return Ok(Some(Value::array_state(ArrayState {
            array: Array {
                shape: vec![],
                storage: if sparse {
                    Storage::Sparse(Default::default())
                } else {
                    Storage::Dense(vec![])
                },
            },
            valueless: true,
            raw_sparse: Default::default(),
            raw: None,
            shape_value: None,
        })));
    }
    if sparse
        && matches!(args[1], Value::None)
        && let Value::Array(source) = &args[0]
    {
        let state = source.parts()?;
        if matches!(state.array.storage, Storage::Sparse(_)) {
            // The no-shape sparse-copy path copies the dictionary, not its
            // flattened/sympified iteration. It is independent, not an alias.
            return Ok(Some(Value::array_state(state)));
        }
    }
    let dict = if sparse {
        if let Value::Dict(pairs) = &args[0] {
            Some(pairs)
        } else {
            None
        }
    } else {
        None
    };
    fn nullable_storage(value: &Value) -> Value {
        match value {
            Value::None => Value::Int(0),
            Value::List(v) => Value::List(v.iter().map(nullable_storage).collect()),
            Value::Tuple(v) => Value::Tuple(v.iter().map(nullable_storage).collect()),
            _ => value.clone(),
        }
    }
    fn has_none(value: &Value) -> bool {
        match value {
            Value::None => true,
            Value::List(v) | Value::Tuple(v) => v.iter().any(has_none),
            _ => false,
        }
    }
    if sparse && matches!(args[0], Value::List(_) | Value::Tuple(_)) && has_none(&args[0]) {
        return Err(Error::Sympify("SympifyError: None".into()));
    }
    let normalized = if sparse {
        sparse_list_data(&args[0])
    } else if matches!(args[0], Value::List(_) | Value::Tuple(_)) {
        nullable_storage(&args[0])
    } else {
        args[0].clone()
    };
    let data = if let Some(pairs) = dict {
        native::dict(
            c,
            pairs
                .iter()
                .map(|(key, value)| {
                    let key = crate::objects::to_expr(c, key)?.ok_or_else(|| {
                        Error::Unsupported("nullable sparse dictionary key".into())
                    })?;
                    let value = crate::objects::to_expr(c, value)?.ok_or_else(|| {
                        Error::Unsupported("nullable sparse dictionary value".into())
                    })?;
                    Ok((key, value))
                })
                .collect::<Result<_>>()?,
        )?
    } else {
        crate::objects::to_expr(c, &normalized)?.ok_or_else(|| {
            Error::Unsupported("array data None needs a native value adapter".into())
        })?
    };
    let shape = crate::objects::to_expr(c, &args[1])?;
    let expression = native::construct(c, &data, shape.as_ref(), sparse)?;
    fn flatten(value: &Value, out: &mut Vec<Value>) {
        match value {
            Value::List(v) | Value::Tuple(v) => {
                for v in v {
                    flatten(v, out);
                }
            }
            _ => out.push(value.clone()),
        }
    }
    let raw = if sparse {
        None
    } else if let Value::Array(a) = &args[0] {
        let source = a.parts()?;
        if source.array.shape.len() == 1
            && matches!(source.array.storage, Storage::Sparse(_))
            && !matches!(args[1], Value::None)
        {
            Some(
                native::dense(c, &source.array)?
                    .into_iter()
                    .enumerate()
                    .map(|(i, e)| source.raw_sparse.get(&i).cloned().unwrap_or(Value::Expr(e)))
                    .collect(),
            )
        } else {
            source.raw
        }
    } else if matches!(
        &args[0],
        Value::List(_) | Value::Tuple(_) | Value::Int(_) | Value::BigInt(_) | Value::Bool(_)
    ) {
        let mut cells = vec![];
        flatten(&args[0], &mut cells);
        Some(cells)
    } else {
        None
    };
    let mut array = native::read(&expression)?;
    let mut raw_sparse = std::collections::BTreeMap::new();
    if !sparse && let Value::Array(source) = &args[0] {
        let source = source.parts()?;
        if source.array.shape.len() > 1
            && matches!(source.array.storage, Storage::Sparse(_))
            && let Storage::Dense(entries) = &mut array.storage
        {
            // Sparse row iteration rebuilds rows from lists before flattening.
            for (&i, cell) in &source.raw_sparse {
                if primitive_zero(cell) {
                    entries[i] = c.zero();
                }
            }
        }
    }
    if sparse && let Value::Array(source) = &args[0] {
        let source = source.parts()?;
        if let Storage::Sparse(entries) = &mut array.storage {
            if let Some(raw) = &source.raw {
                for (i, cell) in raw.iter().enumerate() {
                    if primitive_zero(cell) {
                        entries.remove(&i);
                    }
                }
            }
            for (&i, cell) in &source.raw_sparse {
                if primitive_zero(cell) {
                    entries.remove(&i);
                }
            }
        }
    }
    if let Some(pairs) = dict {
        for (key, value) in pairs {
            let key = crate::objects::to_expr(c, key)?.expect("dictionary key validated above");
            let i = native::dictionary_index(&key, &array.shape)?;
            raw_sparse.insert(i, value.clone());
            if let Storage::Sparse(entries) = &mut array.storage {
                // Dict construction keeps explicit zeros, unlike list construction.
                entries.insert(
                    i,
                    crate::objects::to_expr(c, value)?.expect("dictionary value validated above"),
                );
            }
        }
    }
    Ok(Some(Value::array_state(ArrayState {
        array,
        valueless: false,
        raw_sparse,
        raw,
        shape_value: None,
    })))
}
