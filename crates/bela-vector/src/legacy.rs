//! Mathematical projections used by the legacy vector views and the shared
//! table. Runtime object handling belongs to the native kernels.
use crate::prelude::*;
use bela_core::{Compound, Context, Expr, Result};
use bela_matrix::prelude::DmContext as _;

pub fn projections(c: &Context, expression: &Expr) -> Result<[Expr; 3]> {
    if crate::is_zero_of(expression) {
        Ok([c.zero(), c.zero(), c.zero()])
    } else {
        c.projections(expression)
    }
}
pub fn base(c: &Context, expression: &Expr) -> Expr {
    c.base_and_measure(expression)
        .map_or_else(|| expression.clone(), |b| b.0)
}
pub fn measure(c: &Context, expression: &Expr) -> Expr {
    c.base_and_measure(expression)
        .map_or_else(|| c.one(), |b| b.1)
}
pub fn component_system(c: &Context, expression: &Expr) -> Result<Option<Expr>> {
    Ok(c.components(expression)?.first().map(|(basis, _)| {
        if crate::class(basis) == Some(Compound::BaseDyadic) {
            basis.args()[0].args()[1].clone()
        } else {
            basis.args()[1].clone()
        }
    }))
}

pub fn inverse_parent_rotation(
    c: &Context,
    system: &Expr,
) -> Result<bela_core::matrix_data::Matrix> {
    let matrix = c
        .matrix_inv(&c.parent_rotation(system))
        .map_err(|error| bela_core::Error::InvalidArgument(error.to_string()))?;
    let data = matrix
        .data
        .iter()
        .map(|value| c.simplify(value, Default::default()))
        .collect::<Result<Vec<_>>>()?;
    Ok(bela_core::matrix_data::Matrix::new(
        matrix.rows,
        matrix.cols,
        data,
    ))
}
