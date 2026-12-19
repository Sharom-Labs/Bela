//! Transports expression heads (`e.head`). Application, ordering, equality
//! and display are the engine's (`bela_native::ops::structure`).
use pyo3::prelude::*;
use pyo3::pyclass::CompareOp;
use pyo3::types::PyTuple;
use bela_native::ops::structure::head::{self, HEAD};
use bela_native::{OPS, Value};

use super::PyCodec;

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: HEAD.descriptor(),
    encode: |host, _, value| Ok(Py::new(host.python(), Head(Some(value)))?.into_any()),
};

/// The head of an expression: `e.head(*e.arguments) == e`. Every function
/// object is a head too (`Function` is a subclass): its instances carry
/// no engine head here and answer through their function value.
#[pyclass(frozen, subclass, module = "sympy_bela")]
pub(crate) struct Head(pub(crate) Option<Value>);

impl Head {
    /// The engine value of this head: an engine head, or a function value.
    pub(in crate::native) fn value(slf: &Bound<'_, Self>) -> PyResult<Value> {
        if let Some(v) = &slf.get().0 {
            return Ok(v.clone());
        }
        match slf.cast::<crate::native::functions::NativeFunction>() {
            Ok(f) => f.get().head_value(slf.py()),
            Err(_) => Err(pyo3::exceptions::PyTypeError::new_err(
                "this head has no engine value",
            )),
        }
    }
}

fn run<'py>(py: Python<'py>, name: &str, args: Vec<Value>) -> PyResult<Bound<'py, PyAny>> {
    let op = OPS[crate::native::index_of(name)?];
    let result = crate::native::with_ctx(py, |c| bela_native::bind::run_op(c, op, args, vec![]))?;
    crate::native::convert::to_native_view(py, result)
}

#[pymethods]
impl Head {
    #[pyo3(signature = (*arguments))]
    fn __call__<'py>(
        slf: &Bound<'py, Self>,
        arguments: &Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = arguments.py();
        let mut args = vec![Head::value(slf)?];
        for a in arguments.iter() {
            args.push(crate::native::to_value(&a)?);
        }
        run(py, "native.apply_head", args)
    }

    #[getter]
    fn argument_order<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        run(slf.py(), "native.argument_order", vec![Head::value(slf)?])
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        Head::value(slf)?
            .py_str()
            .map_err(|e| crate::native::error(slf.py(), e))
    }

    fn __hash__(slf: &Bound<'_, Self>) -> PyResult<isize> {
        let value = Head::value(slf)?;
        let template = crate::native::with_ctx(slf.py(), |c| Ok(head::template_of(c, &value)))?;
        Ok(template.map_or(0, |t| head::hash(&t) as isize))
    }

    fn __richcmp__<'py>(
        slf: &Bound<'py, Self>,
        other: &Bound<'py, PyAny>,
        op: CompareOp,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = other.py();
        if !matches!(op, CompareOp::Eq | CompareOp::Ne) {
            return Ok(py.NotImplemented().into_bound(py));
        }
        let other = crate::native::to_value(other)?;
        let this = Head::value(slf)?;
        let (this, that) = crate::native::with_ctx(py, |c| {
            Ok((head::template_of(c, &this), head::template_of(c, &other)))
        })?;
        let (Some(this), Some(that)) = (this, that) else {
            return Ok(py.NotImplemented().into_bound(py));
        };
        let equal = head::same(&this, &that) == matches!(op, CompareOp::Eq);
        Ok(pyo3::types::PyBool::new(py, equal).to_owned().into_any())
    }
}
