use crate::objects::array_methods::*;
#[allow(unused_imports)]
use crate::prelude::*;

pub(super) fn get(c: &Context, e: &Expr, a: &Array, key: &Value) -> Result<Value> {
    let keys = match key {
        Value::Tuple(v) | Value::List(v) => v.as_slice(),
        _ => std::slice::from_ref(key),
    };
    if keys.iter().any(
        |v| matches!(v,Value::Expr(e) if Context::is_expr_node(e) && !crate::assume::is_number(e)),
    ) {
        let mut args = vec![e.clone()];
        for (axis, key) in keys.iter().enumerate() {
            if let Ok(i) = indexing::integer(key) {
                if let Some(&n) = a.shape.get(axis)
                    && (i < num_bigint::BigInt::from(0) || i >= n.into())
                {
                    return Err(value("index out of range"));
                }
            }
            args.push(crate::objects::to_expr(c, key)?.ok_or_else(|| {
                Error::Unsupported("nullable symbolic array indices need a native adapter".into())
            })?);
        }
        return Ok(Value::Expr(crate::indexed::construct(
            c,
            crate::indexed::Kind::Indexed,
            args,
            vec![],
        )?));
    }
    if keys.len() > a.shape.len() {
        return Err(value("Dimension of index greater than rank of array"));
    }
    let mut axes = Vec::new();
    for (axis, key) in keys.iter().enumerate() {
        let n = *a
            .shape
            .get(axis)
            .ok_or_else(|| value("Wrong number of array axes"))?;
        if let Value::Slice(bounds) = key {
            axes.push(Axis::Slice(indexing::slice_range(bounds, n)?));
        } else {
            let index = indexing::integer(key)?;
            let index = index
                .to_isize()
                .ok_or_else(|| value("index out of range"))?;
            axes.push(Axis::Integer(index));
        }
    }
    if matches!(key, Value::Tuple(_))
        && !keys.iter().any(|v| matches!(v, Value::Slice(_)))
        && a.shape.contains(&0)
    {
        return Err(value("Index not valid with an empty array"));
    }
    let (shape, indices) = ar::selection(&a.shape, &axes).map_err(|message| {
        if message == "index out of range" {
            let values = a
                .shape
                .iter()
                .enumerate()
                .map(|(j, _)| {
                    Value::Int(match axes.get(j) {
                        Some(Axis::Integer(i)) => *i as i64,
                        Some(Axis::Slice(v)) => v.first().copied().unwrap_or(0) as i64,
                        None => 0,
                    })
                })
                .collect();
            value(format!(
                "Index {} out of border",
                indexing::repr(&Value::Tuple(values)).unwrap_or_default()
            ))
        } else {
            value(message)
        }
    })?;
    let entry = |i: usize| match &a.storage {
        Storage::Dense(data) => data[i].clone(),
        Storage::Sparse(data) => data.get(&i).cloned().unwrap_or_else(|| c.zero()),
    };
    if shape.is_empty() {
        return Ok(Value::expression(entry(indices[0])));
    }
    let entries = indices.into_iter().map(entry).collect::<Vec<_>>();
    // Slicing preserves the receiver class, including sparse storage.
    let storage = if matches!(a.storage, Storage::Sparse(_)) {
        Storage::Sparse(
            entries
                .into_iter()
                .enumerate()
                .filter(|(_, v)| !v.is_zero())
                .collect(),
        )
    } else {
        Storage::Dense(entries)
    };
    pack(c, Array { shape, storage })
}
pub(super) fn raw_indices(a: &Array, key: &Value) -> Result<Option<Vec<usize>>> {
    let keys = match key {
        Value::Tuple(v) | Value::List(v) => v.as_slice(),
        _ => std::slice::from_ref(key),
    };
    let mut axes = vec![];
    for (j, key) in keys.iter().enumerate() {
        if let Value::Slice(bounds) = key {
            let n = *a
                .shape
                .get(j)
                .ok_or_else(|| value("Wrong number of array axes"))?;
            axes.push(Axis::Slice(indexing::slice_range(bounds, n)?));
        } else if let Ok(i) = indexing::integer(key) {
            axes.push(Axis::Integer(
                i.to_isize().ok_or_else(|| value("index out of range"))?,
            ));
        } else {
            return Ok(None);
        }
    }
    Ok(Some(ar::selection(&a.shape, &axes).map_err(value)?.1))
}
