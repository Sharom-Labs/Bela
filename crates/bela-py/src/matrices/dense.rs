//! Binding-only flat matrix and exception codecs.
//! Mathematical/argument policies live in native-matrices/slim_ma1.
use crate::{Out, require};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use bela_core::Expr;
use bela_core::matrix_data::Matrix;

pub(crate) type Flat<'py> = (usize, usize, Vec<Bound<'py, PyAny>>);
pub(crate) type FlatOut = (usize, usize, Vec<Out>);

pub(crate) fn mat(m: &Flat<'_>) -> PyResult<Matrix> {
    let (rows, cols, xs) = m;
    if xs.len() != rows * cols {
        return Err(PyValueError::new_err("matrix data length"));
    }
    let data = xs.iter().map(require).collect::<PyResult<Vec<Expr>>>()?;
    Ok(Matrix::new(*rows, *cols, data))
}
pub(crate) fn out(m: Matrix) -> FlatOut {
    (m.rows, m.cols, m.data.into_iter().map(Out).collect())
}
