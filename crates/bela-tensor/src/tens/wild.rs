//! `WildTensor`: a wild tensor, made by calling a `WildTensorHead`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{T, class, index_type, raw};
use crate::error::Result;
use crate::expr::{Context, Expr};

/// `WildTensor(head, indices)`: a plain `Tensor` for a `TensorHead`, the
/// matched expression for a `_WildTensExpr` (as `subs` puts it back).
pub fn wild_tensor(ctx: &Context, head: &Expr, indices: Vec<Expr>) -> Result<Expr> {
    match class(head) {
        Some(T::TensorHead) => super::tensor::tensor(ctx, head, indices),
        Some(T::WildTensExpr) => super::matching::wild_expr_call(head, &indices),
        _ => {
            let indices = super::tensor::parse_indices(head, indices)?;
            let types: Vec<Expr> = indices.iter().map(|i| index_type(i).clone()).collect();
            let comm = ctx.int(super::head_comm(head) as i64);
            let unordered = super::truth(&head.args()[4]);
            let h = super::head::wild_head(ctx, &head.args()[0], types, None, &comm, unordered)?;
            super::structure::IndexStructure::from_indices(&indices)?;
            Ok(raw(ctx, T::WildTensor, vec![h, ctx.tuple(&indices)?]))
        }
    }
}
