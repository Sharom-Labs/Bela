//! Runtime invocation/keyword codec for shared sampled-query composition.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

#[pyclass(frozen, module = "sympy_bela._sympy_bela.stats")]
struct QueryCallbacks {
    condition: Py<PyAny>,
    kwargs: Py<PyDict>,
}

#[pymethods]
impl QueryCallbacks {
    // Backend calls retain the original keyword dictionary and condition,
    // including non-string-key errors, subclass objects and callback identity.
    fn _call<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        args: &Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let mut values: Vec<_> = args.iter().collect();
        values.push(self.condition.bind(py).clone());
        py.import("sympy_bela.stats")?
            .getattr(name)?
            .call(PyTuple::new(py, values)?, Some(self.kwargs.bind(py)))
    }

    fn _keyword<'py>(&self, py: Python<'py>, key: &str) -> PyResult<(bool, Py<PyAny>)> {
        Ok(match self.kwargs.bind(py).get_item(key)? {
            Some(value) => (true, value.unbind()),
            None => (false, py.None()),
        })
    }
}

#[pyfunction]
pub(super) fn sampled_query<'py>(
    py: Python<'py>,
    name: &str,
    args: &Bound<'py, PyTuple>,
    condition: &Bound<'py, PyAny>,
    kwargs: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyAny>> {
    let services = Bound::new(
        py,
        QueryCallbacks {
            condition: condition.clone().unbind(),
            kwargs: kwargs.clone().unbind(),
        },
    )?;
    let values = PyTuple::new(
        py,
        [
            name.into_pyobject(py)?.into_any(),
            args.clone().into_any(),
            services.into_any(),
        ],
    )?;
    crate::native::call(py, "_st1_sampled_query", &values, None).map(|value| value.into_bound(py))
}
