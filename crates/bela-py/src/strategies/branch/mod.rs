//! Branching strategies (`sympy.strategies.branch`): rules that give every
//! possible result, as iterators, instead of one.
//!
//! `BranchRule` is the callable each strategy returns; calling it gives a
//! `BranchIter`, which runs the strategy lazily in Rust and calls back only
//! into the Python parts (the rules it combines, predicates, actions).

use pyo3::prelude::*;
use pyo3::types::PyTuple;

use super::fns::Fns;

mod core;
mod iter;
mod traverse;

pub(crate) use iter::BranchIter;

/// What `onaction` does on each change.
pub(crate) enum Action {
    /// `fn(brule, expr, result)`.
    Py(Py<PyAny>),
    /// `debug`: write the change to this file.
    Debug(Py<PyAny>),
}

pub(crate) enum BKind {
    Identity,
    Exhaust(Py<PyAny>),
    OnAction(Py<PyAny>, Action),
    Multiplex(Vec<Py<PyAny>>),
    Condition(Py<PyAny>, Py<PyAny>),
    SFilter(Py<PyAny>, Py<PyAny>),
    NotEmpty(Py<PyAny>),
    DoOne(Vec<Py<PyAny>>),
    Chain(Vec<Py<PyAny>>),
    Yieldify(Py<PyAny>),
    TopDown(Py<PyAny>, Fns),
    Sall(Py<PyAny>, Fns),
}

#[pyclass(frozen, module = "sympy_bela.strategies.branch.core")]
pub struct BranchRule {
    pub(crate) kind: BKind,
}

pub(crate) fn new_brule(py: Python<'_>, kind: BKind) -> PyResult<Py<BranchRule>> {
    Py::new(py, BranchRule { kind })
}

pub(crate) fn brule_list(rules: &Bound<'_, PyTuple>) -> Vec<Py<PyAny>> {
    rules.iter().map(Bound::unbind).collect()
}

impl BranchRule {
    fn name(&self) -> &'static str {
        match &self.kind {
            BKind::Identity => "identity",
            BKind::Exhaust(_) => "exhaust_brl",
            BKind::OnAction(..) => "onaction_brl",
            BKind::Multiplex(_) => "multiplex_brl",
            BKind::Condition(..) => "conditioned_brl",
            BKind::SFilter(..) => "filtered_brl",
            BKind::NotEmpty(_) => "notempty_brl",
            BKind::DoOne(_) => "do_one_brl",
            BKind::Chain(_) | BKind::TopDown(..) => "chain_brl",
            BKind::Yieldify(_) => "brl",
            BKind::Sall(..) => "all_rl",
        }
    }
}

#[pymethods]
impl BranchRule {
    fn __call__(slf: &Bound<'_, Self>, expr: Py<PyAny>) -> PyResult<BranchIter> {
        BranchIter::start(slf, expr)
    }

    #[getter]
    fn __name__(&self) -> &'static str {
        self.name()
    }

    fn __repr__(&self) -> String {
        format!("<branching rule {}>", self.name())
    }
}

pub fn register_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    core::register(m)
}

pub fn register_traverse(m: &Bound<'_, PyModule>) -> PyResult<()> {
    traverse::register(m)
}

pub fn register_tools(m: &Bound<'_, PyModule>) -> PyResult<()> {
    traverse::register_tools(m)
}

pub(crate) use core::{chain, multiplex, yieldify};
