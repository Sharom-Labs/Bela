//! `sympy_bela._sympy_bela.strategies.traverse`: applying a rule throughout a tree
//! (`sympy.strategies.traverse`).

use pyo3::prelude::*;

use super::fns::Fns;
use super::rule::{Kind, Rule, Traversal, call, new_rule};

/// Rebuild `expr` with `f` applied to each child; leaves are kept.
fn sall<'py>(
    fns: &Fns,
    expr: Bound<'py, PyAny>,
    f: &dyn Fn(Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    if fns.is_leaf(&expr)? {
        return Ok(expr);
    }
    let children = fns.children(&expr)?;
    let op = fns.op(&expr)?;
    let args = children.into_iter().map(f).collect::<PyResult<Vec<_>>>()?;
    fns.rebuild(&op, args)
}

fn top_down<'py>(
    rule: &Bound<'py, PyAny>,
    fns: &Fns,
    expr: Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let expr = call(rule, expr)?;
    sall(fns, expr, &|c| top_down(rule, fns, c))
}

fn bottom_up<'py>(
    rule: &Bound<'py, PyAny>,
    fns: &Fns,
    expr: Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let expr = sall(fns, expr, &|c| bottom_up(rule, fns, c))?;
    call(rule, expr)
}

/// The first of `steps` applied to `expr` that changes it.
fn first_change<'py>(
    expr: Bound<'py, PyAny>,
    steps: [&dyn Fn(Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>>; 2],
) -> PyResult<Bound<'py, PyAny>> {
    for step in steps {
        let result = step(expr.clone())?;
        if result.ne(&expr)? {
            return Ok(result);
        }
    }
    Ok(expr)
}

pub(crate) fn apply<'py>(
    t: Traversal,
    rule: &Bound<'py, PyAny>,
    fns: &Fns,
    expr: Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    match t {
        Traversal::TopDown => top_down(rule, fns, expr),
        Traversal::BottomUp => bottom_up(rule, fns, expr),
        Traversal::TopDownOnce => first_change(
            expr,
            [&|e| call(rule, e), &|e| {
                sall(fns, e, &|c| top_down(rule, fns, c))
            }],
        ),
        Traversal::BottomUpOnce => first_change(
            expr,
            [&|e| sall(fns, e, &|c| bottom_up(rule, fns, c)), &|e| {
                call(rule, e)
            }],
        ),
        Traversal::Sall => sall(fns, expr, &|c| call(rule, c)),
    }
}

pub(crate) fn traversal(
    t: Traversal,
    rule: Bound<'_, PyAny>,
    fns: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<Rule>> {
    let fns = Fns::from_py(fns)?;
    new_rule(rule.py(), Kind::Traverse(t, rule.unbind(), fns))
}

// Apply `rule` to each node, the top first.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__traverse__top_down!()]
#[pyfunction]
#[pyo3(name = "top_down", signature = (rule, fns=None))]
pub(crate) fn top_down_rule(
    rule: Bound<'_, PyAny>,
    fns: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<Rule>> {
    traversal(Traversal::TopDown, rule, fns)
}

// Apply `rule` to each node, the leaves first.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__traverse__bottom_up!()]
#[pyfunction]
#[pyo3(name = "bottom_up", signature = (rule, fns=None))]
fn bottom_up_rule(rule: Bound<'_, PyAny>, fns: Option<&Bound<'_, PyAny>>) -> PyResult<Py<Rule>> {
    traversal(Traversal::BottomUp, rule, fns)
}

// Apply `rule` to the top; only if that changes nothing, top-down to the
// children.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__traverse__top_down_once!()]
#[pyfunction]
#[pyo3(signature = (rule, fns=None))]
fn top_down_once(rule: Bound<'_, PyAny>, fns: Option<&Bound<'_, PyAny>>) -> PyResult<Py<Rule>> {
    traversal(Traversal::TopDownOnce, rule, fns)
}

// Apply `rule` bottom-up to the children; only if that changes nothing,
// to the top.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__traverse__bottom_up_once!()]
#[pyfunction]
#[pyo3(signature = (rule, fns=None))]
fn bottom_up_once(rule: Bound<'_, PyAny>, fns: Option<&Bound<'_, PyAny>>) -> PyResult<Py<Rule>> {
    traversal(Traversal::BottomUpOnce, rule, fns)
}

// Apply `rule` to each child of the top.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__traverse__sall!()]
#[pyfunction]
#[pyo3(name = "sall", signature = (rule, fns=None))]
fn sall_rule(rule: Bound<'_, PyAny>, fns: Option<&Bound<'_, PyAny>>) -> PyResult<Py<Rule>> {
    traversal(Traversal::Sall, rule, fns)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(top_down_rule, m)?)?;
    m.add_function(wrap_pyfunction!(bottom_up_rule, m)?)?;
    m.add_function(wrap_pyfunction!(top_down_once, m)?)?;
    m.add_function(wrap_pyfunction!(bottom_up_once, m)?)?;
    m.add_function(wrap_pyfunction!(sall_rule, m)?)?;
    Ok(())
}
