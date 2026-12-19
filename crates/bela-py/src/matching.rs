//! Bindings for pattern matching: `Wild`, `WildFunction`, `has`, and the
//! preorder traversal, used by `python/sympy_bela/core.py`.
//!
//! Matching runs in Rust; the only Python code it calls is a `Wild`'s
//! `properties` predicates (`Basic.replace` is the shared native
//! operation).

use std::sync::Arc;

use pyo3::prelude::*;
use bela_core::{Expr, Node, WildProperty};

use super::{Out, ctx, err, require, stash};

/// A `Wild` property: a Python callable; or a class in its `exclude`,
/// which rejects the expressions that have an instance of it.
#[derive(Debug)]
struct PyProperty {
    f: Py<PyAny>,
    exclude_type: bool,
}

impl WildProperty for PyProperty {
    fn id(&self) -> u64 {
        // The object stays alive (it is held here), so its address is a
        // stable identity.
        self.f.as_ptr() as usize as u64
    }

    fn test(&self, e: &Expr) -> bool {
        crate::host_attach(|py| {
            let r = if self.exclude_type {
                Out(e.clone())
                    .into_pyobject(py)
                    .and_then(|o| o.call_method1("has", (self.f.bind(py),)))
                    .and_then(|r| r.is_truthy())
                    .map(|has| !has)
            } else {
                self.f
                    .bind(py)
                    .call1((Out(e.clone()),))
                    .and_then(|r| r.is_truthy())
            };
            match r {
                Ok(v) => v,
                Err(e) => {
                    stash(e);
                    false
                }
            }
        })
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// `Wild(name, exclude, properties, **assumptions)`, with the classes in
/// `exclude` given separately as `exclude_types`.
pub(crate) fn wild(
    name: &str,
    given: &[(bela_core::assume::Fact, bool)],
    exclude: Vec<Expr>,
    properties: Vec<Bound<'_, PyAny>>,
    exclude_types: Vec<Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let prop = |p: Bound<'_, PyAny>, exclude_type: bool| {
        Arc::new(PyProperty {
            f: p.unbind(),
            exclude_type,
        }) as Arc<dyn WildProperty>
    };
    let mut props: Vec<_> = exclude_types.into_iter().map(|p| prop(p, true)).collect();
    props.extend(properties.into_iter().map(|p| prop(p, false)));
    ctx()
        .wild(name, given, exclude, props)
        .map(Out)
        .map_err(err)
}

/// A Wild's `(exclude, properties, exclude_types)`.
#[allow(clippy::type_complexity)]
pub(crate) fn wild_spec(
    py: Python<'_>,
    e: &Expr,
) -> Option<(Vec<Expr>, Vec<Py<PyAny>>, Vec<Py<PyAny>>)> {
    let Node::Symbol(s) = e.node() else {
        return None;
    };
    s.wild().map(|w| {
        let exclude = w.exclude.to_vec();
        let py_props: Vec<&PyProperty> = w
            .properties
            .iter()
            .filter_map(|p| p.as_any().downcast_ref::<PyProperty>())
            .collect();
        let pick = |types: bool| {
            py_props
                .iter()
                .filter(|p| p.exclude_type == types)
                .map(|p| p.f.clone_ref(py))
                .collect()
        };
        (exclude, pick(false), pick(true))
    })
}

/// `e.has(p)` for an expression `p`.
#[pyfunction]
fn _has(e: &Bound<'_, PyAny>, p: &Bound<'_, PyAny>) -> PyResult<bool> {
    ctx().has_pattern(&require(e)?, &require(p)?).map_err(err)
}

/// The nodes of `e` in preorder, repeated as often as they occur (SymPy's
/// `preorder_traversal` without keys).
#[pyfunction]
fn _preorder(e: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    Ok(bela_native::ops::slim_ca1_rewrite::preorder(require(e)?)
        .into_iter()
        .map(Out)
        .collect())
}

/// `Add._combine_inverse(lhs, rhs)` (`add=True`) or
/// `Mul._combine_inverse(lhs, rhs)`.
#[pyfunction]
fn _combine_inverse(lhs: &Bound<'_, PyAny>, rhs: &Bound<'_, PyAny>, add: bool) -> PyResult<Out> {
    let (l, r) = (require(lhs)?, require(rhs)?);
    ctx().combine_inverse(&l, &r, add).map(Out).map_err(err)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_has, m)?)?;
    m.add_function(wrap_pyfunction!(_preorder, m)?)?;
    m.add_function(wrap_pyfunction!(_combine_inverse, m)?)?;
    Ok(())
}
