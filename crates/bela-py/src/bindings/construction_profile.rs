//! The construction profile at the Python boundary (see
//! `bela_core::build::memo::profile`). The native operators enter the
//! native profile (`expression.rs`); Python code called from the engine
//! runs under SymPy's, whatever the engine was building when it called.

use bela_core::build::memo::profile;
use pyo3::prelude::*;

/// `Python::attach` for a call from the engine into Python: the Python
/// code runs under SymPy's construction rules, so a hook or callback
/// invoked from native construction builds what it builds in the SymPy
/// dialect. Use it, not `Python::attach`, in this crate.
pub(crate) fn host_attach<F, R>(f: F) -> R
where
    F: for<'py> FnOnce(Python<'py>) -> R,
{
    Python::attach(|py| {
        let _profile = profile::sympy();
        bela_core::interrupt::staying(|| f(py))
    })
}

/// The construction profile on this thread (`"sympy"` or `"native"`), for
/// the tests that host callbacks run under SymPy's.
#[pyfunction]
pub(crate) fn _construction_profile() -> &'static str {
    match profile::current() {
        profile::Profile::SymPy => "sympy",
        profile::Profile::Native => "native",
    }
}
