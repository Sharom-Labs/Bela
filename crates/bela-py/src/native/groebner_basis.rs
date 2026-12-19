//! Python transport for the engine's Gröbner basis object: a sequence of
//! polynomials with the table's `GroebnerBasis.*` methods. No algebra lives
//! here.
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use bela_native::payload;
use bela_native::{Ctx, NativeHost, Value};
use bela_native_polys::ops::polynomial::GROEBNER;

use super::codecs::PyCodec;
use super::convert::{to_native_view, to_value};
use super::polynomial::PolynomialMethod;

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: GROEBNER.descriptor(),
    encode: |host, _, value| {
        let py = host.python();
        Ok(Bound::new(py, GroebnerBasis(value))?.into_any().unbind())
    },
};

/// The reduced Gröbner basis of an ideal, from `groebner_basis(...)`.
#[pyclass(frozen, sequence, module = "sympy_bela")]
pub(super) struct GroebnerBasis(Value);

/// A Gröbner basis argument: the engine object itself.
pub(super) fn argument(obj: &Bound<'_, PyAny>) -> Option<Value> {
    Some(obj.cast_exact::<GroebnerBasis>().ok()?.get().0.clone())
}

fn native<T>(py: Python<'_>, result: Option<bela_native::Result<T>>) -> PyResult<T> {
    result
        .ok_or_else(|| PyTypeError::new_err("not a Gröbner basis"))?
        .map_err(|e| super::error(py, e))
}

#[pymethods]
impl GroebnerBasis {
    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        let ctx = Ctx::new(crate::ctx(), &NativeHost);
        native(py, payload::len(&ctx, &self.0))
    }

    fn __getitem__<'py>(&self, index: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = index.py();
        let ctx = Ctx::new(crate::ctx(), &NativeHost);
        let item = native(py, payload::item(&ctx, &self.0, &to_value(index)?))?;
        to_native_view(py, item)
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let ctx = Ctx::new(crate::ctx(), &NativeHost);
        let it = native(py, payload::iter(&ctx, &self.0))?;
        to_native_view(py, it)?.try_iter().map(Bound::into_any)
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.0.py_repr().map_err(|e| super::error(py, e))
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add_class::<GroebnerBasis>()?;
    let cls = py.get_type::<GroebnerBasis>();
    for op in bela_native::methods_of("NativeGroebnerBasis") {
        let short = op.short_name();
        let method = if matches!(short, "variables" | "monomial_order") {
            PolynomialMethod::attribute(op)
        } else {
            PolynomialMethod::unbound(op)
        };
        cls.setattr(short, Bound::new(py, method)?)?;
    }
    Ok(())
}
