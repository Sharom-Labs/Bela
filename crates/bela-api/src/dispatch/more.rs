//! Expression-only dispatch for explicit matrices.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::matrix_data::Matrix;
use crate::{integer_value, is_tuple, items};
use bela_core::matrix_node as immutable;

/// Dispatch an explicit matrix operation; None for another name.
pub(crate) fn dispatch(c: &Context, name: &str, args: &[Expr]) -> Result<Option<Expr>> {
    Ok(Some(match name {
        "Matrix" => matrix(c, args)?,
        _ => return Ok(None),
    }))
}

/// An explicit matrix argument.
pub(crate) fn to_matrix(e: &Expr) -> Result<Matrix> {
    if bela_matrices::expressions::class(e).is_none() {
        return Err(Error::Type(format!("expected a Matrix, not {e}")));
    }
    immutable::to_matrix(e)
}

/// `Matrix(rows)` (a `Tuple` of row `Tuple`s, or of entries for a
/// column), `Matrix(r, c, entries)`, or `Matrix()`.
pub(crate) fn matrix(c: &Context, args: &[Expr]) -> Result<Expr> {
    match args {
        [] => immutable::new(c, 0, 0, vec![]),
        [m] if bela_matrices::expressions::class(m).is_some() => {
            Ok(immutable::from_matrix(c, &immutable::to_matrix(m)?))
        }
        [rows] if is_tuple(rows) => {
            let rows = items(rows);
            if rows.is_empty() {
                return immutable::new(c, 0, 0, vec![]);
            }
            if rows.iter().all(is_tuple) {
                let cols = items(&rows[0]).len();
                if rows.iter().any(|r| items(r).len() != cols) {
                    return Err(Error::InvalidArgument("mismatched dimensions".into()));
                }
                let data = rows.iter().flat_map(items).collect::<Vec<_>>();
                return immutable::new(c, rows.len(), cols, data);
            }
            if rows.iter().any(is_tuple) {
                return Err(Error::InvalidArgument("mismatched dimensions".into()));
            }
            immutable::new(c, rows.len(), 1, rows)
        }
        [r, k, entries] if is_tuple(entries) => {
            let dim = |e: &Expr| {
                integer_value(e)
                    .and_then(|v| usize::try_from(v).ok())
                    .ok_or_else(|| Error::InvalidArgument(format!("bad matrix dimension {e}")))
            };
            immutable::new(c, dim(r)?, dim(k)?, items(entries))
        }
        _ => Err(Error::Unsupported("these Matrix arguments".into())),
    }
}
