//! `Rule`: the callable every strategy returns. It holds the strategy and
//! its Python parts (the rules it combines, predicates, keys) and applies
//! the strategy in Rust, calling back only into those parts.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use super::fns::Fns;
use super::{rl, traverse};

/// A tree traversal (`sympy.strategies.traverse`).
#[derive(Clone, Copy)]
pub(crate) enum Traversal {
    TopDown,
    BottomUp,
    TopDownOnce,
    BottomUpOnce,
    Sall,
}

pub(crate) enum Kind {
    Identity,
    Exhaust(Py<PyAny>),
    DoOne(Vec<Py<PyAny>>),
    Rl(rl::Rl),
    Traverse(Traversal, Py<PyAny>, Fns),
    /// The least result of a branching rule under an objective.
    Brute(Py<PyAny>, Option<Py<PyAny>>),
}

#[pyclass(frozen, module = "sympy_bela.strategies.core")]
pub struct Rule {
    pub(crate) kind: Kind,
}

/// Apply `rule` to `expr`, without a Python call when it is a `Rule`.
pub(crate) fn call<'py>(
    rule: &Bound<'py, PyAny>,
    expr: Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    match rule.cast::<Rule>() {
        Ok(r) => r.get().apply(expr),
        Err(_) => rule.call1((expr,)),
    }
}

pub(crate) fn new_rule(py: Python<'_>, kind: Kind) -> PyResult<Py<Rule>> {
    Py::new(py, Rule { kind })
}

pub(crate) fn rule_list(rules: &Bound<'_, PyTuple>) -> Vec<Py<PyAny>> {
    rules.iter().map(Bound::unbind).collect()
}

/// `min(items, key=objective)`: the first least item.
pub(crate) fn least<'py>(
    items: Vec<Bound<'py, PyAny>>,
    objective: Option<&Py<PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let key = |x: &Bound<'py, PyAny>| match objective {
        Some(f) => f.bind(x.py()).call1((x,)),
        None => Ok(x.clone()),
    };
    let mut items = items.into_iter();
    let Some(mut best) = items.next() else {
        return Err(PyValueError::new_err("min() iterable argument is empty"));
    };
    let mut best_key = key(&best)?;
    for x in items {
        let k = key(&x)?;
        if k.lt(&best_key)? {
            best = x;
            best_key = k;
        }
    }
    Ok(best)
}

impl Rule {
    pub(crate) fn apply<'py>(&self, expr: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = expr.py();
        let b = |f: &Py<PyAny>| f.bind(py).clone();
        match &self.kind {
            Kind::Identity => Ok(expr),
            Kind::Exhaust(r) => {
                let (mut old, mut new) = (expr.clone(), call(&b(r), expr)?);
                while new.ne(&old)? {
                    old = new.clone();
                    new = call(&b(r), new)?;
                }
                Ok(new)
            }
            Kind::DoOne(rs) => {
                for r in rs {
                    let result = call(&b(r), expr.clone())?;
                    if result.ne(&expr)? {
                        return Ok(result);
                    }
                }
                Ok(expr)
            }
            Kind::Rl(r) => r.apply(expr),
            Kind::Traverse(t, r, fns) => traverse::apply(*t, &b(r), fns, expr),
            Kind::Brute(brule, objective) => {
                let results = b(brule)
                    .call1((expr,))?
                    .try_iter()?
                    .collect::<PyResult<_>>()?;
                least(results, objective.as_ref())
            }
        }
    }

    /// The name of the function SymPy returns for this strategy.
    fn name(&self) -> &'static str {
        match &self.kind {
            Kind::Identity => "identity",
            Kind::Exhaust(_) => "exhaustive_rl",
            Kind::Traverse(Traversal::TopDown | Traversal::BottomUp, ..) => "chain_rl",
            Kind::DoOne(_)
            | Kind::Traverse(Traversal::TopDownOnce | Traversal::BottomUpOnce, ..) => "do_one_rl",
            Kind::Rl(r) => r.name(),
            Kind::Traverse(Traversal::Sall, ..) => "all_rl",
            Kind::Brute(..) => "<lambda>",
        }
    }
}

#[pymethods]
impl Rule {
    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        &self,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if args.len() != 1 || kwargs.is_some_and(|k| !k.is_empty()) {
            return Err(PyTypeError::new_err(format!(
                "{}() takes 1 positional argument but {} were given",
                self.name(),
                args.len()
            )));
        }
        self.apply(args.get_item(0)?)
    }

    #[getter]
    fn __name__(&self) -> &'static str {
        self.name()
    }

    fn __repr__(&self) -> String {
        format!("<rule {}>", self.name())
    }
}
