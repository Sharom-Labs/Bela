//! `sympy_bela._sympy_bela.strategies.branch.core`: branching strategies that know
//! nothing of what they rewrite (`sympy.strategies.branch.core`).

use pyo3::prelude::*;
use pyo3::types::PyTuple;

use super::{Action, BKind, BranchRule, brule_list, new_brule};

// Apply `brule` again to each new result until none is new.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__branch__core__exhaust!()]
#[pyfunction]
fn exhaust(brule: Bound<'_, PyAny>) -> PyResult<Py<BranchRule>> {
    new_brule(brule.py(), BKind::Exhaust(brule.unbind()))
}

// `brule`, calling `fn(brule, expr, result)` on each result that differs
// from `expr`.
#[doc = ""]
#[pyfunction]
fn onaction(brule: Bound<'_, PyAny>, r#fn: Py<PyAny>) -> PyResult<Py<BranchRule>> {
    new_brule(
        brule.py(),
        BKind::OnAction(brule.unbind(), Action::Py(r#fn)),
    )
}

// `brule`, writing each change to `file` (default stdout).
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__branch__core__debug!()]
#[pyfunction]
#[pyo3(signature = (brule, file=None))]
fn debug(brule: Bound<'_, PyAny>, file: Option<Bound<'_, PyAny>>) -> PyResult<Py<BranchRule>> {
    let py = brule.py();
    let file = match file {
        Some(f) if f.is_truthy()? => f.unbind(),
        _ => py.import("sys")?.getattr("stdout")?.unbind(),
    };
    new_brule(py, BKind::OnAction(brule.unbind(), Action::Debug(file)))
}

// The results of all the rules, each once.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__branch__core__multiplex!()]
#[pyfunction]
#[pyo3(signature = (*brules))]
pub(crate) fn multiplex(brules: &Bound<'_, PyTuple>) -> PyResult<Py<BranchRule>> {
    new_brule(brules.py(), BKind::Multiplex(brule_list(brules)))
}

// The results of `brule` where `cond` holds, none elsewhere.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__branch__core__condition!()]
#[pyfunction]
fn condition(cond: Bound<'_, PyAny>, brule: Py<PyAny>) -> PyResult<Py<BranchRule>> {
    new_brule(cond.py(), BKind::Condition(cond.unbind(), brule))
}

// The results of `brule` that satisfy `pred`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__branch__core__sfilter!()]
#[pyfunction]
fn sfilter(pred: Bound<'_, PyAny>, brule: Py<PyAny>) -> PyResult<Py<BranchRule>> {
    new_brule(pred.py(), BKind::SFilter(pred.unbind(), brule))
}

// The results of `brule`, or the input if there are none.
#[doc = ""]
#[pyfunction]
fn notempty(brule: Bound<'_, PyAny>) -> PyResult<Py<BranchRule>> {
    new_brule(brule.py(), BKind::NotEmpty(brule.unbind()))
}

// The results of the first rule that has any.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__branch__core__do_one!()]
#[pyfunction]
#[pyo3(signature = (*brules))]
fn do_one(brules: &Bound<'_, PyTuple>) -> PyResult<Py<BranchRule>> {
    new_brule(brules.py(), BKind::DoOne(brule_list(brules)))
}

// Each rule applied to each result of the previous one.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__branch__core__chain!()]
#[pyfunction]
#[pyo3(signature = (*brules))]
pub(crate) fn chain(brules: &Bound<'_, PyTuple>) -> PyResult<Py<BranchRule>> {
    new_brule(brules.py(), BKind::Chain(brule_list(brules)))
}

// The rule `rl` as a branching rule with its one result.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__branch__core__yieldify!()]
#[pyfunction]
pub(crate) fn yieldify(rl: Bound<'_, PyAny>) -> PyResult<Py<BranchRule>> {
    new_brule(rl.py(), BKind::Yieldify(rl.unbind()))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(exhaust, m)?)?;
    m.add_function(wrap_pyfunction!(onaction, m)?)?;
    m.add_function(wrap_pyfunction!(debug, m)?)?;
    m.add_function(wrap_pyfunction!(multiplex, m)?)?;
    m.add_function(wrap_pyfunction!(condition, m)?)?;
    m.add_function(wrap_pyfunction!(sfilter, m)?)?;
    m.add_function(wrap_pyfunction!(notempty, m)?)?;
    m.add_function(wrap_pyfunction!(do_one, m)?)?;
    m.add_function(wrap_pyfunction!(chain, m)?)?;
    m.add_function(wrap_pyfunction!(yieldify, m)?)?;
    Ok(())
}
