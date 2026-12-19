//! Existing retained explicit-matrix indexing, moved from runtime indexed::item.
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};
use bela_core::Error;
use bela_core::matrix_data::Matrix;
use bela_native_base::indexed::axis_index;
use bela_native_base::{Ctx, Result, Value};

pub fn item(c: &Ctx<'_>, matrix: &Matrix, index: &Value) -> Result<Value> {
    let position = if let Value::Tuple(keys) = index {
        if keys.len() != 2 {
            return Err(Error::Index("Invalid index".into()).into());
        }
        axis_index(c, &keys[0], matrix.rows, false)? * matrix.cols
            + axis_index(c, &keys[1], matrix.cols, false)?
    } else {
        axis_index(c, index, matrix.data.len(), false)?
    };
    Ok(Value::Expr(matrix.data[position].clone()))
}

pub fn attribute(
    matrix: &bela_core::matrix_data::Matrix,
    name: &str,
) -> bela_native_base::payload::Attempt<bela_native_base::Value> {
    use bela_native_base::{Value, payload::Attempt};
    Attempt::Handled(match name {
        "rows" => Value::int(matrix.rows as i64),
        "cols" => Value::int(matrix.cols as i64),
        "shape" => Value::Tuple(vec![
            Value::int(matrix.rows as i64),
            Value::int(matrix.cols as i64),
        ]),
        _ => return Attempt::Declined,
    })
}
pub fn retained_item(
    c: &Ctx<'_>,
    value: &Value,
    index: &Value,
) -> Result<bela_native_base::payload::Attempt<Value>> {
    use bela_native_base::payload::Attempt;
    if !super::matrix_support::is_matrix_base(c, value) {
        return Ok(Attempt::Declined);
    }
    (|| -> Result<Value> {
        let matrix = super::matrix_support::matrix_of(c, value)?;
        let positions = |key: &Value, length: usize| -> Result<Vec<usize>> {
            let Value::Slice(slice) = key else {
                return Ok(vec![axis_index(c, key, length, false)?]);
            };
            let (mut start, stop, step) = slice.indices(c, &BigInt::from(length))?;
            let mut indices = Vec::new();
            while if step.is_negative() {
                start > stop
            } else {
                start < stop
            } {
                indices.push(start.to_usize().expect("normalized matrix slice index"));
                start += &step;
            }
            Ok(indices)
        };
        let position = if let Value::Tuple(keys) = index {
            if keys.len() != 2 {
                return Err(Error::Index("Invalid index".into()).into());
            }
            if keys.iter().any(|key| matches!(key, Value::Slice(_))) {
                let rows = positions(&keys[0], matrix.rows)?;
                let cols = positions(&keys[1], matrix.cols)?;
                let class =
                    super::values::matrix_kind(value).unwrap_or(super::MatrixClass::MutableDense);
                return Ok(super::of(matrix.extract(&rows, &cols), class));
            }
            axis_index(c, &keys[0], matrix.rows, false)? * matrix.cols
                + axis_index(c, &keys[1], matrix.cols, false)?
        } else if matches!(index, Value::Slice(_)) {
            return Ok(Value::List(
                positions(index, matrix.data.len())?
                    .into_iter()
                    .map(|position| Value::Expr(matrix.data[position].clone()))
                    .collect(),
            ));
        } else {
            axis_index(c, index, matrix.data.len(), false)?
        };
        return Ok(Value::Expr(matrix.data[position].clone()));
    })()
    .map(Attempt::Handled)
}
