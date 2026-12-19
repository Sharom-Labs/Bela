//! The exceptions of `sympy.holonomic.holonomicerrors`.

use pyo3::prelude::*;
use bela_core::Expr;

use bela_holonomic::{Error, Hf};

fn module(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    PyModule::import(py, "sympy_bela.holonomic.holonomicerrors")
}

/// `NotHolonomicError(m)`.
pub(crate) fn not_holonomic(m: &str) -> PyErr {
    crate::host_attach(|py| -> PyResult<PyErr> {
        let e = module(py)?.getattr("NotHolonomicError")?.call1((m,))?;
        Ok(PyErr::from_value(e))
    })
    .unwrap_or_else(|e| e)
}

/// An error class of a holonomic function and a point.
fn with_point(py: Python<'_>, name: &str, f: &Hf, x0: &Expr) -> PyResult<PyErr> {
    let h = Bound::new(py, super::py::HolonomicFunction::wrap(f.clone()))?;
    let e = module(py)?
        .getattr(name)?
        .call1((h, super::util::py_expr(py, x0)?))?;
    Ok(PyErr::from_value(e))
}

/// `NotHyperSeriesError(f, x0)`.
pub(crate) fn not_hyper_series(py: Python<'_>, f: &Hf, x0: &Expr) -> PyResult<PyErr> {
    with_point(py, "NotHyperSeriesError", f, x0)
}

/// `SingularityError(f, x0)`.
pub(crate) fn singularity(py: Python<'_>, f: &Hf, x0: &Expr) -> PyResult<PyErr> {
    with_point(py, "SingularityError", f, x0)
}

/// The Python exception of an engine error: SymPy's exception at the same
/// point, or the host's exception passed back unchanged.
pub(crate) fn herr(e: Error) -> PyErr {
    use pyo3::exceptions::{
        PyAttributeError, PyNotImplementedError, PyTypeError, PyZeroDivisionError,
    };
    match e {
        Error::Core(e) => crate::err(e),
        Error::Poly(e) => crate::polys::errors::perr(e),
        Error::Type(m) => PyTypeError::new_err(m),
        Error::ZeroDivision(m) => PyZeroDivisionError::new_err(m),
        Error::Attribute(m) => PyAttributeError::new_err(m),
        Error::NotImplemented(m) => PyNotImplementedError::new_err(m),
        Error::NotHolonomic(m) => not_holonomic(&m),
        Error::InvalidPolyRep(j) => crate::host_attach(|py| -> PyResult<PyErr> {
            let cls =
                PyModule::import(py, "sympy_bela.polys.polyerrors")?.getattr("PolynomialError")?;
            let s = super::util::py_expr(py, &j)?.str()?.to_string();
            Ok(PyErr::from_value(cls.call1((format!(
                "invalid polynomial representation: {s}"
            ),))?))
        })
        .unwrap_or_else(|e| e),
        Error::NotHyperSeries(f, x) => {
            crate::host_attach(|py| not_hyper_series(py, &f, &x)).unwrap_or_else(|e| e)
        }
        Error::Singularity(f, x) => {
            crate::host_attach(|py| singularity(py, &f, &x)).unwrap_or_else(|e| e)
        }
        Error::Unsupported(m) => PyNotImplementedError::new_err(m),
        Error::Host(b) => match b.downcast::<PyErr>() {
            Ok(e) => *e,
            Err(_) => pyo3::exceptions::PyRuntimeError::new_err("holonomic host error"),
        },
    }
}

/// An engine error carrying a Python exception.
pub(crate) fn host_err(e: PyErr) -> Error {
    Error::Host(Box::new(e))
}

/// The engine's host: `change_ics`, through the series expansions of the
/// bindings.
struct PyHost;

impl bela_holonomic::Host for PyHost {
    fn change_ics(&self, f: &Hf, b: &Expr, lenics: Option<usize>) -> bela_holonomic::Result<Hf> {
        use super::sequence::HfSeries;
        f.change_ics(b, lenics).map_err(host_err)
    }

    fn pop_symbol(&self, z: &Expr) -> bela_holonomic::Result<Option<Expr>> {
        crate::host_attach(|py| -> PyResult<Expr> {
            let u = super::util::sym(py)?;
            let s = super::util::py_expr(py, z)?.call_method1("atoms", (u.getattr("Symbol")?,))?;
            super::util::sympify(&s.call_method0("pop")?)
        })
        .map(Some)
        .map_err(host_err)
    }
}

/// Install the Python host of the holonomic engine.
pub(crate) fn install_host() {
    bela_holonomic::set_host(Box::new(PyHost));
}
