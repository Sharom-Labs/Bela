//! What a dispatcher does about ambiguous signatures: warn
//! (`ambiguity_warn`), or register an implementation raising
//! `NotImplementedError` for them (`ambiguity_register_error_ignore_dup`);
//! and halting the ordering while many implementations are added.

use std::ffi::CString;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use pyo3::exceptions::{PyNotImplementedError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use super::super::conflict::{AmbiguityWarning, super_sig};
use super::super::{signature, str_signature, tuple};

pyo3::create_exception!(
    sympy_bela.multipledispatch.dispatcher,
    MDNotImplementedError,
    PyNotImplementedError,
    "Raised by an implementation to pass the call on to the next match."
);

static RESOLVE: AtomicBool = AtomicBool::new(true);
static UNRESOLVED: Mutex<Vec<Py<PyAny>>> = Mutex::new(Vec::new());

pub(super) fn resolving() -> bool {
    RESOLVE.load(Ordering::SeqCst)
}

/// Queue `d` to be reordered when ordering restarts.
pub(super) fn defer(d: &Bound<'_, PyAny>) {
    let mut queue = UNRESOLVED.lock().unwrap_or_else(|e| e.into_inner());
    if !queue.iter().any(|q| q.is(d)) {
        queue.push(d.clone().unbind());
    }
}

// Stop ordering dispatchers as implementations are added.
#[doc = ""]
#[pyfunction]
fn halt_ordering() {
    RESOLVE.store(false, Ordering::SeqCst);
}

// Resume ordering, reordering every dispatcher changed since the halt.
#[doc = ""]
#[pyfunction]
#[pyo3(signature = (on_ambiguity=None))]
fn restart_ordering(py: Python<'_>, on_ambiguity: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
    RESOLVE.store(true, Ordering::SeqCst);
    loop {
        let next = UNRESOLVED.lock().unwrap_or_else(|e| e.into_inner()).pop();
        let Some(d) = next else {
            return Ok(());
        };
        let kwargs = PyDict::new(py);
        if let Some(f) = on_ambiguity {
            kwargs.set_item("on_ambiguity", f)?;
        }
        d.bind(py).call_method("reorder", (), Some(&kwargs))?;
    }
}

/// The ambiguous pairs as signatures.
fn pairs<'py>(amb: &Bound<'py, PyAny>) -> PyResult<Vec<Vec<Vec<Bound<'py, PyAny>>>>> {
    amb.try_iter()?
        .map(|pair| pair?.try_iter()?.map(|s| signature(&s?)).collect())
        .collect()
}

// The text of the warning about the ambiguities `amb` of dispatcher
// `name`, with the signatures that would resolve them.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__dispatcher__warning_text!()]
#[pyfunction]
fn warning_text(name: &Bound<'_, PyAny>, amb: &Bound<'_, PyAny>) -> PyResult<String> {
    let py = name.py();
    let name = name.str()?.to_string();
    let amb = pairs(amb)?;
    let signatures: Vec<Vec<String>> = amb
        .iter()
        .map(|pair| {
            pair.iter()
                .map(|signature| str_signature(signature.iter().cloned()))
                .collect()
        })
        .collect::<PyResult<_>>()?;
    let fixes: Vec<String> = amb
        .iter()
        .map(|pair| str_signature(super_sig(py, pair)?))
        .collect::<PyResult<_>>()?;
    Ok(bela_native::ops::md1_dispatch::warning_text(
        &name,
        &signatures,
        &fixes,
    ))
}

// Warn with an `AmbiguityWarning` naming the ambiguous pairs.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__dispatcher__ambiguity_warn!()]
#[pyfunction]
pub(super) fn ambiguity_warn(
    dispatcher: &Bound<'_, PyAny>,
    ambiguities: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let py = dispatcher.py();
    let text = warning_text(&dispatcher.getattr("name")?, ambiguities)?;
    let text = CString::new(text).map_err(|e| PyValueError::new_err(e.to_string()))?;
    PyErr::warn(py, &py.get_type::<AmbiguityWarning>(), &text, 1)
}

/// An implementation that raises `NotImplementedError` naming the
/// ambiguous argument types.
#[pyclass(module = "sympy_bela.multipledispatch.dispatcher")]
pub struct RaiseNotImplementedError {
    #[pyo3(get)]
    dispatcher: Py<PyAny>,
}

#[pymethods]
impl RaiseNotImplementedError {
    #[new]
    fn new(dispatcher: Py<PyAny>) -> Self {
        RaiseNotImplementedError { dispatcher }
    }

    #[pyo3(signature = (*args, **_kwargs))]
    fn __call__(
        &self,
        args: &Bound<'_, PyTuple>,
        _kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<()> {
        let py = args.py();
        let types = args.iter().map(|a| a.get_type().into_any());
        Err(PyNotImplementedError::new_err(format!(
            "Ambiguous signature for {}: <{}>",
            self.dispatcher.bind(py).getattr("name")?.str()?,
            str_signature(types)?
        )))
    }
}

// For each ambiguity, register a `RaiseNotImplementedError` for the
// signature that would resolve it, unless that is one type repeated.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__dispatcher__ambiguity_register_error_ignore_dup!()]
#[pyfunction]
fn ambiguity_register_error_ignore_dup(
    dispatcher: &Bound<'_, PyAny>,
    ambiguities: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let py = dispatcher.py();
    let this = wrap_pyfunction!(ambiguity_register_error_ignore_dup, py)?;
    for pair in pairs(ambiguities)? {
        let sig = super_sig(py, &pair)?;
        if bela_multipledispatch::dispatch::homogeneous(&sig, |a, b| a.is(b)) {
            continue;
        }
        let raiser = Bound::new(
            py,
            RaiseNotImplementedError::new(dispatcher.clone().unbind()),
        )?;
        let kwargs = PyDict::new(py);
        kwargs.set_item("on_ambiguity", &this)?;
        dispatcher.call_method("add", (tuple(py, &sig)?, raiser), Some(&kwargs))?;
    }
    Ok(())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add(
        "MDNotImplementedError",
        m.py().get_type::<MDNotImplementedError>(),
    )?;
    m.add_class::<RaiseNotImplementedError>()?;
    m.add_function(wrap_pyfunction!(halt_ordering, m)?)?;
    m.add_function(wrap_pyfunction!(restart_ordering, m)?)?;
    m.add_function(wrap_pyfunction!(warning_text, m)?)?;
    m.add_function(wrap_pyfunction!(ambiguity_warn, m)?)?;
    m.add_function(wrap_pyfunction!(ambiguity_register_error_ignore_dup, m)?)?;
    Ok(())
}
