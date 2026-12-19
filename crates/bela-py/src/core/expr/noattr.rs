//! `_NoAttr`, an attribute SymPy's class doesn't have (`hasattr` is
//! False, as in SymPy), hiding the one the native base defines; and
//! `Expr.as_ordered_terms`'s arguments.

use std::sync::OnceLock;

use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use pyo3::types::PyType;

#[pyclass(frozen, module = "sympy_bela.core.expr", name = "_NoAttr")]
struct NoAttr {
    name: OnceLock<String>,
}

#[pymethods]
impl NoAttr {
    #[new]
    fn new() -> Self {
        NoAttr {
            name: OnceLock::new(),
        }
    }

    fn __set_name__(&self, _owner: &Bound<'_, PyAny>, name: String) {
        let _ = self.name.set(name);
    }

    fn __get__(
        &self,
        obj: Option<&Bound<'_, PyAny>>,
        owner: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let cls = match (obj, owner) {
            (Some(o), _) => o.get_type().name()?.to_string(),
            (None, Some(c)) => c.cast::<PyType>()?.name()?.to_string(),
            (None, None) => String::new(),
        };
        Err(PyAttributeError::new_err(format!(
            "'{cls}' object has no attribute '{}'",
            self.name.get().map_or("", String::as_str)
        )))
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<NoAttr>()?;
    Ok(())
}
