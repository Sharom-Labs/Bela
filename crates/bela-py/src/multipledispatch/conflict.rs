//! `sympy_bela._sympy_bela.multipledispatch.conflict`: specificity, ambiguity and
//! resolution order of type signatures.

use pyo3::exceptions::{PyAssertionError, PyIndexError, PyValueError, PyWarning};
use pyo3::prelude::*;
use pyo3::types::{PyList, PySet, PyTuple};
use bela_multipledispatch::conflict as core;

use super::{Classes, signature, tuple};

pyo3::create_exception!(
    sympy_bela.multipledispatch.conflict,
    AmbiguityWarning,
    PyWarning,
    "Warns that dispatched signatures are ambiguous."
);

type Sig<'py> = Vec<Bound<'py, PyAny>>;

fn sig_list<'py>(sigs: &Bound<'py, PyAny>) -> PyResult<Vec<Sig<'py>>> {
    sigs.try_iter()?.map(|s| signature(&s?)).collect()
}

/// The signatures without repeats (as dictionary keys), first kept.
pub(crate) fn distinct<'py>(sigs: Vec<Sig<'py>>) -> Vec<Sig<'py>> {
    bela_multipledispatch::dispatch::distinct_indices(&sigs, |a, b| a.is(b))
        .into_iter()
        .map(|index| sigs[index].clone())
        .collect()
}

// Every type of `a` is a subclass of the one of `b` at its position.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__conflict__supercedes!()]
#[pyfunction]
fn supercedes(a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<bool> {
    core::supercedes(&Classes(a.py()), &signature(a)?, &signature(b)?)
}

// Some argument types can match both `a` and `b`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__conflict__consistent!()]
#[pyfunction]
fn consistent(a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<bool> {
    core::consistent(&Classes(a.py()), &signature(a)?, &signature(b)?)
}

// `a` and `b` can match the same arguments but neither is more specific.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__conflict__ambiguous!()]
#[pyfunction]
fn ambiguous(a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<bool> {
    core::ambiguous(&Classes(a.py()), &signature(a)?, &signature(b)?)
}

/// The ambiguous pairs of `sigs`, as a set of pairs of tuples.
pub(crate) fn ambiguity_set<'py>(
    py: Python<'py>,
    sigs: &[Sig<'py>],
) -> PyResult<Bound<'py, PySet>> {
    let set = PySet::empty(py)?;
    for (i, j) in core::ambiguities(&Classes(py), sigs)? {
        let (a, b) = (tuple(py, &sigs[i])?, tuple(py, &sigs[j])?);
        // SymPy lists each pair with the smaller hash first.
        if a.hash()? < b.hash()? {
            set.add((a, b))?
        } else {
            set.add((b, a))?
        }
    }
    Ok(set)
}

// The pairs of ambiguous signatures no third signature resolves.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__conflict__ambiguities!()]
#[pyfunction]
fn ambiguities<'py>(signatures: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PySet>> {
    ambiguity_set(signatures.py(), &sig_list(signatures)?)
}

/// `super_signature` as types.
pub(crate) fn super_sig<'py>(py: Python<'py>, sigs: &[Sig<'py>]) -> PyResult<Sig<'py>> {
    match core::super_signature(&Classes(py), sigs)? {
        Some(from) => Ok(from
            .iter()
            .enumerate()
            .map(|(pos, &k)| sigs[k][pos].clone())
            .collect()),
        None if sigs.is_empty() => Err(PyIndexError::new_err("list index out of range")),
        None => Err(PyAssertionError::new_err(())),
    }
}

// A signature more specific than all of `signatures`, resolving their ambiguity.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__conflict__super_signature!()]
#[pyfunction]
fn super_signature<'py>(signatures: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyList>> {
    let py = signatures.py();
    PyList::new(py, super_sig(py, &sig_list(signatures)?)?)
}

/// Whether `a` should be tried before `b`; ties broken by `tie_breaker`
/// (default `hash`).
#[pyfunction]
#[pyo3(signature = (a, b, tie_breaker=None))]
fn edge<'py>(
    a: &Bound<'py, PyAny>,
    b: &Bound<'py, PyAny>,
    tie_breaker: Option<&Bound<'py, PyAny>>,
) -> PyResult<bool> {
    let py = a.py();
    let (sa, sb) = (signature(a)?, signature(b)?);
    if !core::supercedes(&Classes(py), &sa, &sb)? {
        return Ok(false);
    }
    if !core::supercedes(&Classes(py), &sb, &sa)? {
        return Ok(true);
    }
    let key = |s: &Sig<'py>| -> PyResult<Bound<'py, PyAny>> {
        let t = tuple(py, s)?.into_any();
        match tie_breaker {
            Some(f) => f.call1((t,)),
            None => t
                .hash()?
                .into_pyobject(py)
                .map(Bound::into_any)
                .map_err(Into::into),
        }
    };
    key(&sa)?.gt(key(&sb)?)
}

/// The indices of `sigs` in the order to try them.
pub(crate) fn order(py: Python<'_>, sigs: &[Sig<'_>]) -> PyResult<Vec<usize>> {
    core::ordering(&Classes(py), sigs)?.map_err(|_| PyValueError::new_err("Input has cycles"))
}

// The signatures in the order a dispatcher tries them, most specific first.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__conflict__ordering!()]
#[pyfunction]
fn ordering<'py>(signatures: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyList>> {
    let py = signatures.py();
    let sigs = distinct(sig_list(signatures)?);
    let tuples: Vec<Bound<'py, PyTuple>> = order(py, &sigs)?
        .into_iter()
        .map(|i| tuple(py, &sigs[i]))
        .collect::<PyResult<_>>()?;
    PyList::new(py, tuples)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("AmbiguityWarning", m.py().get_type::<AmbiguityWarning>())?;
    m.add_function(wrap_pyfunction!(supercedes, m)?)?;
    m.add_function(wrap_pyfunction!(consistent, m)?)?;
    m.add_function(wrap_pyfunction!(ambiguous, m)?)?;
    m.add_function(wrap_pyfunction!(ambiguities, m)?)?;
    m.add_function(wrap_pyfunction!(super_signature, m)?)?;
    m.add_function(wrap_pyfunction!(edge, m)?)?;
    m.add_function(wrap_pyfunction!(ordering, m)?)?;
    Ok(())
}
