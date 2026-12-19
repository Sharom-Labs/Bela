//! The queries over an expression's nodes: `atoms`, `find`,
//! `count`, `_atomic` and `is_same`.
//!
//! A class test runs on the node's registered class, so the nodes that
//! don't match never get a Python object.

use pyo3::prelude::*;
use pyo3::types::{PySet, PyType};
use bela_core::Expr;
use bela_core::order::sympy_args;

use super::{node_isinstance, obj};
use crate::core::numbers::is_sympify_error;
use crate::core::sympify::{as_expr, sympify_strict};
use crate::core::{Truthy, classes};
use crate::wrappers::class_of;
use crate::{PyExpr, require};

/// `isinstance(n, types)` for nodes `n`.
pub(crate) struct TypeTest<'py> {
    types: Vec<Bound<'py, PyAny>>,
    /// Whether no metaclass of `types` overrides `__instancecheck__`, so
    /// the test can run on the node's class.
    by_class: bool,
}

/// Whether `isinstance(obj, t)` is decided by `type(obj)` alone: no class
/// in the MRO of `t`'s metaclass before `type` defines `__instancecheck__`.
fn plain_instancecheck(t: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = t.py();
    let ty = py.get_type::<PyType>();
    for klass in t
        .get_type()
        .getattr(pyo3::intern!(py, "__mro__"))?
        .try_iter()?
    {
        let klass = klass?;
        if klass.is(&ty) {
            return Ok(true);
        }
        if super::has_own(&klass, "__instancecheck__")? {
            return Ok(false);
        }
    }
    Ok(true)
}

impl<'py> TypeTest<'py> {
    pub(crate) fn new(types: Vec<Bound<'py, PyAny>>) -> PyResult<Self> {
        let mut by_class = true;
        for t in &types {
            by_class &= plain_instancecheck(t)?;
        }
        Ok(TypeTest { types, by_class })
    }

    pub(crate) fn test(&self, py: Python<'py>, e: &Expr) -> PyResult<bool> {
        if self.by_class {
            // Function-class placeholders box as the Python class object,
            // not as an instance of the placeholder's registered class.
            if bela_core::raw::as_function_class(e).is_some() {
                let object = obj(py, e)?;
                for t in &self.types {
                    if object.is_instance(t)? {
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
            // An applied undefined function's class exists only once its
            // node has been converted (a parsed `f(x)` inside a sum): the
            // conversion makes it, as the wrapper's own type.
            let cls = if matches!(e.node(), bela_core::Node::Apply(..)) {
                obj(py, e)?.get_type()
            } else {
                class_of(py, e)
            };
            for t in &self.types {
                if cls.is_subclass(t)? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        let o = obj(py, e)?;
        for t in &self.types {
            if o.is_instance(t)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// `_sympify(p)`, or None if that raises a SympifyError.
pub(crate) fn try_sympify<'py>(p: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    match sympify_strict(p) {
        Ok(v) => Ok(Some(v)),
        Err(e) if is_sympify_error(p.py(), &e)? => Ok(None),
        Err(e) => Err(e),
    }
}

/// The atom-like quantities of `e` as far as substitution is concerned:
/// its free symbols, Derivatives and Functions, not looking inside the
/// latter unless `recursive`.
#[pyfunction]
#[pyo3(name = "_atomic", signature = (e, recursive=Truthy(false)))]
fn atomic<'py>(e: &Bound<'py, PyAny>, recursive: Truthy) -> PyResult<Bound<'py, PySet>> {
    let recursive = recursive.0;
    let py = e.py();
    let out = PySet::empty(py)?;
    if !e.is_instance(&classes::basic(py)?)? {
        return Ok(out);
    }
    let free = e.getattr(pyo3::intern!(e.py(), "free_symbols"))?;
    let symbol = classes::symbol(py)?;
    let applied = TypeTest::new(vec![classes::derivative(py)?, classes::function(py)?])?;
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![require(e)?];
    while let Some(p) = stack.pop() {
        if !seen.insert(p.clone()) {
            continue;
        }
        if node_isinstance(py, &p, &symbol)? {
            let o = obj(py, &p)?;
            if free.contains(&o)? {
                out.add(o)?;
            }
        } else if applied.test(py, &p)? {
            out.add(obj(py, &p)?)?;
            if !recursive {
                continue;
            }
        }
        stack.extend(sympy_args(&p).into_iter().rev());
    }
    Ok(out)
}

/// A node of `is_same`'s walk: native, or any other Python object.
fn postorder_objects<'py>(e: &Bound<'py, PyAny>, out: &mut Vec<Bound<'py, PyAny>>) -> PyResult<()> {
    if e.is_instance(&classes::basic(e.py())?)? {
        for a in e.getattr(pyo3::intern!(e.py(), "args"))?.try_iter()? {
            postorder_objects(&a?, out)?;
        }
    }
    out.push(e.clone());
    Ok(())
}

fn postorder_nodes(e: &Expr, out: &mut Vec<Expr>) {
    for a in sympy_args(e) {
        postorder_nodes(&a, out);
    }
    out.push(e.clone());
}

/// `Basic.is_same(a, b, approx)`: `a` and `b` structurally the same, with
/// the same classes (so `S(2)` and `S(2.0)` differ); `approx(a, b)`
/// decides at the first pair of numbers, if given.
#[pyfunction]
#[pyo3(name = "is_same", signature = (a, b, approx=None))]
pub(crate) fn is_same_objects(
    a: &Bound<'_, PyAny>,
    b: &Bound<'_, PyAny>,
    approx: Option<&Bound<'_, PyAny>>,
) -> PyResult<bool> {
    let py = a.py();
    let approx = approx.filter(|f| f.is_truthy().unwrap_or(true));
    let number = classes::number(py)?;
    // Opaque Basic nodes can retain Python arguments whose classes differ
    // from their internal expression images (e.g. float versus Float).
    if let (Some(x), Some(y)) = (as_expr(a), as_expr(b))
        && !x.has_opaque()
        && !y.has_opaque()
    {
        let (mut xs, mut ys) = (vec![], vec![]);
        postorder_nodes(&x, &mut xs);
        postorder_nodes(&y, &mut ys);
        let eq_slot = py.get_type::<PyExpr>().getattr("__eq__")?;
        for (i, x) in xs.iter().enumerate() {
            let Some(y) = ys.get(i) else {
                return Ok(false);
            };
            let (cx, cy) = (class_of(py, x), class_of(py, y));
            if cx.is_subclass(&number)? {
                if !cy.is_subclass(&number)? {
                    return Ok(false);
                }
                if let Some(f) = approx {
                    return f.call1((obj(py, x)?, obj(py, y)?))?.is_truthy();
                }
            }
            if !cx.is(&cy) {
                return Ok(false);
            }
            let equal = x == y
                || bela_polytools::pure_eq(x, y)
                || (!cx.getattr(pyo3::intern!(cx.py(), "__eq__"))?.is(&eq_slot)
                    && obj(py, x)?.eq(obj(py, y)?)?);
            if !equal {
                return Ok(false);
            }
        }
        return Ok(xs.len() == ys.len());
    }
    let (mut xs, mut ys) = (vec![], vec![]);
    postorder_objects(a, &mut xs)?;
    postorder_objects(b, &mut ys)?;
    for (i, x) in xs.iter().enumerate() {
        let Some(y) = ys.get(i) else {
            return Ok(false);
        };
        if x.is_none() || y.is_none() {
            return Ok(false);
        }
        if x.is_instance(&number)? {
            if !y.is_instance(&number)? {
                return Ok(false);
            }
            if let Some(f) = approx {
                return f.call1((x, y))?.is_truthy();
            }
        }
        if !(x.eq(y)?
            && x.getattr(pyo3::intern!(x.py(), "__class__"))?
                .eq(y.getattr(pyo3::intern!(y.py(), "__class__"))?)?)
        {
            return Ok(false);
        }
    }
    Ok(xs.len() == ys.len())
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(atomic, m)?)?;
    m.add_function(wrap_pyfunction!(is_same_objects, m)?)?;
    Ok(())
}
