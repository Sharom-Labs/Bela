use crate::objects::array_methods::*;
#[allow(unused_imports)]
use crate::prelude::*;

pub(super) fn set(
    c: &Context,
    receiver: &crate::objects::ArrayValue,
    key: &Value,
    rhs: &Value,
) -> Result<Value> {
    // Both sides may contain retained handles to this same receiver.
    let key = key.frozen()?;
    let rhs = rhs.frozen()?;
    let mut state = receiver.lock()?;
    if state.valueless {
        return Err(value("Index not valid with an empty array"));
    }
    let keys = match &key {
        Value::Tuple(v) | Value::List(v) => v.as_slice(),
        _ => std::slice::from_ref(&key),
    };
    if !keys.iter().any(|v| matches!(v, Value::Slice(_)))
        && matches!(rhs, Value::List(_) | Value::Tuple(_))
    {
        return Err(if matches!(state.array.storage, Storage::Sparse(_)) {
            Error::Sympify(format!("SympifyError: {}", indexing::repr(&rhs)?))
        } else {
            Error::NotImplemented(String::new())
        });
    }
    if state.array.shape.len() > 1 && !matches!(&key, Value::Tuple(_)) {
        return Err(value("Only a tuple index is accepted"));
    }
    let mut axes = Vec::new();
    for (j, key) in keys.iter().enumerate() {
        if let Value::Slice(bounds) = key {
            let n = *state
                .array
                .shape
                .get(j)
                .ok_or_else(|| value("Wrong number of array axes"))?;
            axes.push(Axis::Slice(indexing::slice_range(bounds, n)?));
        } else {
            axes.push(Axis::Integer(
                indexing::integer(key)?
                    .to_isize()
                    .ok_or_else(|| value("index out of range"))?,
            ));
        }
    }
    let (shape, indices) = ar::selection(&state.array.shape, &axes).map_err(|message| {
        if message == "index out of range" {
            value(format!(
                "Index {} out of border",
                indexing::repr(&key).unwrap_or_default()
            ))
        } else {
            value(message)
        }
    })?;
    let source = crate::objects::to_expr(c, &rhs)?.ok_or_else(|| {
        Error::Unsupported("nullable array assignment needs native value storage".into())
    })?;
    let source = if shape.is_empty() {
        Array {
            shape: vec![],
            storage: Storage::Dense(vec![source]),
        }
    } else {
        native::scan(&source)?
    };
    let raw_source = if shape.is_empty() {
        None
    } else if let Value::Array(a) = &rhs {
        a.parts()?.raw
    } else {
        fn flatten(value: &Value, cells: &mut Vec<Value>) {
            match value {
                Value::List(v) | Value::Tuple(v) => {
                    for v in v {
                        flatten(v, cells);
                    }
                }
                _ => cells.push(value.clone()),
            }
        }
        let mut cells = vec![];
        flatten(&rhs, &mut cells);
        Some(cells)
    };
    if let Some(error) = crate::take_pending_error() {
        return Err(error);
    }
    for (position, i) in indices.into_iter().enumerate() {
        let coord = ar::coordinates(position, &shape);
        if coord.len() != source.shape.len() || coord.iter().zip(&source.shape).any(|(i, n)| i >= n)
        {
            let diagnostic = Value::List(
                coord
                    .into_iter()
                    .map(|i| Value::integer(i.into()))
                    .collect(),
            );
            return Err(value(format!(
                "Index {} out of border",
                indexing::repr(&diagnostic)?
            )));
        }
        let offset = ar::offset(&coord, &source.shape);
        let e = match &source.storage {
            Storage::Dense(data) => data[offset].clone(),
            Storage::Sparse(data) => data.get(&offset).cloned().unwrap_or_else(|| c.zero()),
        };
        state.raw_sparse.remove(&i);
        if let Some(raw) = &mut state.raw {
            raw[i] = raw_source
                .as_ref()
                .and_then(|values| values.get(offset))
                .cloned()
                .unwrap_or_else(|| Value::Expr(e.clone()));
        }
        match &mut state.array.storage {
            Storage::Dense(data) => data[i] = e,
            Storage::Sparse(data) => {
                if e == c.zero() {
                    data.remove(&i);
                } else {
                    data.insert(i, e);
                }
            }
        }
    }
    Ok(Value::None)
}
