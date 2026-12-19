//! `sympy.core.operations`: `AssocOp` and `LatticeOp`, the bases of user
//! associative operations (bela's `Add` and `Mul` are native), their
//! construction, flattening and `make_args`.
//!
//! Each function takes the class or the instance first, as the method it
//! implements; `python/sympy_bela/core/operations.py` binds them to the
//! classes.

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyFrozenSet, PyList, PyTuple, PyType};

use super::classes;
use super::core_attr;
use super::sympify::{sympify_strict, sympify_value};
use crate::Out;

/// `Basic.__new__(cls, *args)`.
fn basic_new<'py>(
    cls: &Bound<'py, PyAny>,
    args: Vec<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let mut all = Vec::with_capacity(args.len() + 1);
    all.push(cls.clone());
    all.extend(args);
    classes::basic(py)?
        .getattr(pyo3::intern!(py, "__new__"))?
        .call1(PyTuple::new(py, all)?)
}

/// `AssocOp.__new__(cls, *args, evaluate=None, _sympify=True)`: the
/// identity dropped, a lone argument returned, and the rest flattened by
/// `cls.flatten` (unless `evaluate=False`).
#[pyfunction]
#[pyo3(signature = (cls, *args, evaluate=None, _sympify=true))]
fn assoc_new<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    evaluate: Option<&Bound<'py, PyAny>>,
    _sympify: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    // Sympification and exact flatten-result extraction stay at the codec edge.
    let items = if _sympify {
        args.iter()
            .map(|a| sympify_strict(&a))
            .collect::<PyResult<Vec<_>>>()?
    } else {
        args.iter().collect()
    };
    let values = items
        .iter()
        .map(crate::native::convert::retained_value)
        .collect::<Vec<_>>();
    let class = crate::native::convert::retained_value(cls.as_any());
    let evaluate = evaluate
        .map(crate::native::convert::retained_value)
        .unwrap_or(bela_native::Value::None);
    let action = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_co2_operations::assoc_prepare_values(
            c, class, &values, &evaluate, false,
        )
    })?;
    match action {
        bela_native::ops::slim_co2_operations::AssocAction::Return(value) => {
            crate::native::value_to_py(py, value, None)
        }
        bela_native::ops::slim_co2_operations::AssocAction::Flatten { values, .. } => {
            let items = values
                .into_iter()
                .map(|value| crate::native::value_to_py(py, value, None))
                .collect::<PyResult<Vec<_>>>()?;
            let flat =
                cls.call_method1(pyo3::intern!(py, "flatten"), (PyList::new(py, items)?,))?;
            let (c_part, nc_part, _): (Bound<'py, PyAny>, Bound<'py, PyAny>, Bound<'py, PyAny>) =
                flat.extract()?;
            let all = c_part.add(nc_part)?;
            cls.call_method1(pyo3::intern!(py, "_from_args"), (all,))
        }
    }
}

/// `AssocOp._from_args(args)`: an instance of `cls` with exactly these
/// arguments (the identity for none, the argument for one).
#[pyfunction]
#[pyo3(signature = (cls, args, is_commutative=None))]
fn from_args<'py>(
    cls: &Bound<'py, PyAny>,
    args: &Bound<'py, PyAny>,
    is_commutative: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let _ = is_commutative;
    let mut items: Vec<Bound<'py, PyAny>> = args.try_iter()?.collect::<PyResult<_>>()?;
    match items.len() {
        0 => cls.getattr(pyo3::intern!(cls.py(), "identity")),
        1 => Ok(items.remove(0)),
        _ => basic_new(cls, items),
    }
}

/// `AssocOp._new_rawargs(*args)`: `self.func._from_args(args)`.
#[pyfunction]
#[pyo3(signature = (e, *args, reeval=true, **kwargs))]
fn new_rawargs<'py>(
    e: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    reeval: bool,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let _ = (reeval, kwargs);
    call(
        e.py(),
        "AssocOp._new_rawargs",
        std::iter::once(e.clone()).chain(args.iter()),
        None,
    )
}

/// `AssocOp.flatten(seq)`: `([], args, None)` with the nested instances
/// of exactly `cls` merged into their parent, in order.
#[pyfunction]
fn flatten<'py>(cls: &Bound<'py, PyAny>, seq: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let py = cls.py();
    // Preserve Mul's existing direct path and its callback/iteration boundaries.
    if cls.is(super::classes::mul(py)?) {
        let values = seq
            .try_iter()?
            .map(|v| super::sympify::sympify_expr(&v?))
            .collect::<PyResult<Vec<_>>>()?;
        if values.iter().all(bela_core::assume::commutes) {
            let values = bela_native::ops::slim_co2_operations::mul_flatten(crate::ctx(), values)
                .map_err(crate::err)?;
            return PyTuple::new(
                py,
                [
                    pyo3::types::PyList::new(py, values.into_iter().map(Out))?.into_any(),
                    pyo3::types::PyList::empty(py).into_any(),
                    py.None().into_bound(py),
                ],
            );
        }
    }
    let class = crate::native::convert::retained_value(cls);
    let sequence = crate::native::convert::retained_value(seq);
    let result = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_co2_operations::flatten_plain(c, &class, &sequence)
    })?;
    crate::native::value_to_py(py, result, None)?
        .cast_into()
        .map_err(Into::into)
}

/// `sympy_bela.core.operations.ShortCircuit`.
fn short_circuit(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static CELL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    core_attr(py, &CELL, "operations", "ShortCircuit")
}

/// `LatticeOp._new_args_filter(seq)`: the arguments without the identity,
/// nested instances of `cls` flattened; `ShortCircuit` at the zero.
#[pyfunction]
fn new_args_filter<'py>(
    cls: &Bound<'py, PyAny>,
    seq: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyList>> {
    let py = cls.py();
    let class = crate::native::convert::retained_value(cls);
    let sequence = crate::native::convert::retained_value(seq);
    let action = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_co2_operations::filter_action(c, &class, &sequence)
    })?;
    match action {
        bela_native::ops::slim_co2_operations::FilterAction::Zero(value) => {
            let value = crate::native::value_to_py(py, value, None)?;
            Err(PyErr::from_value(short_circuit(py)?.call1((value,))?))
        }
        bela_native::ops::slim_co2_operations::FilterAction::Items(values) => {
            let values = values
                .into_iter()
                .map(|value| crate::native::value_to_py(py, value, None))
                .collect::<PyResult<Vec<_>>>()?;
            PyList::new(py, values)
        }
    }
}

/// `LatticeOp.__new__(cls, *args)`: the distinct arguments (through
/// `cls._new_args_filter`), in canonical order; the zero absorbs all.
#[pyfunction]
#[pyo3(signature = (cls, *args, **options))]
fn lattice_new<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let _ = options;
    let py = cls.py();
    // sympified lazily: the zero stops before the arguments after it
    let sympify = wrap_pyfunction!(super::sympify::sympify_strict, py)?;
    let items = py
        .import("builtins")?
        .getattr("map")?
        .call1((sympify, args))?;
    let filtered = match cls.call_method1(pyo3::intern!(py, "_new_args_filter"), (items,)) {
        Ok(f) => f,
        Err(e) if e.is_instance(py, &short_circuit(py)?) => {
            return sympify_value(&cls.getattr(pyo3::intern!(py, "zero"))?);
        }
        Err(e) => return Err(e),
    };
    let set = PyFrozenSet::new(py, filtered.try_iter()?.collect::<PyResult<Vec<_>>>()?)?;
    match set.len() {
        0 => sympify_value(&cls.getattr(pyo3::intern!(py, "identity"))?),
        1 => set
            .iter()
            .next()
            .ok_or_else(|| PyTypeError::new_err("empty")),
        _ => {
            let ordered = super::sorting::ordered(&set, None, true, false)?;
            basic_new(cls, ordered.try_iter()?.collect::<PyResult<_>>()?)
        }
    }
}

/// `LatticeOp._argset`: the arguments as a frozenset (kept with an
/// `And`/`Or` wrapper, as SymPy keeps it).
#[pyfunction]
fn argset<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyFrozenSet>> {
    if let Ok(w) = e.cast::<crate::PyExpr>()
        && matches!(
            w.get().inner.node(),
            bela_core::Node::Compound(bela_core::Compound::And | bela_core::Compound::Or, _)
        )
    {
        return crate::wrappers::argset_of(e.py(), w.get());
    }
    call(e.py(), "LatticeOp._argset", [e.clone()], None)?
        .cast_into()
        .map_err(Into::into)
}

/// `LatticeOp._compare_pretty(a, b)`: -1, 0 or 1 by the strings.
#[pyfunction]
fn compare_pretty(a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<i32> {
    call(
        a.py(),
        "LatticeOp._compare_pretty",
        [a.clone(), b.clone()],
        None,
    )?
    .extract()
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(assoc_new, m)?)?;
    m.add_function(wrap_pyfunction!(from_args, m)?)?;
    m.add_function(wrap_pyfunction!(new_rawargs, m)?)?;
    m.add_function(wrap_pyfunction!(flatten, m)?)?;
    m.add_function(wrap_pyfunction!(new_args_filter, m)?)?;
    m.add_function(wrap_pyfunction!(lattice_new, m)?)?;
    m.add_function(wrap_pyfunction!(argset, m)?)?;
    m.add_function(wrap_pyfunction!(compare_pretty, m)?)?;
    Ok(())
}

fn call<'py>(
    py: Python<'py>,
    name: &str,
    values: impl IntoIterator<Item = Bound<'py, PyAny>>,
    kw: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    crate::native::slim_co2::operation(py, name, values, kw)
}
