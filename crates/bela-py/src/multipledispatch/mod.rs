//! Bindings for `bela-core`'s multiple dispatch, one submodule per
//! `sympy.multipledispatch` module (`sympy_bela._sympy_bela.multipledispatch.*`).
//!
//! Implementations and types are Python objects held by the dispatcher;
//! resolution, ordering and ambiguity detection run in Rust over Python's
//! subclass relation.

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyModule, PyTuple, PyType};
use bela_multipledispatch::Lattice;

mod conflict;
pub(crate) mod core;
mod dispatcher;
mod utils;

/// Python classes under `issubclass`.
pub(crate) struct Classes<'py>(pub Python<'py>);

impl<'py> Lattice for Classes<'py> {
    type Ty = Bound<'py, PyAny>;
    type Error = PyErr;

    fn is_subclass(&self, a: &Self::Ty, b: &Self::Ty) -> PyResult<bool> {
        issubclass(a, b)
    }

    fn mro_len(&self, t: &Self::Ty) -> PyResult<usize> {
        let t = t.cast::<PyType>().map_err(|_| {
            PyTypeError::new_err("descriptor 'mro' for 'type' objects doesn't apply")
        })?;
        Ok(t.mro().len())
    }
}

/// `issubclass(a, b)`.
pub(crate) fn issubclass(a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<bool> {
    a.cast::<PyType>()
        .map_err(|_| PyTypeError::new_err("issubclass() arg 1 must be a class"))?
        .is_subclass(b)
}

/// A signature (any iterable of types) as a vector.
pub(crate) fn signature<'py>(sig: &Bound<'py, PyAny>) -> PyResult<Vec<Bound<'py, PyAny>>> {
    sig.try_iter()?.collect()
}

/// `str_signature`: the type names joined by commas.
pub(crate) fn str_signature<'py>(
    sig: impl IntoIterator<Item = Bound<'py, PyAny>>,
) -> PyResult<String> {
    let mut names = Vec::new();
    for t in sig {
        names.push(t.getattr("__name__")?.str()?.to_string());
    }
    Ok(names.join(", "))
}

pub(crate) fn tuple<'py>(
    py: Python<'py>,
    items: &[Bound<'py, PyAny>],
) -> PyResult<Bound<'py, PyTuple>> {
    PyTuple::new(py, items)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let pkg = crate::submodule::add(m, "multipledispatch", |_| Ok(()))?;
    crate::submodule::add(&pkg, "multipledispatch.utils", utils::register)?;
    crate::submodule::add(&pkg, "multipledispatch.conflict", conflict::register)?;
    crate::submodule::add(&pkg, "multipledispatch.dispatcher", dispatcher::register)?;
    crate::submodule::add(&pkg, "multipledispatch.core", core::register)?;
    crate::submodule::reexport(
        &pkg,
        &[
            ("core", &["dispatch"]),
            (
                "dispatcher",
                &[
                    "Dispatcher",
                    "MDNotImplementedError",
                    "halt_ordering",
                    "restart_ordering",
                ],
            ),
        ],
    )
}
