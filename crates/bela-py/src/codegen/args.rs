//! The Python side of the codegen constructors: Python values as
//! [`Arg`]s, the [`Env`] that parses strings and iterates objects, and the
//! errors as Python exceptions.

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyString;
use bela_codegen::Arg;
use bela_codegen::CgError;
use bela_codegen::Env;
use bela_core::Expr;

use crate::core::sympify::sympify_value;
use crate::{Out, err, require};
use bela_native::ops::slim_vc1_codegen_arguments as kernel;

/// A Python value as an [`Arg`].
pub(crate) fn to_arg(o: &Bound<'_, PyAny>) -> PyResult<Arg> {
    let py = o.py();
    let value = crate::native::convert::retained_value(o);
    crate::native::with_ctx(py, |c| {
        kernel::argument_with(c, &value, &crate::geometry::Codec(py))
    })
}

/// Strings are parsed and objects iterated by Python.
pub(crate) struct PyEnv<'py> {
    pub(crate) py: Python<'py>,
}

thread_local! {
    /// A Python error raised inside a codegen computation, kept until the
    /// computation returns (the core sees a placeholder error).
    static PENDING: std::cell::RefCell<Option<PyErr>> = const { std::cell::RefCell::new(None) };
}

fn keep(e: PyErr) -> bela_core::Error {
    PENDING.with(|p| {
        p.borrow_mut().get_or_insert(e);
    });
    bela_core::Error::Unsupported("python error".into())
}

impl Env for PyEnv<'_> {
    fn sympify_str(&self, s: &str) -> bela_core::Result<Expr> {
        let r = || -> PyResult<Expr> {
            let v = sympify_value(PyString::new(self.py, s).as_any())?;
            require(&v)
        };
        r().map_err(keep)
    }

    fn iterate(&self, e: &Expr) -> bela_core::Result<Option<Vec<Expr>>> {
        crate::native::with_ctx(self.py, |c| {
            kernel::iterate_expression(c, e, &crate::geometry::Codec(self.py))
        })
        .map_err(keep)
    }
}

/// A codegen error as the Python exception SymPy raises.
pub(crate) fn cg_err(py: Python<'_>, e: CgError) -> PyErr {
    if let Some(p) = PENDING.with(|p| p.borrow_mut().take()) {
        return p;
    }
    match e {
        CgError::Core(e) => err(e),
        CgError::CannotAssign(lhs) => {
            let ty = Out(lhs)
                .into_pyobject(py)
                .and_then(|o| o.get_type().str().map(|s| s.to_string()))
                .unwrap_or_default();
            PyTypeError::new_err(format!("Cannot assign to lhs of type {ty}."))
        }
    }
}

/// `r` with a codegen error raised as Python's.
pub(crate) fn done<T>(py: Python<'_>, r: Result<T, CgError>) -> PyResult<T> {
    crate::take_callback_error()?;
    let r = r.map_err(|e| cg_err(py, e));
    // A Python error kept while the computation went on anyway.
    if let Some(p) = PENDING.with(|p| p.borrow_mut().take()) {
        return Err(p);
    }
    r
}
