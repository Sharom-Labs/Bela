//! Configuration context shell; configuration policy is in shared native ops.
use pyo3::prelude::*;
use pyo3::types::PyDict;
// `setup(key, value=None)`: set an item, or reset it to its default.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__polys__polyconfig__setup!()]
#[pyfunction]
#[pyo3(signature = (key, value=None))]
fn setup(py: Python<'_>, key: &str, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
    crate::polys::polyoptions::invoke(
        py,
        &bela_native::ops::slim_po1::slim_po1_configuration::SETUP,
        vec![
            bela_native::Value::str(key),
            value
                .map(crate::native::convert::retained_value)
                .unwrap_or(bela_native::Value::None),
        ],
    )?;
    Ok(())
}

// `query(key)`: the item's value, or `None`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__polys__polyconfig__query!()]
#[pyfunction]
fn query<'py>(py: Python<'py>, key: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
    let v = crate::polys::polyoptions::invoke(
        py,
        &bela_native::ops::slim_po1::slim_po1_configuration::QUERY,
        vec![bela_native::Value::str(key)],
    )?;
    Ok(if v.is_none() { None } else { Some(v) })
}

// `configure()`: every item from `SYMPY_<KEY>` or its default.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__polys__polyconfig__configure!()]
#[pyfunction]
fn configure(py: Python<'_>) -> PyResult<()> {
    crate::polys::polyoptions::invoke(
        py,
        &bela_native::ops::slim_po1::slim_po1_configuration::CONFIGURE,
        vec![],
    )?;
    Ok(())
}

/// The context of `using(**kwargs)` (`sympy_bela.polys.polyconfig.using`):
/// it sets the items, reset on exit.
#[pyclass(name = "_Using", module = "sympy_bela._sympy_bela.polys.polyconfig")]
struct Using {
    items: Py<PyDict>,
    previous: Option<Py<PyAny>>,
}

#[pymethods]
impl Using {
    #[new]
    #[pyo3(signature = (**kwargs))]
    fn new(py: Python<'_>, kwargs: Option<Bound<'_, PyDict>>) -> Self {
        Using {
            items: kwargs.unwrap_or_else(|| PyDict::new(py)).unbind(),
            previous: None,
        }
    }

    fn __enter__(&mut self, py: Python<'_>) -> PyResult<()> {
        let previous = crate::polys::polyoptions::invoke(
            py,
            &bela_native::ops::slim_po1::slim_po1_configuration::ENTER,
            vec![crate::native::convert::retained_value(
                self.items.bind(py).as_any(),
            )],
        )?;
        self.previous = Some(previous.unbind());
        Ok(())
    }

    fn __exit__(
        &mut self,
        py: Python<'_>,
        _t: &Bound<'_, PyAny>,
        _v: &Bound<'_, PyAny>,
        _tb: &Bound<'_, PyAny>,
    ) -> PyResult<bool> {
        if let Some(previous) = self.previous.take() {
            crate::polys::polyoptions::invoke(
                py,
                &bela_native::ops::slim_po1::slim_po1_configuration::EXIT,
                vec![crate::native::convert::retained_value(previous.bind(py))],
            )?;
        }
        Ok(false)
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(setup, m)?)?;
    m.add_function(wrap_pyfunction!(query, m)?)?;
    m.add_function(wrap_pyfunction!(configure, m)?)?;
    m.add_class::<Using>()?;
    Ok(())
}
