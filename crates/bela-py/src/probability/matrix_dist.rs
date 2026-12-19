//! Matrix-distribution input marshaling and Python dimension types.
use bela_stats::prelude::DistContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

use super::{StatsClass, done};
use crate::{Out, ctx, require};
use pyo3::prelude::*;
use pyo3::types::{PyInt, PyList, PyTuple};

/// Marshal only the input types accepted by the source pdf methods;
/// sympifying arbitrary non-matrices first changes their exceptions.
#[pyfunction]
pub(super) fn matrix_dist_pdf(d: &Bound<'_, PyAny>, x: &Bound<'_, PyAny>) -> PyResult<Out> {
    let py = x.py();
    let x = if x.is_instance_of::<PyList>() {
        py.import("sympy_bela.matrices.immutable")?
            .getattr("ImmutableMatrix")?
            .call1((x,))?
    } else {
        x.clone()
    };
    let base = py
        .import("sympy_bela.matrices.matrixbase")?
        .getattr("MatrixBase")?;
    let symbol = py
        .import("sympy_bela.matrices.expressions.matexpr")?
        .getattr("MatrixSymbol")?;
    if !x.is_instance(&base)? && !x.is_instance(&symbol)? {
        return Err(pyo3::exceptions::PyValueError::new_err(format!(
            "{} should be an isinstance of Matrix or MatrixSymbol",
            x.str()?
        )));
    }
    done(ctx().dist_pdf(&require(d)?, &require(&x)?)).map(Out)
}

#[pyfunction]
pub(super) fn matrix_dist_dimension<'py>(d: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let expr = require(d)?;
    let (n, m) = done(ctx().matrix_dist_dimension(&expr))?;
    let index = match bela_stats::class_of(&expr) {
        Some(StatsClass::MatrixGammaDistribution) => 2,
        Some(StatsClass::MatrixNormalDistribution) => 0,
        _ => 1,
    };
    if bela_matrices::expressions::is_explicit(&expr.args()[index]) {
        let int = d.py().get_type::<PyInt>();
        return PyTuple::new(d.py(), [int.call1((Out(n),))?, int.call1((Out(m),))?]);
    }
    PyTuple::new(d.py(), [Out(n), Out(m)])
}
