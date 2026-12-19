//! LRA Python views: all state and operations live in the shared kernels.
use pyo3::prelude::*;
use bela_native::Value;
use bela_native::ops::slim_sv1_lra as kernel;

fn output(py: Python<'_>, value: Value) -> PyResult<Bound<'_, PyAny>> {
    crate::native::convert::to_py(py, value, None)
}

#[pyclass(name = "LraSolver", module = "sympy_bela._sympy_bela")]
pub(crate) struct PyLra {
    pub(crate) state: kernel::State,
}
impl PyLra {
    fn invoke<'py>(
        &self,
        py: Python<'py>,
        method: &str,
        index: i64,
    ) -> PyResult<Bound<'py, PyAny>> {
        output(
            py,
            crate::native::with_ctx(py, |_| kernel::access(&self.state, method, index))?,
        )
    }
}
#[pymethods]
impl PyLra {
    fn assert_lit<'py>(&self, py: Python<'py>, lit: i64) -> PyResult<Bound<'py, PyAny>> {
        self.invoke(py, "assert_lit", lit)
    }
    fn check<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.invoke(py, "check", 0)
    }
    fn reset_bounds<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.invoke(py, "reset_bounds", 0)
    }
    fn matrix<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.invoke(py, "matrix", 0)
    }
    fn boundaries<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.invoke(py, "boundaries", 0)
    }
    fn nonslack<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.invoke(py, "nonslack", 0)
    }
    fn slack_names<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.invoke(py, "slack_names", 0)
    }
    fn slack_sums<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.invoke(py, "slack_sums", 0)
    }
    fn state<'py>(&self, py: Python<'py>, i: usize) -> PyResult<Bound<'py, PyAny>> {
        output(py, kernel::column(&self.state, i))
    }
}

/// Only convert values and wrap the returned engine handle in its Python view.
#[pyfunction]
fn _lra_from_encoded<'py>(
    py: Python<'py>,
    encoding: Vec<(Bound<'py, PyAny>, i64)>,
) -> PyResult<(Option<Py<PyLra>>, Bound<'py, PyAny>, Bound<'py, PyAny>)> {
    let encoding = Value::List(
        encoding
            .into_iter()
            .map(|(e, i)| {
                Ok(Value::Tuple(vec![
                    Value::Expr(crate::require(&e)?),
                    Value::int(i),
                ]))
            })
            .collect::<PyResult<Vec<_>>>()?,
    );
    let (state, conflicts, error) =
        crate::native::with_ctx(py, |c| kernel::from_encoded(c, &encoding))?;
    let view = state
        .map(|state| Py::new(py, PyLra { state }))
        .transpose()?;
    Ok((view, output(py, conflicts)?, output(py, error)?))
}

#[pyfunction]
fn _lra_pivot<'py>(
    py: Python<'py>,
    rows: Vec<Vec<Bound<'py, PyAny>>>,
    i: usize,
    j: usize,
) -> PyResult<Bound<'py, PyAny>> {
    let rows = Value::List(
        rows.into_iter()
            .map(|row| {
                Value::List(
                    row.iter()
                        .map(crate::native::convert::retained_value)
                        .collect(),
                )
            })
            .collect(),
    );
    output(
        py,
        crate::native::with_ctx(py, |c| kernel::pivot(c, &rows, i, j))?,
    )
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyLra>()?;
    m.add_function(wrap_pyfunction!(_lra_from_encoded, m)?)?;
    m.add_function(wrap_pyfunction!(_lra_pivot, m)?)?;
    Ok(())
}
