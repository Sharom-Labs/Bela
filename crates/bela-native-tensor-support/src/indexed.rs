//! Tensor indexing over retained array snapshots (extracted from runtime indexing).
use crate::{Ctx, Result, Value};
use bela_core::Error;
use bela_native_base::indexed::axis_index;

pub fn item(c: &Ctx<'_>, value: &Value, index: &Value) -> Result<Value> {
    let array = crate::array_of(c, value)?;
    item_snapshot(c, &array, index)
}

/// The descriptor protocol already owns this borrow; do not retain it per cell.
pub fn item_snapshot(
    c: &Ctx<'_>,
    array: &crate::arrays::ArrayValue,
    index: &Value,
) -> Result<Value> {
    let keys = match index {
        Value::Tuple(keys) => keys.clone(),
        other => vec![other.clone()],
    };
    let shape = &array.snapshot.array.shape;
    if keys.len() > shape.len() {
        return Err(
            Error::InvalidArgument("Dimension of index greater than rank of array".into()).into(),
        );
    }
    let mut offset = 0;
    for (key, &dimension) in keys.iter().zip(shape) {
        offset = offset * dimension + axis_index(c, key, dimension, true)?;
    }
    let remaining = &shape[keys.len()..];
    if remaining.is_empty() {
        return Ok(array.cell(offset, false));
    }
    let len = bela_tensor::array::size(remaining).map_err(Error::InvalidArgument)?;
    let mut raw = std::collections::BTreeMap::new();
    let mut cells = Vec::new();
    for i in 0..len {
        let value = array.cell(offset * len + i, false);
        match c.host.basic_expr(&value)? {
            Some(node) => cells.push(c.core.import(&node)?),
            None => {
                raw.insert(i, value);
                cells.push(c.core.zero());
            }
        }
    }
    let indices = array.snapshot.class.sparse().then(|| (0..len).collect());
    let mut result = crate::arrays::ArrayValue::from_cells(
        remaining.to_vec(),
        cells,
        indices,
        array.snapshot.class,
        false,
    )?;
    result.raw = raw;
    Ok(crate::value(std::sync::Arc::new(result)))
}
