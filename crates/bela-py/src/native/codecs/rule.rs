//! Transports rules (`Rule(pattern, replacement, where=...)`). Fields and
//! display are the engine value's (`bela_native::ops::patterns::rule`).
use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use bela_native::ops::patterns::rule::RULE_VALUE;
use bela_native::payload::{self, Attempt};
use bela_native::{Ctx, NativeHost, Value};

use super::PyCodec;
use crate::native::convert::to_native_view;

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: RULE_VALUE.descriptor(),
    encode: |host, _, value| Ok(Py::new(host.python(), Rule(value))?.into_any()),
};

/// A pattern, its replacement and an optional condition. A rule set is a
/// list of rules.
#[pyclass(frozen, module = "sympy_bela")]
pub(in crate::native) struct Rule(pub(in crate::native) Value);

fn ctx() -> Ctx<'static> {
    Ctx::new(crate::ctx(), &NativeHost)
}

impl Rule {
    fn field<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        match payload::get_attr(&ctx(), &self.0, name) {
            Some(Ok(Attempt::Handled(value))) => to_native_view(py, value),
            Some(Err(e)) => Err(crate::native::error(py, e)),
            _ => Err(PyAttributeError::new_err(name.to_owned())),
        }
    }
}

#[pymethods]
impl Rule {
    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        crate::native::convert::visit_value(&self.0, visit)
    }

    #[getter]
    fn pattern<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.field(py, "pattern")
    }

    #[getter]
    fn replacement<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.field(py, "replacement")
    }

    #[getter]
    #[pyo3(name = "where")]
    fn condition<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.field(py, "where")
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let r = bela_native::ops::patterns::rule::RULE_VALUE
            .get(&self.0)
            .expect("a rule");
        let shown = |v: &Value| -> PyResult<String> {
            Ok(match v {
                Value::Expr(_) => v.py_str().map_err(|e| crate::native::error(py, e))?,
                other => to_native_view(py, other.clone())?.repr()?.to_string(),
            })
        };
        let mut text = format!("Rule({}, {}", shown(&r.pattern)?, shown(&r.replacement)?);
        if !matches!(r.condition, Value::None) {
            text.push_str(&format!(", where={}", shown(&r.condition)?));
        }
        text.push(')');
        Ok(text)
    }
}
