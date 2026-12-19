//! Python ownership and attribute access for the shared series value.
use pyo3::{exceptions::PyAttributeError, prelude::*};
use bela_native::{
    Ctx, NativeHost, Value, find,
    ops::native_series_expansion::SERIES,
    payload::{self, Attempt},
};

use super::{codecs::PyCodec, polynomial::PolynomialMethod};

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: SERIES.descriptor(),
    encode: |host, _, value| Ok(Py::new(host.python(), SeriesExpansion(value))?.into_any()),
};

#[pyclass(frozen, module = "sympy_bela")]
pub(super) struct SeriesExpansion(pub(super) Value);

#[pymethods]
impl SeriesExpansion {
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.0.py_repr().map_err(|e| super::error(py, e))
    }

    fn __getattr__<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let ctx = Ctx::new(crate::ctx(), &NativeHost);
        match payload::get_attr(&ctx, &self.0, name) {
            Some(Ok(Attempt::Handled(value))) => super::convert::to_native_view(py, value),
            Some(Err(e)) => Err(super::error(py, e)),
            _ => Err(PyAttributeError::new_err(name.to_owned())),
        }
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    let cls = py.get_type::<SeriesExpansion>();
    for (name, getter) in [
        ("SeriesExpansion.without_big_o", false),
        ("SeriesExpansion.radius_of_convergence", true),
        ("SeriesExpansion.transform", false),
        ("SeriesExpansion.accelerate_convergence", false),
        ("SeriesExpansion.limit_estimate", false),
        ("SeriesExpansion.approximant", false),
        ("SeriesExpansion.generalized_sum", false),
    ] {
        let op = find(name).expect("series expansion operation");
        let descriptor = if getter {
            PolynomialMethod::attribute(op)
        } else {
            PolynomialMethod::unbound(op)
        };
        let descriptor = if name == "SeriesExpansion.approximant" {
            descriptor.with_variants(py, &[("report", "SeriesExpansion.approximant.report")])?
        } else {
            descriptor
        };
        cls.setattr(op.short_name(), Bound::new(py, descriptor)?)?;
    }
    m.add_class::<SeriesExpansion>()
}
