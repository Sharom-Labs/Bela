//! `sympy_bela._sympy_bela.strategies.rl`: rules on one node of an expression tree
//! (`sympy.strategies.rl`), knowing only `args` and the constructors.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PySet};

use super::fns::basic_new;
use super::rule::{Kind, Rule, new_rule};

/// A rule of this module, with its Python parts.
pub(crate) enum Rl {
    /// Group args by `key`, total them with `count` and recombine.
    Glom(Py<PyAny>, Py<PyAny>, Py<PyAny>),
    /// Replace `a` by `b`.
    Subs(Py<PyAny>, Py<PyAny>),
}

fn args<'py>(expr: &Bound<'py, PyAny>) -> PyResult<Vec<Bound<'py, PyAny>>> {
    expr.getattr("args")?.try_iter()?.collect()
}

impl Rl {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Rl::Glom(..) => "conglomerate",
            Rl::Subs(..) => "subs_rl",
        }
    }

    pub(crate) fn apply<'py>(&self, expr: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = expr.py();
        match self {
            Rl::Glom(key, count, combine) => {
                let old = args(&expr)?;
                // The args by key, keys in order of first appearance.
                let index = PyDict::new(py);
                let mut groups: Vec<(Bound<'py, PyAny>, Vec<&Bound<'py, PyAny>>)> = Vec::new();
                for a in &old {
                    let k = key.bind(py).call1((a,))?;
                    match index.get_item(&k)? {
                        Some(i) => groups[i.extract::<usize>()?].1.push(a),
                        None => {
                            index.set_item(&k, groups.len())?;
                            groups.push((k, vec![a]));
                        }
                    }
                }
                let mut newargs = Vec::with_capacity(groups.len());
                for (mat, members) in &groups {
                    let mut total = 0_i64.into_pyobject(py)?.into_any();
                    for a in members {
                        total = total.add(count.bind(py).call1((*a,))?)?;
                    }
                    newargs.push(combine.bind(py).call1((total, mat))?);
                }
                if PySet::new(py, &newargs)?.ne(PySet::new(py, &old)?)? {
                    basic_new(&expr.get_type().into_any(), newargs)
                } else {
                    Ok(expr)
                }
            }
            Rl::Subs(a, b) => Ok(if expr.eq(a.bind(py))? {
                b.bind(py).clone()
            } else {
                expr
            }),
        }
    }
}

fn rl(py: Python<'_>, r: Rl) -> PyResult<Py<Rule>> {
    new_rule(py, Kind::Rl(r))
}

// A rule merging args with the same `key` into `combine(total, key)`,
// the total summing `count` over them (`x + x -> 2*x`).
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__strategies__rl__glom!()]
#[pyfunction]
fn glom(key: Bound<'_, PyAny>, count: Py<PyAny>, combine: Py<PyAny>) -> PyResult<Py<Rule>> {
    rl(key.py(), Rl::Glom(key.unbind(), count, combine))
}

pub(crate) fn subs(a: Bound<'_, PyAny>, b: Py<PyAny>) -> PyResult<Py<Rule>> {
    rl(a.py(), Rl::Subs(a.unbind(), b))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(glom, m)?)?;
    Ok(())
}
