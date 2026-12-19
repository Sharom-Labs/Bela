//! Concrete array creation/storage validation, independent of the adapter.
pub use super::expr::{dense, entries};
use super::{Array, Storage, size};
use bela_core::{Context, Error, Expr, Result};

pub fn convert_storage(ctx: &Context, a: Array, sparse: bool) -> Result<Array> {
    let storage = if sparse {
        Storage::Sparse(
            entries(&a)
                .into_iter()
                .filter(|(_, e)| *e != ctx.integer(0))
                .collect(),
        )
    } else {
        Storage::Dense(dense(ctx, &a)?)
    };
    Ok(Array {
        shape: a.shape,
        storage,
    })
}
pub fn reshape_input(mut a: Array, shape: Vec<usize>) -> Result<Array> {
    if size(&shape).map_err(Error::InvalidArgument)?
        != size(&a.shape).map_err(Error::InvalidArgument)?
    {
        return Err(Error::InvalidArgument(
            "Wrong number of elements for the given shape".into(),
        ));
    }
    a.shape = shape;
    Ok(a)
}
pub fn inferred(values: Vec<Expr>, shape: Vec<usize>, immutable: bool) -> Result<Array> {
    if shape.is_empty() && values.len() != 1 && immutable {
        return Err(Error::InvalidArgument(
            "arrays without shape need one scalar value".into(),
        ));
    }
    if size(&shape).map_err(Error::InvalidArgument)? != values.len() {
        return Err(Error::InvalidArgument(
            "Wrong number of elements for the given shape".into(),
        ));
    }
    Ok(Array {
        shape,
        storage: Storage::Dense(values),
    })
}
