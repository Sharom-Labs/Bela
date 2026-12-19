//! Differentiation produces a native view from the shared matrix kernel.
use super::{Context, Error, Expr, Result, from_matrix};
use crate::{Matrix, prelude::CalculusContext};

pub fn jacobian(c: &Context, values: Vec<Expr>, variables: Vec<Expr>) -> Result<Expr> {
    bound(values.len(), variables.len())?;
    let f = Matrix::new(values.len(), 1, values);
    let x = Matrix::new(variables.len(), 1, variables);
    from_matrix(c, c.matrix_jacobian(&f, &x)?)
}

fn bound(rows: usize, cols: usize) -> Result<()> {
    if rows.saturating_mul(cols) > super::MAX_ENTRIES {
        return Err(Error::Unsupported(
            "derivative matrix is too large to materialize".into(),
        ));
    }
    Ok(())
}
pub fn hessian(c: &Context, f: &Expr, variables: &[Expr]) -> Result<Expr> {
    bound(variables.len(), variables.len())?;
    from_matrix(c, c.matrix_hessian(f, variables, &[])?)
}
