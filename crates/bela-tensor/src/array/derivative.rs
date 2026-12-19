//! Explicit-array gradient kernel. The boundary supplies scalar protocol
//! callbacks, not array arithmetic or axis/storage decisions.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Array, Storage, size};
use crate::{Context, Expr, error::Error};
use std::collections::BTreeMap;

fn entries(array: &Array) -> Box<dyn Iterator<Item = (usize, &Expr)> + '_> {
    match &array.storage {
        Storage::Dense(values) => Box::new(values.iter().enumerate()),
        Storage::Sparse(values) => Box::new(values.iter().map(|(&i, value)| (i, value))),
    }
}

/// Differentiate every expression entry by every variable entry, prepending
/// the variable axes. Sparse implicit variable zeros are invalid; implicit
/// expression zeros need not be visited. Scalar protocol errors propagate.
pub fn derive_by_array<V, D, E>(
    ctx: &Context,
    expression: &Array,
    variables: &Array,
    array_variables: bool,
    mut valid_variable: V,
    mut diff: D,
) -> std::result::Result<Array, E>
where
    E: From<Error>,
    V: FnMut(&Expr) -> std::result::Result<bool, E>,
    D: FnMut(&Expr, &Expr) -> std::result::Result<Expr, E>,
{
    let invalid = || Error::InvalidArgument("cannot derive by this array".into());
    let nvars = size(&variables.shape).map_err(Error::InvalidArgument)?;
    if array_variables
        && matches!(&variables.storage, Storage::Sparse(values) if nvars > values.len())
    {
        return Err(invalid().into());
    }
    let n = size(&expression.shape).map_err(Error::InvalidArgument)?;
    let mut shape = variables.shape.clone();
    shape.extend(&expression.shape);
    let total = size(&shape).map_err(Error::InvalidArgument)?;
    let zero = ctx.zero();
    let mut result = BTreeMap::new();
    for (i, variable) in entries(variables) {
        if array_variables && !valid_variable(variable)? {
            return Err(invalid().into());
        }
        for (j, value) in entries(expression) {
            let derivative = diff(value, variable)?;
            if derivative != zero {
                result.insert(i * n + j, derivative);
            }
        }
    }
    let storage = match expression.storage {
        Storage::Sparse(_) => Storage::Sparse(result),
        Storage::Dense(_) => Storage::Dense(
            (0..total)
                .map(|i| result.remove(&i).unwrap_or_else(|| zero.clone()))
                .collect(),
        ),
    };
    Ok(Array { shape, storage })
}

/// Sparse array gradients evaluate one whole-array derivative per variable.
/// The caller owns constructor/runtime dispatch; axis and offset composition
/// stay here. Unlike scalar entry mapping, this preserves probe/callback order.
pub fn sparse_blocks<E: From<Error>>(
    expression_shape: &[usize],
    variables: &Array,
    mut derivative: impl FnMut(&Expr) -> std::result::Result<Array, E>,
) -> std::result::Result<Array, E> {
    let n = size(expression_shape).map_err(Error::InvalidArgument)?;
    let mut shape = variables.shape.clone();
    shape.extend(expression_shape);
    size(&shape).map_err(Error::InvalidArgument)?;
    let mut values = BTreeMap::new();
    for (i, variable) in entries(variables) {
        let block = derivative(variable)?;
        if let Storage::Sparse(block) = block.storage {
            for (j, value) in block {
                values.insert(i * n + j, value);
            }
        } else {
            return Err(Error::Type("expected a sparse derivative block".into()).into());
        }
    }
    Ok(Array {
        shape,
        storage: Storage::Sparse(values),
    })
}

#[cfg(test)]
#[path = "derivative/tests.rs"]
mod tests;
