use crate::objects::array_methods::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// Fetch one first-axis item without copying or densifying the source array.
pub(in crate::objects) fn iter_item(
    c: &Context,
    a: &Array,
    raw: Option<&[Value]>,
    raw_sparse: Option<&std::collections::BTreeMap<usize, Value>>,
    index: usize,
) -> Result<Option<Value>> {
    if index >= a.shape.first().copied().unwrap_or(1) {
        return Ok(None);
    }
    let shape = if a.shape.is_empty() {
        vec![]
    } else {
        a.shape[1..].to_vec()
    };
    let span = ar::size(&shape).map_err(value)?;
    let start = index * span;
    if shape.is_empty() {
        return Ok(Some(if let Some(raw) = raw {
            raw[index].clone()
        } else if let Some(value) = raw_sparse.and_then(|values| values.get(&index)) {
            value.clone()
        } else {
            Value::Expr(match &a.storage {
                Storage::Dense(v) => v[index].clone(),
                Storage::Sparse(v) => v.get(&index).cloned().unwrap_or_else(|| c.zero()),
            })
        }));
    }
    let storage = match &a.storage {
        Storage::Dense(v) => Storage::Dense(v[start..start + span].to_vec()),
        Storage::Sparse(v) => Storage::Sparse(
            v.range(start..start + span)
                .map(|(&i, e)| (i - start, e.clone()))
                .collect(),
        ),
    };
    Ok(Some(Value::array_state(
        crate::objects::values::ArrayState {
            array: Array { shape, storage },
            valueless: false,
            raw_sparse: Default::default(),
            raw: raw.map(|values| values[start..start + span].to_vec()),
            shape_value: None,
        },
    )))
}
