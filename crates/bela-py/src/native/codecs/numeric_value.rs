//! Transport for certified numbers (`numeric()` and `find_root` results).
//! The engine value does the ball arithmetic, comparisons and display; this
//! class only forwards Python's operators to it.
use pyo3::exceptions::{PyAttributeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::PyList;
use bela_native::ops::numeric::{NUMERIC_VALUE, NUMERIC_VALUE_ATTRIBUTES};
use bela_native::payload::{self, Attempt, BinaryOp, CompareOp, OperandSide, UnaryOp};
use bela_native::{Ctx, Value};

use super::PyCodec;
use crate::native::PyHost;
use crate::native::convert::{to_native_view, to_value};

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: NUMERIC_VALUE.descriptor(),
    encode: |host, _, value| Ok(Py::new(host.python(), NumericValue(value))?.into_any()),
};

/// A number whose printed significant digits are all certified: `enclosure`
/// is an exact interval that contains it, and arithmetic keeps it certified.
#[pyclass(frozen, module = "sympy_bela")]
struct NumericValue(Value);

fn operand(other: &Bound<'_, PyAny>) -> PyResult<Value> {
    match other.cast::<NumericValue>() {
        Ok(v) => Ok(v.get().0.clone()),
        Err(_) => to_value(other),
    }
}

fn attempt<'py>(
    py: Python<'py>,
    result: Option<bela_native::Result<Attempt<Value>>>,
) -> PyResult<Bound<'py, PyAny>> {
    match result
        .transpose()
        .map_err(|e| crate::native::error(py, e))?
    {
        Some(Attempt::Handled(value)) => to_native_view(py, value),
        _ => Ok(py.NotImplemented().into_bound(py)),
    }
}

impl NumericValue {
    fn binary<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        op: BinaryOp,
        side: OperandSide,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = other.py();
        let other = operand(other)?;
        let host = PyHost::new(py);
        let ctx = Ctx::new(crate::ctx(), &host);
        attempt(py, payload::binary(&ctx, &self.0, &other, op, side))
    }

    fn unary<'py>(&self, py: Python<'py>, op: UnaryOp) -> PyResult<Bound<'py, PyAny>> {
        let host = PyHost::new(py);
        let ctx = Ctx::new(crate::ctx(), &host);
        attempt(py, payload::unary(&ctx, &self.0, op))
    }

    fn method<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let host = PyHost::new(py);
        let ctx = Ctx::new(crate::ctx(), &host);
        attempt(
            py,
            payload::call_method(&ctx, &self.0, name, vec![], vec![]),
        )
    }
}

#[pymethods]
impl NumericValue {
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.0.py_str().map_err(|e| crate::native::error(py, e))
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        self.__repr__(py)
    }

    fn __getattr__<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let host = PyHost::new(py);
        let ctx = Ctx::new(crate::ctx(), &host);
        match payload::get_attr(&ctx, &self.0, name) {
            Some(Ok(Attempt::Handled(value))) => to_native_view(py, value),
            Some(Err(e)) => Err(crate::native::error(py, e)),
            _ => Err(PyAttributeError::new_err(format!(
                "'NumericValue' object has no attribute '{name}'"
            ))),
        }
    }

    fn __dir__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyList>> {
        // The class's own names plus the engine value's attributes.
        let names = slf.get_type().as_any().dir()?;
        for name in NUMERIC_VALUE_ATTRIBUTES {
            names.append(*name)?;
        }
        names.sort()?;
        Ok(names)
    }

    fn __float__(&self, py: Python<'_>) -> PyResult<f64> {
        self.method(py, "__float__")?.extract()
    }

    fn __bool__(&self, py: Python<'_>) -> PyResult<bool> {
        let host = PyHost::new(py);
        let ctx = Ctx::new(crate::ctx(), &host);
        match payload::truth(&ctx, &self.0) {
            Some(result) => result.map_err(|e| crate::native::error(py, e)),
            None => Ok(true),
        }
    }

    fn __hash__(&self) -> PyResult<isize> {
        Err(PyTypeError::new_err("unhashable type: 'NumericValue'"))
    }

    fn __richcmp__<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        op: pyo3::pyclass::CompareOp,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = other.py();
        let op = match op {
            pyo3::pyclass::CompareOp::Lt => CompareOp::Lt,
            pyo3::pyclass::CompareOp::Le => CompareOp::Le,
            pyo3::pyclass::CompareOp::Gt => CompareOp::Gt,
            pyo3::pyclass::CompareOp::Ge => CompareOp::Ge,
            pyo3::pyclass::CompareOp::Eq => CompareOp::Eq,
            pyo3::pyclass::CompareOp::Ne => CompareOp::Ne,
        };
        let other = operand(other)?;
        let host = PyHost::new(py);
        let ctx = Ctx::new(crate::ctx(), &host);
        attempt(py, payload::compare(&ctx, &self.0, &other, op))
    }

    fn __add__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(other, BinaryOp::Add, OperandSide::Left)
    }
    fn __radd__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(other, BinaryOp::Add, OperandSide::Right)
    }
    fn __sub__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(other, BinaryOp::Sub, OperandSide::Left)
    }
    fn __rsub__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(other, BinaryOp::Sub, OperandSide::Right)
    }
    fn __mul__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(other, BinaryOp::Mul, OperandSide::Left)
    }
    fn __rmul__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(other, BinaryOp::Mul, OperandSide::Right)
    }
    fn __truediv__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(other, BinaryOp::TrueDiv, OperandSide::Left)
    }
    fn __rtruediv__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.binary(other, BinaryOp::TrueDiv, OperandSide::Right)
    }
    fn __pow__<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        modulo: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if modulo.is_some_and(|m| !m.is_none()) {
            return Ok(other.py().NotImplemented().into_bound(other.py()));
        }
        self.binary(other, BinaryOp::Pow, OperandSide::Left)
    }
    fn __rpow__<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        modulo: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if modulo.is_some_and(|m| !m.is_none()) {
            return Ok(other.py().NotImplemented().into_bound(other.py()));
        }
        self.binary(other, BinaryOp::Pow, OperandSide::Right)
    }
    fn __neg__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.unary(py, UnaryOp::Neg)
    }
    fn __pos__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.unary(py, UnaryOp::Pos)
    }
    fn __abs__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.unary(py, UnaryOp::Abs)
    }
}
