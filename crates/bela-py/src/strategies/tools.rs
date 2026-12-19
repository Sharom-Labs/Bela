//! `sympy_bela._sympy_bela.strategies.tools`: strategies built from the others
//! (`sympy.strategies.tools`).

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use super::fns::Fns;
use super::rule::{Kind, Rule, Traversal, new_rule, rule_list};

fn top_down(py: Python<'_>, rule: Kind, fns: Option<&Bound<'_, PyAny>>) -> PyResult<Py<Rule>> {
    let rule = new_rule(py, rule)?.into_any();
    new_rule(
        py,
        Kind::Traverse(Traversal::TopDown, rule, Fns::from_py(fns)?),
    )
}

/// `top_down`'s keywords (only `fns`) from `**kwargs`.
fn top_down_fns<'py>(kwargs: Option<&Bound<'py, PyDict>>) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(kwargs) = kwargs else {
        return Ok(None);
    };
    for key in kwargs.keys() {
        if key.extract::<&str>().ok() != Some("fns") {
            return Err(PyTypeError::new_err(format!(
                "top_down() got an unexpected keyword argument {}",
                key.repr()?
            )));
        }
    }
    kwargs.get_item("fns")
}

// Replace, top-down and simultaneously, each key of `d` by its value;
// `fns` (the only keyword) is the tree access.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__tools__subs!()]
#[pyfunction]
#[pyo3(signature = (d, **kwargs))]
fn subs(d: &Bound<'_, PyAny>, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<Py<Rule>> {
    let py = d.py();
    if !d.is_truthy()? {
        return new_rule(py, Kind::Identity);
    }
    let fns = top_down_fns(kwargs)?;
    let fns = fns.as_ref();
    let mut rules = Vec::new();
    for item in d.call_method0("items")?.try_iter()? {
        let (a, b): (Bound<'_, PyAny>, Py<PyAny>) = item?.extract()?;
        rules.push(super::rl::subs(a, b)?.into_any());
    }
    top_down(py, Kind::DoOne(rules), fns)
}

// Apply the rules top-down, each exhaustively, until nothing changes.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__tools__canon!()]
#[pyfunction]
#[pyo3(signature = (*rules, **kwargs))]
fn canon(rules: &Bound<'_, PyTuple>, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<Py<Rule>> {
    let py = rules.py();
    let fns = top_down_fns(kwargs)?;
    let fns = fns.as_ref();
    let one = new_rule(py, Kind::DoOne(rule_list(rules)))?.into_any();
    let down = top_down(py, Kind::Exhaust(one), fns)?.into_any();
    new_rule(py, Kind::Exhaust(down))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(subs, m)?)?;
    m.add_function(wrap_pyfunction!(canon, m)?)?;
    Ok(())
}
