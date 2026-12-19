//! `TensorHead` and `WildTensorHead`, and the tensors made by calling
//! them.
#[allow(unused_imports)]
use crate::prelude::*;

use super::symmetry::{no_symmetry, rank};
use super::{T, class, head_comm, manager, raw, value_error};
use crate::error::Result;
use crate::expr::{Context, Expr};

/// `TensorHead(name, index_types, symmetry, comm)`.
pub fn head(
    ctx: &Context,
    name: &Expr,
    index_types: Vec<Expr>,
    symmetry: Option<Expr>,
    comm: &Expr,
) -> Result<Expr> {
    let sym = match symmetry {
        None => no_symmetry(ctx, index_types.len() as i64)?,
        Some(s) => {
            if rank(&s)? != index_types.len() as i64 {
                return Err(value_error("AssertionError"));
            }
            s
        }
    };
    Ok(raw(
        ctx,
        T::TensorHead,
        vec![name.clone(), ctx.tuple(&index_types)?, sym, comm.clone()],
    ))
}

/// `WildTensorHead(name, index_types, symmetry, comm, unordered_indices)`.
pub fn wild_head(
    ctx: &Context,
    name: &Expr,
    index_types: Vec<Expr>,
    symmetry: Option<Expr>,
    comm: &Expr,
    unordered: bool,
) -> Result<Expr> {
    let none = no_symmetry(ctx, index_types.len() as i64)?;
    let sym = match symmetry {
        None => none.clone(),
        Some(s) => {
            if rank(&s)? != index_types.len() as i64 {
                return Err(value_error("AssertionError"));
            }
            s
        }
    };
    if sym != none {
        return Err(crate::error::Error::NotImplemented(
            "Wild matching based on symmetry is not implemented.".into(),
        ));
    }
    Ok(raw(
        ctx,
        T::WildTensorHead,
        vec![
            name.clone(),
            ctx.tuple(&index_types)?,
            sym,
            comm.clone(),
            ctx.boolean(unordered),
        ],
    ))
}

/// `head.rank`.
pub fn head_rank(h: &Expr) -> usize {
    h.args()[1].args().len()
}

/// `head.commutes_with(other)`: 0, 1 or `None`.
pub fn commutes_with(a: &Expr, b: &Expr) -> Option<i64> {
    manager::get_comm(head_comm(a), head_comm(b))
}

/// `head(*indices)`: `Tensor(head, indices).doit()` (a `WildTensor` for a
/// wild head).
pub fn call(h: &Expr, indices: Vec<Expr>) -> Result<Expr> {
    let ctx = h.context();
    match class(h) {
        Some(T::WildTensorHead) => {
            let t = super::wild::wild_tensor(&ctx, h, indices)?;
            super::expr::doit(&t, true)
        }
        _ => {
            let t = super::tensor::tensor(&ctx, h, indices)?;
            super::expr::doit(&t, true)
        }
    }
}
