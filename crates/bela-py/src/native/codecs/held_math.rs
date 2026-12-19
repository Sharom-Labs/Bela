//! Only transports native holds. Construction and evaluation use shared Ops;
//! arithmetic uses the same payload protocol as other native hosts.
use pyo3::{prelude::*, types::PyType};
use bela_native::payload::{self, Attempt, BinaryOp, OperandSide, UnaryOp};
use bela_native::{Ctx, NativeHost, Value, ops::held_math::HELD_EXPRESSION};

use super::PyCodec;
use crate::native::convert::{to_py, to_value};

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: HELD_EXPRESSION.descriptor(),
    encode: |host, _, value| Ok(Py::new(host.python(), HeldExpression(value))?.into_any()),
};

#[pyclass(frozen, module = "sympy_bela")]
pub(in crate::native) struct HeldExpression(pub(in crate::native) Value);

/// Explicit Expression(held) projects the stored syntax, not its value.
pub(crate) fn syntax(value: &Bound<'_, PyAny>) -> Option<bela_core::Expr> {
    let held = value.cast_exact::<HeldExpression>().ok()?;
    Some(HELD_EXPRESSION.get(&held.get().0)?.syntax.clone())
}

pub(in crate::native) fn class(py: Python<'_>) -> Bound<'_, PyType> {
    py.get_type::<HeldExpression>()
}

impl HeldExpression {
    fn binary<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        op: BinaryOp,
        side: OperandSide,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = other.py();
        let ctx = Ctx::new(crate::ctx(), &NativeHost);
        let other = if let Some((re, im)) = crate::native::convert::bare_complex(other) {
            use bela_native::bind::floats::{bare_complex_error, exact_complex};
            let expr = if other.is_instance_of::<pyo3::types::PyComplex>() {
                exact_complex(ctx.core, re, im)
            } else {
                Err(bare_complex_error(re, im))
            };
            Value::Expr(expr.map_err(crate::err)?)
        } else if let Some(x) = crate::native::convert::bare_float(other) {
            Value::Float(x)
        } else {
            to_value(other)?
        };
        attempt(py, payload::binary(&ctx, &self.0, &other, op, side))
    }
}

fn attempt(
    py: Python<'_>,
    result: Option<bela_native::Result<Attempt<Value>>>,
) -> PyResult<Bound<'_, PyAny>> {
    let value = match result
        .transpose()
        .map_err(|e| crate::native::error(py, e))?
    {
        Some(Attempt::Handled(value)) => value,
        _ => Value::NotImplemented,
    };
    to_py(py, value, None)
}

#[pymethods]
impl HeldExpression {
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.0.py_str().map_err(|e| crate::native::error(py, e))
    }

    fn __bool__(&self, py: Python<'_>) -> PyResult<bool> {
        Ctx::new(crate::ctx(), &NativeHost)
            .truthy(&self.0)
            .map_err(|e| crate::native::error(py, e))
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
        let ctx = Ctx::new(crate::ctx(), &NativeHost);
        attempt(py, payload::unary(&ctx, &self.0, UnaryOp::Neg))
    }

    fn __pos__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let ctx = Ctx::new(crate::ctx(), &NativeHost);
        attempt(py, payload::unary(&ctx, &self.0, UnaryOp::Pos))
    }
}
