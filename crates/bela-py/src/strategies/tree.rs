//! `sympy_bela._sympy_bela.strategies.tree`: strategic trees (`sympy.strategies.tree`).
//! In a tree a list is a choice among its branches, a tuple their
//! sequence, and anything else a leaf rule.

use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};

use super::branch;
use super::rule::{Kind, Rule, new_rule};

fn apply<'py>(
    tree: &Bound<'py, PyAny>,
    leaf: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = tree.py();
    let parts = || -> PyResult<Bound<'py, PyTuple>> {
        let parts = tree
            .try_iter()?
            .map(|t| apply(&t?, leaf))
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, parts)
    };
    if tree.is_instance_of::<PyList>() {
        return Ok(branch::multiplex(&parts()?)?.into_bound(py).into_any());
    }
    if tree.is_instance_of::<PyTuple>() {
        return Ok(branch::chain(&parts()?)?.into_bound(py).into_any());
    }
    match leaf {
        Some(f) => f.call1((tree,)),
        None => Ok(branch::yieldify(tree.clone())?.into_bound(py).into_any()),
    }
}

// The branching rule of `tree`: every result of every path through it.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__tree__allresults!()]
#[pyfunction]
#[pyo3(signature = (tree, leaf=None))]
fn allresults<'py>(
    tree: &Bound<'py, PyAny>,
    leaf: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    apply(tree, leaf)
}

// The rule of `tree` giving its result minimizing `objective`, trying
// every path.
#[doc = ""]
#[pyfunction]
#[pyo3(signature = (tree, objective=None, leaf=None))]
fn brute(
    tree: &Bound<'_, PyAny>,
    objective: Option<Py<PyAny>>,
    leaf: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<Rule>> {
    let all = apply(tree, leaf)?;
    new_rule(tree.py(), Kind::Brute(all.unbind(), objective))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(allresults, m)?)?;
    m.add_function(wrap_pyfunction!(brute, m)?)?;
    Ok(())
}
