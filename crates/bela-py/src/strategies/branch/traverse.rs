//! `sympy_bela._sympy_bela.strategies.branch.traverse` and `.tools`: branching rules
//! applied throughout a tree.

use pyo3::prelude::*;
use pyo3::types::PyTuple;

use super::super::fns::Fns;
use super::{BKind, BranchRule, new_brule};

// Apply `brule` to each node, the top first; a node it gives nothing
// for is kept.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__branch__traverse__top_down!()]
#[pyfunction]
#[pyo3(signature = (brule, fns=None))]
fn top_down(brule: Bound<'_, PyAny>, fns: Option<&Bound<'_, PyAny>>) -> PyResult<Py<BranchRule>> {
    new_brule(
        brule.py(),
        BKind::TopDown(brule.unbind(), Fns::from_py(fns)?),
    )
}

// Every rebuild of the top with one result of `brule` per child.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__branch__traverse__sall!()]
#[pyfunction]
#[pyo3(signature = (brule, fns=None))]
fn sall(brule: Bound<'_, PyAny>, fns: Option<&Bound<'_, PyAny>>) -> PyResult<Py<BranchRule>> {
    new_brule(brule.py(), BKind::Sall(brule.unbind(), Fns::from_py(fns)?))
}

// The top-down traversals of the rules, multiplexed, until nothing is
// new.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__branch__tools__canon!()]
#[pyfunction]
#[pyo3(signature = (*rules))]
fn canon(rules: &Bound<'_, PyTuple>) -> PyResult<Py<BranchRule>> {
    let py = rules.py();
    let downs = rules
        .iter()
        .map(|r| Ok(new_brule(py, BKind::TopDown(r.unbind(), Fns::from_py(None)?))?.into_any()))
        .collect::<PyResult<Vec<_>>>()?;
    let all = new_brule(py, BKind::Multiplex(downs))?.into_any();
    new_brule(py, BKind::Exhaust(all))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(top_down, m)?)?;
    m.add_function(wrap_pyfunction!(sall, m)?)?;
    Ok(())
}

pub fn register_tools(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(canon, m)?)
}
