//! `sympy.matrices.dense`'s NumPy helpers: `list2numpy`, `matrix2numpy`
//! and `symarray` (an object array of Symbols named by their indices).

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use crate::core::classes;

/// `numpy.empty(shape, dtype)`.
fn empty<'py>(
    py: Python<'py>,
    shape: impl IntoPyObject<'py>,
    dtype: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    py.import("numpy")?.getattr("empty")?.call1((shape, dtype))
}

// `list2numpy(l, dtype=object)`: a 1-D array of the items of `l`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__matrices__dense__list2numpy!()]
#[pyfunction(signature = (l, dtype=crate::core::Arg::Omitted), text_signature = "(l, dtype=object)")]
fn list2numpy<'py>(
    l: &Bound<'py, PyAny>,
    dtype: crate::core::Arg<'py>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = l.py();
    let dtype = match dtype {
        crate::core::Arg::Given(d) => d,
        crate::core::Arg::Omitted => py.import("builtins")?.getattr("object")?,
    };
    let a = empty(py, l.len()?, &dtype)?;
    for (i, s) in l.try_iter()?.enumerate() {
        a.set_item(i, s?)?;
    }
    Ok(a)
}

// `matrix2numpy(m, dtype=object)`: a 2-D array of the entries of `m`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__matrices__dense__matrix2numpy!()]
#[pyfunction(signature = (m, dtype=crate::core::Arg::Omitted), text_signature = "(m, dtype=object)")]
fn matrix2numpy<'py>(
    m: &Bound<'py, PyAny>,
    dtype: crate::core::Arg<'py>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = m.py();
    let dtype = match dtype {
        crate::core::Arg::Given(d) => d,
        crate::core::Arg::Omitted => py.import("builtins")?.getattr("object")?,
    };
    let a = empty(py, m.getattr("shape")?, &dtype)?;
    let rows: usize = m.getattr("rows")?.extract()?;
    let cols: usize = m.getattr("cols")?.extract()?;
    for i in 0..rows {
        for j in 0..cols {
            a.set_item((i, j), m.get_item((i, j))?)?;
        }
    }
    Ok(a)
}

// `symarray(prefix, shape, **kwargs)`: an object array whose entry at
// `(i, j, ...)` is `Symbol("prefix_i_j...", **kwargs)`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__matrices__dense__symarray!()]
#[pyfunction(signature = (prefix, shape, **kwargs))]
fn symarray<'py>(
    prefix: &Bound<'py, PyAny>,
    shape: &Bound<'py, PyAny>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = prefix.py();
    let np = py.import("numpy")?;
    let object = py.import("builtins")?.getattr("object")?;
    let arr = empty(py, shape, &object)?;
    let prefix = prefix.str()?.to_string();
    let symbol = classes::symbol(py)?;
    for index in np.getattr("ndindex")?.call1((shape,))?.try_iter()? {
        let index = index?.cast_into::<PyTuple>()?;
        let mut name = prefix.clone();
        for i in index.iter() {
            name.push('_');
            name.push_str(&i.str()?.to_string());
        }
        arr.set_item(&index, symbol.call((name,), kwargs)?)?;
    }
    Ok(arr)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(list2numpy, m)?)?;
    m.add_function(wrap_pyfunction!(matrix2numpy, m)?)?;
    m.add_function(wrap_pyfunction!(symarray, m)?)
}
